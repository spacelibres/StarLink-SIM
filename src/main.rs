use starlink_sim::*;
fn main() -> anyhow::Result<()> {
    for p in [Profile::Ut, Profile::Legacy] {
        let c = load(std::path::Path::new("data"), p, true)?;
        println!(
            "{p:?}: {} frames, {} windows, range {:?} {:?}",
            c.frames.len(),
            c.power.len(),
            c.power.iter().copied().reduce(f32::min),
            c.power.iter().copied().reduce(f32::max)
        );
        for f in &c.frames {
            println!(
                "{:.6} {} {} {:?} {:?} {}",
                f.time_ms, f.id, f.gps, f.geo, f.ground, f.cw
            )
        }
        println!("{:?}", c.rejected);
    }
    Ok(())
}
