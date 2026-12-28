//! Optional offline cross-check on an E137 JSON export. Print aggregates only.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use starlink_sim::period::{Period, State, fits};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

#[derive(Deserialize)]
struct Input {
    captures: BTreeMap<String, Vec<Row>>,
}
#[derive(Deserialize)]
struct Row {
    counter: u64,
    word: u16,
    tail_prefix: String,
    counter_observed: bool,
    word_observed: bool,
    tail_prefix_observed: bool,
}
fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .context("usage: periods E137.json")?;
    let input: Input = serde_json::from_slice(&fs::read(path)?)?;
    for (name, rows) in input.captures {
        for direct in [true, false] {
            let mut groups = BTreeMap::<u8, Vec<Period>>::new();
            for r in rows.iter().filter(|r| !direct || r.tail_prefix_observed) {
                ensure!(r.counter_observed && r.word_observed, "missing F or W");
                ensure!(
                    r.tail_prefix.len() == 68 && r.tail_prefix.is_ascii(),
                    "unexpected prefix"
                );
                let b = u8::from_str_radix(&r.tail_prefix[66..], 16)?;
                groups
                    .entry(b)
                    .or_default()
                    .push(Period::read(r.counter, b, r.word));
            }
            for (b, v) in groups {
                let ends = v.iter().filter_map(|r| r.boundary).collect::<Vec<_>>();
                let n = ends.len();
                let trials = (2..=63)
                    .filter(|&q| n > 0 && fits(&v, q) == n)
                    .collect::<Vec<_>>();
                let count = |s| v.iter().filter(|r| r.state == s).count();
                println!(
                    "{name} direct_only={direct} B={b} rows={} zero={} reload={} invalid={} aligned={}/{n} boundaries={} q={trials:?}",
                    v.len(),
                    count(State::Inactive),
                    count(State::Reload),
                    count(State::Invalid),
                    count(State::Aligned),
                    ends.into_iter().collect::<BTreeSet<_>>().len()
                );
            }
        }
    }
    Ok(())
}
