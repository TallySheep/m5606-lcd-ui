[**简体中文**](README.md) | [English](README.en.md)

# m5606-lcd-ui

适用于 **M5606 5G CPE** 的轻量级纯 Rust 物理 LCD 状态界面（通过 `/dev/bsp_lcd` 驱动 `ST7735S` SPI 屏幕）。

![预览](assets/preview-sheet.png)

## 项目亮点

- **零依赖**：完全使用 Rust 标准库实现——不需要任何第三方 crate，也不依赖 `liblvgl.so` 或厂商私有库。
- **体积极小**：静态链接的 `aarch64-unknown-linux-musl` 二进制约 485 KB，常驻内存 **约 0.5 MB RSS**（原厂 `mmi_lcd` 约 6.8 MB）。
- **低开销、日志干净**：持续映射 `/dev/bsp_lcd`，仅在画面变化时刷新增量区域的边界矩形，不产生额外 `dmesg` 噪声。
- **非侵入式**：不修改 `/usr/sbin/mmi_lcd` 或 `/etc/syslaunchd.conf`，安装完成后保持 `/` 为只读挂载；内置零轮询崩溃守护进程，连续崩溃时自动熔断并回退到原厂 `mmi_lcd`。
- **隐私优先**：只显示 Wi-Fi SSID 和连接数——不显示密码，不生成二维码；不切换 SIM 卡槽，也不修改网络选择设置。

## 已验证的硬件与固件

- **设备**：M5606 5G CPE（`M5606-CU_V1.2`，紫光展锐 Unisoc UDX710，`aarch64`，Linux `4.14.98`）
- **固件**：`20250918.1219`（`20250918035525`）

> **其他固件版本请注意**：启用开机自启前，务必先运行 `--test-pattern`，确认屏幕可见边界、RGB565 字节序和背光 GPIO 均正常。

## 硬件接口（ABI）

| 组件 | 说明 |
|---|---|
| 屏幕 / 驱动 | `spi0.0` 上的 `ST7735S`（`spi_lcd`，最高 50 MHz） |
| 设备节点 | `/dev/bsp_lcd`（字符设备 `235:0`，无 `/dev/fb0`） |
| 分辨率 | `128 × 160` 竖屏，`mmap(NULL, 0xa000, PROT_READ\|PROT_WRITE, MAP_SHARED, fd, 0)` |
| 像素格式 | 16 位 **RGB565 大端序**（`[hi, lo]`），脏矩形像素从 `mmap[0]` 起连续排列 |
| 刷新 IOCTL | `ioctl(fd, 0x5d09, &area)`，结构体 `struct { uint16_t x1, y1, x2, y2; }`（闭区间） |
| 背光控制 | `/sys/class/gpio/gpio222/value`（`gpiochip128 + gpio-bl 94 = 222`），唤醒时还会调用 `ioctl(fd, 0x5d02)` |
| 物理按键 | `/dev/input/event0`（`gpio-keys`）：`KEY_MENU`（`139`，`Wps Key`）和 `KEY_POWER`（`116`） |

## 页面与单键操作

1. **概览**：网络制式标签（`5G SA`/`4G`）、信号格、运营商、未读短信角标、`EXT` SIM 锁定角标、实时上下行速率、频段标签、累计流量、Wi-Fi 连接数、最高温度。
2. **蜂窝网络**：`NR5G-SA`/`LTE`、频段、PCI、ARFCN、PLMN、RSRP / SINR / RSRQ 彩色信号条、在线状态与连接时长。
3. **系统**：CPU 占用率、内存已用/总量、`SoC` / `NRCP` / `PA5G` 温度、`PERF`/`ECO` 模式、`EXT` 锁定角标、可选 `CF` 角标（`cloud_filter_badge=auto`）、运行时长。
4. **Wi-Fi**：5 GHz 与 2.4 GHz 开关状态、SSID、连接数、LAN IP、`ETH` / `USB` 连接状态（不显示密码，不生成二维码）。

**按键行为**：
- 息屏 + **短按**：仅点亮屏幕（不会跳过当前页）。
- 亮屏 + **短按**：循环切换页面（`1 → 2 → 3 → 4 → 1`）。
- **长按**（默认 `2s`）：立即手动息屏（绝不会关闭 CPE）。
- 无操作 `60s` 后自动息屏；再次唤醒时回到第 1 页。

## 快速安装（从 Release 下载）

从 GitHub Releases 下载 `m5606-lcd-ui-<version>-aarch64-musl.tar.gz`，通过 SSH/SCP 复制到 M5606 的 `/tmp`，然后执行：

```sh
cd /tmp
tar -xzf m5606-lcd-ui-*-aarch64-musl.tar.gz
cd m5606-lcd-ui-*-aarch64-musl
sh scripts/install.sh
```

安装脚本会校验 `aarch64` 架构和 `/dev/bsp_lcd`，将原厂 `/usr/sbin/mmi_lcd` 和 `/etc/syslaunchd.conf` 备份到 `/mnt/data/m5606-lcd-ui/backup/`，保留已有的 `config.conf`，临时将 `/` 重新挂载为可写以安装启动钩子（`/etc/init.d/m5606-lcd-ui` + `/etc/rc5.d/S99zz-m5606-lcd-ui`），完成后恢复 `/` 为只读并启动带崩溃守护的 UI。

## 从源码构建

需要安装 Rust 以及 `aarch64-unknown-linux-musl` 目标（`.cargo/config.toml` 中已配置使用内置的 `rust-lld`）：

```bash
rustup target add aarch64-unknown-linux-musl
cargo build --release --locked --target aarch64-unknown-linux-musl

# 可选：生成离线 PPM 预览图和拼图
cargo run --locked -- --dump-ppm preview
python3 make_sheet.py
```

构建产物：`target/aarch64-unknown-linux-musl/release/m5606-lcd-ui`

## 配置说明（`/mnt/data/m5606-lcd-ui/config.conf`）

| 配置项 | 默认值 | 说明 |
|---|---|---|
| `screen_timeout_sec` | `60` | 自动息屏超时（`10..3600` 秒） |
| `long_press_ms` | `2000` | 手动息屏的长按阈值（`500..5000` 毫秒） |
| `refresh_ms` | `1000` | 亮屏时的界面刷新间隔（`250..5000` 毫秒） |
| `wan_iface` | `sipa_eth0` | 用于计算上下行速率的蜂窝 WAN 网卡 |
| `backlight_gpio` | `/sys/class/gpio/gpio222/value` | 背光 sysfs GPIO 路径 |
| `cloud_filter_badge` | `auto` | 系统页可选的 `CF` 角标：`auto` \| `show` \| `hide` |

修改后重启服务：`/etc/init.d/m5606-lcd-ui restart`

## 服务管理与回滚

```sh
/etc/init.d/m5606-lcd-ui status
/etc/init.d/m5606-lcd-ui restart
/etc/init.d/m5606-lcd-ui stop
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh test       # 屏幕对齐与颜色测试图案
```

卸载并恢复原厂 `/usr/sbin/mmi_lcd`：

```sh
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh rollback
# 或者彻底删除 /mnt/data/m5606-lcd-ui：
sh scripts/uninstall.sh --purge
```

在 Windows PowerShell 中远程回滚：

```powershell
powershell -ExecutionPolicy Bypass -File .\rollback.ps1 -HostIp 192.168.1.1
# 可选：指定自定义 SSH 密钥
powershell -ExecutionPolicy Bypass -File .\rollback.ps1 -HostIp 192.168.1.1 -KeyPath C:\path\to\key
```

## 免责声明与许可

使用风险自负。本项目是独立的社区项目，与设备制造商或芯片厂商无关。仓库不包含任何私有固件二进制、字体或素材。

Copyright (C) 2026 m5606-lcd-ui contributors

本项目是自由软件：你可以根据自由软件基金会发布的 [GNU General Public License](LICENSE) 条款重新分发和/或修改它，许可证版本为第 3 版或（由你选择）任何更高版本。

本项目按“现状”分发，不提供任何担保，包括适销性或特定用途适用性的暗示担保。详情请参阅 [GNU General Public License 第 3 版](LICENSE)。
