<img src="assets/icon-primary.svg" width="84" alt="spacelibre">

# StarLink-SIM

**v0.1.19** · Rust 2024 · [官网 / Website](https://spacelibres.github.io/StarLink-SIM/) · [下载 / Releases](https://github.com/spacelibres/StarLink-SIM/releases/latest) · [中文](#zh) · [English](#en) · [研究文档 / Research](#research) · [版本记录 / Changelog](CHANGELOG.md)

离线查看 Ku 波段录播中的 OFDM 资源、星座和校验结果，或按 UTC 回放 S 波段功率谱。所有分析在本机运行。

Inspect Ku-band OFDM resources, constellations and checks offline, or replay S-band power spectra on a UTC timeline. Processing stays on the local machine.

![U03 帧格与实测星座 / U03 resource grid and measured constellation](docs/images/grid.png)

*图 1 · 250 MS/s 录播 U03，第 04 区为 MCS 66。右侧抽取 4000 个实测点。 / Fig. 1 · UT 250 MS/s, U03, region 04. The plot samples 4000 measured points from the MCS 66 allocation.*

<a id="zh"></a>

## 中文

在 [Releases](https://github.com/spacelibres/StarLink-SIM/releases) 选择对应的系统包，核对 SHA256SUMS 后解压。Windows 运行 `starlink-sim.exe`，Linux 和 Apple Silicon Mac 在解压目录运行 `./starlink-sim`。程序未做平台签名或公证。下载包不含录播。要检查 Code 5 时隙，载入 Ku 数据后按 G，选择第 02 区，按 B 再按 Page Down。详见[字段与交叉检查](docs/BROADCAST.md#slots)。

### 从一个可以复现的例子开始

新克隆不含录播。安装支持 2024 版的 Rust 稳定工具链和系统图形驱动。首次构建需访问 crates.io 和 GitHub。以下命令不要求已有 IQ 文件。演示模式中的频谱、历史和计数来自显示模型，缺少观测的字段留空。程序不采集实时 SDR 数据。

```sh
git clone https://github.com/spacelibres/StarLink-SIM.git
cd StarLink-SIM
cargo build --release --locked
cargo run --release --locked -- --video --lang zh-CN --time 15.4 --paused
```

![演示模式，未加载 IQ / Display model without IQ](docs/images/demo.png)

*图 2 · 未加载 IQ 的演示窗口。图中的计数不能用于推断接收性能。 / Fig. 2 · Demonstration without IQ. These counters cannot measure reception performance.*

### 选择输入

- **Ku 单源**。按下方[输入清单](#inputs)取得模型和公开的 250 MS/s 文件，再运行帧格示例。首次重建按固定 SHA-256 检查输入，在本机生成 v10 索引。只加载一份录播也可用，另一来源不会产生实测数据。
- **Ku 双源**。另需散列匹配的旧版 `data/Starlink_Downlink_IQ.npy`。两份文件都在默认目录且无参数时打开 L02。监测台有 26 个跟踪帧，图册另列两条边界记录。八个窗口交替复用两份异步录播，偏移为各自时长的 0、¼、½、¾。不能把它们当作八路同步测量。
- **S 波段**。使用 Scott Tilley 2025 年 10 月的 18,405 个 BIN，按每条 UTC 和积分时长索引，读取 1,104,286 条完整谱。末文件保留 46 条，忽略 17,088 个不完整字节。原始文件是功率谱，缺少复数相位，无法从中恢复 Ku 复数帧或 M28 字段。见[回放说明](docs/SBAND.md)。

### 操作

| 视图 | 操作 |
| --- | --- |
| 通用 | F2 选择语言，L 循环切换，F11 全屏，Esc 退出菜单或全屏 |
| 监测台 | M 切换可用来源与模式，G 进入帧格，O 切换广播与分配，B 展开未来波束分配候选，D 切换原始位图，空格播放或暂停，S 变速，P 峰值保持，1–8 锁定，R 轮播 |
| 帧格 | M 换来源，← → 换帧，↑ ↓ 选区，点击格子后用 [ 和 ] 逐点移动，D 切换幅度，Z 放大，空格每 1.5 秒切一帧 |
| 记录 | 选 02 广播区或分配区后按 B，Page Up / Page Down 翻页，V 查看参考多普勒 |
| S 波段 | T 输入 UTC，Enter 确认。点击日期、进度条或瀑布图定位，← → 逐条，S 变速，R 循环，Z 切换频宽 |

`--time` 在演示模式中为秒，在 IQ 模式中为毫秒。帧和区域参数从 1 开始，L 编号从 00 开始。旧版 L02 中 H2 使用 BPSK，紧随的 M10 使用 QPSK，每码字 8192 个资源，对应 16384 个编码位。M28 的 C、T 按文件内字段首次出现的顺序分组。见[帧格](docs/FRAME-GRID.md)和 [M28](docs/M28.md)。

<a id="en"></a>

## English

Choose a platform archive from [Releases](https://github.com/spacelibres/StarLink-SIM/releases), verify SHA256SUMS and extract. Run `starlink-sim.exe` on Windows or `./starlink-sim` from the extracted directory on Linux or Apple Silicon Macs. Packages have no publisher signature or notarization. Supply recordings separately. To inspect Code 5 slots with Ku data, press G, select region 02, press B then Page Down. See the [field checks](docs/BROADCAST.md#slot-checks).

### First run

Clone and build with the commands above using stable Rust with edition 2024 support. The first build fetches crates and the pinned Git dependency. For an English demo use `cargo run --release --locked -- --video --lang en --time 15.4 --paused`. No captures ship here. The demo models power, history and counters. Missing observations stay blank. The app does not connect to an SDR.

### Choosing data

- **One Ku capture.** Fetch the models and UT file below. Rebuilding validates the input hashes and creates local v10 indices. A second capture is optional.
- **Two Ku captures.** Supply the pinned Legacy NPY as well. With both captures and no arguments the app opens L02. The monitor has 26 tracked frames. The atlas adds two edge entries. Eight views alternate the two asynchronous sources, with offsets of 0, ¼, ½ and ¾ of each duration. They do not constitute eight simultaneous measurements.
- **S band.** The October 2025 Scott Tilley archive has 18,405 files and 1,104,286 complete spectra. Replay uses each UTC start and integration duration. Forty-six records survive in the last file. The remaining 17,088 bytes are incomplete. Power alone cannot recover complex phase, Ku frames or M28 fields. See the [S-band guide](docs/SBAND.md).

![单源监测台 / Single-source IQ monitor](docs/images/utc.png)

*图 3 · UT 单源，文件内时刻 14 ms。 / Fig. 3 · Single UT capture at 14 ms of file time.*

![未来波束分配候选 / Future beam allocation candidates](docs/images/beam.png)

*图 3b · 在广播详情点击区域候选或按 B，查看 U03 的原始字节 107、候选周期 53 帧、下一候选帧（+5.33 ms）和倒计时边界（+60 ms）。 / Fig. 3b · Click the region in Broadcast or press B to see U03 byte 107, candidate period of 53 frames, next slot at +5.33 ms and countdown boundary at +60 ms.*

### Controls

| View | Action |
| --- | --- |
| All | F2 selects a locale, L cycles, F11 toggles fullscreen, Esc closes the picker or fullscreen |
| Monitor | M cycles available modes, G opens the grid, O toggles broadcast and allocations, B shows future beam allocation candidates, D toggles raw bits, Space toggles playback, S changes speed, P holds peaks, 1–8 pin views and R resumes rotation |
| Grid | M switches captures. Left/right select frames, up/down select regions. Click a cell and step with [ and ]. D switches magnitude, Z zooms, Space advances every 1.5 seconds |
| Records | Select region 02 or an allocation. B shows bytes. Page Up and Page Down navigate. V shows reference Doppler |
| S band | T accepts UTC, Enter confirms. Select a day, timeline or waterfall position. Left/right step, S changes speed, R loops, Z changes span |

`--time` uses demo seconds or IQ milliseconds. CLI frames and regions are one-based. Legacy labels start at L00. In L02 the BPSK H2 header precedes QPSK M10, with 8192 resources for 16384 coded bits per word. M28 groups C and T are local to a file. See the [grid](docs/FRAME-GRID.md#english) and [M28](docs/M28.md#english).

<a id="inputs"></a>

## 输入与复现 / Inputs and reproduction

以下下载命令只获取公开的模型与 UT 录播，建议在新克隆中运行。Windows PowerShell 可用 `curl.exe`。旧版 480 MS/s 文件不随仓库提供。文件名、校验值及检验范围见[数据来源](docs/SCIENCE.md)。

Run these downloads in a fresh checkout. They fetch the public models and UT capture only. Use `curl.exe` in Windows PowerShell. Supply the archived 480 MS/s file separately if available. Check [provenance and digests](docs/SCIENCE.md#english).

```sh
curl -fL --create-dirs -o data/ar4ja_observed_mcs.json https://raw.githubusercontent.com/yyisahandsomeboy/starlink_phy/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models/ar4ja_observed_mcs.json
curl -fL --create-dirs -o data/ar4ja_effective_rows.json https://raw.githubusercontent.com/yyisahandsomeboy/starlink_phy/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models/ar4ja_effective_rows.json
curl -fL --create-dirs -o data/Starlink_Downlink_IQ_250MSps.bin https://github.com/misaka666/Starlink-Downlink-Analysis/releases/download/v2.0.0/Starlink_Downlink_IQ_250MSps.bin
cargo run --release --locked -- --data data --rebuild
cargo run --release --locked -- --grid --source 250 --frame 3 --region 4 --lang zh-CN
cargo run --release --locked -- --source 250 --time 14 --lang zh-CN --paused
cargo run --release --locked -- --atlas frames.html --report iq-report.json
```

HTML 和 JSON 均须指定新文件名。以下示例分别需要旧版录播、已验证的 CSV/NPY 工程或 S 波段档案。替换尖括号中的本地路径。

Use new output paths for HTML and JSON. The examples below require the Legacy file, a verified CSV/NPY project or the S-band archive, respectively. Replace paths in angle brackets.

```sh
cargo run --release --locked -- --records --source 480 --frame 7 --region 5 --page 5
cargo run --release --locked -- --beacon-project "<project>" --source 480 --frame 3 --region 5
cargo run --release --locked -- --starshield "<starshield_sband>" --utc 2025-10-12T00:27:15.526Z
```

## 语言 / Languages

![语言选择器 / Language picker](docs/images/locale.png)

简体中文 `zh-CN` · English `en` · Español `es` · 繁體中文 `zh-TW` · 日本語 `ja` · 한국어 `ko` · Português `pt` · Français `fr` · Deutsch `de` · Italiano `it` · Русский `ru` · العربية `ar` · हिन्दी `hi` · Bahasa Indonesia `id` · Tiếng Việt `vi` · ไทย `th` · Türkçe `tr` · Nederlands `nl` · Polski `pl` · فارسی `fa` · Українська `uk` · עברית `he` · Bahasa Melayu `ms`

桌面端提供 23 个区域语言选项，简体与繁体分列。F2 直接选择，或用 `--lang` 指定。沿用 [VI 语言表](https://github.com/spacelibres/vi/blob/b9d766e3eb4dd8cef87d97f5792703ecab24a2b2/i18n.js) 的 22 项并增加马来语。专业缩写、单位和部分公式通用。技术说明有精简，未逐语种完成母语审校。科学坐标与表格保持原方向。HTML 导出为中英对照说明，命令行和 JSON 字段使用固定标识符。

The desktop offers 23 locale choices, including both Chinese scripts. Choose with F2 or `--lang`. We use the 22 VI locales plus Malay. Technical abbreviations, units and some equations are shared. Some labels use condensed notation. Native-speaker review is incomplete. Scientific axes and table order stay fixed. HTML reports include Chinese and English guidance. CLI switches and JSON identifiers remain stable.

字体依赖操作系统。Linux 建议安装 Liberation Sans、DejaVu Sans Mono 和 Noto 的 CJK、阿拉伯文、希伯来文、天城文和泰文字体。缺少字形时请检查 [字体路径](src/paint.rs)。/ Font coverage depends on system fonts. On Linux install Liberation Sans, DejaVu Sans Mono and Noto for CJK, Arabic, Hebrew, Devanagari and Thai. See the [font paths](src/paint.rs).

<a id="research"></a>

## 研究文档 / Research

| 中文 | English |
| --- | --- |
| [来源、频谱与验证范围](docs/SCIENCE.md) | [Provenance, spectrum and validation](docs/SCIENCE.md#english) |
| [双源与八路回放](docs/OFDM.md) | [Two captures and eight views](docs/OFDM.md#english) |
| [帧格与区域](docs/FRAME-GRID.md) | [Grid and region dictionary](docs/FRAME-GRID.md#english) |
| [广播目录和未归类位段](docs/BROADCAST.md) | [Broadcast records and unmapped bits](docs/BROADCAST.md#english) |
| [字节边界](docs/BYTE-LAYOUT.md) | [Byte accounting](docs/BYTE-LAYOUT.md#english) |
| [M28 分片与证据限制](docs/M28.md) | [M28 fragments and limits](docs/M28.md#english) |
| [多普勒与几何假设](docs/DOPPLER.md) | [Doppler and reference geometry](docs/DOPPLER.md#english) |
| [S 波段回放](docs/SBAND.md) | [S-band replay](docs/SBAND.md#english) |
| [第三方来源及许可](docs/NOTICES.md) | [Third-party notices](docs/NOTICES.md#english) |

## 验证 / Verification

```sh
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --release --locked
cargo test --release --locked --example sband
cargo test --release --locked --test release -- --ignored
cd formal
lake exe cache get
lake build
```

标签检查需干净工作树和完整注释标签历史。另在仓库根目录使用下列命令验证两份固定 Ku 数据，S 波段测试见专页。持续集成流程见 [verify.yml](.github/workflows/verify.yml)。[Lean 文件](formal/Downlink.lean) 的 37 条定理或引理只覆盖所列数学命题，包括时隙索引和边界。

The tag check requires a clean full clone with annotated releases. In the repository root, the additional command below exercises both pinned Ku captures. S-band tests are described separately. See [CI](.github/workflows/verify.yml). The 37 theorems or lemmas in [Lean](formal/Downlink.lean) cover the stated mathematical claims only. These include slot indexing and bounds.

```sh
cargo test --release --locked -- --include-ignored --skip annotated_release --skip all_recordings --skip local_player_controls
```

图 1、3、3b 为 UT 数据的可视化，作者 Wenkai Qin、Mark L. Psiaki、John R. Bowman、Todd E. Humphreys，2026，[来源及 CC BY 4.0](docs/NOTICES.md)。图 2、4 无录播输入。图标和主配色来自 [spacelibre VI](https://github.com/spacelibres/vi)。

Figures 1, 3 and 3b visualize UT data by Wenkai Qin, Mark L. Psiaki, John R. Bowman and Todd E. Humphreys (2026), [source and CC BY 4.0](docs/NOTICES.md#english). Figures 2 and 4 require no recording. The mark and primary colors follow [spacelibre VI](https://github.com/spacelibres/vi).
