# M28、广播参考点和多普勒 · Broadcast reference and Doppler

[English](#english) · [首页 / Home](../README.md)

在帧格按 V 打开或关闭多普勒页，左右切帧，M 切换来源，空格按回放时间更新。曲线横轴按文件内帧起点间隔排列，纵轴为相对各自最小值的几何多普勒，每 GHz 归一化，Δ 是全段最大值减最小值。黄色标记 M28，白圈为当前帧。没有实时 SDR 输入，图中所有状态来自本地录播。

## 小区判据

M28 是 H2 的调制编码档位。按 [Liu 等的下行帧结构](https://arxiv.org/abs/2610.29387v2) 和当前接收模型，H2 给出分配与数量，无法单凭这个编号识别服务小区。用同帧 Code 5 的三维地面参考向量转成 WGS84 经纬度，按椭球高 0 m 复算，并用 h3o 0.12.0 遍历分辨率 0–15 的包含单元。取网格中心与参考点的 ECEF 距离小于 1 mm 作为数值相容条件，复核 StarlinkBeacon E170。参阅 [H3 索引和中心定义](https://h3geo.org/docs/api/indexing/)。

| 采样率<br>Rate | 卫星编号<br>Candidate ID | M28 帧 / 可见帧<br>M28 / visible frames | 最粗相容中心<br>Coarsest center | 相容分辨率<br>Matching levels |
|---|---:|---:|---|---|
| 480 MS/s | 2472 | 4 / 18 | 851196c7fffffff | 5–15 |
| 250 MS/s | 31848 | 0 / 10 | 86489e227ffffff | 6–15 |

480 MS/s 每帧广播参考点相同，含 14 个未使用 M28 的帧。中心重合不能判定实际网格分辨率。未观察到独立的 M28 服务小区字段，不能把参考点归给某个终端。H3 值由坐标派生，未从空口直接读取。两份录播来自不同时间和位置，八路复用不能增加独立视线。

## 逐帧几何

用同一时刻的卫星地固位置 s、速度 v 和静止广播参考点 r 计算一阶近似。距离率为 (s − r) · v / ‖s − r‖，多普勒为 −载频 × 距离率 / 299792458。靠近为正。只做静止点几何计算，没有解算传播时延、传播期间的地球自转、大气、终端运动、发射端修正或收发时钟误差。

| 帧<br>Frame | M28 码字<br>M28 words | 距离率 m/s<br>Range rate, m/s | 预测 Hz/GHz<br>Prediction, Hz/GHz | 接收机 CFO Hz<br>CFO, Hz |
|---|---:|---:|---:|---:|
| L02 | 50 | −4539.749 | +15142.972 | +48269.023 |
| L06 | 50 | −4539.575 | +15142.394 | +48258.532 |
| L10 | 41 | −4539.402 | +15141.814 | +48254.486 |
| L14 | 48 | −4539.228 | +15141.235 | +48246.418 |

接收机 CFO 是同步模型估计的总频偏。U10 的频率参数继承自前一帧，在几何视图留空并从弧段分析排除。原始射频中心在本次输入中未获确认。示例 `starlink-sim --doppler --source 480 --frame 3 --region 5 --rf-hz 12000000000` 仅对 480 MS/s 文件假设 12 GHz，L02 得到 +181715.668 Hz。参数换算不改变信号解调。采样率、显示中频和射频载频不可混用。

## 为什么没有终端位置

多普勒约束的是发射卫星与测量接收机之间的径向相对速度。下行录播没有提供另一台用户终端所测的多普勒。即使定位录播接收机本身，单个频率读数也不足以区分未知频差和不同位置。参见 [Lin 等的 Starlink 时钟误差研究](https://www.ion.org/publications/abstract.cfm?articleID=20065)。可靠地估计自有接收机位置需要其带时间标记的测量、载频与钟漂模型、可信星历和足够变化的视线几何，例如同步观测多颗卫星或跟踪更长的弧段。运动平台还要处理自身速度。

做了两组灵敏度对照。沿参考点的局部东、北切向分别平移 1000 m，在同一卫星状态下重新计算预测差。假设接收频差中有自由常数与一次时间项，用最小二乘分别消去这两项。下表数字是两种位置的预测差 RMS，单位 Hz/GHz。时间取文件内 PSS 起点。切向平移没有投回椭球。

| 样本<br>Sample | 时间跨度 ms<br>Span, ms | 东移原始 → 去趋势<br>East, raw → detrended | 北移原始 → 去趋势<br>North, raw → detrended | CFO 去趋势 RMS Hz<br>CFO residual, Hz RMS |
|---|---:|---|---|---:|
| 480 的 4 个 M28 帧 | 16.000 | 16.047 → 1.17e−7 | 8.065 → 4.62e−7 | 1.318 |
| 480 的 18 帧 | 22.667 | 16.047 → 2.65e−7 | 8.065 → 4.81e−7 | 3.444 |
| 250 的 9 个完整帧 | 44.000 | 23.294 → 5.71e−7 | 16.153 → 4.89e−7 | 5.316 |

按示例 12 GHz 换算，M28 两种位移去趋势后都小于 0.000006 Hz。微小残差随广播速度量化和模型变化，不代表测频精度。实测 CFO 去趋势后也包含未建模信号，不能直接用作噪声方差。以上是局部灵敏度试验，不能推出定位误差上界或物理不可能性。

## 验证

报告字段 atlas[].reference_prediction、doppler_arc、m28_arc 分别提供逐帧几何、完整帧弧段、M28 子集。Rust 测试包括径向和横向速度、已知仿射项、双录波网格中心、M28 时序及载频换算。Lean 的 doppler_free_bias 和 doppler_linear_nuisance 仅证明自由偏差与仿射项的代数等价性。没有用广播点作为定位真值。

## English

Press V in the grid. Left/right change frames, M switches sources and Space starts the recorded sequence. Horizontal spacing follows file timestamps. Each geometric curve is offset by its own minimum in Hz/GHz. Δ is its span. Yellow marks M28 and a white ring marks the current frame.

M28 is an H2 modulation and coding index. The Code 5 reference vector is converted to WGS84 and recomputed at zero height. Following E170, h3o 0.12.0 tests containing cells at resolutions 0…15. A center within 1 mm in ECEF is numerically compatible. The H3 values are derived, not transmitted IDs. All Legacy frames share the reference, including 14 without M28. Coincidence cannot select a resolution or associate a terminal. Replaying unsynchronized sources adds no lines of sight.

For satellite position s, velocity v and stationary reference r at a common epoch, range rate is (s−r)·v/‖s−r‖. Predicted shift is −f × range rate / 299792458, positive on approach. The first-order calculation omits propagation time, Earth rotation during propagation, atmosphere, terminal motion, transmitter compensation and clocks. Measured CFO is the total synchronization offset. U10 inherits it and is omitted from arc fitting. The 12 GHz example above gives +181715.668 Hz at L02 for an assumed RF only. It does not retune decoding. Sample rate, IF and RF are distinct.

A recording contains the receiver's frequency observation. It gives no other terminal's measured Doppler. A single reading is ambiguous with frequency bias. A receiver solution needs sufficient changing geometry, timed observations, ephemerides, clock and carrier models and velocity for a moving platform. See Lin et al. above.

The last table uses the four M28 frames, all 18 Legacy frames and nine complete UT frames. Move the reference 1000 m along east or north tangents without projecting back, difference predictions in Hz/GHz, then remove a constant and linear trend by least squares using PSS times. At the illustrative 12 GHz both M28 residuals are below 0.000006 Hz. Model and velocity quantization affect them. CFO residuals contain unmodeled terms. This local test yields neither a position error bound nor a proof of impossibility.

See `atlas[].reference_prediction`, `doppler_arc` and `m28_arc`. Rust tests cover radial and transverse motion, affine terms, centers, timing and frequency conversion. Lean checks only the bias and affine identities named above. The broadcast point is not positioning ground truth.
