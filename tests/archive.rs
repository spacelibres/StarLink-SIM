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
