# m5606-lcd-ui

[English](README.md) | **简体中文**

面向 **M5606 5G CPE** 的轻量级纯 Rust 物理 LCD 界面（通过 `/dev/bsp_lcd` 驱动 `ST7735S` SPI LCD）。

![预览](assets/preview-sheet.png)

## 特性亮点

- **零依赖**：完全基于 Rust 标准库构建 —— 无需任何外部 crate，也不需要 `liblvgl.so` 或厂商专有库。
- **极小体积**：约 485 KB 的静态链接 `aarch64-unknown-linux-musl` 可执行文件，**常驻内存约 0.5 MB**（原厂 `mmi_lcd` 约 6.8 MB）。
- **低开销、干净的 `dmesg`**：持久映射 `/dev/bsp_lcd`，仅在内容变化时刷新脏矩形区域。
- **非侵入且可回滚**：完全不修改 `/usr/sbin/mmi_lcd`，备份 `/etc/syslaunchd.conf`（仅注释 `mmi_lcd` 配置段以消除开机启动画面），保持 `/` 只读挂载，并提供零轮询崩溃守护进程，连续崩溃后自动熔断并回退到原厂 `mmi_lcd`。
- **隐私优先**：仅显示 Wi-Fi SSID 和连接数 —— 不显示密码，也不生成二维码；从不切换 SIM 卡槽或修改网络选择设置。

## 已验证的硬件与固件

- **设备**：M5606 5G CPE（`M5606-CU_V1.2`，Unisoc UDX710，`aarch64`，Linux `4.14.98`）
- **固件**：`20250918.1219`（`20250918035525`）

> **其他固件版本注意事项**：启用开机自启前，请务必先运行 `--test-pattern`，确认显示边界、RGB565 字节序和背光 GPIO 是否正确。

## 硬件 ABI

| 组件 | 说明 |
|---|---|
| 面板 / 驱动 | `spi0.0` 上的 `ST7735S`（`spi_lcd`，最高 50 MHz） |
| 设备节点 | `/dev/bsp_lcd`（字符设备 `235:0`；无 `/dev/fb0`） |
| 分辨率 | `128 × 160` 竖屏，`mmap(NULL, 0xa000, PROT_READ\|PROT_WRITE, MAP_SHARED, fd, 0)` |
| 像素格式 | 16 位 **RGB565 大端**（`[hi, lo]`），脏矩形从 `mmap[0]` 起连续打包 |
| 刷新 IOCTL | `ioctl(fd, 0x5d09, &area)`，结构为 `struct { uint16_t x1, y1, x2, y2; }`（含边界） |
| 背光控制 | `/sys/class/gpio/gpio222/value`（`gpiochip128 + gpio-bl 94 = 222`），唤醒时另加 `ioctl(fd, 0x5d02)` |
| 物理按键 | `/dev/input/event0`（`gpio-keys`）：`KEY_MENU`（`139`，`Wps Key`）与 `KEY_POWER`（`116`） |

## 页面与单键操作

1. **概览**：RAT 胶囊标签（`5G SA`/`4G`/`NO SVC`）、信号格、运营商、未读短信角标、`EXT` SIM 锁角标、实时下行/上行速率、频段标签、累计流量、在线设备数（Wi-Fi + 有线 LAN）、最高温度。
2. **蜂窝**：`NR5G-SA`/`LTE`、频段、PCI、ARFCN、PLMN、RSRP / SINR / RSRQ 彩色信号条、在线状态与会话时长。
3. **系统**：CPU 占用率、内存已用/总量、`SoC` / `NRCP` / `PA5G` 温度、`PERF`/`ECO` 模式、`EXT` 锁角标、可选 `CF` 角标（`cloud_filter_badge=auto`）、运行时间。
4. **Wi-Fi**：5 GHz 与 2.4 GHz 开关状态、SSID、STA 数量、LAN IP、有线 LAN 客户端数及设备总数（不显示密码，不生成二维码）。

**按键行为**：
- 息屏 + **短按**：仅点亮屏幕（不切换页面）。
- 亮屏 + **短按**：循环切换页面（`1 → 2 → 3 → 4 → 1`）。
- **长按**（默认 `2s`）：立即手动息屏（不会关闭 CPE）。
- 无操作 `60s` 后自动息屏；下次唤醒时回到第 1 页。

## 快速安装（使用 Release 包）

从 GitHub Releases 下载 `m5606-lcd-ui-<version>-aarch64-musl.tar.gz`，通过 SSH/SCP 复制到 M5606 的 `/tmp` 目录，然后执行：

```sh
cd /tmp
tar -xzf m5606-lcd-ui-*-aarch64-musl.tar.gz
cd m5606-lcd-ui-*-aarch64-musl
sh scripts/install.sh
```

安装脚本会校验 `aarch64` 架构与 `/dev/bsp_lcd`，将原厂 `/usr/sbin/mmi_lcd` 和 `/etc/syslaunchd.conf` 备份至 `/mnt/data/m5606-lcd-ui/backup/`，仅注释 `/etc/syslaunchd.conf` 中的 `mmi_lcd` 守护进程配置段（避免开机时闪现原厂界面），保留已有的 `config.conf`，安装开机启动脚本（`/etc/init.d/m5606-lcd-ui` + `/etc/rc5.d/S99zz-m5606-lcd-ui`），重新将 `/` 挂载为只读，并启动带守护的 UI。

## 从源码构建

需要安装 Rust 及 `aarch64-unknown-linux-musl` 目标（通过 `.cargo/config.toml` 使用内置的 `rust-lld`）：

```bash
rustup target add aarch64-unknown-linux-musl
cargo build --release --locked --target aarch64-unknown-linux-musl

# 可选：生成离线 PPM 预览图和拼图
cargo run --locked -- --dump-ppm preview
python3 make_sheet.py
```

构建产物：`target/aarch64-unknown-linux-musl/release/m5606-lcd-ui`

## 配置（`/mnt/data/m5606-lcd-ui/config.conf`）

| 键 | 默认值 | 说明 |
|---|---|---|
| `screen_timeout_sec` | `60` | 自动息屏超时（`10..3600` 秒） |
| `long_press_ms` | `2000` | 长按手动息屏阈值（`500..5000` 毫秒） |
| `refresh_ms` | `1000` | 亮屏时的刷新间隔（`250..5000` 毫秒） |
| `wan_iface` | `sipa_eth0` | 用于实时下行/上行测速的蜂窝 WAN 接口 |
| `backlight_gpio` | `/sys/class/gpio/gpio222/value` | 背光 sysfs GPIO 路径 |
| `cloud_filter_badge` | `auto` | 系统页可选的 `CF` 角标：`auto` \| `show` \| `hide` |

修改后重启：`/etc/init.d/m5606-lcd-ui restart`

## 服务管理与回滚

```sh
/etc/init.d/m5606-lcd-ui status
/etc/init.d/m5606-lcd-ui restart
/etc/init.d/m5606-lcd-ui stop
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh test       # 显示对齐与颜色测试图
```

卸载并恢复原厂 `/usr/sbin/mmi_lcd`：

```sh
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh rollback
# 或彻底删除 /mnt/data/m5606-lcd-ui：
sh scripts/uninstall.sh --purge
```

## 免责声明与许可证

使用风险自负。本项目为独立社区项目，与设备制造商或芯片厂商无关，不包含任何专有固件二进制、字体或资源。

Copyright (C) 2026 m5606-lcd-ui contributors

> 以下许可证声明为便于理解的中文说明，具法律约束力的文本以英文原文及 [LICENSE](LICENSE) 为准。

本程序是自由软件：您可以依据自由软件基金会发布的 GNU 通用公共许可证条款（第 3 版，或您选择的任何更新版本）重新分发和/或修改它。

本程序的发布是希望它有用，但不提供任何担保；甚至不包含适销性或特定用途适用性的默示担保。详情请参阅 GNU 通用公共许可证。

您应当已收到本程序附带的 GNU 通用公共许可证副本。如果没有，请参阅 <https://www.gnu.org/licenses/>。

本项目基于 **GNU 通用公共许可证 v3.0 或更新版本**（`GPL-3.0-or-later`）开源。完整许可证文本见 [LICENSE](LICENSE)。
