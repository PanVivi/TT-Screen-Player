# TT 副屏播放器

[English](README.en.md) · [下载 Windows x64 版](https://github.com/PanVivi/TT-Screen-Player/releases/latest) · [反馈问题](https://github.com/PanVivi/TT-Screen-Player/issues)

在 Thermaltake 6 英寸机箱副屏上循环播放本地视频，同时显示 CPU、GPU 和内存状态。这个项目起源于使用 TT RGB PLUS 时遇到的响应慢、画面卡顿和播放忽快忽慢。播放器用独立时钟控制出帧，把解码、硬件采样和 USB 发送分开处理。

这是独立开发的第三方 Windows 应用，界面为简体中文，功能限于副屏播放与监控。风扇、水泵和 RGB 灯效仍由其他工具管理。

![TT 副屏播放器的温度、负载和内存叠加效果](docs/overlay.jpg)

*用播放器的实际渲染代码生成，背景和读数为演示内容。*

## 先确认设备

| 项目 | 适用范围 |
| --- | --- |
| 机箱屏 | Thermaltake 6 英寸 USB LCD，硬件 ID 为 `VID_264A&PID_2347` |
| 输出画面 | 1110 × 540，宽高比 37∶18，静音 |
| 系统 | Windows x64，需有简体中文字体和可用的 OpenGL 显卡驱动 |
| 传感器 | CPU 总负载和物理内存来自 Windows。CPU 温度适配 Intel，显卡监控适配 AMD ADL 的第一个适配器 |

可在设备管理器中打开 USB 输入设备的“属性 → 详细信息 → 硬件 ID”核对。程序直接向 USB HID 设备发送画面，不会把视频投到第二台桌面显示器。其他硬件 ID、普通 HDMI 屏及其他型号的 TT 屏尚未验证。

## 快速开始

1. 在 [Releases](https://github.com/PanVivi/TT-Screen-Player/releases/latest) 下载 Windows x64 压缩包，解压到独立文件夹。程序未做代码签名，可用随版本发布的 SHA-256 校验下载文件。
2. 准备下方所列的 FFmpeg。先从托盘退出 TT RGB PLUS 和旧版 CasePanel。若原厂程序还负责散热控制，请先确认退出不会影响风扇或水泵。
3. 双击 `tt-screen-player.exe`。正式版会请求 Windows 管理员权限，用于读取处理器温度。只打开可信的本地视频。
4. 点 **批量导入** 选择视频，点 **预览** 检查画面，再点 **播放到机箱屏**。没有原厂示例视频时，可直接从空列表开始。
5. 点窗口右上角 **×** 收入托盘，投屏继续。单击绿色显示器图标恢复窗口。右键选择 **退出并停止投屏** 可释放设备。

### 解码器和传感器

播放器依次检查这两个固定路径，不会搜索当前目录或系统 PATH。保留 FFmpeg 配套的动态库。

1. `C:\Program Files\Tt\TT RGB PLUS\ffmpeg\ffmpeg.exe`，使用 TT RGB PLUS 附带的版本。
2. `C:\Program Files\FFmpeg\bin\ffmpeg.exe`，可自行安装 [FFmpeg 的 Windows 构建](https://ffmpeg.org/download.html#build-windows)。

CPU 封装温度需要 [PawnIO](https://pawnio.eu/) 和 `C:\Program Files\PawnIO\PawnIOLib.dll`。多路 CPU 显示最高封装温度。AMD 显卡读数来自显卡驱动。缺少支持时，相应位置显示 `--`，仍可播放视频。无需单独运行 Libre Hardware Monitor。下载包不包含 FFmpeg、驱动或原厂视频。

## 播放和显示

- **视频库** 保存文件路径、显示名称和分组。输入新的组名即可建组。拖动左侧手柄或点“上移”“下移”调整顺序。移出列表会保留磁盘上的原文件。原文件移动后请重新导入。
- **单片循环** 重复当前视频。**组内循环** 从选中项开始，按列表顺序播放同组视频，播完回到组首。改完分组或排序后重新点播放或预览。导入和双击条目会切回本地预览。
- **画面适配** 支持居中裁切、完整显示、拉伸铺满、原尺寸居中。希望保留整幅画面时选“完整显示”，接受裁边并希望填满屏幕时选“居中裁切”。
- **监控文字** 可放在顶部、底部、左侧或右侧，也可隐藏。CPU、GPU 和 RAM 可分别缩放至 50%～145%。可选择预设颜色、自定义颜色，或根据每组文字背后的亮度自适应切换深浅色。

### 播放节奏和排查

常见的 59.94、60 和 50 帧视频分别按 29.97、30 和 25 帧/秒输出。常见的 23.976、24、25、29.97 和 30 帧视频保留原节奏，无法识别时按 25 帧/秒处理。USB 忙时先写完当前帧，随后发送最新待发帧，避免积压后连续快放。

为兼容旧版，设置保存在 `%LOCALAPPDATA%\CasePanel`。

| 文件 | 用途 |
| --- | --- |
| `library.json` | 视频路径、分组、顺序及显示设置。迁移前请退出程序并备份 |
| `decoder.log` | 当前解码器错误。不能播放时先核对 FFmpeg 路径和视频格式 |
| `panel-status.txt` | 播放模式、帧计数、监控读数 |
| `timing.txt` | 最近最多 300 个间隔的帧率、P95 和最长间隔。超过 80 毫秒的次数从本次播放开始累计 |

`clock` 表示播放调度，`preview` 表示窗口取帧，`usb` 表示 USB 完整写帧。窗口隐藏时预览可能显示 `idle`。USB 写入时间无法直接反映液晶面板实际刷新时间。反馈卡顿时请说明片源帧率、画面适配模式和发生位置，并附上脱敏后的时间统计。视频库和解码日志可能含私人路径。

## 从源码构建

使用 Windows x64、Rust stable MSVC 工具链、Visual Studio C++ Build Tools 和 Windows SDK。开发测试使用 Rust 1.92。安装上述 FFmpeg，并确保支持 lavfi 和 MPEG-4 编码，测试会在本地生成短片。

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --test-threads=1
cargo build --release --locked
```

生成的程序位于 `target\release\tt-screen-player.exe`。正式构建嵌入管理员权限清单。首次启动默认预览；如需直接投屏，可使用 `--live`。测试不向真实 USB 屏写入数据，发布前需另外检查实机播放、停止、托盘恢复和长时间循环。

[第三方组件、协议参考和许可说明](THIRD_PARTY.md)
