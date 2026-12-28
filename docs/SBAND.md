# 星盾 S 波段功率谱 · Starshield S band

[English](#english) · [首页 / Home](../README.md)

使用 Scott Tilley 的 [2025 年 10 月观测资料](https://zenodo.org/records/17373141) 对应的单站功率谱格式。程序按这组档案的文件名和大小读取，从 `2025-10-01T07_55_49_000000.bin` 到 `2025-10-01T07_55_49_018404.bin`。不支持任意同名波形。文件和本地结果不随代码发布。

## 桌面操作

```sh
cargo run --release --locked -- --starshield "<starshield_sband>" --utc 2025-10-12T00:27:15.526Z
```

省略 UTC 参数从头启动。也可在可执行文件同目录新建 `starshield.path`，一行 UTF-8 路径，相对路径从可执行文件所在目录解析。无参数启动时读取该配置。空格切换播放，方向键左右逐条，PageUp / PageDown 前后 60 秒，Home / End 到首尾。S 循环切换 1、2、5、10、30、60、300 倍，R 循环，Z 在 100 kHz 和 520.834 kHz 间切换。高速播放时屏幕可跳过短记录。点选日期保留时刻并限制在当天覆盖范围，拖动时间条或点击瀑布图后暂停。T 接受当天时间或完整 UTC，Enter 跳转。

每条记录含 256 字节头、5208 个小端 float32 功率值，名义中心 2067.600 MHz，带宽 520834 Hz。频率取通道中心。18,404 个文件各 60 条，最后 46 条完整，余 17,088 字节不计。合计 1,104,286 条。按 UTC 开始和积分时长，区间左闭右开。查询时选择起点不晚于该时刻的最新一条，若已结束则显示缺测。通道和文件号从 0 开始，行和记录显示从 1 开始。

桌面瀑布每列用一秒格中点所在记录，频率格取最大值，灰色表示无样本。色标范围 0 到 30 dB。单条谱取当前时刻，最低显示 −10 dB。功率基准取本条线性功率中位值，严格局部峰另按对数功率中位值加 14 dB 筛选。右栏对全频带统计并列出最高四个合格峰。HTML 窗口按各积分中点归入一秒格，频率格 500 Hz，与桌面采样方式不同。功率未经绝对标定。漂移斜率不能独立确认发射源。

## 复算与测试 / Reproduction and tests

```sh
cargo run --offline --release --locked --example sband -- scan "<starshield_sband>" "<output>"
cargo run --offline --release --locked --example sband -- report "<starshield_sband>" "<output>"
cargo test --offline --release --locked --example sband
cargo test --offline --release --locked --lib all_recordings -- --ignored
cargo test --offline --release --locked --bin starlink-sim local_player_controls -- --ignored
```

先构建以缓存依赖。扫描使用新的输出目录。报告写入 `report/index.html` 和 CSV。最后两条测试需设置环境变量 `SBAND_ROOT` 为原始目录，`SBAND_SCAN` 为扫描得到的 `spectra.txt`。比对时间、积分、最强通道、峰值比和局部峰数，不验证每个通道的绝对精度。

## English

Use the single-site format associated with [Scott Tilley's October 2025 observations](https://zenodo.org/records/17373141). The exact first and last filenames appear above. The archive and generated results are excluded. Use the desktop command above or omit the timestamp to start at the beginning. A one-line UTF-8 `starshield.path` next to the executable selects an archive on a no-argument launch. Relative paths resolve from the executable.

Space toggles playback. Left/right step by record, Page Up/Down move 60 seconds, Home/End select the endpoints. S cycles 1, 2, 5, 10, 30, 60 and 300 times speed. Short records can pass between redraws. R loops and Z toggles 100 kHz or 520.834 kHz. Dates retain time of day within available limits. Seek with the timeline, waterfall or T and Enter using a time of day or full UTC timestamp.

Each record has a 256-byte header and 5208 little-endian float32 powers. Nominal tuning is 2067.600 MHz over 520834 Hz. Use channel centers. The 18,405 files contain 1,104,286 complete spectra. The first 18,404 files contain 60 records each and the last contains 46. Discard the final 17088 bytes. Choose the latest start at or before the cursor and show a gap if its integration has ended. Intervals are half open. File and channel indices start at zero, displayed rows and records at one.

The desktop waterfall samples each one-second cell at its midpoint and uses frequency-bin maxima, gray for gaps and a 0–30 dB scale. The instantaneous plot clips below −10 dB. Display ratios reference the linear power median. Strict local peaks must exceed the log-power median by more than 14 dB. The side panel counts across the full band and lists the strongest four qualifying peaks. HTML bins integration midpoints in 1 s × 500 Hz cells instead. Power is uncalibrated. Drift alone does not identify an emitter.

Cache dependencies first. Scan into a fresh output directory. The second command writes CSV and `report/index.html`. For the final two tests set `SBAND_ROOT` to the archive directory and `SBAND_SCAN` to the generated `spectra.txt`. The comparison checks time, duration, strongest channel, relative peak power and peak count. It cannot validate absolute calibration.
