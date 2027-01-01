# Third-party notices · 第三方说明

TT Screen Player is an independent project. Thermaltake and TT RGB PLUS are referenced to identify compatible hardware and software. The distribution contains no Thermaltake videos, fonts, FFmpeg binaries, graphics drivers or PawnIO driver installer.

本项目为第三方应用。Thermaltake 和 TT RGB PLUS 名称用于说明设备及软件兼容性。发布包不含原厂视频、字体、FFmpeg、显卡驱动或 PawnIO 驱动安装程序。

## USB LCD

The USB command framing and JPEG packet layout were implemented with reference to the [Thermaltake protocol description in Neru](https://github.com/Huzzama/Neru-screen-control/blob/main/crates/neru-core/src/screen/thermaltake_by.rs). The known USB device ID is 264A:2347.

USB 命令和 JPEG 分包格式参考上述协议资料，仅针对已知设备 264A:2347。

## Intel CPU temperature · Intel 处理器温度

The player embeds the unmodified IntelMSR.bin from [PawnIO.Modules 0.2.2](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.2), copyright © 2025 namazso. The module is distributed under [LGPL-2.1-or-later](third_party/PawnIO.Modules/COPYING). The [module source](third_party/PawnIO.Modules/IntelMSR.p) and [headers](third_party/PawnIO.Modules/include) accompany this distribution. The headers retain their own notices. The module was also verified byte-for-byte against the [LibreHardwareMonitor resource](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Resources/PawnIo/IntelMSR.bin).

程序内嵌上述 IntelMSR 原版模块，仅请求读取目标温度和封装热状态。模块源文件、头文件及许可文本随附。驱动需单独安装。对应上游源码及构建流程见 [PawnIO.Modules 0.2.2](https://github.com/namazso/PawnIO.Modules/tree/0.2.2)。

`src/IntelMSR.bin` SHA-256

```text
ed41a0d0de082f4668a9caccb9681ebbad97a8ed3452c41918dda1eb454b77a9
```

For the upstream module build see the [original build recipe](https://github.com/namazso/PawnIO.Modules/blob/0.2.2/.github/workflows/ci.yml). To rebuild the player with a compatible module, place it at `src/IntelMSR.bin` and run `cargo build --release --locked` in the player source tree. Driver signature requirements still apply.

## Rust and bundled components · Rust 与随附组件

See [Rust dependency and font notices](third_party/RUST-NOTICES.txt) for the Windows x64 dependency index, copyright notices and license texts. This software is based in part on the work of the Independent JPEG Group.

Windows x64 依赖、字体及相关许可信息见上述清单。各第三方组件保留各自的许可条款。
