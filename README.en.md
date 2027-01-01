# TT Screen Player

[简体中文](README.md) · [Download for Windows x64](https://github.com/PanVivi/TT-Screen-Player/releases/latest) · [Report an issue](https://github.com/PanVivi/TT-Screen-Player/issues)

Play local videos on a Thermaltake 6-inch case display with live CPU, GPU and memory readings. This project grew out of slow controls, stuttering and sudden playback speedups experienced with TT RGB PLUS. A dedicated playback clock keeps the video moving while separate workers decode frames, sample sensors and write to USB.

This is an independent Windows application with a Simplified Chinese interface. It controls the LCD only. Fan, pump and RGB control remain with your other software.

![Temperature, load and memory on the case display](docs/overlay.jpg)

*Rendered with the player’s overlay code using an illustrative background and sample readings.*

## Check your hardware

| Component | Support |
| --- | --- |
| Display | Thermaltake 6-inch USB LCD with hardware ID `VID_264A&PID_2347` |
| Output | 1110 × 540, 37∶18, muted |
| PC | Windows x64 with Simplified Chinese fonts and a working OpenGL graphics driver |
| Sensors | Windows CPU load and physical memory, Intel CPU package temperature, AMD ADL graphics adapter 0 |

Check **Device Manager → USB Input Device → Properties → Details → Hardware Ids**. The player writes frames directly to the USB HID device. It does not use a Windows extended desktop. Other USB IDs, HDMI monitors and other TT panels have not been verified.

## Quick start

1. Download the Windows x64 ZIP from [Releases](https://github.com/PanVivi/TT-Screen-Player/releases/latest) and extract it to a dedicated folder. The executable is unsigned. You can compare the ZIP’s SHA-256 with the checksum published with the release.
2. Set up FFmpeg as described below. Exit TT RGB PLUS and any older CasePanel instance from the system tray. If you also use the vendor software for cooling, check your fan and pump controls before exiting it.
3. Double-click `tt-screen-player.exe`. The release build requests Windows administrator access for CPU temperature readings. Use trusted local media.
4. Click **批量导入** (Import), select videos, then click **预览** (Preview). Click **播放到机箱屏** (Play on case display) when ready. An empty library is expected if the vendor sample is absent.
5. The **×** button hides the window and keeps playback running. Click the green monitor icon in the system tray to reopen it. Right-click it and select **退出并停止投屏** to exit and release the display.

### Decoder and sensors

The player checks these locations in order. Keep any supporting DLLs with FFmpeg. The player does not search the working directory or PATH.

1. `C:\Program Files\Tt\TT RGB PLUS\ffmpeg\ffmpeg.exe` from the TT RGB PLUS installation.
2. `C:\Program Files\FFmpeg\bin\ffmpeg.exe` for a standalone [Windows build of FFmpeg](https://ffmpeg.org/download.html#build-windows).

For Intel package temperature, install [PawnIO](https://pawnio.eu/) with `C:\Program Files\PawnIO\PawnIOLib.dll`. The highest package temperature is shown on multi-socket systems. AMD GPU readings come from the graphics driver. Unavailable readings show `--` and video playback continues. Libre Hardware Monitor does not need to be running. The download excludes FFmpeg, drivers and vendor media.

## Controls

| Chinese label | What it does |
| --- | --- |
| 显示名称 · 分组 | Rename a library entry or type a group name. The library stores file paths. Removing an entry leaves the original file intact. Reimport files you move. |
| 上移 · 下移 | Reorder videos with the buttons or drag the handle on the left. Apply changes by starting playback or preview again. |
| 单片循环 · 组内循环 | Repeat one item or loop the selected group in list order, starting at the selected item. Importing or double-clicking an item switches to preview. |
| 居中裁切 · 完整显示 | Fill the screen with a center crop or fit the whole frame with padding. Both preserve the aspect ratio. |
| 拉伸铺满 · 原尺寸居中 | Stretch to fill the display or center at native size, cropping or padding as needed. |
| 顶部 · 底部 · 竖排靠左 · 竖排靠右 · 隐藏 | Place the overlay at the top, bottom, left or right, or hide it. |
| 文字颜色 · 自适应 | Select a preset or custom color, or switch between light and dark text according to local brightness. Each sensor block scales independently from 50% to 145%. |
| 负载 · 已用 | CPU and GPU load, and used RAM out of total capacity. Large figures show temperatures and memory usage percentage. |

## Frame pacing and diagnostics

The player converts 59.94, 60 and 50 fps to 29.97, 30 and 25 fps respectively. Common 23.976, 24, 25, 29.97 and 30 fps clips retain their cadence. The fallback is 25 fps. When USB is busy, the player finishes the current JPEG and keeps only the newest pending frame to avoid replaying a backlog at high speed.

The data folder stays at `%LOCALAPPDATA%\CasePanel` for compatibility with earlier versions.

| File | Contents |
| --- | --- |
| `library.json` | Video paths, groups, order and display settings. Exit the player before backing up or migrating the file. |
| `decoder.log` | Current decoder errors. Check the FFmpeg path and video format first. |
| `panel-status.txt` | Mode, frame count and sensor readings. |
| `timing.txt` | Frame rate, P95 and longest gap over up to 300 recent intervals. Gaps over 80 ms are counted since playback started. |

`clock` tracks scheduled frames, `preview` tracks frames picked up by the desktop UI, and `usb` tracks completed frame writes. Preview can show `idle` while hidden. USB timing cannot measure the panel’s physical refresh. For a stutter report, include the source frame rate, fit mode, affected display and sanitized timing data. Library and decoder files may contain private paths.

## Build from source

Use Windows x64, stable Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Development builds were tested with Rust 1.92. Install FFmpeg at one of the paths above with lavfi and MPEG-4 encoding support so the tests can generate local video fixtures.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --test-threads=1
cargo build --release --locked
```

The output is `target\release\tt-screen-player.exe`. The release build embeds a Windows administrator manifest. Launch normally to preview or pass `--live` to start sending video to the LCD. Automated tests do not write to the physical panel. Check playback, stop, tray restore and sustained looping separately on the device.

[Third-party components, protocol references and notices](THIRD_PARTY.md)
