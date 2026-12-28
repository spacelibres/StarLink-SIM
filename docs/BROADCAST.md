# 逐帧广播记录与剩余位段 · Broadcast records and unmapped bits

[English](#english) · [首页 / Home](../README.md)

在帧格选择第 02 区，按 B 打开广播记录。Page Down 和 Page Up 依次切换目录、条目、分组、未归类位段。按左右键切帧。直达示例为 `starlink-sim --records --source 250 --frame 1 --region 2 --page 3`。离线 frames.html 中展开各帧的第 02 区可查看同一证据。

## 逐帧清单

每帧容量为 H1 码字数乘 128 字节。L 的目录占 32 字节，记录标签依次为 00、08 5D、02、01。U 的目录占 24 字节，依次为 00、08 5D、01。表中长度列不含目录或零填充。目录加所有记录再加零填充等于容量。L00 的 PSS 起点为外推，U10 的后续 H2 部分截断。两者的广播区均完整。

| 帧<br>Frame | 帧号 F<br>Counter F | 容量 B<br>Capacity, B | 各条长度 B<br>Record lengths, B | 零填充 B<br>Padding, B | 单元 / 组<br>Units / groups | 待归类位数<br>Unmapped bits |
|---|---:|---:|---|---:|---:|---:|
| L00 | 4333 | 768 | 163 + 13 + 386 + 51 | 123 | 5 / 2 | 3775 |
| L01 | 4334 | 768 | 163 + 13 + 385 + 65 | 110 | 7 / 3 | 3839 |
| L02 | 4335 | 640 | 163 + 13 + 271 + 79 | 82 | 9 / 3 | 2999 |
| L03 | 4336 | 384 | 163 + 13 + 85 + 37 | 54 | 3 / 2 | 1295 |
| L04 | 4337 | 768 | 163 + 13 + 386 + 51 | 123 | 5 / 2 | 3775 |
| L05 | 4338 | 768 | 163 + 13 + 385 + 51 | 124 | 5 / 2 | 3767 |
| L06 | 4339 | 640 | 163 + 13 + 271 + 86 | 75 | 10 / 3 | 3035 |
| L07 | 4340 | 384 | 163 + 13 + 85 + 37 | 54 | 3 / 2 | 1295 |
| L08 | 4341 | 768 | 163 + 13 + 386 + 79 | 95 | 9 / 4 | 3919 |
| L09 | 4342 | 768 | 163 + 13 + 385 + 51 | 124 | 5 / 2 | 3767 |
| L10 | 4343 | 640 | 163 + 13 + 271 + 79 | 82 | 9 / 3 | 2999 |
| L11 | 4344 | 384 | 163 + 13 + 85 + 37 | 54 | 3 / 2 | 1295 |
| L12 | 4345 | 768 | 163 + 13 + 386 + 58 | 116 | 6 / 3 | 3811 |
| L13 | 4346 | 768 | 163 + 13 + 385 + 65 | 110 | 7 / 3 | 3839 |
| L14 | 4347 | 640 | 163 + 13 + 271 + 72 | 89 | 8 / 3 | 2963 |
| L15 | 4348 | 384 | 163 + 13 + 85 + 37 | 54 | 3 / 1 | 1295 |
| L16 | 4349 | 640 | 163 + 13 + 386 + 44 | 2 | 4 / 1 | 3739 |
| L17 | 4350 | 768 | 163 + 13 + 385 + 58 | 117 | 6 / 3 | 3803 |
| U01 | 6942 | 512 | 163 + 21 + 242 | 62 | 28 / 8 | 1724 |
| U02 | 6947 | 512 | 163 + 21 + 242 | 62 | 28 / 8 | 1724 |
| U03 | 6951 | 512 | 163 + 21 + 242 | 62 | 28 / 8 | 1724 |
| U04 | 6955 | 512 | 163 + 21 + 242 | 62 | 28 / 8 | 1724 |
| U05 | 6959 | 512 | 163 + 21 + 199 | 105 | 22 / 10 | 1484 |
| U06 | 6963 | 512 | 163 + 21 + 242 | 62 | 28 / 8 | 1724 |
| U07 | 6967 | 512 | 163 + 21 + 219 | 85 | 25 / 8 | 1604 |
| U08 | 6971 | 512 | 163 + 21 + 233 | 71 | 27 / 7 | 1684 |
| U09 | 6975 | 384 | 163 + 21 + 170 | 6 | 18 / 11 | 1324 |
| U10 | 6979 | 384 | 163 + 21 + 175 | 1 | 19 / 9 | 1364 |

28 个广播区共有 16,512 字节。其中目录 816 字节，102 条记录 13,530 字节，零填充 2,166 字节。记录内共有 71,290 位尚未归类。偏移按每条记录的起点归零，左闭右开，字节内低位在先。待归类计数排除了格式标志、重复值和候选切片等已定位字段。这里只统计 H1 后的广播区。H2 单独见[分配字节核验](BYTE-LAYOUT.md)。

| 标签<br>Tag | 记录数<br>Records | 待归类位数<br>Unmapped bits | 已验证的关系<br>Observed relation |
|---|---:|---:|---|
| 00 | 28 | 11,872 | 卫星状态、首记录时钟、布局选择、四个可选条目、参考点候选 |
| 08 5D | 28 | 1,216 | 内长为 8 或 16，一个或两个八字节项，末字节为零。首四字节用小端读取 |
| 02 | 18 | 41,512 | 除标签外读取偏移 1 的四字节字段，和 08 5D 首项取差。余下部分用途未明 |
| 01 | 28 | 16,690 | 重复帧号、内长、序号、组共享值、细值候选和新版尾表 |

<a id="slots"></a>

## 未来波束分配候选

单源和八视图回放共用这一页。若右侧显示 OFDM，按 O 切到广播详情。区域候选下方给出原始字节、候选周期、下一候选帧、预计延时和参考点核对结果。点击该区域或按 B 暂停并展开列表，按左右键切帧，按 D 切换原始位图，再按 B 收起。按命令直接打开示例 `starlink-sim --source 250 --time 14 --beam --lang zh-CN --paused`。

![广播详情 / Broadcast details](images/beam.png)

**怎样读第一行**

U03 的相邻字节为 **107**（0x6B），候选周期为 **53 帧**。距倒计时边界 6996 还有 45 帧，即 60 ms。下一行候选指向 6955，按 750 帧/秒换算，比当前帧晚 4 × 1000 / 750 ≈ 5.33 ms。录播中的 6955 帧也读出 107，参考点未变。表中 7 行有相同参考点，3 行超出录播范围，超出部分的值留空。参考点变化通过两帧的参考坐标直接比较。H3 为按坐标算出的最粗相容网格。相邻字节单独列出，不作为小区编号。

| 录播 / Capture | 相邻字节 / Byte | 参考网格候选 / Derived H3 | 参考坐标 / Reference |
|---|---:|---|---|
| U | 107 (0x6B) | 86489e227ffffff | 30.281491° N, 97.623993° W |
| L | 121 (0x79) | 851196c7fffffff | 50.292173° N, 35.857573° E |

HTML 图册可展开每一帧的时间表。JSON 的 `captures[].atlas[].beam_candidates` 保存目标计数、相隔帧数、预计延时、实收字节、参考坐标及核对状态。

![按 D 查看原始位图 / D for raw bits](images/bits.png)

U03 的 F = 6951，W = 0x0C5A，K = 45，J = 6。第 1 组的 0 位为 1，对应 6955。第 1–7 组在文件内找到 6955、6959、6963、6967、6971、6975、6979，七个参考向量均与源帧相同。第 8–10 组仍有置位，但目标已超过录播末端。第 11 组覆盖偏移 44–47，跨越 K，整组排除。灰暗组只展示原位值。薄荷绿色表示参与检查的置位，等号表示后续实收参考坐标相同，不等号表示变化。没有符号表示无配对结果。

切换分析需要同时对照候选时隙、对应帧的实际参考向量与不同参考点的编号。当前位图提供时间索引，参考向量取自每个后续帧的独立字段。用 L 的清零配对作为反例，避免把每个零位读成切出或停发。

### 如何核对候选周期

图册开头按来源、卫星、时间段与字节分组。只对已见的 B = 107、115、121 取高七位 P = B >> 1。取 K = (W >> 1) & 63，检查 K ≤ 56 和 W = 2K + 512⌈K/8⌉。零字、K = P 的重载候选与格式不符的记录分列。普通帧检验 (F + K) mod P = 0。另用相同普通帧遍历 q = 2…63，要求每一帧满足 K < q 且 (F + K) mod q = 0。表中列出所有通过的 q。固定零相位，未拟合偏移。倒计时边界为算术外推，时隙仍从位图读取。

|来源 / Source|B → P|对齐 / Ordinary|不同边界 F + K / Distinct ends|q|
|---|---|---|---|---|
|UT|107 → 53|9/9|6943, 6996|53|
|Legacy|121 → 60|18/18|4380|60|
|LeoSOP 5890|115 → 57|14/14|8436|37, 38, 57|
|LeoSOP 32108|107 → 53|11/11|9858, 9911, 9964, 10070|53|

单个边界不能展示重复。5890 的 17 帧中 3 帧为零字，32108 的 14 帧中 2 帧为零字、1 帧为重载。按消息 GPS 秒划分 15 秒区间，156 字节记录只核对计数及末尾相对偏移 −36 到 −34 的三个字节。独立归档用 `cargo test --release --locked --lib period::` 核对。JSON 的 `captures[].atlas[].period_candidate` 给出原值、相位、状态和边界。

本地 E137 的 Qin 汇总可用 `cargo run --release --locked --example periods -- E137.json` 复算。只保留前缀完整观测的记录，752 条中 13 条零字、101 条重载，638 条普通帧全部对齐，覆盖 108 个不同边界。纳入部分前缀后为 795/795，共 109 个边界。Qin 与 UT 有重叠，分开统计。E137 文件不随软件分发。

### 参考向量之后的字段

![U03 时隙表 / Slot table](images/slots.png)

U03 · UT 250 MS/s · [数据来源与许可 / Data credit and license](NOTICES.md)

在第 02 区按 B 再按 Page Down。金色行中 +0 是紧接参考向量的字节，W 是计时字，i0..13 给出按时间候选顺序排列的十六进制数字。对本版两组 163 字节的 00 记录，向量为字节 [103,127)，+0 在 127，W 在 [128,130)，候选表在 [130,137)。135 字节分支的相对位置相同，三个起点各提前 28 字节。156 字节布局不套用该表。表和 +0 保留为探索性读数，仍计入未归类范围。没有证据将 +0 等同于外部图表的 A。

依据本地实验 E137–E139，W 按小端解释。仅检验 W = 2K + 512⌈K/8⌉ 且 1 ≤ K < P 的普通帧。每字节低半字节在先。第 i 组的第 d 位对应 F + 4i + d，其中 1 ≤ i ≤ 13，0 ≤ d < 4，4i + 3 < K。跳过多位置位组、零字、重载帧和越界组。仅与同录播、同卫星编号、同 GPS 锚点、到达差误差不超过 0.05 帧的实收记录配对。点击 HTML 图册中 1 或 0 列的链接查看对应帧。

| 录播 / Capture | 帧 / Frames | +0 | 置位配对 / Set pairs | 清零配对 / Clear pairs | 不同参考点 / Distinct references |
|---|---:|---:|---:|---:|---:|
| L · 480 MS/s | 18 | 0x79 | 32 | 73 | 1 |
| U · 250 MS/s | 10 | 0x6B | 28 | 0 | 1 |

分母为可配对的源帧与后续实收帧组合。同一目标可以重复出现，不能按独立事件计算准确率。L 中清零位也收到帧。两份录播各自的参考点均不变，缺少跨小区转移样本。图册同时列出 F 对 53 和 57 的余数。现有短录播不足以独立确定周期，外部图的 C 是否与 F 同义尚未证实。复核用 `cargo test --locked --release --test archive slot_ -- --include-ignored`，须提供两份固定输入。

## 同源数据内的规律

480 MS/s 的 18 帧连续，F 从 4333 增至 4350。按 F 对 4 取余，02 的长度与差值分别如下。查看全样本后做回顾性检查，用 L00–L03 建表，L04–L17 的二元组命中 14/14。相位移动 1、2、3 时各命中 0/14。该规律没有参与接收或选择边界，也没有独立旧版录波验证。250 MS/s 未观测到 02，不能跨版本套用。

| F mod 4 | 02 字节数<br>02 length, B | 差值<br>Difference | 样本数<br>Samples |
|---:|---:|---:|---:|
| 0 | 85 | +836 | 4 |
| 1 | 386 | +832 | 5 |
| 2 | 385 | +836 | 5 |
| 3 | 271 | +836 | 4 |

首记录倒计数 K 与三位分组字段 J 满足 J = ⌈K/8⌉。旧版各帧 F + K = 4380，新版普通帧 F + K 可被 53 整除，U02 的 K = 53 且 F mod 53 = 4。倒计数对应的物理事件未知。此处 J 与 01 内的分组分别读取。

01 的帧号独立取自位 [19,33)，28/28 与首记录一致。旧版按 16 字节头加若干 7 字节单元确定长度，107 个单元共 44 组。首单元序号与格式标记重叠，后续序号循环。按共享值低七位的变化划组，组内核对完整十四位。细值从相对位 33 开始取四位，另有位 34 起的候选，不能唯一解释。新版从位 161 起，每 60 位一个单元。251 个单元共 85 组，组内序号从零起，尾表按组复核共享值低七位。尾表最高位用途未知。界面单元页上的 K 表示共享值，计时页上的 K 表示倒计数。

## 同步候选复查

`cargo run --locked --release --example window_audit -- target/windows-new.json` 读取固定哈希的 250 MS/s 文件。以 480 MS/s 网格的 38 个名义窗口为基准，将搜索范围从 ±100 扩到 ±400 个网格样点，借用最近已验收帧的频偏。依次试验相关峰、邻帧投影时刻、相关峰重新拟合。最后一个截断窗口未做第三项。28 个原先未通过的窗口三项均未通过检查。原有 10 个正例前两项都通过，重拟合为 9/9。正例允许使用其自身的参数，作用是检查重放一致性。此分析既不能排除其他频偏和波形，也不能将这些窗口直接判为丢帧。结果写入命令指定的新文件。

## 依据与复现

[论文](https://arxiv.org/abs/2610.29387v2) 和[作者公开代码](https://github.com/yyisahandsomeboy/starlink_phy) 用于物理层背景。广播层使用本地 StarlinkBeacon 的 E100、E101、E137、E141、E151、E157、E158 和 E160。归档测试摘录仅含结构字段及校验摘要。运行时不读这些测试数据。通过 `cargo test --locked --release --test archive broadcast_inventory -- --ignored` 复核各帧的边界、计数、分组和字段。原始归档与当前计算共享采样，不能视为独立采集。

Lean 的 padding_unique 和 unit_key_bound 分别证明给定容量与记录长度时填充长度唯一、60 位单元内的十四位字段位于尾表之前。Rust 另测坏目录、越界、末尾非零、计数和尾表扰动。数学证明的范围见科学性说明。

## English

<a id="slot-checks"></a>

### Future beam allocation candidates

In single-source and eight-view replay, press O if OFDM is visible. Click the region in Broadcast or press B to pause and see the time-ordered list. Press D to toggle the 56 raw bits. Use the arrow keys to step, then B to collapse. Launch with `starlink-sim --source 250 --time 14 --beam --lang en --paused`.

Read U03 as follows. Its raw byte 107 (0x6B) suggests a 53-frame period. The countdown ends at 6996 in 45 frames or 60 ms. Frame 6955 is four frames or about 5.33 ms later at 750 frames/s. It also contains 107 and the same reference. Seven targets have matching coordinates. Three targets fall outside the archive and have blank values. Compare reference coordinates directly. H3 is the coarsest compatible grid derived from the coordinates. The byte is tracked separately from the grid index. Expand any frame in the atlas or read `captures[].atlas[].beam_candidates` for counters, frame differences, nominal delays, observed bytes, reference coordinates and comparison results.

For U03, F = 6951, W = 0x0C5A, K = 45 and J = 6. Group 1 bit 0 points to 6955. Groups 1–7 match 6955, 6959, 6963, 6967, 6971, 6975 and 6979 with unchanged references. Groups 8–10 have set bits beyond the recording. Group 11 spans offsets 44–47 and crosses K. Dim groups show raw bits only. Mint indicates an eligible set bit. The signs = and ≠ compare the observed reference coordinates with the source. No sign means no comparison. The time bitmap and later reference fields are distinct observations. Legacy clear-bit matches show why a zero cannot itself indicate a switch.

### Testing the period

Expand the groups at the top of the atlas. For observed bytes B = 107, 115 and 121, test P = B >> 1. Extract K = (W >> 1) & 63. Require K ≤ 56 and the exact timing word below. Separate zeros, reload candidates K = P and invalid words. Test (F + K) mod P = 0 on ordinary rows. On those same rows, list every q in 2…63 satisfying both K < q and (F + K) mod q = 0 without fitting a phase. A single boundary cannot show repetition. ID 5890 admits 37, 38 and 57, all at 8436. A projected boundary is distinct from a bitmap slot.

Run `cargo test --release --locked --lib period::` for the independent LeoSOP archive. ID 5890 has three zeros among 17 rows. ID 32108 has two zeros and one reload among 14. Group by 15-second intervals from message GPS seconds. Only test F and the three bytes at offsets −36 through −34 in 156-byte records. See `captures[].atlas[].period_candidate` for raw fields, phase, state and projected end.

For an optional local E137 export, run `cargo run --release --locked --example periods -- E137.json`. Of 752 Qin rows with fully observed prefixes, 13 have zero words and 101 are reloads. All 638 ordinary rows align across 108 distinct ends. Including partial prefixes gives 795/795 and 109 ends. UT overlaps Qin. Keep the counts separate. The export is not bundled.

### Fields following the reference vector

Press B then Page Down in region 02. In the gold row, +0 is the raw byte after the vector, W is the timing word and i0..13 lists hex digits in candidate time order. In a 163-byte 00 record the vector spans [103,127), followed by byte 127, W at [128,130) and seven bytes at [130,137). For 135 bytes subtract 28 from each offset. Exclude the 156-byte layout. The adjacent byte and table remain exploratory and count as unmapped. The external chart's A has no established mapping to +0.

Following local experiments E137–E139, require little-endian W = 2K + 512⌈K/8⌉ with 1 ≤ K < P. Read low nibbles first. Bit d of group i proposes F + 4i + d, with 1 ≤ i ≤ 13, 0 ≤ d < 4 and 4i + 3 < K. Exclude multi-bit groups, inactive words, reloads and incomplete groups. Match within one capture, satellite ID and GPS anchor, allowing 0.05 frame arrival error. Follow links under 1 or 0 in the HTML atlas.

The [table](#slots) counts source–observation pairs. Repeated targets prevent interpreting the counts as independent accuracy trials. Legacy has 73 received pairs at clear bits. Each recording contains only one reference, so cell changes cannot be tested. The atlas shows F modulo 53 and 57 separately. Neither short recording establishes a period independently or proves that F equals the external chart's C. Reproduce with both pinned inputs and `cargo test --locked --release --test archive slot_ -- --include-ignored`.

Select region 02 and press B. Page Up and Page Down show the directory, entries, groups and unmapped spans. Left/right change frames. The CLI shortcut above opens UT page 3. Expand region 02 in the offline atlas for the same evidence.

Capacity equals H1 word count times 128 bytes. Legacy uses a 32-byte directory then 00, 08 5D, 02, 01. UT uses 24 bytes then 00, 08 5D, 01. Listed record lengths exclude directory and padding. Both L00 and U10 have complete broadcast areas. Across 28 regions the 16,512 bytes consist of 816 directory bytes, 13,530 bytes in 102 records and 2,166 zero bytes. There are 71,290 unmapped record bits. Offsets reset at each record, intervals are half open, LSB first. Mapped positions include flags, repeats and tentative slices. See [H2 allocations](BYTE-LAYOUT.md) separately.

- 00 covers satellite state, clock, layout selector, four optional entries and reference candidates.
- 08 5D has length 8 or 16, one or two eight-byte entries and a final zero. Read the initial four bytes little-endian.
- 02 has a four-byte field at offset 1. Compare it to the first 08 5D entry. Other contents remain unresolved.
- 01 repeats the frame count and carries length, sequence, shared values, candidate fine fields and a newer trailing table.

Legacy F runs from 4333 through 4350. The table of 02 length and difference by F mod 4 was checked retrospectively. Training on L00–03 gives 14/14 matches on L04–17 and 0/14 at each shifted phase. This did not choose boundaries. No independent Legacy capture validates it. UT lacks 02.

For the first record J = ceil(K/8), with countdown K and three-bit group count J. Legacy F + K is 4380. Ordinary UT records have F + K divisible by 53. U02 has K = 53 and F mod 53 = 4. The event is unknown. The unit page uses K for a different shared value. In 01 the separately read counter at [19,33) matches 28/28. Legacy has a 16-byte header and seven-byte units, 107 in 44 groups. The first sequence overlaps the format flag. Subsequent indices cycle. Group by changes in the low seven bits then verify all 14. Four-bit candidates at relative bit 33 and 34 remain ambiguous. UT starts at bit 161 with 251 sixty-bit units in 85 groups. Each sequence starts at zero. The tail verifies seven low bits per group. Its high bit is unresolved.

The window audit above examines 38 nominal UT windows at 480 MS/s, widening ±100 to ±400 samples using the nearest accepted CFO. Peak, neighbor projection and refitted peak did not recover any of the 28 rejected windows. Ten positive controls passed the first two and nine eligible controls passed the third. The truncated final window was excluded from refitting. Reusing own parameters checks replay consistency only. Rejections do not prove losses or exclude other waveforms or offsets.

The archive command above compares counts, boundaries and groups from the listed StarlinkBeacon experiments on shared samples. Fixtures hold structure and digests only. Lean proves padding uniqueness and a 14-bit field bound. Rust tests corrupt directories, limits, nonzero tails, counts and group tables.
