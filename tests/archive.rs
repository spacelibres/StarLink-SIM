use serde_json::{Value, json};
use starlink_sim::{Profile, load};
use std::{collections::BTreeSet, path::Path};

#[test]
#[ignore = "requires the two source IQ files and verified indices or models"]
fn archived_observations() {
    // Fixtures are test-only projections of StarlinkBeacon E174 and E311.
    let archive: Vec<Value> = include_str!("e174.jsonl")
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(archive.len(), 28);
    let mut modes = BTreeSet::new();
    let mut retries = 0;
    let mut matched = 0;
    let mut hashes = 0;
    for (profile, name, words) in [
        (Profile::Ut, "ut250", 684),
        (Profile::Legacy, "legacy480", 529),
    ] {
        let c = load(Path::new("data"), profile, false).unwrap();
        let mut count = 0;
        let mut seen = BTreeSet::new();
        for (i, f) in c.frames.iter().enumerate() {
            let entries = archive
                .iter()
                .filter(|e| e["profile"] == name && e["gps"] == f.gps)
                .collect::<Vec<_>>();
            assert_eq!(entries.len(), 1);
            let e = entries[0];
            assert!(seen.insert(&f.gps));
            assert_eq!(e["frame"], i);
            let p = &f.ofdm;
            assert!(p.crc8_both);
            assert_eq!(e["h1"], json!(p.h1));
            assert_eq!(e["h2"], json!(p.h2));
            assert_eq!(e["start"], p.h2_start);
            assert_eq!(p.h2_end, p.h2_start + 114 * p.h2.len());
            let t = &p.clock;
            assert_eq!(
                e["clock"],
                json!([
                    t.counter,
                    t.anchor_gps_s,
                    t.correction_ticks_540mhz,
                    t.length_selector,
                    t.record_bytes,
                    t.countdown,
                    t.groups
                ])
            );
            assert!((-27..=0).contains(&t.residual_27ths_ns));
            let expected = e["allocations"].as_array().unwrap();
            assert_eq!(expected.len(), p.allocations.len());
            let mut next = p.h2_end;
            for (a, v) in p.allocations.iter().zip(expected) {
                assert_eq!(v["mcs"], a.mcs);
                assert_eq!(v["codeword_count"], a.words);
                assert_eq!(a.start, next);
                next += a.resources_per_word * a.words;
                assert_eq!(a.stop, next);
                assert_eq!(a.checks.len(), a.words);
                assert_eq!(a.passed(), a.words);
                modes.insert(a.mcs);
                count += a.words;
                for w in &a.checks {
                    if let Some(first) = &w.first_attempt {
                        assert!(first.final_failed > 0 && first.codeword_sha256.is_none());
                        retries += 1;
                    }
                    assert_eq!(w.final_failed, 0);
                    assert!(w.shifted_failed > 0);
                }
            }
            assert_eq!(next + p.unassigned, 301200);
            assert!((-0.6..0.4).contains(&p.tail_db_re_h1.unwrap()));
            matched += 1;
        }
        assert_eq!(count, words);
        if profile == Profile::Ut {
            for line in include_str!("e311.txt").lines() {
                let mut it = line.split_whitespace();
                let [frame, mcs, resource] =
                    std::array::from_fn(|_| it.next().unwrap().parse::<usize>().unwrap());
                let a = c.frames[frame]
                    .ofdm
                    .allocations
                    .iter()
                    .find(|a| a.mcs == mcs && (a.start..a.stop).contains(&resource))
                    .unwrap();
                let off = resource - a.start;
                assert_eq!(off % a.resources_per_word, 0);
                assert_eq!(
                    a.checks[off / a.resources_per_word]
                        .codeword_sha256
                        .as_deref(),
                    it.next()
                );
                hashes += 1;
            }
        }
    }
    assert_eq!((matched, modes.len(), hashes, retries), (26, 19, 10, 1));
}

#[test]
#[ignore = "requires pinned IQ files"]
fn liu_atlas() {
    use starlink_sim::grid::{Kind, SIZE, coord};
    let mut regions = 0;
    let mut measured = 0;
    let mut deltas = [vec![], vec![], vec![]];
    let records = include_str!("e174.jsonl")
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
    for source in [Profile::Ut, Profile::Legacy] {
        let c = load(Path::new("data"), source, false).unwrap();
        for (i, f) in c.atlas().enumerate() {
            let e = records.iter().find(|e| e["gps"] == f.gps).unwrap();
            assert_eq!(e["h1"], json!(f.ofdm.h1));
            assert_eq!(e["h2"], json!(f.ofdm.h2));
            assert_eq!(e["start"], f.ofdm.h2_start);
            let g = &f.grid;
            assert_eq!(g.iq.len(), g.observed);
            let mut next = 0;
            for r in &g.regions {
                assert_eq!(r.start, next);
                assert_eq!(r.first, coord(next));
                next = r.stop;
                assert_eq!(r.last, coord(next - 1));
                assert_eq!(r.samples(&g.iq).count(), r.observed.min(4000));
                measured += r.observed;
                regions += 1;
            }
            assert_eq!(next, SIZE);
            if source == Profile::Legacy {
                assert_eq!(g.observed, SIZE);
                // Table I in chronological file order (R16/R17 occur earlier).
                let leading = g
                    .regions
                    .iter()
                    .take_while(|r| match r.kind {
                        Kind::Allocation(j) => f.ofdm.allocations[j].modulation == "BPSK",
                        Kind::Suffix => false,
                        _ => true,
                    })
                    .last()
                    .unwrap()
                    .stop;
                assert_eq!(
                    leading,
                    [
                        12744, 14792, 10924, 8648, 12744, 27080, 10810, 6600, 12744, 41416, 10810,
                        8648, 12744, 27080, 27308, 6600, 10810, 25032
                    ][i]
                );
                let ends = g.signal_ends.unwrap();
                if i == 2 {
                    assert_eq!(ends[1], 296995);
                    assert_eq!(g.descriptor_end, 296995);
                }
                for (j, &end) in ends.iter().enumerate() {
                    deltas[j].push(g.descriptor_end as i64 - end as i64)
                }
            } else if i == 9 {
                assert_eq!(g.observed, 35 * 1004);
                assert_eq!(f.ofdm.allocations[0].checks.len(), 6);
                assert!(g.signal_ends.is_none() && g.periodic.is_none());
                assert!(g.regions.last().unwrap().mean_iq.is_none());
            } else {
                let tail = g.periodic.as_ref().unwrap();
                assert!(tail.held_score >= 0.8);
                assert_eq!(tail.refined, g.descriptor_end);
            }
        }
    }
    assert_eq!((regions, measured), (193, 8167540));
    assert_eq!(
        deltas[1]
            .iter()
            .filter(|&&d| d != 0)
            .copied()
            .collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(
        deltas.map(|row| row.iter().filter(|&&d| d == 0).count()),
        [9, 16, 15]
    );
}

#[test]
#[ignore = "requires the two verified IQ captures"]
fn byte_boundaries() {
    for (source, fixture, n, records, children, bytes) in [
        (
            Profile::Legacy,
            include_str!("e380.jsonl"),
            32,
            36,
            348,
            422000,
        ),
        (
            Profile::Ut,
            include_str!("e311-boundaries.jsonl"),
            9,
            133,
            880,
            1058720,
        ),
    ] {
        let capture = load(Path::new("data"), source, false).unwrap();
        let rows: Vec<Value> = fixture
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), n);
        let mut matched = BTreeSet::new();
        let mut totals = (0, 0, 0, 0, 0);
        for (i, f) in capture.atlas().enumerate() {
            let frame = i as i64 - i64::from(source == Profile::Legacy);
            let span = f.control.control_span.as_ref().unwrap();
            assert_eq!(Some(span.first_bytes), f.ofdm.clock.record_bytes);
            assert_eq!(
                span.next_marker,
                f.control.directory.as_ref().unwrap().length + span.first_bytes
            );
            assert!(span.optional.is_some());
            for a in &f.ofdm.allocations {
                let l = &a.layout;
                assert_eq!(l.negative_hits, 0);
                assert_eq!(l.expected, a.words * a.systematic_bits / 8);
                totals.2 += l.verified_prefix;
                if l.verified_prefix < l.expected {
                    assert_eq!((source, i), (Profile::Ut, 9));
                    assert!(l.zero_tail.is_none() && l.records.is_empty());
                    if a.mcs == 66 {
                        assert_eq!(l.verified_prefix, 9216);
                        assert_eq!(l.prefix_candidates.len(), 1);
                        let candidate = &l.prefix_candidates[0];
                        assert_eq!(
                            (candidate.start, candidate.stop, candidate.type_hex.as_str()),
                            (88, 156, "90")
                        );
                        assert_eq!(l.directory.as_ref().unwrap().length, 88);
                    } else {
                        assert_eq!(l.verified_prefix, 0)
                    }
                    continue;
                }
                assert!(l.prefix_candidates.is_empty());
                totals.3 += 1;
                totals.4 += usize::from(l.complemented);
                let dir = l.directory.as_ref().map_or(0, |d| d.length);
                let mut offset = dir;
                for r in &l.records {
                    assert_eq!(r.start, offset);
                    assert_eq!(
                        r.header_bytes,
                        (20 + 12 * r.child_lengths.len()).div_ceil(8)
                    );
                    assert_eq!(r.header_padding.unwrap_or(0), 0);
                    offset += r.header_bytes;
                    for (&start, &len) in r.child_starts.iter().zip(&r.child_lengths) {
                        assert_eq!(start, offset);
                        assert!((1..=2047).contains(&len));
                        offset += len;
                        totals.1 += 1;
                    }
                    assert_eq!(offset, r.stop);
                    totals.0 += 1;
                }
                assert_eq!(offset + l.zero_tail.unwrap(), l.expected);
                if source == Profile::Legacy && a.mcs == 5 {
                    assert_eq!((dir, l.zero_tail), (8, Some(120)));
                }
                if let Some(e) = rows
                    .iter()
                    .find(|e| e["frame"] == frame && e["resource"] == a.start)
                {
                    assert!(matched.insert((frame, a.start)));
                    assert_eq!(e["mcs"], a.mcs);
                    assert_eq!(e["words"], a.words);
                    assert_eq!(e["records"], json!(l.records));
                    assert_eq!(e["tail"], json!(l.zero_tail));
                    if source == Profile::Legacy {
                        assert_eq!(e["directory"], dir);
                        assert_eq!(e["sha"], json!(l.system_bytes_sha256));
                    }
                }
            }
        }
        assert_eq!(matched.len(), n);
        let (closed, inverted) = if source == Profile::Legacy {
            (34, 6)
        } else {
            (43, 0)
        };
        assert_eq!(totals, (records, children, bytes, closed, inverted));
    }
}
