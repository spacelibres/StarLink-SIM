# 双录波 OFDM 核验 · v0.1.4 · Two-capture OFDM checks

[English](#english) · [首页 / Home](../README.md)

本次从原始 IQ 重算 26 个完整帧。按 H2 声明分出 76 段、1213 个码字，含两个 MCS 5 码字。其余 1211 个覆盖 18 种 MCS。26 帧都能读出 H1、H2，并通过各自的 CRC8。以下是固定输入的复算结果，不能外推到其他采样设备或未知协议版本。

| 录波<br>Capture | 帧数<br>Frames | H2 各 MCS 及码字数（编号 × 数量）<br>MCS index × codewords in H2 | 终态校验通过<br>Passed after retry |
| --- | ---: | --- | ---: |
| UT 250 MS/s | 9 | 57 × 7，66 × 376，70 × 91，71 × 6，78 × 1，85 × 199，88 × 1，92 × 3 | 684 / 684 |
| Legacy 480 MS/s | 17 | 3 × 3，5 × 2，9 × 31，10 × 10，12 × 1，21 × 277，27 × 1，28 × 189，37 × 7，39 × 1，68 × 7 | 529 / 529 |

## 从样点到字段

1. 搜索窗、频偏初值和两份 IQ 的散列见 [录波说明](SCIENCE.md)。480 MS/s 在初步跟踪后，用首末 PSS 间隔除以 16 × 640000 初估尺度，再按导频残差更新两次采样尺度和频偏。检查细化前后的 H1、H2 字完全相同。250 MS/s 使用 LeoSOP 的导频迭代。报告保留每帧 sampling_scale 和 cfo_hz。
2. 每帧取 300 × 1004 个非导频资源，按符号、载波顺序展平。区间采用从零开始的左闭右开形式。H1 占 228 个资源，随后为 q 个 2048 资源的 MCS 5 码字。H2 从 228 + 2048q 开始，每个 32 位信息字占 114 个资源。按传输顺序跳过 16 位后，每段分配的前 8 位和后 12 位分别按低位在前解释为 MCS 和码字数。检查长度、头角色、CRC、字数和资源上界，未知映射不作猜测。
3. H1 的 MCS 5 判决给出逐载波复增益。高阶星座以另一奇偶组的数据做逐载波及逐符号增益修正。每个星座图等距抽取 256 个实测复数值；RMS 是整段至最近理想点的均方根距离，使用判决反馈，不能视为已知发送符号下的 EVM。K/N 为系统位数和发送位数，RE/CW 为每码字资源宽度。8 点星座按实测标签映射，未假定是 8PSK。
4. 每码字独立计算最大对数近似软判决，距离差除以 0.03 并限幅至 ±50，截去最后符号中超出 N 的位。固定有效校验图上使用系数 0.8 的归一化最小和算法，最多 30 轮。硬判决直接通过 474 个，首轮处理后通过 1212 个。若有失败，仅用同段其他已通过码字中完整符号重估载波增益，再对失败项试一次。输出仅含检查结果、星座样点与码字摘要，没有导出业务载荷。
5. 唯一重试是 GPS 1421546979.275799277，MCS 85，第 6 个码字，资源 [225146,228423)。第一次结束仍有 696 条校验不满足。重估后迭代 17 轮归零，首次检查保存在 first_attempt。corrected_bits 是终判相对该次输入硬判的翻转数，不能作真实误码数。对终判循环左移一位，1213 个码字均出现非零综合征。该负对照只检验一种错位。零综合征不能排除其他合法码字、标签极性歧义或误纠，无法证明业务语义。
6. H2 分配终点至 301200 之间保留 370 至 292552 个未解释资源。tail_db_re_h1 是尾段与 H1 对应 MCS 5 区均采用同一逐载波增益后，线性平均功率之比的 10 log₁₀，范围约 −0.58 至 +0.35 dB。RE? 显示尾段长度。功率相近不能判定用途或信息量。

## 归档与证据

- 只读参照 StarlinkBeacon 提交 5636f574。E015、E021 用于时钟和增益方法，E016–E018、E025、E028、E030 用于星座映射，E068、E097、E137、E174 用于分配和时钟，E317 用于宽度核对。参见 [Liu 等的条件头部模型](https://arxiv.org/abs/2610.29387) 和 [固定版本的公开模型](https://github.com/yyisahandsomeboy/starlink_phy/tree/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models)。模型文件的 SHA-256 见 src/ofdm.rs 和报告。表有 25 个编号，未观测到的 6 个未验收。
- tests/e174.jsonl 摘自 runs/v181-code5-json-v2 下 E174 的两份 control_records.v2.json。按 GPS 十进制秒精确配对，核对 26 帧的双头部原字、H2 起点、全部分配及七个时钟与长度字段。保留而不计入的两条是 UT 帧 9（结尾截断）和 Legacy 帧 −1（起点不全）。tests/e311.txt 摘自 runs/v321-ku-ut250-wideband-ar4ja-stable 下 E311 的 ut_wideband_ar4ja_replay.json，按帧、MCS 和资源起点核对 MCS 57 及 92 共 10 个通过项。报告摘要逐字节低位先打包后计算 SHA-256。两套旧结果来自同源样点，仅用于实现间交叉验证。
- E174 的时钟数组依次为帧计数、GPS 锚点秒、540 MHz 修正刻度、长度选择值、记录字节数、尾部倒计数及组数。前三项来自首记录第 421、485、453 位起的 14、35、23 位字段。锚点原值必须为奇数，整除 2 后按 15 秒对齐。时钟残差为 27 × (GPS 纳秒 − 锚点纳秒) − 50 × (计数 × 720000 + 4719600 − 修正刻度)，单位 1/27 ns。观测范围为 −27 至 0，反映字段内部一致性，不代表绝对授时精度。
- Lean 证明资源区间在给定上界内、540 MHz 刻度换算和分组功率恒等式。Rust 测试覆盖跨字字段、128 个单比特破坏、星座标签、固定录波、负对照和回放。未形式化证明接收机或协议。

## 八路回放

八路共用 50 ms 回放轴。通道 1、3、5、7 读取 UT，2、4、6、8 读取 Legacy。每源按 0、1/4、1/2、3/4 段长偏移后取模。每路只显示截至当前样点最近的完整归档帧，第一帧前留空，距 PSS 达到 1/750 秒后标灰。为离线查看，帧在 PSS 起点展示，未模拟解码延迟。底部计数取两份源文件的合计。报告 virtual_lanes 给出全部映射。

每路保留相对基带 [−125,125) MHz 内的 FFT 中心频点，按频点中心归入 256 段，线性功率求和后转 dB。dBr 以各源窗内带宽积分功率的全片最大值为 0。每路历史取近 1 ms，纵轴从 +2 到 −22 dBr，峰值取本轮最近至多 64 窗。显示中频按 250 MHz 等宽拼接，未作相干合成、同步接收或射频功率标定。自动测试每隔 0.1 ms 核对 8 路时刻、功率积分和峰值，共 501 个时刻。

## English

The original v0.1.4 comparison covers 26 complete tracked frames, excluding the two edge cases in the later [grid](FRAME-GRID.md). There were 76 H2 allocations and 1213 words, including two MCS 5 words and 1211 across 18 other indices. Both header CRC8 checks passed in every frame. See the table above for per-source totals. These are conditional results for the pinned models.

### From samples to checks

1. See [input settings](SCIENCE.md). Legacy first estimates scale over 16 × 640000 samples using outer PSS times. Two pilot-residual updates refine CFO and scale, with identical H1/H2 words before and after. UT uses the LeoSOP pilot iteration. The report retains sampling scale and CFO.
2. Flatten 300 × 1004 non-pilot resources in slot/carrier order. H1 uses 228 positions. After q control words, H2 starts at 228 + 2048q. Each information word occupies 114 positions. Skip the 16-bit prefix and read 8-bit MCS and 12-bit counts LSB first per descriptor. Check role, length, CRC and bounds. Unknown models stop decoding.
3. H1-associated MCS 5 decisions estimate per-carrier gains. Higher orders use the other parity group for gain refinement. The monitor samples 256 points. Nearest-point RMS over an allocation is decision-directed, not known-symbol EVM. K and N denote systematic and transmitted bits, RE/CW the width per word. Eight points need not be 8PSK.
4. Max-log metrics use distance differences divided by 0.03, clipped to ±50 and trimmed to N. Normalized min-sum uses 0.8 and at most 30 iterations. Hard decisions passed 474 words, the first attempt 1212. A retry estimates carrier gain using complete symbols from other passing words in the same allocation. Reports contain diagnostics and digests, not payloads.
5. The only retry was MCS 85 word 6 at GPS 1421546979.275799277, [225146,228423). The first attempt left 696 unsatisfied checks. Iteration 17 of the retry reached zero. See `first_attempt`. Changes from hard decisions are not measured channel errors. Rotating decisions by one bit failed all 1213 checks. This single negative control cannot exclude valid but incorrect words, labeling ambiguities or miscorrections.
6. Unassigned suffixes span 370–292552 positions to resource 301200. The ratio of mean linear suffix to control power after shared gain correction, in dB, ranges from about −0.58 to +0.35. Similar power does not establish purpose.

### Evidence and replay

The references above list the StarlinkBeacon experiments at 5636f574 and the public model revision. Nineteen of 25 indices occur. E174 compares both headers, H2 start, allocations and seven clock/length fields by exact decimal GPS. The two boundary cases are separate. E311 checks the ten MCS 57/92 word digests packed low bit first. Both archives reuse the original observations.

The seven E174 entries are count, GPS anchor, correction ticks, length selector, record bytes, countdown and groups. The first three fields start at bits 421/485/453 and span 14/35/23 bits. The odd anchor value is integer-divided by two and aligned to 15 s. In units of 1/27 ns, the residual is 27 × (GPS ns − anchor ns) − 50 × (count × 720000 + 4719600 − correction). The observed range −27…0 measures internal agreement only. Lean checks interval, unit and power identities. Rust covers cross-word fields, 128 single-bit changes, labeling and replay.

The 50 ms display alternates UT and Legacy with offsets 0, ¼, ½ and ¾ of each source duration, wrapping independently. Only past complete frames appear, marked stale after 1/750 s. Display begins at PSS without decoder latency. Counts use both sources once. See `virtual_lanes`. Bin centers in [−125,125) MHz are grouped into 256 bands. Linear sums are referenced to each source's peak integrated window. Histories cover about 1 ms (+2…−22 dBr), peak hold up to 64 windows. Tests check 501 instants spaced 0.1 ms apart. This is a virtual IF with no coherent combination, common clock or RF power calibration.
