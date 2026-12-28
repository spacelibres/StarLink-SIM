# spacelibre · Starlink Sim 0.1.14

Rust 桌面回放工具。Windows 本地包中双击 `starlink-sim.exe`。保留同目录的 `data`。不连接 SDR，不需要联网，不发送数据。

**双击启动默认打开逐帧图，按 G 返回监测台。** 两份宽带录波齐全时，默认选中 480 MS/s 的 L02。用 M 换文件，左右键切帧，上下键选区域。点击帧格查看实测 I/Q，方括号键逐个资源移动，Z 放大，D 切换幅度，空格逐帧展示。查看 [逐区解释与论文核对](docs/FRAME-GRID.md)。

**M28 区域分析**　选择 480 MS/s 的 L06 第 05 区按 B。首页分开显示首片、完整子段和尾片，附描述符复读和头间距核对。Page Down 依次查看区域字节分布、跨帧接续、历史对照、同位置字节对照和子段。C、T 独立分组，终端对应关系未知。离线 frames.html 顶部可展开 Qin 全部 67 项历史分配。参阅 [M28 区域分析和复验](docs/M28.md)。

**从本地 beacon 工程只读复算**　运行 `starlink-sim --beacon-project "<工程根目录>" --source 480 --frame 7 --region 5 --records --page 5`。根目录应包含 `data/downlink_analysis`。程序核对已知 Ku CSV 和 NPY 的 SHA-256 与每对复样本，直接重算，不写外部工程缓存。可另加 `--report <新文件.json>` 导出报告。该入口只载入这份已知 Ku 录波。参见 [频段核对和 C2 字节对照](docs/M28.md)。

**多普勒与 M28**　按 V 查看同帧广播参考点、H3 相容中心、几何多普勒曲线和接收机频偏。黄色为 M28 分配。默认单位 Hz/GHz，只有指定来源及射频载频时才换算为 Hz。见 [M28 对照和接收机定位限制](docs/DOPPLER.md)。此功能使用离线录播。

**逐帧广播记录**　选中 02 区按 B，翻页查看控制记录长度、可选条目、单元序号、分组和未归类位段。参阅 [28 帧清单与同步复查](docs/BROADCAST.md)。可用 `--records --source 480 --frame 1 --region 2 --page 2` 直达。

**查看字节结构**　选中广播控制或 H2 分配区按 B，使用 Page Up / Page Down 翻页。可检查目录、记录头、子段、零尾与缺失范围。离线图册每帧下方可展开各区。参阅 [字节收支、复核与未知项](docs/BYTE-LAYOUT.md)。

**八路复用**　 奇数通道读取 250 MS/s，偶数通道读取 480 MS/s，各自相隔四分之一段录波。功率、频谱、星座和时间来自样点。两台接收机不共时，不能用这八个窗口统计同时在视卫星。底部 H2 数量按原始录波去重。详见 [OFDM 核验与限制](docs/OFDM.md)。

| 操作 | 功能 |
| --- | --- |
| M 或点击顶部模式名 | 循环选择八路复用、视频仿真、250、480 MS/s。视频仿真保留原视频的合成功率和计数 |
| O 或右上详情切换 | 切换广播状态和 OFDM 分配表。RE? 为未解释的尾部资源数 |
| 点击分配行或按 ↑ / ↓ | 切换星座。点击时暂停并在八路复用中锁定通道。各行按分配序号显示，超出时取最后一项，M 后数字是实际 MCS |
| 空格或右上角 | 暂停、继续 |
| 拖动底部进度条 | 定位并暂停，Home 回到起点 |
| ← / → | 视频仿真步进 0.25 秒，八路复用步进 0.25 毫秒，单源 IQ 模式跳转到相邻已解码帧并暂停 |
| 点击通道或数字 1–8 | 锁定通道，R、轮显按钮或再次点击同一行解除 |
| 点击 IQ 帧行 | 定位到该帧 PSS，列表显示截至该时刻的最近八帧 |
| P 或点击峰值保持 | 开关峰值曲线 |
| S 或点击底部倍率 | 0.5、1、2、4 倍。IQ 模式用每秒播放的录波毫秒数标示 |
| L 或顶部语言 | 简体中文、English、Español |
| F11 / Esc | 切换或退出全屏 |

**English** — B shows byte boundaries for control and allocations. Page Up and Page Down change pages. G switches the grid and monitor. On the grid, M switches captures, arrows select frames and regions, D shows magnitude and Z zooms. Eight views repeat two unsynchronized sources. M cycles through replay, video simulation and individual IQ files. O switches state and OFDM. Click a resource row to pause and inspect it. Space resumes, L changes language. Only video simulation has synthetic power and counters.

**Español** — B muestra los límites de control y asignaciones. Re Pág y Av Pág cambian la página. G cambia entre mapa y monitor. M cambia la captura, las flechas eligen trama y zona, D muestra amplitud y Z amplía. Ocho vistas reutilizan dos fuentes sin sincronía. M alterna entre vistas, simulación de vídeo e IQ individual. O cambia entre estado y OFDM. Seleccione una fila para pausar e inspeccionar la asignación. Espacio reanuda y L cambia el idioma. Solo la simulación usa potencia y contadores sintéticos.

## 构建与复现

使用支持 Rust 2024 的近期稳定工具链，本机验证使用 Rust 1.99.1。依赖版本见 Cargo.lock。首次构建需要访问 GitHub 和 crates.io。使用 eframe、wgpu 和操作系统字体。Linux 建议安装 Noto Sans CJK 和 Liberation Sans。未找到中文字体时回退到英文。视频参考尺寸为 1920×1080，建议 16∶9 全屏。

```sh
cargo build --locked --release
cargo run --locked --release -- --data data
cargo run --locked --release -- --data data --grid --source 480 --frame 3 --region 5
cargo run --locked --release -- --data data --atlas frames.html
cargo run --locked --release -- --data data --source 250 --time 28.6 --paused --lang en
cargo run --locked --release -- --data data --rebuild --report iq-report.json
```

`--time` 的单位仅在视频仿真（用 --video 启动）中为秒，其余均为毫秒。--ofdm --allocation 2 选择 OFDM 的第 2 行。指定报告路径须为新文件。仅 `--report` 可以使用经过散列核验的索引，`--rebuild` 从原始样点重新解码并写索引，耗时视处理器而定。报告的 GPS 时间保存为十进制字符串。可用 `--shot view.png --time 15.4 --width 1280` 输出静帧，宽度按系统逻辑像素指定。

## 数据

本机包附两份原始输入的本地副本和派生索引，未推送或公开再分发。Git 保存程序、校验参数和仅供测试的归档摘录。首次解码或重建还需以下两个固定版本的模型文件。新克隆可在仓库根目录创建 data 目录并取得 [250 MS/s 发行资产](https://github.com/misaka666/Starlink-Downlink-Analysis/releases/tag/v2.0.0)。

```sh
curl -fL --create-dirs -o data/ar4ja_observed_mcs.json https://raw.githubusercontent.com/yyisahandsomeboy/starlink_phy/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models/ar4ja_observed_mcs.json
curl -fL --create-dirs -o data/ar4ja_effective_rows.json https://raw.githubusercontent.com/yyisahandsomeboy/starlink_phy/e03a975ef91f2ee4e3149da27a5daede5d6b304f/matlab/protocol_receiver/models/ar4ja_effective_rows.json
curl -fL --create-dirs -o data/Starlink_Downlink_IQ_250MSps.bin https://github.com/misaka666/Starlink-Downlink-Analysis/releases/download/v2.0.0/Starlink_Downlink_IQ_250MSps.bin
```

旧版 NPY 使用本地已存档的 `data/Starlink_Downlink_IQ.npy`。[旧发行页](https://github.com/misaka666/Starlink-Downlink-Analysis/releases/tag/v1.0.0) 此次查询没有可下载附件。也可用 `--data` 指向已有目录。只提供一份时，另一来源的字段留空。没有录波时仅可查看仿真曲线。校验不符的文件不会参与回放。

[研究与验证记录](docs/SCIENCE.md) · [版本记录](CHANGELOG.md) · [形式证明](formal/Downlink.lean)

## 星盾 S 波段桌面回放

双击本机星盾包里的 `Starshield.exe`。同目录的 `starshield.path` 只有一行 UTF-8 原始录播目录，支持相对可执行文件的路径。也可直接从现有 Rust 工程运行，命令行模式下省略 `--utc` 将从首条记录播放。

```sh
cargo run --offline --release --locked -- --starshield "<starshield_sband>" --utc 2025-10-12T00:27:15.526Z
```

- 空格播放或暂停，左右键逐条查看，PageUp / PageDown 前后移动一分钟，Home / End 跳至首尾。S 循环切换 1、2、5、10、30、60、300 倍速，R 切换循环。播放结束后按空格从头重播。
- 日期按钮保留当天时刻并限制在有效区间。拖动日期下方的进度条选择当天时间。点击瀑布图精确定位，指针显示该时刻最近频率通道的单条读数。T 输入当天 UTC 时间，如 `00:27:15.526`，也可以粘贴完整时间戳 `2025-10-12T00:27:15.526Z`，按 Enter 确认。定位后暂停。Z 在 100 kHz 和完整 520.834 kHz 间切换。L 切换中文、英语和西班牙语，F11 切换全屏。
- 只读访问原始 BIN。采用逐条 UTC 和积分长度，左闭右开，重叠时取较晚开始的记录。末文件保留 46 条完整记录。功率谱来自实际记录，播放加速时屏幕可能跳过短记录，可暂停逐条查看。时间缺口保留，灰带表示无记录，文件损坏会报错。
- 瀑布图每列取 1 秒时间格中点覆盖的记录，每个频率格显示最大值，色标截在 0 至 30 dB。短记录可能未覆盖格中点。下方单条谱按当前时刻读取，纵轴最低 −10 dB。数值相对各条线性功率中位值，局部峰门限沿用对数功率中位值加 14 dB。右侧按完整频带统计并列出最强的四个合格峰。通道及文件号从零起算，记录和文件内行号从一起算。仅回放功率谱，不推断单颗卫星或终端身份。
- `formal/Downlink.lean` 的 `sband_` 定理验证相邻时间区间、缺口及通道中心的数学边界和间隔。Rust 时间定位、浮点和绘图实现通过测试另行检查。

## 独立 S 波段频谱工具

`examples/sband.rs` 可离线处理 2025 年 10 月的 Starshield 单站功率谱档案。输入为 18,405 个带逐记录头的 BIN 文件。它与 Ku 复基带回放分开运行，不需要轨道或外部目录。将下列路径替换为原始文件目录和一个新的本地输出目录。

```sh
cargo run --offline --release --locked --example sband -- scan "<starshield_sband>" "<output>"
cargo run --offline --release --locked --example sband -- report "<starshield_sband>" "<output>"
cargo test --offline --release --locked --example sband
```

打开输出目录的 `report/index.html`。报告独立运行并内含每日强信号窗口。CSV 包含按文件、按日、按五分钟、按频带、异常时间和拟合片段的统计。中间文件中的时间以 2025 年 10 月 1 日 UTC 零点起的毫秒数表示。第二步更新指定输出目录的报告。原始频谱没有相位或绝对校准，不能用于 IQ 解调或单独认定具体卫星。

## 验证与发行

```sh
cargo fmt --check
cargo test --release --locked
cargo test --release --locked -- --include-ignored --skip annotated_release --skip all_recordings --skip local_player_controls
cd formal
lake exe cache get
lake build
cd ..
cargo test --release --locked --test release -- --ignored
```

第三条要求本机具备两份 Ku 录波。如另有 S 波段数据，设置环境变量 `SBAND_ROOT` 为原始目录、`SBAND_SCAN` 为独立扫描的 `spectra.txt` 路径，去掉最后两个跳过选项即可验证播放器和全量记录。最后一条要求干净仓库及完整注释标签历史。每个里程碑先递增 Cargo.toml 的补丁位，同步 Cargo.lock 和 CHANGELOG.md，通过测试再提交并创建同号注释标签。发布检查对比各版本的 Cargo.toml、标签对象、父提交及版本连续性。已发布标签保持不变。CI 定义在 .github/workflows/verify.yml。
