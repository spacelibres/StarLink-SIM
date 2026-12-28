# 版本记录 · Changelog

## 0.1.19

广播详情分列原始字节、候选周期、下一候选时隙和倒计时边界。图册逐帧比较周期，单列零字与重载，加入 31 条独立归档记录。JSON 增加 period_candidate。新增两条条件算术证明。

Separate the raw byte, candidate period, next slot and countdown boundary. Compare periods in the atlas with inactive and reload rows marked separately and 31 archive records shown independently. Add period_candidate to JSON and two conditional arithmetic proofs.

## 0.1.18

按预计时间列出波束分配候选，显示相邻字节的十进制和十六进制值、参考网格、目标帧及后续实收值。按 D 查看原始位图。图册和 JSON 新增逐帧时间表。

List candidate slots by delay, with decimal and hexadecimal byte values, reference grid, target counters and observed bytes. Press D for raw bits. Export the same schedule in the frame atlas and JSON.

## 0.1.17

在单源和八视图回放中，点击广播详情的区域候选或按 B，展开未来波束分配候选。逐位显示原始值、候选帧号和参考向量比较。界面、图册及文档统一按字段、分组和校验结果描述。

Click the region in Broadcast or press B in single-source or eight-view replay. Inspect the raw bitmap, candidate frame counters and reference comparisons. The interface, atlas and notes focus on fields, grouping and checks.

## 0.1.16

新增三平台发布包构建和官网入口。v10 索引保存 Code 5 参考向量后的原始字节、计时字和 14 个半字节。图册逐帧核对同时间轴的后续记录。两份录播均无小区切换真值。

Build desktop packages for three platforms and link the project site. The v10 index records the byte after the Code 5 reference vector, the timing word and 14 nibbles. The atlas links later observations on the same timeline. Neither capture supplies cell handover ground truth.

## 0.1.15

使用官方 VI 的 Aurora Jump 深色方案，新增 23 个桌面语言选项和 F2 菜单，分开排版从右向左的文字与数值单位。补齐中英文研究文档、界面实截图和 HTML 报告英文说明。

Use the official Aurora Jump dark theme, add a 23-locale desktop catalog and F2 picker, separate RTL shaping from numerical units, and publish bilingual documentation and annotated screen captures. The HTML exports now include English guidance.

## 0.1.14

星盾 S 波段桌面回放。按 UTC 在原始文件中查找记录，共用离线扫描解析器，显示 12 分钟瀑布图、单条功率谱和全带峰值。支持逐条、日期跳转、循环、倍速、三语及全屏。增加时间和频率的 Mathlib 证明、全量比对及交互测试。

Added UTC-indexed S-band desktop replay with a 12-minute waterfall, spectra, full-band peaks, stepping, dates, looping, speed, three initial locales and fullscreen. Added timing and frequency proofs, full comparison and interaction tests.

## 0.1.13

加入独立的 S 波段频谱复算工具。按每条记录的实际时标核对覆盖范围，统计相对峰值、同谱多峰和连续频率斜率。输出逐日交互瀑布图与 CSV。原始档案和本地结果不进入源码仓库。

Added the offline S-band analysis example, using record times to measure coverage, relative peaks, multiple peaks and drift. It exports day views and CSV locally.

## 0.1.12

加入只读 Ku CSV 录播入口，逐样本核对 complex64 回放并从头解调。增加 M28 完整子段的同位置字节对照，分开报告序号列、其余头部和头后范围。索引升级至 v9，启用 JSON 浮点精确回读，防止重放改变几何计算末位。

Added a read-only Ku CSV path, sample-level complex64 checks, reprocessing and aligned M28 column comparisons. Index v9 enables precise float round trips for geometry.

## 0.1.11

M28 分开显示首尾片、完整子段和跨帧接续。增加不依赖预期长度的逐字节扫头、描述符逐位复读、跨帧候选对照及 Qin 变长复验。索引升级至 v8。

Separated M28 edge fragments, complete segments and joins. Added length-blind header scanning, bitwise descriptor checks, cross-frame candidates and Qin variable lengths. Index v8.

## 0.1.10

集成 M28 逐子段双字段分类、双侧头预测、广播共享值对照、字节收支和 Qin 独立档案核验。增加离线历史对照导入与三语分析页。索引升级至 v7。

Added independent M28 grouping, two-sided header prediction, broadcast comparisons, byte accounting, archival imports and trilingual views. Index v7.

## 0.1.9

新增 M28 子段头一致性、跨帧分片和分组键检查。广播候选标签只汇总格式与数量。缓存升级为 v6。

Checked M28 header agreement, fragment links and grouping keys. Broadcast candidates retain format and counts. Cache v6.

## 0.1.8

新增逐帧广播参考点的 H3 中心检验、M28 同帧对照、几何多普勒及短弧灵敏度分析。区分预测值和同步频偏。

Added H3 reference-center checks, M28 comparison, normalized geometric Doppler and short-arc sensitivity. Separated synchronization CFO from predictions.

## 0.1.7

逐帧读取广播目录、嵌套条目、重复帧计数、两种单元布局和零填充。提供未归类位段与同源归档对照，索引升级为 v5。

Added broadcast directories, entries, repeated counts, two unit formats, padding and unmapped spans. Compared with shared-source records. Index v5.

## 0.1.6

新增系统字节视图、CRC24 目录与分层记录边界核验。补充相位对照、极性检查和旧档案逐记录比对。索引升级为 v4。

Added systematic byte views, CRC24 directories, nested boundaries, phase and polarity controls and archived comparisons. Index v4.

## 0.1.5

新增按 Liu 附录 A 组织的逐帧资源图、星座和边界表，保留全帧实测 IQ 与两条边界记录。增加三尺度帧尾搜索、60 资源周期对照和区域解释。

Added the Liu Appendix A grid, per-region scatter and bounds, measured I/Q, two edge cases, three-scale suffix search and a 60-resource comparison.

## 0.1.4

新增双录波八路错时回放、H2 分配详情、逐码字 FEC 与时钟残差。修正 480 MS/s 采样时钟跟踪，加入 E174 和 E311 归档核对、三条 Mathlib 定理。

Added eight time-offset views, H2 allocations, FEC and clock residuals. Corrected 480 MS/s sampling-clock tracking, compared E174/E311 and added three Mathlib theorems.

## 0.1.3

增加原始 IQ 回放报告、三平台构建流程、版本与交互测试。补充正交变换能量和高度筛选的形式证明、数据来源与本地发行说明。

Added IQ reports, three-platform build workflows, version and interaction tests, conditional energy and height proofs, provenance and local packaging notes.

## 0.1.2

原生 Rust 三语桌面监测台。按视频时间轴重绘八路仿真、频谱、历史和轮显详情，支持两份独立 IQ 的帧步进、拖动与峰值保持。加入经过 SHA-256 验证的索引快读。

Added the Rust desktop monitor in three languages, eight modeled channels, history, rotation, IQ stepping, seek, peak hold and SHA-256-verified index loading.

## 0.1.1

首个通过验证的里程碑。固定 LeoSOP 依赖，验证两组 IQ、广播状态、复数频谱和 WGS84 波束候选。加入 Lean 4.7.0 与 Mathlib 证明。

Pinned LeoSOP and checked two IQ inputs, broadcast state, complex spectra and WGS84 beam candidates. Added Lean 4.7.0 and Mathlib proofs.
