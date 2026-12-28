# 从帧格定位系统字节 · Systematic bytes in the grid

[English](#english) · [首页 / Home](../README.md)

选中第 02 区或 H2 后的分配区，按 B 查看字节结构。按 Page Up、Page Down 或点击左右翻页按钮。B 返回星座。字节偏移从选区的 0 开始，区间左闭右开。记录和子段属于嵌套关系，不能把父行与子行的字节数相加。

例如运行 `starlink-sim --records --source 480 --frame 3 --region 5`，选中按时间排序的 L02 第 05 区。MCS 28 的 50 个码字各有 8,960 个系统位，共 56,000 字节。两条 B8 分别占 [0, 240) 和 [240, 56000)。第一条的 6 字节头后是 125 和 109 字节的子段，第二条头长 67 字节。两条合计 45 个子段。第二条恰好用尽容量，因此零尾为 0。

## 公开录播的字节收支

计数按来源和物理帧去重。含 L00 的完整帧体，U10 单列。八路回放复用同两份数据。

| H2 完整分配<br>Complete H2 allocations | 数量<br>Count | 系统字节<br>Systematic B | CRC24 目录字节<br>Directory B | 记录头字节<br>Record header B | 子段字节<br>Child B | 零尾字节<br>Zero tail B | 记录数<br>Records | 子段数<br>Children |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 480 MS/s | 34 | 422,000 | 336 | 618 | 410,284 | 10,762 | 36 | 348 |
| 250 MS/s | 43 | 1,049,504 | 792 | 1,678 | 1,017,590 | 29,444 | 133 | 880 |
| 合计 | 77 | 1,471,504 | 1,128 | 2,296 | 1,427,874 | 40,206 | 169 | 1,228 |

完整分配里有 27 个 CRC24 目录。75 项含记录，另两项 MCS 5 各有 8 字节目录和 120 个零字节。标签 80、90、B8 分别出现 3、24、142 次。此处只报告实测结构，标签用途、头内未知位、子段业务含义、零尾用途均未确认。程序不导出子段正文。

U10 另有四个 H2 分配。MCS 66 仅有前 6 个完整码字，共 9,216 / 69,120 字节。88 字节目录通过 CRC24，前缀的 90 候选占 [88, 156)，包含一个 64 字节子段。整条链无尾部证据，单列于 prefix_candidates。其后 MCS 70、71、85 没有完整码字。头部给出的容量不能补回丢失的采样。

## 读取方法和限制

- [Liu 等，附录 A](https://arxiv.org/abs/2610.29387v2) 用于物理层帧格与区域核对。后续结构另据本地 StarlinkBeacon E091、E103、E134、E151、E166、E311、E380，以及 [公开接收机的模型版本](https://github.com/yyisahandsomeboy/starlink_phy/tree/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models)。这些扩展结论的范围限于本次样本。
- H1 后的 MCS 5 控制区单列。28 个目录全部通过 CRC24。目录第 5、6 字节按小端右移四位得到首记录跨度。28 帧均为 163 字节，和地面坐标候选长度一致，末端实测 08 5D 标记。首记录相对 [66, 94) 有四个 7 字节条目，共 112 个。按 E151 验证标签交替、编号高位共享及低位关系、条目顺序和尾部形式。编号关联对象未知。完整目录与后续记录见[逐帧广播清单](BROADCAST.md)。
- 每项 H2 分配只连接从起点连续通过校验的完整码字。每字取前 K 位，按 LeoSOP 固定 PN15 模型逐字复位，按字节低位在先打包。STD 是当前星座标号。仅在每条校验方程权重都为偶数且整段完整时比较互补极性。双解不接收。本次 6 项为 INV，涉及 MCS 10、12、27。原始码字摘要保留。另以 PN 相位前后偏移一位和省略 PN 做对照，未出现通过的目录或闭合项。有限对照无法证明一般误判概率。
- 目录从字节 0 读取小端长度并校验 CRC24。紧凑目录由偏移 5 开始，低四位为 7 时占两字节且后接标签 3，标签 3 占五字节。终止标签低四位为 F，终止两字节之后至 CRC 前只允许 FF。8 字节目录单列。CRC24 仅覆盖目录。
- 从目录终点或分配首字节顺序读取，拒绝跳位搜索。外层头第 20 位开始是连续 12 位小端描述符，最低位指示最后一项，高 11 位给出正字节数。头长为 ⌈(20 + 12n)/8⌉。记录终点须在容量内。只在随后所有记录连续覆盖至容量或实测全零尾部时给出闭合状态。此规则无法验证每个子段的内容。
- JSON 每帧的 control 和 ofdm.allocations[].layout 提供分层结果。verified_prefix 是完整校验前缀字节数，expected 是头部预测容量。zero_tail 为 null 表示未确认闭合或无此项，数值 0 表示恰好用尽。system_bytes_sha256 只对实际前缀计算，codeword_sha256 对原始纠错输出计算。

## 可复验性

`cargo test --release --locked --test archive byte_boundaries -- --ignored` 核对 E380 的 32 项系统字节 SHA-256、目录长度、每条记录的头长、偏移、低四位、子段和零尾。另核对 E311 的 9 项 MCS 57 和 92 记录边界。测试文件仅含结构及摘要，运行时接收机不读它们。同源 IQ 的旧实现对照不能替代独立采集。

Lean 的 descriptor_unique 和 children_bounded 验证长度与终止位分解的唯一性，以及给定容量和正长度假设下相邻子段的顺序及上界。Rust 测试覆盖截断、不连续字、错误目录、可选条目位扰动、错误长度和实测容量守恒。形式证明未覆盖浮点接收机、Rust 实现等价性或业务语义。

## English

Select region 02 or an allocation after H2. B alternates between the byte view and constellation. Page Up and Page Down navigate. Byte spans are zero-based, half open, relative to the selected region. A child is included in its parent. Never add the same bytes twice.

The command above opens L02 region 05. Fifty MCS 28 words of 8960 systematic bits give 56000 bytes. The two B8 spans are [0,240) and [240,56000). A six-byte header precedes 125 and 109-byte children in the first. The second header is 67 bytes. There are 45 children and no remaining bytes.

### Counting rules

The table counts physical allocations once, includes the L00 body and excludes U10. The 77 complete allocations contain 27 CRC24 directories and 75 allocations with records. Two MCS 5 allocations have eight directory bytes and 120 zeros each. Tags 80/90/B8 occur 3/24/142 times. The purpose of tags, unknown header bits, child data and trailing zeros remains unconfirmed. No child contents are exported.

The partial U10 has four more allocations. Only six MCS 66 words are complete (9216 of 69120 bytes). The 88-byte directory passes CRC24. A candidate 90 span at [88,156) contains a 64-byte child. Without closure this remains in `prefix_candidates`. No complete word survives in the following MCS 70/71/85. Predicted capacity never fills missing samples.

### Methods and checks

The grid uses Liu Appendix A. Record analysis uses the listed StarlinkBeacon experiments and pinned receiver models. The H1-associated MCS 5 region is counted separately. All 28 control directories pass CRC24. The little-endian field in directory bytes 5 and 6 shifted right by four gives a 163-byte first record in every case, ending at 08 5D. Four optional seven-byte entries at relative [66,94) give 112 entries. E151 checks label alternation, shared upper ID bits, lower-bit relations, order and tail patterns without identifying the associated entity.

For H2, concatenate only consecutive verified whole words from the start. Take K bits each, restart the fixed PN15 model and pack LSB first. STD denotes current labeling. Compare complementary polarity only on a complete allocation with even parity-row weights. Reject ambiguity. Six INV cases involve MCS 10, 12 and 27. Neither a ±1 PN shift nor omission produced a valid directory or closure. This does not estimate a general false-positive rate.

Read the little-endian size at byte 0. CRC24 covers the directory only. In the compact format at offset 5, low nibble 7 occupies two bytes followed by tag 3, which occupies five. After the two-byte F terminator only FF is allowed before CRC. Eight-byte directories are separate. Read records sequentially from the end of the directory or the allocation start. From bit 20, each 12-bit little-endian descriptor holds the last flag in bit zero and a positive length in the high eleven bits. Header bytes are ceil((20+12n)/8). Closure requires a continuous chain within capacity ending exactly or followed by observed zeros. This validates bounds only.

See `control` and `ofdm.allocations[].layout`. The verified prefix and expected capacity are separate. A null zero tail means no confirmed closure or inapplicability, whereas zero means exact use. Systematic hashes cover observed prefixes. Word hashes cover original corrected decisions. The test above compares 32 E380 systematic hashes and directory, record, nibble, child and padding data, plus nine E311 MCS 57/92 boundaries. Fixtures are excluded from runtime and use the same samples. Lean checks descriptor uniqueness and ordered bounds under hypotheses. Rust checks truncation, discontinuities, broken directories, optional-bit mutations, bad lengths and capacity conservation. No implementation equivalence or application meaning is proved.
