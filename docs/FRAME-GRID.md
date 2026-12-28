# OFDM 帧格与区域字典 · OFDM frame atlas

[English](#english) · [首页 / Home](../README.md)

按 [Liu 等，附录 A、图 15–23](https://arxiv.org/html/2610.29387v2#A1) 在本机重新绘图。对两份固定宽带文件逐帧重算，图中每个非导频点来自均衡、移除位置参考后的 IQ。每帧只用重新编码的 H1 全部 228 个资源估计一个复增益。星座按区等距抽取至多 4000 个点，不用分区修正或纠错判决替换。监测台 O 页的 256 点用于演示译码器内部校正，和本页的处理阶段不同。

## 如何核对

- 两份 IQ 齐全且无启动参数时进入 L02。G 切换监测台与帧格，M 切换文件，左右键切帧，上下键选区。点击区域行定位到首点，Z 放大到 20 个时隙，D 在分区和幅度间切换。点选格子后按 [ 或 ] 逐个移动，读取 I、Q、区域序号、码字序号和码字内偏移。格图缩屏显示，逐点读取以索引为准。空格为每 1.5 秒一帧的浏览模式。
- 命令行 --grid --source 480 --frame 3 --region 5 打开第 3 条记录的第 5 区。参数从 1 开始。--atlas frames.html 写入新文件，可离线浏览全部帧的图表。--report iq-report.json 保存逐帧数值。--rebuild 从 IQ 重新构建索引。
- 监测台保留 26 个原有帧。帧格单列两条边界记录。L00 的 PSS 起点由下一帧和跟踪周期外推，早于文件起点约 17.56 个样点。SSS 和 300 个帧体时隙完整。U10 在文件末端，只保留 35 个完整帧体时隙，共 35140 个资源。其 PSS 独立捕获，采样尺度和频偏沿用上一帧。H2 声明区间可以超出实测范围，灰区无数据。第一项 MCS 66 声明 45 个码字，只有 6 个完整码字可校验，6 个均通过。
- 28 条记录共 193 个区域，实测非导频样点 8167540 个。帧体完整的 27 条中有一条 PSS 不全。只覆盖这两份录波已检出且双头通过的记录，不能据此保证每个弱信号都已检出。

## 读图

按 [论文第二节及表 I、II](https://arxiv.org/html/2610.29387v2#S2)，名义帧率 750 Hz。时隙 0 的 PSS 用于捕获和粗同步，时隙 1 的 SSS 用于信道估计。时隙 2 至 301 才是图中 300 列。每个常规 OFDM 时隙为 4.4 μs，包含循环前缀，保护间隔约 4.533 μs。循环前缀与保护间隔不占帧格。末两时隙保留实测分区，不假定固定同步图案。

| 区域<br>Region | 可验证的物理含义<br>Physical evidence | 不能据此断言<br>Limits |
| --- | --- | --- |
| 黑色导频 | 每时隙 k = −496…−489 和 488…495。接收机使用其中 8 根拟合公共相位及随频率变化的相位斜率 | 导频不属于分配载荷 |
| 白色中心空载波 | k = −2、−1、0、1，在模型中未加载 | 不代表实测功率必须为零 |
| 01 H1 | 两个终止卷积编码块，共 228 个 BPSK 资源。解出后续 MCS 5 数量，定位 H2 | 未确认全部前缀和保留位含义 |
| 02 M5 | 码字宽 2048，系统位 1024。目录经过 CRC24 核验。首记录含时间、卫星编号候选、地固位置、速度、时钟字段 | 目录 CRC 不验证整段业务内容，地面向量用途未定 |
| 03 H2 | 每个块含 32 位保留信息及 6 个终止输入，经 1/3 卷积编码占 114 资源。头部整体做 CRC8 | 20 位描述符是有证据的工作假设，无法排除所有其他布局 |
| 04 起的分配 | 按 H2 顺序，以每码字单独取整的宽度定位，显示调制、K/N、码字数及校验。K 为系统位数，N 为发送位数 | 码字通过只说明满足给定校验图。不能从 MCS 指定业务、收件人或应用数据 |
| REF? | H2 所有分配结束后的候选尾段。L 文件测试固定参考，U 文件测试周期 60 模板 | 有能量，不能归为无信号或确认业务用途 |

载波 k 从 −512 到 +511。排除 16 个导频和 4 个中心空载波后，每时隙有 1004 个非导频资源，编号 q = 0…1003。全帧坐标 r = 1004(s−2)+q，范围 [0,301200)。边界表列出首末点，两端都包含。JSON 的 stop 表示第一个不属于该段的资源。H1 位 5 和 H2 位 5 分别为 0、1，位 8…10 是块数候选 N，位 12…15 是分配条数候选 D。第 16 位起按低位在前读 8 位编号和 12 位码字数。末 8 位为 CRC。第八个编号位与其余零位的具体用途未确认。见[论文第四节](https://arxiv.org/html/2610.29387v2#S4)。

## 实例与来源区分

L02 按 H1 定位出 5 个 MCS 5 码字。H2 占 [10468,10924)。其后四段依次为 MCS 10 × 1、28 × 50、37 × 1、68 × 1。M10 按[论文表 III](https://arxiv.org/html/2610.29387v2#S6.SS6) 使用 8192 个 QPSK 符号传输 16384 个编码位，前面的 H2 使用 BPSK。第一个载荷点为 (12,884,+384)。预测尾段起点 r = 296995，即 (297,815,+315)，还剩 4205 个资源。与论文 R02 的边界一致。MCS 28、37 在文中只验证核心码，MCS 68 在文中未确定编码。软件的全块检验来自后续固定模型。U 文件高阶档位同样属于扩展，见 [模型依据](OFDM.md)。

L 按时间排序。按表 I、II、分配和调制进行的图形对照为 L00–06 对 R00–06，L07 对 R16，L08–14 对 R07–13，L15 对 R17，L16–17 对 R14–15。相同模式的帧可能不可区分，编号对照不充当独立身份认证。U 文件不套用 R 编号。

| 检验<br>Check | 结果<br>Result |
| --- | --- |
| L 文件 18 帧连续首段 BPSK 长度 | 按对应顺序全部符合论文表 I。不能把 H2 末端一律当作 BPSK 末端 |
| 式 16–17，距离尺度 0.01、0.02、0.04 | 精确相等分别为 9、16、15 帧。0.02 时 L07 预测比信号估计晚 2 个资源，L08 晚 1 个 |
| U 文件 9 个完整帧 | E067 周期检验的留出分数约 0.965–0.972，相位细化后全部与头部预测吻合。U10 不测尾段 |

[论文 IV-C](https://arxiv.org/html/2610.29387v2#S4.SS3) 的边界搜索从最后头部后开始，搜索时不输入预测终点。按本机 BPSK 头部正相位坐标，固定参考候选为 (1+i)/√2。可变候选为单位平均能量的四点及方形十六点星座，各取 0° 和 45°。比较各候选的等权对数似然，累计相对固定参考的差值，取前缀最大值。接收前端、相位约定和备选星座库影响结果。L02 的 0.01 估计为 299192，与论文该尺度结果不同，另外两档均为 296995。保留三档结果，不按头部反调估计。

U 文件用 StarlinkBeacon E025/E067 的已知符号模板。末 60 点选择相位并拟合复增益，前 60 点留出，要求相位一致、相对误差改善至少 0.80、比常值模板高至少 0.10。从更早的样点倒序累计符号符合度后取近邻相位细化。单凭相位无法解决整周期歧义，且模板来自同源研究。

## 逐点复查与验证

v10.json 固定索引含 v10.bin 的 SHA-256。二进制按同一源的 states 顺序存放，最后追加 edge。每条记录按 r 递增连续保存 grid.observed 对小端 float32 I、Q，无填零。L00 在二进制中位于末尾，在图册中排首位。JSON 的 atlas 以 GPS 字符串关联。只有原始 IQ 和索引散列都匹配才使用缓存。

Lean 证明扁平索引单射、每帧容量和减去共同基准时的比较等价。Rust 遍历全部 307200 个时频位置检查非导频正反映射，并与 E174 归档逐帧比较头部。上述验证未证明浮点接收机、时钟物理真值或任何未识别的业务含义。

### M10 与 H2 的独立星座检查

运行 `cargo test --release --locked --test archive m10_and_header_constellations -- --ignored`，需旧版 NPY。对消除参考相位、经 H1 增益归一化、尚未判决的复样点 z，计算能量加权相位矩 ρₖ = |Σ |z|² exp(ik arg z)| / Σ |z|²。L02、L06、L10、L14 中，M10 的码字数依次为 1、1、7、1。逐码字检验 ρ₂ < 0.05 和 ρ₄ > 0.85，同帧 H2 检验 ρ₂ > 0.95。阈值为本录播回归条件。相位矩不能证明星座标号、编码唯一性或其他录播的调制。

## English

### Checking M10 against H2

The test command above requires the Legacy NPY. It measures the energy-weighted phase moments ρₖ = |Σ |z|² exp(ik arg z)| / Σ |z|² on reference-removed, H1-normalized samples before slicing. L02, L06, L10 and L14 contain 1, 1, 7 and 1 M10 words. Each must satisfy ρ₂ < 0.05 and ρ₄ > 0.85 while the corresponding H2 has ρ₂ > 0.95. These are recording-specific regression bounds. They establish neither labeling nor unique coding nor the modulation in other captures.

### Reading the atlas

The grid follows Liu et al., Appendix A, Figures 15–23, linked above. Equalized, reference-removed I/Q is scaled by a single complex gain fitted to all 228 re-encoded H1 resources. Region plots select up to 4000 evenly spaced observations with no replacement by slicer decisions. The 256 points in monitor view O are at a different correction stage.

With both captures and no arguments the app opens L02. G switches views, M switches inputs, left/right select frames and up/down select regions. Select a row to focus its first point. Z magnifies 20 slots, D toggles magnitude, and [ or ] steps through resources after selecting a cell. Use indices for precise I/Q, region, word and offset. Space advances frames every 1.5 s. The CLI example above uses one-based frame and region numbers. Use new paths for HTML and JSON exports. Rebuilding decodes the original samples.

The monitor has 26 tracked frames. L00 extrapolates PSS about 17.56 samples before the file but has SSS and the entire body. U10 acquired PSS independently, inherited scale and CFO and retains only 35 complete slots (35,140 resources). Gray cells are unobserved. Only six of 45 declared MCS 66 words are complete and all six pass. Across 28 atlas entries there are 193 regions and 8,167,540 non-pilot observations. Of 27 complete bodies, one lacks full PSS. The search need not detect all weak frames.

### Coordinates and evidence

Nominal cadence is 750 Hz. Slots 0 and 1 provide acquisition and channel estimation. The 300 columns are slots 2…301. Each ordinary slot takes 4.4 µs including the cyclic prefix. The guard is about 4.533 µs. Neither prefix nor guard occupies grid cells. Terminal slots retain the observed partition. For k from −512 to 511 exclude pilots −496…−489 and 488…495 plus nulls −2…1. Eight pilots support phase and slope tracking. Nulls can have measured power. For q from 0 to 1003, r = 1004(s−2)+q. Displayed endpoints are inclusive and JSON stop is exclusive.

H1 has two terminated convolutional blocks. M5 uses K/N = 1024/2048. Directory CRC24 and candidate timing, ID, ECEF position and velocity do not authenticate service content. H2 blocks each map 32 bits plus six tail inputs to 114 BPSK resources. Header CRC8 applies to the full header. Bit 5 distinguishes H1/H2. Bits 8…10 and 12…15 give candidate block and entry counts. From bit 16, read 8-bit index and 12-bit count LSB first. The final eight bits are CRC. The layout remains conditional. Round widths per word. A passed check identifies neither service nor recipient. REF? tests a fixed suffix in L and a period-60 template in U.

L02 has five M5 words and H2 at [10468,10924). Next are 10 × 1, 28 × 50, 37 × 1 and 68 × 1. M10 begins at (12,884,+384). Its 8192 QPSK symbols carry 16384 coded bits, unlike the BPSK header. See [Liu, Table III](https://arxiv.org/html/2610.29387v2#S6.SS6). The tail begins at r = 296995 or (297,815,+315), leaving 4205 positions. Liu verified cores only for 28/37 and did not determine 68. Full checks and U higher orders rely on later models. The L-to-R mapping above is a pattern comparison, not an identity guarantee. U has no R labels.

All 18 leading BPSK runs match Table I under this mapping. For the independent suffix search after H2, compare a fixed (1+i)/√2 symbol against four- and sixteen-point alphabets at 0° and 45° using cumulative equal-weight log likelihood differences. Scales 0.01/0.02/0.04 match 9/16/15 endpoints. At 0.02, L07 and L08 predictions are late by two and one positions. L02 at 0.01 gives 299192, unlike the paper. The other two give 296995. No scaling was tuned to match the header. In U the last 60 points fit phase and gain, and the preceding 60 are held out. Require phase agreement, improvement ≥0.80 and ≥0.10 over constant. Held-out scores are about 0.965–0.972 on nine bodies. Phase alone cannot resolve whole periods.

The v10 JSON records the binary digest. The binary stores little-endian f32 I/Q pairs in r order, states then edge, without padding. L00 is last in storage and first on screen. Match using GPS strings. Rust tests cover 307200 positions and E174 headers. Lean checks index injectivity, capacity and score ordering under common subtraction. Neither validates physical time or service semantics.
