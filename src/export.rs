//! Self-contained, script-free frame atlas. Historical projections are separated from IQ replay.
use crate::atlas::{color, coords, fmt, title};
use anyhow::Result;
use starlink_sim::{
    Capture, Frame,
    grid::{self, Cell, Kind},
};
use std::{fmt::Write, fs::File, io::Write as _, path::Path};

const CSS: &str = r#"
*{box-sizing:border-box}
html{background:#0d211d;color:#f1f9f7;font:16px/1.5 Arial,"Microsoft YaHei",sans-serif}
body{max-width:1480px;margin:auto;padding:24px}
nav,header,.caption{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
header svg{height:48px;width:48px;margin-right:10px}
a{color:#89f5d9;text-decoration:none} a:hover,a:focus{color:white;background:#286453}
summary{cursor:pointer;padding:8px;color:#89f5d9} details{border-bottom:1px solid #346155}summary:hover{background:#193b35}
nav a,.top{padding:6px 10px;background:#193b35;border-radius:4px}
article{margin:24px 0 56px;border-top:1px solid #41675f;padding-top:16px;scroll-margin:8px;}
h1,h2{font-size:24px;margin:0 16px 0 0}
h2{color:#89f5d9}
p{color:#c9d8d5;margin:12px 0}
strong{color:#f7da64}
code,.mono,td{font:15px/1.45 Consolas,monospace;font-variant-numeric:tabular-nums}
.map{display:block;width:100%;background:#102e29}
text{fill:#f1f9f7;font:15px Consolas,monospace}
.legend{display:flex;gap:18px;flex-wrap:wrap;align-items:center}
.dot{display:inline-block;width:13px;height:13px;margin-right:6px}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(170px,1fr));gap:8px;margin:12px 0 20px}
.card{background:#193b35;text-align:center;padding:8px}
.card svg{width:100%;display:block;margin:6px 0}
small{color:#c9d8d5}
.wrap{overflow:auto}table{border-collapse:collapse;width:100%}th,td{text-align:left;border-bottom:1px solid #346155;padding:6px;white-space:nowrap}
th{font-weight:400;color:#c9d8d5}
td:last-child{white-space:normal;font:15px/1.4 Arial,"Microsoft YaHei",sans-serif}
tr:target,.card:target{background:#286453}
@media screen{body:has(article:target,article :target) article:not(:target):not(:has(:target)){display:none}}
@media screen and (min-width:1220px){.cards{grid-template-columns:repeat(var(--n),minmax(0,1fr))}.card{font-size:14px;padding:5px}.card small{font-size:12px}}
@media print{html{print-color-adjust:exact}article{break-before:page;content-visibility:visible;margin:0}.top{display:none}.cards{grid-template-columns:repeat(5,1fr)}table,td,td:last-child{font-size:11px}body{padding:0}}
"#;
fn hex(k: Kind) -> String {
    let c = color(k);
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
fn broadcast_table(
    s: &mut String,
    f: &Frame,
    b: &starlink_sim::broadcast::Broadcast,
) -> std::fmt::Result {
    use starlink_sim::broadcast::Detail;
    let t = &f.ofdm.clock;
    write!(
        s,
        "<h3>广播控制区 / Broadcast · {} 条记录</h3><p>目录 CRC24、容量和末尾 {} 个零字节已核对。尚未归类 {} 位，范围相对于各条记录首位，从 0 起算，右端不计入。</p><p lang='en'>All offsets start at zero and exclude the end. Broadcast checks cover directory CRC24, capacity and zero padding. Unmapped bits are record-relative.</p>",
        b.records.len(),
        b.padding_bytes,
        b.unmapped_bits
    )?;
    write!(
        s,
        "<p>地固位置 / ECEF (m) <code>{:?}</code>　速度 (m/s) / Velocity <code>{:?}</code><br>GPS 锚点 {} s　帧号 {}　540 MHz 修正 {} 刻度　残差 {}/27 ns</p>",
        f.xyz,
        f.velocity,
        t.anchor_gps_s,
        t.counter,
        t.correction_ticks_540mhz,
        t.residual_27ths_ns
    )?;
    if let Some([lat, lon]) = f.ground {
        write!(
            s,
            "<p>地面参考候选 / Ground candidate　纬度 {lat:.6}°　经度 {lon:.6}°</p>"
        )?
    }
    s.push_str("<div class='wrap'><table><tr><th>记录标签<br>Tag</th><th>字节范围<br>Byte span</th><th>长度 B<br>Length B</th><th>字段和复核结果<br>Fields and checks</th></tr>");
    for r in &b.records {
        write!(
            s,
            "<tr><td>0x{:02X}</td><td>[{}, {})</td><td>{}</td><td>",
            r.tag,
            r.start,
            r.stop,
            r.stop - r.start
        )?;
        match &r.detail {
            Detail::State => write!(
                s,
                "卫星编号 {}　长度选择 {}　倒计数 {}　分组字段 {}",
                f.id,
                t.length_selector,
                t.countdown.map_or("—".into(), |v| v.to_string()),
                t.groups.map_or("—".into(), |v| v.to_string())
            )?,
            Detail::Entries {
                common_word, count, ..
            } => write!(
                s,
                "08 5D 内长 {} B，{count} 个八字节项，首四字节按小端读取为 {common_word}，末字节为零。",
                count * 8
            )?,
            Detail::Difference { delta } => write!(
                s,
                "帧号模 4 等于 {}。相对第二条记录首项的 32 位字段差值 {delta:+}，单位和用途未知。",
                t.counter % 4
            )?,
            Detail::Units {
                counter,
                delta,
                groups,
                width,
                units,
                ..
            } => write!(
                s,
                "独立读取帧号 {counter}，与首记录相差 {delta:+}。{} 个 {width} 位单元，{groups} 组。内长吻合。",
                units.len()
            )?,
            Detail::Unknown => s.push_str("仅确认目录边界。"),
        }
        if let Some(n) = r.distinct_sid_candidates {
            write!(s, "<p>独立对照中有 {n} 种 12 位候选标签。按本帧去重。</p>")?
        }
        write!(
            s,
            "<details><summary>未归类位段 / Unmapped bits · {} bit</summary>",
            r.unmapped.iter().map(|(a, z)| z - a).sum::<usize>()
        )?;
        for (a, z) in &r.unmapped {
            write!(s, "<code>[{a}, {z})</code>　")?
        }
        s.push_str("</details></td></tr>");
    }
    write!(
        s,
        "<tr><td>零填充 / Zero fill</td><td>[{}, {})</td><td>{}</td><td>目录给出的长度与实测全零尾部一致。</td></tr></table></div>",
        b.padding_start, f.control.expected, b.padding_bytes
    )?;
    for rec in &b.records {
        if let Detail::Units {
            units,
            footer,
            width,
            ..
        } = &rec.detail
        {
            write!(
                s,
                "<details><summary>逐单元字段 / Unit fields · {} × {width} bit</summary><p>首位相对于该记录。旧版细值为候选切片。尾表用十六进制显示，最高位作用未确定。旧版没有该尾表。</p><div class='wrap'><table><tr><th>单元<br>Unit</th><th>首位<br>Start bit</th><th>组号<br>Group</th><th>序号<br>Index</th><th>14 位共享值<br>Shared 14 bits</th><th>低七位<br>Low 7 bits</th><th>细值候选<br>Fine candidate</th><th>尾表<br>Tail</th></tr>",
                units.len()
            )?;
            for (j, u) in units.iter().enumerate() {
                write!(
                    s,
                    "<tr><td>{j}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    u.bit,
                    u.group,
                    u.sequence,
                    u.shared,
                    u.shared & 127,
                    u.fine_candidate,
                    footer
                        .get(u.group)
                        .map_or("—".into(), |v| format!("{v:02X}"))
                )?;
            }
            s.push_str("</table></div></details>");
        }
    }
    Ok(())
}
fn page(s: &mut String, f: &Frame, name: &str, rate: f64, rf: Option<f64>) -> std::fmt::Result {
    let p = &f.ofdm;
    let g = &f.grid;
    write!(
        s,
        r##"<article id="{name}"><div class="caption"><h2>{name}　{rate} MS/s</h2><code>GPS {}　 PSS {:.7} ms　 F {}　 ID {}　 {} / 301200 RE</code><a href="#intro" class="top">返回索引 / Index ↑</a></div>"##,
        f.gps, f.time_ms, p.clock.counter, f.id, g.observed
    )?;
    if let Some(m) = starlink_sim::doppler::predict(f, rf) {
        write!(
            s,
            "<p>广播参考点 / Reference {:.6}°, {:.6}°　M28 码字 {}　斜距 / Range {:.3} km　距离率 / Range rate {:+.3} m/s　几何多普勒 / Geometric Doppler {:+.3} Hz/GHz",
            m.reference_deg[0],
            m.reference_deg[1],
            m.m28_words,
            m.range_m / 1000.,
            m.range_rate_mps,
            m.hz_per_ghz
        )?;
        if let (Some(hz), Some(frequency)) = (m.geometric_hz, m.assumed_rf_hz) {
            write!(s, "　按指定 {:.6} GHz 换算 {hz:+.3} Hz", frequency / 1e9)?;
        }
        if let Some(hz) = m.receiver_cfo_hz {
            write!(s, "　接收频偏 {hz:+.3} Hz",)?;
        } else {
            s.push_str("　接收频偏沿用前帧。 / CFO inherited.")
        }
        if let Some((level, cell)) = m.compatible_h3_centers.first() {
            write!(
                s,
                "<br>最粗相容 H3 中心 R{level} <code>{cell}</code>　另有 {} 个更细网格中心相容。",
                m.compatible_h3_centers.len() - 1
            )?;
        }
        s.push_str("　频偏含本振等误差。</p><p lang='en'>CFO includes oscillator error.</p>");
    }
    if f.time_ms < 0. {
        s.push_str("<strong>PSS 开头缺样，起点为外推值。SSS 和帧体完整。</strong><p lang='en'>PSS start extrapolated. SSS and body complete.</p>")
    }
    if g.observed < grid::SIZE {
        s.push_str(
            "<strong>末帧截断。仅计完整 OFDM 时隙，灰区坐标来自头部预测，未补写数据。</strong><p lang='en'>Truncated. Only complete slots counted. Gray areas are predictions without samples.</p>",
        )
    }
    write!(
        s,
        r#"<p><code>H1　{}　　 H2　{}</code>　 两头部 CRC8 通过</p>"#,
        p.h1.join(" "),
        p.h2.join(" ")
    )?;
    s.push_str(r##"<svg class="map" viewBox="0 0 1264 302" role="img" aria-label="时隙 2 至 301，载波负 512 至正 511"><g transform="translate(52 12) scale(4 .25)" shape-rendering="crispEdges">"##);
    // One vertical strip per slot, preserving the two pilot bands and DC.
    for slot in 2..=301 {
        let mut start = 0;
        let key = |row: i32| match grid::cell(slot, 511 - row) {
            Cell::Null => -1,
            Cell::Pilot => -2,
            Cell::Data(i) if i >= g.observed => -3,
            Cell::Data(i) => g.region(i) as i32,
        };
        while start < 1024 {
            let k = key(start);
            let mut end = start + 1;
            while end < 1024 && key(end) == k {
                end += 1
            }
            let fill = match k {
                -1 => "#ffffff".to_owned(),
                -2 => "#080f20".to_owned(),
                -3 => "#323c4c".to_owned(),
                _ => hex(g.regions[k as usize].kind),
            };
            write!(
                s,
                "<path fill='{fill}' d='M{} {start}h1V{end}h-1Z'/>",
                slot - 2
            )?;
            start = end;
        }
    }
    s.push_str("</g><text x='5' y='24'>+511</text><text x='27' y='145'>0</text><text x='5' y='267'>-512</text>");
    for j in 0..=10 {
        let slot = (j * 30 + 2).min(301);
        write!(
            s,
            "<text x='{}' y='291' text-anchor='middle'>{slot}</text>",
            54 + (slot - 2) * 4
        )?;
    }
    let mut occupied: Vec<(f32, f32)> = vec![];
    for (i, r) in g.regions.iter().enumerate() {
        if r.observed == 0 {
            continue;
        }
        let index = r.start + r.observed / 2;
        let pos = grid::coord(index);
        let x = 54 + (pos.s - 2) * 4;
        let origin = (12. + (511 - pos.k) as f32 / 4.).clamp(24., 255.);
        let y = crate::atlas::marker(&mut occupied, x as f32, origin, 12., 256.);
        if y != origin {
            write!(s, "<path d='M{x} {origin}V{y}' stroke='#12352d'/>")?;
        }
        let n = i + 1;
        write!(
            s,
            "<a href='#row-{name}-{n}'><circle cx='{x}' cy='{y}' r='11' fill='#12233b' stroke='white'/><text x='{x}' y='{}' text-anchor='middle'>{n}</text></a>",
            y + 5.
        )?;
    }
    write!(
        s,
        "</svg><div class='cards' style='--n:{}'>",
        g.regions.len()
    )?;
    for (i, r) in g.regions.iter().enumerate() {
        let n = i + 1;
        write!(
            s,
            "<a class='card' id='plot-{name}-{n}' href='#row-{name}-{n}' style='border-top:4px solid {}'>{n}　{}　{}<svg viewBox='0 0 200 200'><path stroke='#46617e' d='M0 100h200M100 0v200'/><path stroke='#89f5d9' stroke-linecap='round' stroke-width='1.9' fill='none' d='",
            hex(r.kind),
            r.label(p),
            fmt(f, r)
        )?;
        for &[a, b] in r.samples(&g.iq) {
            write!(s, "M{:.1} {:.1}h.01", 100. + a * 54., 100. - b * 54.)?;
        }
        write!(
            s,
            "'/></svg><small>n {}　/　N {}</small></a>",
            r.observed.min(4000),
            r.stop - r.start
        )?;
    }
    s.push_str("</div><div class='wrap'><table><tr><th>区<br>Region</th><th>类型<br>Type</th><th>首点 (s,q,k)<br>First (s,q,k)</th><th>末点 (s,q,k)<br>Last (s,q,k)</th><th>实测 / 预测<br>Seen / expected</th><th>校验<br>Checks</th><th>解释与限制<br>Scope</th></tr>");
    for (i, r) in g.regions.iter().enumerate() {
        let n = i + 1;
        let (checks, meaning) = match r.kind {
            Kind::H1 => (
                "CRC8".into(),
                format!(
                    "第一头部 / H1，声明 {} 个 MCS 5 码字。H2 从 RE {} 开始。",
                    f.cw, p.h2_start
                ),
            ),
            Kind::Control => (
                "CRC24".into(),
                format!(
                    "首条广播记录含时间与状态，目录 CRC24 通过。时钟锚点 {} s，修正 {} 个 540 MHz 刻度。",
                    p.clock.anchor_gps_s, p.clock.correction_ticks_540mhz
                ),
            ),
            Kind::H2 => (
                "CRC8".into(),
                format!(
                    "第二头部 / H2，按 20 位模型读出 {} 段分配。第 8 个索引位含义未定。",
                    p.allocations.len()
                ),
            ),
            Kind::Allocation(j) => {
                let a = &p.allocations[j];
                let scope = match a.mcs {
                    28 | 37 => "论文仅验证核心码。",
                    68 => "论文中编码未决。",
                    57.. => "扩展模型。",
                    _ => "其余位段。",
                };
                (
                    if a.checks.is_empty() {
                        "未采到 / Unobserved".into()
                    } else {
                        format!("{}/{} FEC", a.passed(), a.checks.len())
                    },
                    format!(
                        "{}，{} × {} RE，K/N {}/{}。{}",
                        a.modulation,
                        a.words,
                        a.resources_per_word,
                        a.systematic_bits,
                        a.coded_bits,
                        scope
                    ),
                )
            }
            Kind::Suffix => {
                let msg = if let Some(v) = g.signal_ends {
                    format!(
                        "固定参考候选。 / Fixed reference candidate.式 17 三尺度起点 {}、{}、{}，预测减中间估计为 {:+} RE。",
                        v[0],
                        v[1],
                        v[2],
                        g.descriptor_end as i64 - v[1] as i64
                    )
                } else if let Some(t) = &g.periodic {
                    format!(
                        "周期 60 / Period 60，留出分数 {:.3}，粗起点 {}，相位细化至 {}。",
                        t.held_score, t.coarse, t.refined
                    )
                } else {
                    "尾段没有完整观测。 / Incomplete suffix.".into()
                };
                (format!("RE {}", g.descriptor_end), msg)
            }
        };
        write!(
            s,
            "<tr id='row-{name}-{n}'><td><a href='#plot-{name}-{n}'>{n}</a></td><td><span class='dot' style='background:{}'></span>{}</td><td>{}</td><td>{}</td><td>{}/{}</td><td>{checks}</td><td>{meaning}</td></tr>",
            hex(r.kind),
            r.label(p),
            coords(r.first),
            coords(r.last),
            r.observed,
            r.stop - r.start
        )?;
    }
    s.push_str("</table></div><h3>系统字节结构 / Systematic bytes</h3><p>偏移从每个区的 0 开始，右端不计入。# 为子段。展开各区查看边界。</p><p lang='en'>Expand a region for header and child spans. Offsets are local. A child belongs to its parent. </p>");
    for (index, region) in g.regions.iter().enumerate() {
        let l = match region.kind {
            Kind::Control => &f.control,
            Kind::Allocation(i) => &p.allocations[i].layout,
            _ => continue,
        };
        let status = if region.kind == Kind::Control {
            f.broadcast.as_ref().map_or(
                "广播控制 · 目录待核 / Unchecked directory".to_owned(),
                |b| {
                    format!(
                        "广播控制 · {} 条记录 · 待归类 {} 位",
                        b.records.len(),
                        b.unmapped_bits
                    )
                },
            )
        } else if let Some(n) = l.zero_tail {
            format!(
                "{} 条记录 · {} 个子段 · 零尾 {n} B{}",
                l.records.len(),
                l.records
                    .iter()
                    .map(|r| r.child_starts.len())
                    .sum::<usize>(),
                if l.complemented {
                    " · 互补极性 / Inverted"
                } else {
                    ""
                }
            )
        } else if l.verified_prefix < l.expected {
            "观测或校验不完整 / Incomplete".into()
        } else {
            "边界未确认 / Open".into()
        };
        write!(
            s,
            "<details><summary>{:02}　{}　已验证前缀 / Verified prefix {} / {} B　{status}</summary>",
            index + 1,
            region.label(p),
            l.verified_prefix,
            l.expected
        )?;
        if let Some(h) = &l.directory {
            write!(s, "<p>目录 [0, {})　CRC24 通过", h.length)?;
            if let Some(entries) = &h.entries {
                for (at, tag) in entries {
                    write!(s, "　标签 {tag} @ {at}")?;
                }
            }
            if let Some(span) = &l.control_span {
                write!(
                    s,
                    "　首记录 [{}, {})　08 5D 标记 @ {}",
                    h.length, span.next_marker, span.next_marker
                )?;
                if f.broadcast.is_none() {
                    s.push_str("　后续结构未通过检查。")
                }
                if let Some(items) = span.optional {
                    for (i, (tag, id)) in items.into_iter().enumerate() {
                        let at = h.length + 66 + 7 * i;
                        write!(
                            s,
                            "<br>可选条目 / Optional entries {}　[{at}, {})　标签 {tag:02X}　编号 {id}",
                            i + 1,
                            at + 7
                        )?;
                    }
                }
            }
            s.push_str("</p>");
        }
        if region.kind == Kind::Control
            && let Some(b) = &f.broadcast
        {
            broadcast_table(s, f, b)?;
        }
        if let Some(a) = &l.m28 {
            let b = &a.budget;
            write!(
                s,
                "<h3>M28 字节分布 / Budget</h3><p>B8 记录头 {} B　完整子段头 {} B　完整子段头后 {} B　分片 {} B　目录 {} B　零尾 {} B　未分类 {} B　合计 {} / {} B</p>",
                b.record_headers,
                b.whole_headers,
                b.whole_remainder,
                b.fragments,
                b.directory,
                b.padding,
                b.unclassified,
                b.total(),
                l.expected
            )?;
            if let Some(shared) = &a.shared13 {
                write!(
                    s,
                    "<p>Code 5 共享值一致的副本 {} / 4　与前一广播帧相比{}</p>",
                    shared.copies,
                    match shared.changed_from_previous_frame {
                        Some(true) => "变化",
                        Some(false) => "相同",
                        None => "无法比较 / No comparison",
                    }
                )?;
            }
            for block in &a.blocks {
                if let Some(test) = &block.aligned {
                    write!(
                        s,
                        "<h3>同位置字节对照 / Aligned bytes · B8 @ {}</h3><p>等长完整子段 {} × {} B。20 字节头内变化偏移 {:?}，忽略序号 [6,8) 后第一个变化位置为 {}。偏移从 0 开始。</p><p>头后固定位置 {} / {}，共同零尾 {} B，188 B 同步检查通过 {} / {} 段。只报告同一记录内的变化。</p><p lang='en'>Within a record, compare equal-length segments. Skip the sequence at [6,8) for the first difference. Compare constant columns and 188-byte sync tests.</p>",
                        block.offset,
                        test.whole,
                        test.width,
                        test.changing_header_columns,
                        test.first_change_excluding_counter
                            .map_or("—".into(), |v| v.to_string()),
                        test.constant_after_header,
                        test.width - 20,
                        test.common_zero_suffix,
                        test.transport_sync_runs,
                        test.whole
                    )?;
                }
            }
            for t in &a.split_trials {
                write!(
                    s,
                    "<p>F {} → {}　长度以外的条件{}　{} + {} = {} B　与后继完整段长度{}。</p>",
                    t.from_counter,
                    p.clock.counter,
                    if t.length_free_match {
                        "通过 / Pass"
                    } else {
                        "未通过 / Fail"
                    },
                    t.tail,
                    t.head,
                    t.tail + t.head,
                    if t.sum_matches_next {
                        "相符 / Match"
                    } else {
                        "不符 / Mismatch"
                    }
                )?;
            }
            s.push_str("<p>描述符按 12 位小端位序复读。去掉最低位后取长度。头间距为同记录内下一个可见头的偏移差，无后继时留空。</p><p lang='en'>A 12-bit little-endian descriptor gives the length after removing its low flag. A missing next header leaves the gap blank.</p>");
            s.push_str("<div class='wrap'><table><tr><th>记录偏移<br>Record offset</th><th>子段<br>Part</th><th>范围 B<br>Span B</th><th>长度 B<br>Length B</th><th>描述符<br>Descriptor</th><th>头间距 B<br>Gap B</th><th>类别 C / 标签 T<br>Class C / tag T</th><th>序号步进<br>Step</th></tr>");
            for block in &a.blocks {
                for (j, p) in block.parts.iter().enumerate() {
                    let group = if p.partial_start {
                        "首片 / Lead".into()
                    } else if p.partial_end {
                        "尾片 / End".into()
                    } else {
                        p.class
                            .zip(p.label)
                            .map_or("未确认 / Unconfirmed".into(), |(c, t)| {
                                format!("C{c} / T{t}")
                            })
                    };
                    write!(
                        s,
                        "<tr data-m28='{}'><td>{}</td><td>{}</td><td>[{}, {})</td><td>{}</td><td>{}</td><td>{}</td><td>{group}</td><td>{}</td></tr>",
                        p.start,
                        block.offset,
                        j + 1,
                        p.start,
                        p.start + p.length,
                        p.length,
                        p.descriptor.map_or("—".into(), |n| format!("0x{n:03X}")),
                        p.next_header_gap.map_or("—".into(), |n| n.to_string()),
                        match p.step {
                            Some(true) => "+1",
                            Some(false) => "未通过 / Fail",
                            None => "—",
                        }
                    )?;
                }
            }
            s.push_str("</table></div>");
            s.push_str("<h3>M28 子段头分组 / Header groups</h3><p>C 序号按本文件首次观测排序，只比较 M28 子段头的一组字段。相同模式可以跨帧重复。首尾分片单列，不计入完整子段。</p><p lang='en'>C compares local header fields only. Patterns may repeat. Edge fragments are separate.</p><div class='wrap'><table><tr><th>偏移 B<br>Offset B</th><th>本地类别<br>Local class</th><th>完整子段<br>Whole segments</th><th>头匹配<br>Header hits</th><th>序号加一<br>Counter +1</th><th>首片 / 尾片<br>First / last fragment</th></tr>");
            for item in &a.blocks {
                let whole = item.segments.saturating_sub(
                    usize::from(item.partial_start) + usize::from(item.partial_end),
                );
                write!(
                    s,
                    "<tr><td>{}</td><td>{}</td><td>{whole}</td><td>{}</td><td>{}</td><td>{} / {}</td></tr>",
                    item.offset,
                    item.local_class.map_or("—".into(), |c| format!("C{c}")),
                    item.matching_headers,
                    item.adjacent_steps,
                    usize::from(item.partial_start),
                    usize::from(item.partial_end)
                )?;
            }
            s.push_str("</table></div>");
            for v in &a.links {
                let link = v.split_lengths.map_or(
                    "完整子段衔接 / Whole segment continuity".into(),
                    |[a, b]| {
                        format!(
                            "分片 {a} + {b} = {} B　双侧头预测{}",
                            a + b,
                            match v.bilateral_header_match {
                                Some(true) => "通过 / Pass",
                                Some(false) => "失败",
                                None => "不可用",
                            }
                        )
                    },
                );
                write!(
                    s,
                    "<p>帧号 {} → {}　记录偏移 {} → {}　{link}　外层计数{}</p>",
                    v.previous_counter,
                    p.clock.counter,
                    v.previous_offset,
                    v.offset,
                    if v.outer_increment {
                        "加一"
                    } else {
                        "未加一"
                    }
                )?;
            }
        }
        if !l.prefix_candidates.is_empty() {
            s.push_str("<strong>以下为前缀候选，缺少尾部观测，未计入闭合记录。</strong>")
        }
        if !l.records.is_empty() || !l.prefix_candidates.is_empty() {
            s.push_str("<table><tr><th>标签<br>Tag</th><th>记录范围<br>Record span</th><th>头长 B<br>Header B</th><th>低四位<br>Low 4 bits</th><th>子段范围与字节数<br>Child spans and sizes</th></tr>");
            for rec in l.records.iter().chain(&l.prefix_candidates) {
                write!(
                    s,
                    "<tr><td>0x{}</td><td>[{}, {})</td><td>{}</td><td>{}</td><td>",
                    rec.type_hex,
                    rec.start,
                    rec.stop,
                    rec.header_bytes,
                    rec.first_length_low_nibble
                )?;
                for (i, (&a, &n)) in rec.child_starts.iter().zip(&rec.child_lengths).enumerate() {
                    write!(s, "<code>#{} [{a}, {})　{n} B</code><br>", i + 1, a + n)?;
                }
                s.push_str("</td></tr>");
            }
            s.push_str("</table>");
        }
        s.push_str("</details>");
    }
    s.push_str("</article>");
    Ok(())
}
fn width_audit(out: &mut String, cs: &[Capture]) -> Result<()> {
    for c in cs {
        if c.profile != starlink_sim::Profile::Legacy {
            continue;
        }
        out.push_str("<h3>分片长度核对 / Fragment audit · 西电 480 MS/s</h3><p>金色为首尾分片，完整长度包含 20 字节头。扫描仅使用 B8 外层边界，逐字节查找子段头。相邻头间距与描述符分开计算。C 编号由完整子段确定。</p><p lang='en'>Gold marks fragments. Whole lengths include 20 header bytes. Header gaps come from scanning within B8 bounds independently of the descriptors.</p><div class='wrap'><table><tr><th>帧<br>Frame</th><th>记录<br>Record</th><th>首片 B<br>Lead B</th><th>完整长度 B × 次数<br>Whole B × count</th><th>尾片 B<br>End B</th><th>头间距一致 / 完整数<br>Matching gaps / whole</th><th>入向接续 B<br>Incoming B</th></tr>");
        for (i, f) in c.atlas().enumerate() {
            let name = title(c.profile, i);
            for m in f
                .ofdm
                .allocations
                .iter()
                .filter_map(|a| a.layout.m28.as_ref())
            {
                for b in m.blocks.iter().filter(|b| b.partial_start && b.partial_end) {
                    let mut counts = std::collections::BTreeMap::new();
                    for p in b.whole() {
                        *counts.entry(p.length).or_insert(0usize) += 1;
                    }
                    let lengths = counts
                        .iter()
                        .map(|(len, n)| format!("{len} × {n}"))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let matched = m
                        .split_trials
                        .iter()
                        .filter(|t| t.to_offset == b.offset && t.length_free_match)
                        .map(|t| format!("{} + {} = {}", t.tail, t.head, t.tail + t.head))
                        .collect::<Vec<_>>();
                    let incoming = if matched.is_empty() {
                        "未配对 / Unpaired".into()
                    } else {
                        matched.join(" / ")
                    };
                    write!(
                        out,
                        "<tr data-split='{name}'><td><a href='#{name}'>{name}</a></td><td>B8 @ {}</td><td><strong>{}</strong></td><td>{lengths}</td><td><strong>{}</strong></td><td>{} / {}</td><td>{incoming}</td></tr>",
                        b.offset,
                        b.parts[0].length,
                        b.parts.last().unwrap().length,
                        b.exact_gaps(),
                        b.whole().count()
                    )?;
                }
            }
        }
        out.push_str("</table></div><p>接续按同星、时钟锚、时间方向、内外序号和双侧头预测筛选。两片长度之和在筛选后计算。无前驱或后继时保留残片。</p><p lang='en'>Check matching source, anchor, direction, counters and both header predictions before summing fragment lengths. Keep unmatched parts.</p>");
    }
    Ok(())
}
fn history(out: &mut String, cs: &[Capture]) -> Result<()> {
    let h = starlink_sim::m28::history();
    let q = &h.qin;
    let l = &h.legacy;
    write!(
        out,
        "<section id='m28'><h2>M28 区域分析 / Allocation analysis</h2><p>西电 480 MS/s 实测　{} 个完整子段，{} 次跨帧分片通过双侧头部核对。C 是五字节分组键，T 是双字节标签。两组均按首次出现独立编号。</p><p lang='en'>C and T group five-byte keys and two-byte tags independently by first appearance. Counts are whole segments and verified two-sided joins. </p>",
        l.whole, l.bilateral
    )?;
    width_audit(out, cs)?;
    out.push_str("<details><summary>西电 · 四帧对照与长度统计 / Four frames and lengths</summary><div class='wrap'><table><tr><th>分组<br>Group</th><th>标签<br>Tag</th><th>长度 B<br>Length B</th><th>完整子段<br>Whole segments</th></tr>");
    for [c, t, n, k] in &l.histogram {
        write!(
            out,
            "<tr><td>C{c}</td><td>T{t}</td><td>{n}</td><td>{k}</td></tr>"
        )?;
    }
    write!(
        out,
        "</table></div><p>Code 5 可选条目 / Optional entries在 18 帧内有 {} 个不同的 13 位共享值。相邻帧有 {} / 17 对发生变化。以下为共享值相等的次数。</p>",
        l.shared13_distinct, l.changes
    )?;
    for [lag, k, n] in &l.lag_equal {
        write!(out, "<code>间隔 {lag} 帧　{k}/{n}　</code>")?;
    }
    for [a, b, e] in &l.m28_equal {
        write!(
            out,
            "<p>L{a:02} → L{b:02}　分片接续，广播共享值{}</p>",
            if *e == 1 { "相同" } else { "变化" }
        )?;
    }
    write!(
        out,
        "</details><details><summary>Qin · {} 项历史分配与 {} 对分片接续</summary><p>从 E350 已解码系统字节独立重读。共 {} 个码字，{} 项满容量。{} 条末记录进入头部对照，{} 个头起点，{} 次序号步进。只有 {} 对接续相隔四帧。未计入 I/Q 回放。横线表示不在这项检验的样本内。</p><p lang='en'>Qin archive only. Re-read E350 systematic bytes. A dash means excluded from this comparison. These historical rows add no IQ frames.</p>",
        q.rows.len(),
        q.links.len(),
        q.words(),
        q.full,
        q.eligible,
        q.headers,
        q.steps,
        q.lag4()
    )?;
    for [gap, n] in &q.gap_histogram {
        write!(out, "<code>头间距 {gap} B × {n}　</code>")?;
    }
    for [frame, offset, width] in &q.gap_exceptions {
        write!(
            out,
            "<p>非众数间距 / Nonmodal gap　档案帧 {frame}　偏移 {offset} B　实测 {width} B</p>"
        )?;
    }
    out.push_str("<div class='wrap'><table><tr><th>档案帧<br>Archive frame</th><th>资源 [起, 止)<br>Resources [start,stop)</th><th>码字<br>Words</th><th>容量 B<br>Capacity B</th><th>CRC24 目录 B<br>CRC24 directory B</th><th>记录<br>Record</th><th>零尾 B<br>Zero tail B</th><th>内部子段<br>Inner parts</th><th>接自档案帧 / 帧号差<br>Source / lag</th></tr>");
    for r in &q.rows {
        let incoming = q
            .links
            .iter()
            .find(|p| p[1] == r.frame)
            .map_or("—".into(), |p| format!("{} / {}", p[0], p[2]));
        write!(
            out,
            "<tr data-qin='{}'><td>{}</td><td>[{}, {})</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{incoming}</td></tr>",
            r.frame,
            r.frame,
            r.start,
            r.stop,
            r.words,
            1120 * r.words,
            r.directory,
            r.records,
            r.padding,
            r.interior.map_or("—".into(), |n| n.to_string())
        )?;
    }
    out.push_str("</table></div></details></section>");
    Ok(())
}
fn period_audit(out: &mut String, cs: &[Capture]) -> Result<()> {
    use starlink_sim::period::{Period, State, archive, fits};
    use std::collections::{BTreeMap, BTreeSet};
    type Sources = BTreeMap<(&'static str, u64, u64, u8), Vec<(String, Period)>>;
    let mut sources = Sources::new();
    for c in cs {
        for (i, f) in c.atlas().enumerate() {
            let t = &f.ofdm.clock;
            if let Some(a) = &t.after_ground {
                let name = title(c.profile, i);
                let source = if c.profile == starlink_sim::Profile::Ut {
                    "UT"
                } else {
                    "Legacy"
                };
                sources
                    .entry((source, u64::from(f.id), t.anchor_gps_s, a.adjacent_byte))
                    .or_default()
                    .push((format!("<a href='#{name}'>{name}</a>"), a.period(t.counter)));
            }
        }
    }
    for ((id, epoch, b), rows) in archive()? {
        sources.insert(
            ("LeoSOP", id.into(), epoch, b),
            rows.into_iter().map(|r| ("—".into(), r)).collect(),
        );
    }
    out.push_str("<h2 id='period'>Code 5 · 原始字节与倒计时边界 / Byte and countdown boundary</h2>
    <p>展开一组查看每帧。B 右移一位得到候选周期 P（帧）。表中列出普通帧的 F + K 能同时对齐的所有周期 q（2–63，K &lt; q）。单个边界无法展示重复。LeoSOP 是独立归档。下方时隙表另列下一候选帧。</p>
    <p lang='en'>Expand each group for individual frames. P = B &gt;&gt; 1 in frames. Test all q from 2 to 63 on the same ordinary rows, requiring K &lt; q and (F + K) mod q = 0. One boundary cannot show repetition. LeoSOP is a separate archive. Candidate slots follow below.</p>");
    for ((source, id, epoch, b), entries) in sources {
        let rows = entries.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>();
        let ends = rows.iter().filter_map(|r| r.boundary).collect::<Vec<_>>();
        let distinct = ends.iter().collect::<BTreeSet<_>>();
        let trials = (2..=63)
            .filter(|&q| !ends.is_empty() && fits(&rows, q) == ends.len())
            .map(|q| q.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let p = rows[0].period;
        let label = p.map_or("—".into(), |v| v.to_string());
        let hits = p.map_or(0, |v| fits(&rows, v));
        write!(
            out,
            "<details><summary>{source} · ID {id}　B {b} → P {label}　对齐 / Aligned {hits}/{}　不同边界 / Distinct boundaries {}　q = {}</summary><p>GPS {epoch}　F + K ∈ {distinct:?}</p>",
            ends.len(),
            distinct.len(),
            if trials.is_empty() { "—" } else { &trials }
        )?;
        out.push_str("<div class='wrap'><table><tr><th>帧 / Frame</th><th>F</th><th>B hex</th><th>W hex</th><th>F mod P</th><th>K</th><th>F + K</th><th>Δ ms</th><th>核对 / Check</th></tr>");
        for (name, r) in entries {
            let status = match r.state {
                State::Inactive => "零字 / Zero",
                State::Reload => "重载 / Reload",
                State::Aligned => "对齐 / Aligned",
                State::OffGrid => "未对齐 / Off grid",
                State::Invalid => "未采用 / Excluded",
            };
            let fmt = |v: Option<u64>| v.map_or("—".into(), |n| n.to_string());
            write!(
                out,
                "<tr><td>{name}</td><td>{}</td><td>{b:02X}</td><td>{:04X}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{status}</td></tr>",
                r.counter,
                r.word,
                fmt(r.phase),
                r.k,
                fmt(r.boundary),
                r.delay_ms.map_or("—".into(), |v| format!("{v:.2}"))
            )?;
        }
        out.push_str("</table></div></details>");
    }
    Ok(())
}

fn slot_audit(out: &mut String, c: &Capture) -> std::fmt::Result {
    out.push_str("<details><summary>Code 5 · 未来波束分配候选 / Future beam allocation candidates</summary>
    <p>+0 是紧邻参考向量的原始字节。W 为小端计时字。每个十六进制数字代表一组，低半字节在先。只列同星、同时间锚、到达差在 0.05 帧内的后续实收帧。1 和 0 分列置位和清零，空列不代表静默。两种取余仅用于比较，不能推出小区编号或切换。</p>
    <p lang='en'>+0 is the byte following the reference vector. W is little endian. Each hex digit is a group, low nibble first. For complete future groups before the countdown boundary, columns 1 and 0 link to later observations on the same satellite and time anchor within 0.05 frame of the expected lag. Missing observations do not imply silence. The remainders are diagnostic. Cell IDs and handovers are unverified.</p>
    <div class='wrap'><table><tr><th>帧 / Frame</th><th>F</th><th>F mod 53</th><th>F mod 57</th><th>+0 hex</th><th>W hex</th><th>K</th><th>J</th><th>i = 0 … 13</th><th>1</th><th>0</th></tr>");
    for (i, f) in c.atlas().enumerate() {
        let t = &f.ofdm.clock;
        let Some(a) = &t.after_ground else { continue };
        let name = title(c.profile, i);
        let n = t.counter;
        write!(
            out,
            "<tr><td><a href='#{name}'>{name}</a></td><td>{n}</td><td>{}</td><td>{}</td><td>{:02X}</td><td>{:04X}</td><td>{}</td><td>{}</td><td><code>{}</code></td>",
            n % 53,
            n % 57,
            a.adjacent_byte,
            a.timing_word,
            (a.timing_word >> 1) & 63,
            (a.timing_word >> 9) & 7,
            a.digits()
        )?;
        for state in [true, false] {
            out.push_str("<td>");
            for (j, next) in c.atlas().enumerate().skip(i + 1) {
                let Some(bit) = f.slot_match(next) else {
                    continue;
                };
                if bit == state {
                    let label = title(c.profile, j);
                    write!(out, "<a href='#{label}'>{label}</a> ")?;
                }
            }
            out.push_str("</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</table></div>");
    out.push_str("<p>按帧展开，查看下一候选的时间和参考点。目标字节取自后续实收帧。 / Expand a frame for candidate times and reference checks. Target bytes come from later observations.</p>");
    for (i, f) in c.atlas().enumerate() {
        let name = title(c.profile, i);
        let t = &f.ofdm.clock;
        let Some(a) = t.after_ground.as_ref() else {
            continue;
        };
        let rows = c.beam_candidates(f);
        write!(
            out,
            "<details><summary>{name}　F {}　参考点后字节 / Adjacent byte　{} (0x{:02X})　候选 / Candidates　{}</summary>",
            t.counter,
            a.adjacent_byte,
            a.adjacent_byte,
            rows.len()
        )?;
        if rows.is_empty() {
            out.push_str("<p>没有符合完整组条件的时隙 / No eligible slots in complete groups.</p>");
        } else {
            out.push_str("<div class='wrap'><table><tr><th>目标帧 / Target F</th><th>相隔帧数 / ΔF</th><th>预计延时 / ms</th><th>目标字节 / Byte</th><th>参考点 / Reference</th><th>核对 / Check</th></tr>");
            for cand in rows {
                use starlink_sim::ReferenceCheck::*;
                let label = match cand.check {
                    Same => "参考点相同 / Same",
                    Changed => "参考点变化 / Changed",
                    Outside => "超出末帧 / Beyond last frame",
                    Unmatched => "无配对 / No match",
                };
                let point = cand
                    .observed_reference_deg
                    .map_or("—".into(), |[a, b]| format!("{a:.6}°, {b:.6}°"));
                let byte = cand.observed_byte.map_or("—".into(), |v| v.to_string());
                write!(
                    out,
                    "<tr><td>{}</td><td>+{}</td><td>{:.2}</td><td>{byte}</td><td>{point}</td><td>{label}</td></tr>",
                    cand.counter, cand.delta, cand.delay_ms
                )?;
            }
            out.push_str("</table></div>");
        }
        out.push_str("</details>");
    }
    out.push_str("</details>");
    Ok(())
}

pub fn export(path: &Path, cs: &[Capture]) -> Result<()> {
    anyhow::ensure!(!cs.is_empty(), "missing source data");
    let mut out = String::from(
        "<!doctype html><html lang='zh-CN'><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>StarLink-SIM · OFDM 逐帧图册 / OFDM frame atlas</title><style>",
    );
    out.push_str(CSS);
    out.push_str("</style><body><header id='intro'>");
    out.push_str(
        &include_str!("../assets/icon-primary.svg")
            .split_once("<svg")
            .map(|(_, tail)| format!("<svg{tail}"))
            .unwrap()
            .replace("#002044", "#CE43EF")
            .replace("#007bff", "#12D6B0"),
    );
    write!(
        out,
        "<h1>StarLink-SIM · OFDM 逐帧图册 / OFDM frame atlas</h1><code>v{}</code></header>",
        env!("CARGO_PKG_VERSION")
    )?;
    out.push_str("<p>按文件采样时间排列。L 与 U 是文件内编号。按帧头与分配模式，L00–06 对应论文 R00–06，L07 对应 R16，L08–14 对应 R07–13，L15 对应 R17，L16–17 对应 R14–15。相同布局不能单独证明帧身份。横轴为时隙 s，纵轴为子载波 k。黑色为导频，白色为中心空载波，灰色为未采到 / Unobserved的资源。q 只数非导频载波。图中数字、星座与表格逐区对应。</p><p>每帧仅用 H1 的 228 个资源统一归一化。I 水平向右，Q 竖直向上。N 是预测资源数，n 是星座抽取点数。FEC 给出通过数与实际检查数，未采到 / Unobserved的码字不参与检查。<a href='https://arxiv.org/html/2610.29387v2#A1'>Liu 等，附录 A</a></p><p lang='en'>L and U use file order. L00–06 correspond to R00–06, L07 to R16, L08–14 to R07–13, L15 to R17 and L16–17 to R14–15 by pattern only. Horizontal slots, vertical carriers. Black pilots, white DC nulls, gray unobserved. Each frame uses one gain from 228 H1 samples. I points right and Q up. N is predicted size, n is plotted count. FEC counts passed/tested words.</p>");
    period_audit(&mut out, cs)?;
    for c in cs.iter().rev() {
        write!(
            out,
            "<p>{} MS/s　<code>{}</code></p><nav>",
            c.profile.spec().3,
            c.profile.spec().0
        )?;
        for (j, _) in c.atlas().enumerate() {
            let name = title(c.profile, j);
            write!(out, "<a href='#{name}'>{name}</a>")?;
        }
        out.push_str("</nav>");
        slot_audit(&mut out, c)?;
    }
    history(&mut out, cs)?;
    for c in cs.iter().rev() {
        for (i, f) in c.atlas().enumerate() {
            page(
                &mut out,
                f,
                &title(c.profile, i),
                c.profile.spec().3,
                c.rf(crate::rf_setting()?),
            )?;
        }
    }
    out.push_str("</body></html>");
    File::create_new(path)?.write_all(out.as_bytes())?;
    Ok(())
}
