//! Recheck only the eight frozen public-study files. Never copy raw headers or bodies.
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use starlink_sim::{
    Profile, load,
    records::{Record, archive_layout},
};
use std::{collections::BTreeMap, fs, path::Path};
const FILES: [(&str, &str); 8] = [
    (
        "v360-qin-code28-system-bytes/artifacts/experiments/E350/results/qin_code28_system_bytes.json",
        "16d54e601dbb14dbed863c9ddb6608c0ded4f622643dabf0b028167b83d4a20a",
    ),
    (
        "v360-qin-code28-fragment-audit/artifacts/experiments/E350/results/qin_code28_fragment_audit.json",
        "51e7a41a4c31b3a6af484eef3db47124bba9694c607e258f50f79cba1579b6a2",
    ),
    (
        "v421-ku-b8-header-label/artifacts/experiments/E408/results/ku_b8_header_label.json",
        "11063280f81fc9eeaed15ca7b7f83d4a389c34ce1788f9b060593244ea5e0650",
    ),
    (
        "v427-code5-cross-layer-final/artifacts/experiments/E414/results/code5_cross_layer_semantics.json",
        "bace2159a4f534891022eae1f5f093fd8595dfabaab28493830792d55f53cdca",
    ),
    (
        "v428-code5-id-transitions/artifacts/experiments/E415/results/code5_id_transitions.json",
        "e52b894fa5c1344e221afbe9c6ea0f6a6c38a2a8baa5d4c077b1d3d0993057a9",
    ),
    (
        "v419-ku-legacy-blind-counters/artifacts/experiments/E407/results/ku_legacy_blind_counters.json",
        "00a1119b6cfb74e384cfbe2cadc322234e39b0ea81fff6c2d583f47fbcd1e18d",
    ),
    (
        "v359-code28-full-capacity/artifacts/experiments/E349/results/code28_full_capacity_fragments.json",
        "de524c71bac5d2c10b2e76a6ac126d8b3aa84ea6e3c553fc6a70f80b0432d76a",
    ),
    (
        "v444-code5-id-recurrence/artifacts/experiments/E431/results/code5_id_recurrence.json",
        "3cf3d57b1d8bec96bfbd93c82b0ddd2f879ad463c01068c81386e863703f8cc9",
    ),
];
fn read(root: &Path, i: usize) -> Result<V> {
    let (path, hash) = FILES[i];
    let bytes = fs::read(root.join(path)).with_context(|| path)?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == hash,
        "unexpected input {path}"
    );
    Ok(serde_json::from_slice(&bytes)?)
}
fn arr(v: &V) -> &Vec<V> {
    v.as_array().expect("frozen array")
}
fn num(v: &V) -> usize {
    v.as_u64().expect("frozen unsigned") as usize
}
fn legacy(root: &Path) -> Result<V> {
    let e349 = read(root, 6)?;
    let e407 = read(root, 5)?;
    let e408 = read(root, 2)?;
    let e414 = read(root, 3)?;
    let e415 = read(root, 4)?;
    let c = load(Path::new("data"), Profile::Legacy, false)?;
    let mut classes = BTreeMap::new();
    let mut tags = BTreeMap::new();
    let mut counts = BTreeMap::new();
    let (mut headers, mut splits, mut groups, mut changes) = (0, 0, 0, 0);
    let mut ids = vec![];
    let mut allocation_ids = vec![];
    for (i, f) in c.atlas().enumerate() {
        let row = &e414["rows"]["legacy480"][i];
        let items = f.control.control_span.as_ref().unwrap().optional.unwrap();
        let id = items[0].1 >> 3;
        ensure!(
            row["counter"] == f.ofdm.clock.counter
                && row["optional_id_complete_copies"] == 4
                && row["optional_id"] == id
                && items.iter().all(|x| x.1 >> 3 == id),
            "E414 frame {i}"
        );
        if i > 0 {
            let t = &e415["transitions"]["legacy480"][i - 1];
            ensure!(
                t["to_counter"] == f.ofdm.clock.counter
                    && t["id_from"] == ids[i - 1]
                    && t["id_to"] == id,
                "E415 frame {i}"
            );
            changes += usize::from(id != ids[i - 1]);
        }
        ids.push(id);
        for a in f.ofdm.allocations.iter().filter(|a| a.mcs == 28) {
            let m = a.layout.m28.as_ref().unwrap();
            let old = &e349["allocations"][groups];
            let records: Vec<Record> = serde_json::from_value(old["records"].clone())?;
            ensure!(
                old["resource"] == a.start
                    && old["code5_frame_counter"] == f.ofdm.clock.counter
                    && records == a.layout.records
                    && old["capacity_bytes"] == m.budget.total(),
                "E349 frame {i}"
            );
            allocation_ids.push((i, id));
            groups += 1;
            for b in &m.blocks {
                for s in b
                    .parts
                    .iter()
                    .filter(|s| !s.partial_start && !s.partial_end)
                {
                    let coord = json!([i - 1, 28, a.start, b.offset, s.start, s.start + s.length]);
                    let h = arr(&e408["children"])
                        .iter()
                        .find(|h| h["coordinate"] == coord)
                        .context("E408 coordinate")?;
                    let cid = classes.len() + 1;
                    let tid = tags.len() + 1;
                    let k = *classes
                        .entry(h["identity_hex"].as_str().unwrap())
                        .or_insert(cid);
                    let t = *tags.entry(h["label_hex"].as_str().unwrap()).or_insert(tid);
                    ensure!(
                        s.class == Some(k) && s.label == Some(t) && h["width"] == s.length,
                        "E408 mismatch"
                    );
                    *counts.entry((k, t, s.length)).or_insert(0usize) += 1;
                    headers += 1;
                }
            }
            for link in &m.links {
                if let Some(pair) = link.split_lengths {
                    let hit = arr(&e407["split_events"])
                        .iter()
                        .find(|e| e["target"][1] == 28 && e["target"][0] == i - 1)
                        .context("E407")?;
                    ensure!(
                        hit["fragment_lengths"] == json!(pair)
                            && hit["scores"]["left"]["full_header"] == true
                            && hit["scores"]["right"]["full_header"] == true
                            && link.bilateral_header_match == Some(true)
                    );
                    splits += 1;
                }
            }
        }
    }
    ensure!(headers == 163 && groups == 4 && splits == 3 && ids.len() == 18);
    let e431 = read(root, 7)?;
    let mut lag_eq = vec![];
    for lag in [4, 8] {
        let pairs = arr(&e431["captures"]["legacy480"]["pair_rows_by_lag"][lag.to_string()]);
        ensure!(pairs.len() == ids.len() - lag);
        let mut equal = 0;
        for p in pairs {
            let i = num(&p["counters"][0]) - 4333;
            ensure!(
                p["ids"] == json!([ids[i], ids[i + lag]])
                    && num(&p["counters"][1]) == 4333 + i + lag
            );
            equal += usize::from(ids[i] == ids[i + lag]);
        }
        lag_eq.push([lag, equal, pairs.len()]);
    }
    let transitions: Vec<_> = allocation_ids
        .windows(2)
        .map(|pair| [pair[0].0, pair[1].0, usize::from(pair[0].1 == pair[1].1)])
        .collect();
    ids.sort_unstable();
    ids.dedup();
    Ok(
        json!({"allocations":groups,"whole":headers,"bilateral":splits,"shared13_distinct":ids.len(),"changes":changes,
    "lag_equal":lag_eq,"m28_equal":transitions,"histogram":counts.into_iter().map(|((c,t,n),count)|[c,t,n,count]).collect::<Vec<_>>() }),
    )
}
fn qin(root: &Path) -> Result<V> {
    let sys = read(root, 0)?;
    let audit = read(root, 1)?;
    let mut rows = vec![];
    let (mut hits, mut steps, mut covered, mut full, mut links) = (0, 0, 0, 0, 0);
    let mut boundaries = BTreeMap::new();
    let mut gaps = vec![];
    let mut histogram = BTreeMap::new();
    for a in arr(&sys["allocations"]) {
        let frame = num(&a["frame"]);
        let words = num(&a["words"]);
        let start = num(&a["resource"]);
        let stop = num(&a["stop_resource"]);
        let hex = a["system_bytes_hex"].as_str().unwrap();
        let data: Vec<_> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
            .collect::<Result<_, _>>()?;
        let l = archive_layout(&data);
        ensure!(
            data.len() == 1120 * words
                && a["capacity_bytes"] == data.len()
                && stop - start == 5462 * words
                && a["sha256"] == l.system_bytes_sha256.unwrap(),
            "Qin {frame} data"
        );
        let padding = l
            .zero_tail
            .with_context(|| format!("Qin {frame} closure"))?;
        let dir = l.directory.context("Qin CRC24")?.length;
        full += usize::from(padding == 0);
        let mut inner = None;
        if let Some(b) = arr(&audit["allocations"])
            .iter()
            .find(|b| b["frame"] == frame)
        {
            let r = l.records.last().context("no trailing record")?;
            ensure!(
                r == &serde_json::from_value::<Record>(b["record"].clone())?
                    && r.type_hex == "b8"
                    && r.first_length_low_nibble == 14
            );
            let n = r.child_lengths.len();
            let heads: Vec<_> = starlink_sim::m28::scan_headers(&data[r.start..r.stop])
                .into_iter()
                .map(|i| i + r.start)
                .collect();
            let at = &r.child_starts[1..];
            ensure!(
                heads == at,
                "Qin frame {frame} scan {} expected {}",
                heads.len(),
                at.len()
            );
            for pair in heads.windows(2) {
                let width = pair[1] - pair[0];
                gaps.push([frame, pair[0], width]);
                *histogram.entry(width).or_insert(0usize) += 1;
            }
            ensure!(b["independent_header_positions"] == json!(at));
            let seq = |p: usize| u16::from_be_bytes([data[p + 6], data[p + 7]]);
            for (j, &p) in at.iter().enumerate() {
                ensure!(r.child_lengths[j + 1] >= 20 && b["children"][j + 1]["counter"] == seq(p));
                if j > 0 {
                    ensure!(seq(at[j - 1]).wrapping_add(1) == seq(p));
                    steps += 1;
                }
            }
            boundaries.insert(
                frame,
                (
                    r.child_lengths[0],
                    seq(at[0]),
                    r.child_lengths[n - 1],
                    seq(at[n - 2]),
                    num(&b["frame_counter"]),
                ),
            );
            hits += at.len();
            covered += 1;
            inner = Some(n - 2);
        }
        rows.push(json!({"frame":frame,"start":start,"stop":stop,"words":words,"directory":dir,"records":l.records.len(),"padding":padding,"interior":inner}));
    }
    let mut pairs = vec![];
    for (&src, &(_, _, tail, last, prev)) in &boundaries {
        for (&dst, &(head, first, _, _, next)) in &boundaries {
            if src == dst || tail + head != 1518 || first != last.wrapping_add(1) {
                continue;
            }
            let p = arr(&audit["joined_children"])
                .iter()
                .find(|p| p["source_frame"] == src && p["target_frame"] == dst)
                .context("extra E350 link")?;
            let delta = (next + 16384 - prev) % 16384;
            ensure!(p["frame_counter_delta"] == delta && p["length_counter_match"] == true);
            pairs.push([src, dst, delta]);
            links += 1;
        }
    }
    ensure!(
        rows.len() == 67
            && full == 23
            && covered == 44
            && hits == 738
            && steps == 694
            && links == arr(&audit["joined_children"]).len()
            && links == 27
    );
    let mode = *histogram
        .iter()
        .max_by_key(|(_, n)| **n)
        .context("no measured gaps")?
        .0;
    let exceptions: Vec<_> = gaps.iter().filter(|g| g[2] != mode).collect();
    ensure!(gaps.len() == steps);
    Ok(
        json!({"gap_histogram":histogram.into_iter().collect::<Vec<_>>(),"gap_exceptions":exceptions,"rows":rows,"full":full,"eligible":covered,"headers":hits,"steps":steps,"links":pairs}),
    )
}
fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .context("pass the StarlinkBeacon runs directory")?;
    let root = Path::new(&path);
    let report = json!({"sha256":FILES.map(|(_,sha)|sha),"legacy":legacy(root)?,"qin":qin(root)?});
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
