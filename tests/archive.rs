use serde_json::{Value, json};
use starlink_sim::{Profile, load};
use std::{collections::BTreeSet, path::Path};

#[test]
fn slot_layout_and_boundaries() {
    use starlink_sim::ofdm::AfterGround;
    for len in [135, 163] {
        let mut record = vec![0; len];
        let p = len - 36;
        record[p..p + 10].copy_from_slice(&[107, 32, 4, 0x21, 0x84, 0x30, 0, 0, 0, 0x10]);
        let mut a = AfterGround::read(&record).unwrap();
        assert_eq!(a.adjacent_byte, 107);
        assert_eq!(a.digits(), "12480300000001");
        assert_eq!(a.candidate(0), None);
        for i in 4..16 {
            assert_eq!(a.candidate(i), Some([5, 10, 15].contains(&i)));
        }
        assert_eq!(a.candidate(16), None);
        for word in [
            0,
            0x0400 + 30,
            0x0400 + 0x20 + 1,
            0x0e00 + 106,
            0x0e00 + 114,
        ] {
            a.timing_word = word;
            assert_eq!(a.candidate(15), None);
        }
        a.timing_word = 0x0800 + 64;
        assert_eq!(a.candidate(20), None);
        assert_eq!(a.candidate(usize::MAX), None);
        record[0] = 1;
        assert!(AfterGround::read(&record).is_none());
    }
    assert!(AfterGround::read(&[0; 156]).is_none());
    assert!(AfterGround::read(&[]).is_none());
}

#[test]
#[ignore = "requires both pinned Ku captures"]
fn slot_observations() {
    for (profile, adjacent, expected) in [
        (Profile::Legacy, 121, [73, 32]),
        (Profile::Ut, 107, [0, 28]),
    ] {
        let c = load(Path::new("data"), profile, false).unwrap();
        let first = c.atlas().next().unwrap().ground.unwrap();
        let mut count = [0usize; 2];
        for f in c.atlas() {
            assert_eq!(f.ground, Some(first));
            let t = &f.ofdm.clock;
            let a = t.after_ground.as_ref().unwrap();
            assert_eq!(a.adjacent_byte, adjacent);
            assert_eq!(
                a.timing_word,
                2 * u16::from(t.countdown.unwrap()) + 512 * u16::from(t.groups.unwrap())
            );
            for bit in c.atlas().filter_map(|g| f.slot_match(g)) {
                count[usize::from(bit)] += 1;
            }
        }
        let periods = c
            .atlas()
            .map(|f| {
                let t = &f.ofdm.clock;
                t.after_ground.as_ref().unwrap().period(t.counter)
            })
            .collect::<Vec<_>>();
        let ends = periods
            .iter()
            .filter_map(|r| r.boundary)
            .collect::<BTreeSet<_>>();
        let fits = |q| starlink_sim::period::fits(&periods, q);
        let ordinary = periods.iter().filter(|r| r.boundary.is_some()).count();
        assert_eq!(fits(adjacent >> 1), ordinary);
        assert_eq!(
            (2..=63)
                .filter(|&q| fits(q) == ordinary)
                .collect::<Vec<_>>(),
            [adjacent >> 1]
        );
        if profile == Profile::Legacy {
            assert_eq!(ends, [4380].into());
            assert_eq!(ordinary, 18);
        }
        if profile == Profile::Ut {
            assert_eq!(ends, [6943, 6996].into());
            assert_eq!(ordinary, 9);
            assert_eq!(periods[1].state, starlink_sim::period::State::Reload);
            assert_eq!(periods[2].delay_ms, Some(60.));
            use starlink_sim::ReferenceCheck::{Outside, Same};
            let u03 = c.atlas().nth(2).unwrap();
            let rows = c.beam_candidates(u03);
            assert_eq!(rows.len(), 10);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(row.counter, 6955 + 4 * i as u64);
                assert_eq!(row.check, if i < 7 { Same } else { Outside });
                assert_eq!(row.observed_byte, (i < 7).then_some(107));
                assert_eq!(
                    row.observed_reference_deg,
                    if i < 7 { u03.ground } else { None }
                );
            }
            assert_eq!(format!("{:.2}", rows[0].delay_ms), "5.33");
            assert!(c.beam_candidates(c.atlas().nth(1).unwrap()).is_empty());
        }
        assert_eq!(count, expected);
    }
}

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

#[test]
#[ignore = "requires the two verified IQ captures"]
fn broadcast_inventory() {
    use starlink_sim::broadcast::Detail;
    let reference: Vec<Value> = include_str!("broadcast.jsonl")
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(reference.len(), 28);
    for (profile, src, count, unit_count, group_count, unknown) in [
        (Profile::Legacy, "480MSps", 72, 107, 44, 55210),
        (Profile::Ut, "250MSps", 30, 251, 85, 16080),
    ] {
        let c = load(Path::new("data"), profile, false).unwrap();
        let mut totals = (0, 0, 0, 0);
        let mut phases = [None; 4];
        let mut phase_matches = [0usize; 4];
        for (i, f) in c.atlas().enumerate() {
            let number = i as i64 - i64::from(profile == Profile::Legacy);
            let row = reference
                .iter()
                .find(|e| e["source"] == src && e["frame"] == number)
                .unwrap();
            let b = f.broadcast.as_ref().unwrap();
            let clock = &f.ofdm.clock;
            let k = clock.countdown.unwrap();
            assert_eq!(clock.groups, Some(k.div_ceil(8)));
            if profile == Profile::Legacy {
                assert_eq!(clock.counter + u64::from(k), 4380);
            } else if k == 53 {
                assert_eq!(clock.counter % 53, 4)
            } else {
                assert_eq!((clock.counter + u64::from(k)) % 53, 0)
            }
            assert_eq!(row["zeros"], b.padding_bytes);
            assert_eq!(b.padding_start + b.padding_bytes, f.cw as usize * 128);
            let mut at = f.control.directory.as_ref().unwrap().length;
            let mut unmapped = 0;
            let mut tags = vec![];
            for (j, r) in b.records.iter().enumerate() {
                tags.push(r.tag);
                assert_eq!(r.start, at);
                assert_eq!(row["starts"][j], r.start);
                assert_eq!(row["lengths"][j], r.stop - at);
                let mut prev = 0;
                for &(a, z) in &r.unmapped {
                    assert!(prev <= a && a < z && z <= 8 * (r.stop - at));
                    unmapped += z - a;
                    prev = z
                }
                at = r.stop;
                totals.0 += 1;
                match &r.detail {
                    Detail::State => assert_eq!(j, 0),
                    Detail::Entries { sha256, count, .. } => {
                        assert_eq!(row["wrapper"], *sha256);
                        assert_eq!(r.stop - r.start, 5 + count * 8);
                    }
                    Detail::Difference { delta } => {
                        assert_eq!(row["delta"], *delta);
                        let phase = (clock.counter % 4) as usize;
                        let pair = Some((r.stop - r.start, *delta));
                        if i < 4 {
                            phases[phase] = pair
                        } else {
                            for (shift, matched) in phase_matches.iter_mut().enumerate() {
                                *matched += usize::from(pair == phases[(phase + shift) % 4])
                            }
                        }
                    }
                    Detail::Units {
                        units,
                        groups,
                        footer,
                        counter,
                        delta,
                        width,
                    } => {
                        assert_eq!(row["counter"], *counter);
                        assert_eq!(*delta, 0);
                        assert_eq!(u64::from(*counter), f.ofdm.clock.counter);
                        assert_eq!(row["footer"], json!(footer));
                        assert_eq!(row["shared"].as_array().unwrap().len(), units.len());
                        let starts = row["groups"].as_array().unwrap();
                        assert_eq!(*groups, starts.len());
                        for (k, u) in units.iter().enumerate() {
                            assert_eq!(row["shared"][k], u.shared);
                            assert_eq!(row["fine"][k], u.fine_candidate);
                            let group =
                                starts.partition_point(|x| x.as_u64().unwrap() <= k as u64) - 1;
                            assert_eq!(u.group, group);
                            assert!(u.bit + width <= (r.stop - r.start) * 8);
                            if *width == 60 {
                                assert_eq!(
                                    u.sequence as usize,
                                    k - starts[group].as_u64().unwrap() as usize
                                )
                            } else if k > 0 {
                                assert_eq!(u.sequence as usize, (k - 1) % 4)
                            }
                        }
                        totals.1 += units.len();
                        totals.2 += groups;
                    }
                    Detail::Unknown => panic!("unclassified message {src} {number}"),
                }
            }
            assert_eq!(
                tags,
                if profile == Profile::Legacy {
                    vec![0, 8, 2, 1]
                } else {
                    vec![0, 8, 1]
                }
            );
            assert_eq!(at, b.padding_start);
            assert_eq!(unmapped, b.unmapped_bits);
            totals.3 += unmapped;
        }
        assert_eq!(totals, (count, unit_count, group_count, unknown));
        if profile == Profile::Legacy {
            assert_eq!(phase_matches, [14, 0, 0, 0]);
        }
    }
}

#[test]
#[ignore = "requires both public IQ files"]
fn reference_doppler() {
    use starlink_sim::doppler::{arc_check, predict};
    for (profile, res, h3, expected) in [
        (Profile::Legacy, 5, "851196c7fffffff", 15143.2619242),
        (Profile::Ut, 6, "86489e227ffffff", -13981.619472),
    ] {
        let c = load(Path::new("data"), profile, false).unwrap();
        let mut indices = vec![];
        for (i, f) in c.atlas().enumerate() {
            let p = predict(f, None).unwrap();
            assert!(p.geometric_hz.is_none());
            assert_eq!(p.compatible_h3_centers[0], (res, h3.to_string()));
            assert_eq!(p.compatible_h3_centers.len(), 16 - res as usize);
            assert_eq!(
                p.receiver_cfo_hz.is_some(),
                !(profile == Profile::Ut && i == 9)
            );
            if i == 0 {
                assert!((p.hz_per_ghz - expected).abs() < 0.001)
            }
            let rf = 12e9;
            let v = predict(f, Some(rf)).unwrap();
            assert!((v.geometric_hz.unwrap() + p.range_rate_mps * rf / 299792458.).abs() < 1e-8);
            if p.m28_words > 0 {
                indices.push((i, p.m28_words))
            }
        }
        let arc = arc_check(&c, false).unwrap();
        assert_eq!(arc.frames, if profile == Profile::Legacy { 18 } else { 9 });
        if profile == Profile::Legacy {
            assert_eq!(indices, [(2, 50), (6, 50), (10, 41), (14, 48)]);
            let m = arc_check(&c, true).unwrap();
            assert_eq!(m.frames, 4);
            assert!((m.span_ms - 16.).abs() < 0.001);
            for [before, after] in [
                m.east_km_before_after_detrending_hz_per_ghz,
                m.north_km_before_after_detrending_hz_per_ghz,
            ] {
                assert!(before > 8. && after < 1e-6)
            }
        } else {
            assert!(indices.is_empty() && arc_check(&c, true).is_none())
        }
    }
}

#[test]
#[ignore = "requires both pinned IQ files"]
fn m28_header_evidence() {
    let mut totals = [0; 4];
    let mut split_rows = vec![];
    let mut matches = vec![];
    let mut trials = 0;
    let mut gaps = 0;
    let mut descriptors = 0;
    let mut census = std::collections::BTreeMap::new();
    let mut blocks = vec![];
    let mut links = vec![];
    let mut labels = vec![];
    for profile in [Profile::Legacy, Profile::Ut] {
        let c = load(Path::new("data"), profile, false).unwrap();
        for (i, f) in c.atlas().enumerate() {
            let msg = f
                .broadcast
                .as_ref()
                .unwrap()
                .records
                .iter()
                .find(|r| r.tag == 1)
                .unwrap();
            if profile == Profile::Legacy {
                assert!(msg.distinct_sid_candidates.is_none())
            } else {
                labels.push(msg.distinct_sid_candidates.unwrap())
            }
            for a in &f.ofdm.allocations {
                if a.mcs != 28 {
                    assert!(a.layout.m28.is_none());
                    continue;
                }
                assert_eq!(profile, Profile::Legacy);
                let e = a.layout.m28.as_ref().unwrap();
                assert!(e.terminal_id.is_none() && e.terminal_count.is_none());
                assert_eq!(e.blocks.len(), a.layout.records.len());
                let budget = &e.budget;
                assert_eq!(budget.total(), a.words * 1120);
                assert_eq!(budget.unclassified + budget.directory + budget.padding, 0);
                for (sum, n) in totals.iter_mut().zip([
                    budget.record_headers,
                    budget.whole_headers,
                    budget.whole_remainder,
                    budget.fragments,
                ]) {
                    *sum += n;
                }
                let check = e.shared13.as_ref().unwrap();
                assert_eq!(check.copies, 4);
                assert_eq!(check.changed_from_previous_frame, Some(true));
                for (b, r) in e.blocks.iter().zip(&a.layout.records) {
                    assert_eq!(b.parts.len(), r.child_lengths.len());
                    assert_eq!(b.shifted_hits, 0);
                    assert_eq!(b.verified_descriptors(), b.parts.len());
                    descriptors += b.verified_descriptors();
                    assert_eq!(b.exact_gaps(), b.measured_gaps());
                    gaps += b.exact_gaps();
                    if b.local_class == Some(2) {
                        let cmp = b.aligned.as_ref().unwrap();
                        assert_eq!((cmp.whole, cmp.width), (b.exact_gaps(), 1316));
                        assert_eq!(cmp.changing_header_columns, [7]);
                        assert_eq!(cmp.first_change_excluding_counter, Some(20));
                        assert_eq!(
                            (
                                cmp.constant_after_header,
                                cmp.common_zero_suffix,
                                cmp.transport_sync_runs
                            ),
                            (0, 0, 0)
                        );
                        assert_eq!(b.scanned_starts, r.child_starts[1..]);
                        assert!(b.whole().all(
                            |p| p.descriptor == Some(0xa48) && p.next_header_gap == Some(1316)
                        ));
                        split_rows.push((
                            i,
                            b.parts[0].length,
                            b.exact_gaps(),
                            b.parts.last().unwrap().length,
                        ));
                    }
                    for (j, s) in b.parts.iter().enumerate() {
                        assert_eq!((s.start, s.length), (r.child_starts[j], r.child_lengths[j]));
                        if s.partial_start || s.partial_end {
                            assert!(s.class.is_none() && s.label.is_none() && s.step.is_none())
                        } else {
                            *census
                                .entry((s.class.unwrap(), s.label.unwrap(), s.length))
                                .or_insert(0usize) += 1;
                        }
                    }
                }
                for b in &e.blocks {
                    assert_eq!(b.distinct_patterns, 1);
                    assert_eq!(
                        b.matching_headers
                            + usize::from(b.partial_start)
                            + usize::from(b.partial_end),
                        b.segments
                    );
                    assert_eq!(b.adjacent_steps + 1, b.matching_headers);
                    blocks.push((i, b.offset, b.local_class.unwrap(), b.matching_headers));
                }
                trials += e.split_trials.len();
                for t in e.split_trials.iter().filter(|t| t.length_free_match) {
                    matches.push((t.tail, t.head));
                    assert!(t.sum_matches_next);
                }
                for l in &e.links {
                    assert!(l.outer_increment);
                    assert_eq!(l.bilateral_header_match, l.split_lengths.map(|_| true));
                    assert_eq!(l.previous_counter + 4, f.ofdm.clock.counter);
                    links.push((i, l.previous_offset, l.offset, l.split_lengths));
                }
            }
        }
    }
    assert_eq!(totals, [279, 3260, 201999, 6142]);
    assert_eq!((descriptors, gaps, trials), (171, 159, 6));
    assert_eq!(matches, [(496, 820), (773, 543), (576, 740)]);
    assert_eq!(
        split_rows,
        [
            (2, 1241, 41, 496),
            (6, 820, 40, 773),
            (10, 543, 34, 576),
            (14, 740, 39, 953)
        ]
    );
    assert_eq!(
        census
            .into_iter()
            .map(|((c, t, n), k)| [c, t, n, k])
            .collect::<Vec<_>>(),
        starlink_sim::m28::history().legacy.histogram
    );
    assert_eq!(labels, [28, 28, 28, 28, 22, 28, 25, 27, 18, 19]);
    assert_eq!(
        blocks,
        [
            (2, 0, 1, 2),
            (2, 240, 2, 41),
            (6, 0, 1, 4),
            (6, 879, 3, 1),
            (6, 1701, 2, 40),
            (10, 0, 2, 34),
            (14, 0, 1, 2),
            (14, 679, 2, 39)
        ]
    );
    assert_eq!(
        links,
        [
            (6, 0, 0, None),
            (6, 240, 1701, Some([496, 820])),
            (10, 1701, 0, Some([773, 543])),
            (14, 0, 679, Some([576, 740]))
        ]
    );
}

#[test]
fn cache_coordinates_roundtrip_exactly() {
    for v in [37.527586928042766_f64, 15143.261924200635, -0.0] {
        let json = serde_json::to_vec(&v).unwrap();
        assert_eq!(
            serde_json::from_slice::<f64>(&json).unwrap().to_bits(),
            v.to_bits()
        );
    }
}

#[test]
fn archive_separates_replay_from_qin() {
    let h = starlink_sim::m28::history();
    let q = &h.qin;
    assert_eq!((q.rows.len(), q.full, q.words()), (67, 23, 1088));
    assert_eq!((q.headers, q.steps, q.eligible), (738, 694, 44));
    assert_eq!((q.links.len(), q.lag4()), (27, 16));
    assert_eq!(q.gap_histogram, [[1106, 1], [1518, 693]]);
    assert_eq!(q.gap_exceptions, [[553, 39823, 1106]]);
    assert_eq!(
        q.rows.iter().filter_map(|r| r.interior).sum::<usize>(),
        q.steps
    );
    assert_eq!(q.rows.iter().filter(|r| r.padding == 0).count(), q.full);
    assert_eq!(q.rows.iter().map(|r| r.padding).sum::<usize>(), 32907);
    assert_eq!(q.rows.iter().map(|r| r.directory).sum::<usize>(), 4296);
    assert!(
        q.rows.iter().all(
            |r| r.stop - r.start == 5462 * r.words && r.directory + r.padding <= 1120 * r.words
        )
    );
    let mut targets = BTreeSet::new();
    for [src, dst, _] in &q.links {
        assert!(targets.insert(dst) && src < dst);
        for id in [src, dst] {
            assert!(
                q.rows
                    .iter()
                    .any(|r| r.frame == *id && r.interior.is_some())
            )
        }
    }
    assert_eq!(h.legacy.m28_equal, [[2, 6, 0], [6, 10, 0], [10, 14, 0]]);
    assert_eq!(h.legacy.lag_equal, [[4, 2, 14], [8, 0, 10]]);
    let projected: Value =
        serde_json::from_str(include_str!("../assets/m28-history.json")).unwrap();
    assert_eq!(json!(h), projected);
}
#[test]
#[ignore = "requires pinned Legacy IQ"]
fn m10_and_header_constellations() {
    // Equalized, reference-removed grid samples. No sliced symbols or
    // allocation-specific gain estimates. Thresholds apply only to this input.
    let moments = |z: &[[f32; 2]]| {
        let (mut energy, mut p2, mut p4) = (0., [0.; 2], [0.; 2]);
        for &[i, q] in z {
            let (i, q) = (i as f64, q as f64);
            let p = i * i + q * q;
            if p == 0. {
                continue;
            }
            energy += p;
            let (x, y) = (i * i - q * q, 2. * i * q);
            p2[0] += x;
            p2[1] += y;
            p4[0] += (x * x - y * y) / p;
            p4[1] += 2. * x * y / p;
        }
        [p2, p4].map(|v| v[0].hypot(v[1]) / energy)
    };
    let c = starlink_sim::load(
        std::path::Path::new("data"),
        starlink_sim::Profile::Legacy,
        false,
    )
    .unwrap();
    let mut counts = vec![];
    for (i, f) in c.atlas().enumerate() {
        let p = &f.ofdm;
        for a in p.allocations.iter().filter(|a| a.mcs == 10) {
            assert_eq!(a.modulation, "QPSK");
            assert_eq!((a.coded_bits, a.resources_per_word), (16384, 8192));
            assert_eq!(a.passed(), a.words);
            assert_eq!(a.stop - a.start, 8192 * a.words);
            assert!(moments(&f.grid.iq[p.h2_start..p.h2_end])[0] > 0.95);
            for word in f.grid.iq[a.start..a.stop].as_chunks::<8192>().0 {
                let [m2, m4] = moments(word);
                assert!(m2 < 0.05 && m4 > 0.85, "L{i:02} {m2} {m4}");
            }
            counts.push((i, a.words));
        }
    }
    assert_eq!(counts, [(2, 1), (6, 1), (10, 7), (14, 1)]);
}
