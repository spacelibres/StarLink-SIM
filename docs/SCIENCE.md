# 录波、仿真与验证范围 · Data, display and validation

[English](#english) · [首页 / Home](../README.md)

八路复用和 OFDM 的实测结果见 [OFDM 核验](OFDM.md)。下述视频场景使用 --video 单独打开。

## 参考画面

输入是 1920×1080、30 fps 的屏摄视频，长度约 31.868 秒，SHA-256 为 `45d636359e62a2a7a97c91755b2c3442f1ce5f36f9924bb8c21b607e8684af21`。检查分布在全片的画面、切换前后的密集抽帧以及每半秒的通道标题。视频只提供一个监测窗口的可见行为。界面直接由 Rust 绘制，不嵌入屏摄画面。校正透视、眩光和裁边，增加 VI 图标、回放、模式、语言及进度控件。未进行像素一致性验收，也没有原程序隐藏菜单或硬件连接协议。

| 视频时间<br>Video time | 复建状态<br>Display model |
| --- | --- |
| 0–9.7 s | CH 05 / 08 活跃，其他通道显示历史或未接收 |
| 9.7–11.25 s | 仅历史记录，峰值曲线有短暂保留 |
| 11.25–26.5 s | CH 01 / 03 / 06 活跃。15.4 s 可对照 CH 06 的 GPS 1347023225.798765512 与 ECEF |
| 26.5 s 至结尾 | 新记录停止，轮显灰色历史 |

时间界线是根据屏摄画面估计的。仿真以 353.8 + 250k MHz、k = 0…7 标出八路**中频**，不代表实际射频调谐值。频谱、60 秒历史、活跃门限、收帧年龄和本路计数来自显示模型。底栏按视频可辨认的计数快照分段插值，漏读、拒收沿用画面零值，SEQ 用总计数近似。它们不进入 IQ 报告。仿真将同一批已验证的星历、星座点按通道复用并循环取帧，GPS 允许跳变。US 和 UA 为对应两组坐标的显示标签，无通用地理定位或覆盖归属推断。

## 数据与代码

| 来源<br>Source | 原始格式<br>Original format | 本机结果<br>Local result |
| --- | --- | --- |
| [misaka666 v2.0.0](https://github.com/misaka666/Starlink-Downlink-Analysis/blob/main/data/metadata.json) 与 UT Qin exemplar250-257.bin 的散列一致 | 50,000,000 字节，小端交错 CI16，250 MS/s，50 ms | 37 个预设搜索窗，9 帧通过，28 窗未通过相关阈值。31848，首帧 GPS 1421546979.258466222 |
| [旧录波来源清单](https://github.com/spacelibres/StarlinkDownlinkAnalysis/blob/main/provenance/legacy_research_import.json) 中的本机 NPY | 92,161,568 字节，小端 complex64，480 MS/s，约 24 ms | 自适应跟踪 17 帧通过。2472，首帧 GPS 1347023225.778764909 |
| [LeoSOP 31 帧](https://github.com/spacelibres/LeoSOP/blob/37bfbbc11492e9ceb4a20bc0c968c513b244c67b/data/code5/real_frames_2025-02-23.json) | 两个频段的已解码记录 | Rust 回归测试复核 31 帧、110 码字。没有并入上面两条 IQ 时间轴 |

原始 SHA-256 分别为 `c69e82022d45173cdcaf1a5fdc8a2b864e2d61e85ae819af54b16002044adae3` 和 `a218fc9d307b7c0f3acb8263529ab5a690618119604adbcc4847ea87e6272abf`。源码固定 [LeoSOP 0.1.103](https://github.com/spacelibres/LeoSOP/tree/37bfbbc11492e9ceb4a20bc0c968c513b244c67b/src/receiver) Rust 接收机版本。参考 [StarlinkDownlinkAnalysis 证据表](https://github.com/spacelibres/StarlinkDownlinkAnalysis/blob/main/docs/DECODE_MAP.md) 的控制记录边界和 [misaka666 的 PDU 研究](https://github.com/misaka666/Starlink-Downlink-Analysis)。离线处理广播状态及物理层纠错。未实现通用接收机，未验证未知录波。

250 MS/s 以 480 MHz 处理网格上的 240000 + 640001.6k 为中心，搜索半径 100，粗频偏约 −171.1 kHz，相关阈值 0.34、精搜 0.55。480 MS/s 跟踪采用已知起点 639992 和初始频偏约 45.17 kHz。频偏包含本振和传播效应。两者均校验 H1/H2、MCS-5 码字和目录，再解析状态。散点取均衡后的首个 MCS-5 码字前 256 个复数值。波束候选在 135、156、163 字节三种布局中检验地心半径与 WGS84 椭球高，只有唯一满足 6350–6390 km 且绝对高度小于 100 m 的向量才显示。该筛选提供几何合理性，不能证明字段语义。候选分别约为 (30.281491, −97.623993) 与 (50.292173, 35.857573)。

## 频谱与时间

IQ 模式以 N = 2048 的不重叠矩形窗执行复 FFT，零频居中，横轴为相对基带 MHz。频点功率为 |X[k]|²/(N·R)²，显示 10 log₁₀，数值下限 −200 dB，图轴裁至 [−120, 0]。总功率先在线性域求和。CI16 的 R = 32768，NPY 的 R = 1，后者缺乏 ADC 标定，不能读作 dBFS 或 dBm。分别产生 6103、5625 个完整分析窗，舍弃末尾不足一窗的样点。峰值取当前及此前最多 63 个窗。行历史使用截至 PSS 所在窗口的约 1 ms 数据。IQ 模式 1 ms/s 表示一秒墙钟经过一毫秒录波。PSS 样点时刻、GPS 广播状态时刻和仿真秒相互独立。未通过的候选窗口不等于丢帧数。

## 论文依据与边界

- Humphreys 等，[Signal Structure of the Starlink Ku-Band Downlink](https://radionavlab.ae.utexas.edu/wp-content/uploads/starlink_structure.pdf)。用于理解八路 Ku 信道和 OFDM 栅格。视频 2048 点显示 FFT 与协议 1024 点有效子载波栅格分开。
- Qin 等，[Timing Properties of the Starlink Ku-Band Downlink](https://arxiv.org/abs/2501.05302)。用于区分帧节拍、分配周期和独立时钟。显示的纳秒位数不表示绝对时标精度。
- Wenkai Qin、Mark L. Psiaki、John R. Bowman、Todd E. Humphreys，[Pilots and other predictable elements of the Starlink Ku-band downlink](https://www.nature.com/articles/s44459-026-00075-6)，npj Wireless Technology 2, 69 (2026)。[UT 补充材料](https://rnl-data.ae.utexas.edu/datastore/supplementaryMaterial/qin-starlink-pilots/) · [Zenodo](https://doi.org/10.5281/zenodo.21404931)。本机保留未修改 IQ，生成频谱和状态索引。数据许可见 Qin-LICENSE.txt。
- [Unveiling Starlink for PNT](https://people.engineering.osu.edu/media/document/2025-02-07/kassas_unveiling_starlink_for_pnt.pdf) 用于核对信道和定位模型边界。另检查 [StarLoc](https://github.com/GiddaZhang/Starloc) 和 [StarAngle](https://github.com/raghavrathi10/StarAngle) 的数据用途，未将其他设备与观测期的数据混为同一次采集。检索有范围限制，未穷尽全球论文库和所有 GitHub 项目。

## 数学与软件验证

Lean 4.7.0，Mathlib 固定到 [a45ae63](https://github.com/leanprover-community/mathlib4/tree/a45ae63747140c1b2cbad9d46f518015c047047a)。Downlink.lean 含 35 条定理或引理，涵盖单位复旋转、FFT 蝶形、给定列正交条件下的能量恒等式、条件频谱归一化、频率间隔、八路边界、采样时标、时长、峰值上界、高度门限、资源区间、时钟单位换算和频带功率求和。另证资源编号单射、帧格容量和减去共同基准不改变评分次序，并核对时隙索引唯一性和边界、记录算术与 S 波段时频边界。未证明具体 FFT 实现的正交性、浮点舍入、接收机实现或广播内容真值。Rust 另测复单音、Parseval、原始录波、归档记录、时间轴、交互和版本。未验证实时接收能力或定位精度。

VI 图标采用 [spacelibres/vi 原始 SVG](https://github.com/spacelibres/vi/blob/b9d766e3eb4dd8cef87d97f5792703ecab24a2b2/01-logos/icon-primary.svg)，Git blob e302e88cbe6e043b7bc0f1d7a369cebd645c1199。Aurora Jump 深色轨道与星球色。深色屏幕与通道色按参考界面适配。

## English

### What the monitor represents

See [OFDM](OFDM.md) for the sample-based views. The separate `--video` mode reconstructs visible behavior from a 1920×1080, 30 fps screen recording lasting about 31.868 s. The first section gives its digest. The Rust UI redraws the scene from selected frames and channel headings inspected at half-second intervals, with added navigation and the official VI mark. We did not verify pixel identity, hidden menus or hardware communication.

The transition times are approximate. Channels 05 and 08 are active until 9.7 s. Only history remains until 11.25 s. Channels 01, 03 and 06 run until 26.5 s, followed by history. The CH 06 display at 15.4 s is a comparison point. Channel labels are IF values of 353.8 + 250k MHz for k = 0…7. The spectrum, 60 s history, gates, ages and counts are modeled. Bottom counters interpolate visible snapshots, missed and rejected counts remain zero and SEQ approximates the total. This mode reuses available ephemerides and constellation samples across channels, so GPS can jump. US and UA label two matching coordinate pairs only. The display model is excluded from IQ reports.

### Input and estimator audit

The source table and the two SHA-256 digests above are in UT, Legacy order. UT has 50,000,000 bytes of little-endian interleaved signed 16-bit I/Q at 250 MS/s (50 ms), matching Qin exemplar250-257.bin. Nine of 37 search windows passed, beginning at GPS 1421546979.258466222, candidate ID 31848. The archived 92,161,568-byte little-endian complex64 NPY at 480 MS/s spans about 24 ms. Tracking yielded 17 frames, first GPS 1347023225.778764909, candidate ID 2472. The separate LeoSOP regression corpus has 31 frames and 110 words. It adds no IQ time to either source. The linked receiver revision and metadata identify the exact inputs. These results do not establish operation on arbitrary files.

UT acquisition uses a 480 MHz processing grid, center 240000 + 640001.6k, radius 100, initial offset about −171.1 kHz and thresholds 0.34 and 0.55. Legacy starts at 639992 and about +45.17 kHz. CFO includes oscillator and propagation terms. Both paths check the two headers, MCS 5 words and directory before reading state. Control scatter uses the first 256 equalized samples of word one. Among 135, 156 and 163-byte layouts, only a unique vector at radius 6350–6390 km and absolute WGS84 height below 100 m qualifies. The two coordinate pairs above satisfy this geometry. Their service meaning remains unknown.

### Spectrum, time and limits

For the centered complex FFT, N = 2048, disjoint rectangular windows give 6103 and 5625 complete spectra. Drop the partial tail. Power per bin is |X[k]|²/(NR)². Sum in linear units before conversion to 10 log₁₀, with a −200 dB floor and plot range [−120,0]. R is 32768 for CI16 and 1 for NPY. The latter lacks ADC calibration. Peak hold spans up to 64 windows. Row histories end at the PSS window and cover about 1 ms. One ms/s advances one recording millisecond per wall second. Sample time, broadcast GPS and modeled seconds are separate. Failed acquisition windows are not a frame-loss count.

The references above separate the 2048-point display FFT from the 1024-carrier protocol grid, distinguish clocks and frame periods, and document the UT supplement and its terms. GPS digits do not imply absolute timing accuracy. Literature and code coverage is selective. The VI icon matches the linked original and uses Aurora Jump dark colors.

Lean 4.7.0 and Mathlib at the pinned revision check **35 theorems or lemmas** in `formal/Downlink.lean`. These include conditional energy identities, index and range bounds, timing units, power sums, slot uniqueness and bounds, record arithmetic and S-band interval and channel identities. The assumptions do not prove the FFT implementation, floating-point accuracy, receiver correctness, actual broadcast semantics, real-time operation or positioning accuracy. Rust tests exercise tones, Parseval consistency, fixed captures, archives, interaction, timing and version history.
