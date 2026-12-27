# m5606-lcd-ui

**English** | [简体中文](README.zh-CN.md)

A lightweight, pure-Rust physical LCD UI for the **M5606 5G CPE** (`ST7735S` SPI LCD via `/dev/bsp_lcd`).

![Preview](assets/preview-sheet.png)

## Highlights

- **Zero dependencies**: Built purely with the Rust standard library — no external crates, no `liblvgl.so` or proprietary vendor libraries required.
- **Tiny footprint**: ~485 KB statically linked `aarch64-unknown-linux-musl` binary, **~0.5 MB RSS** (vs. ~6.8 MB for stock `mmi_lcd`).
- **Low overhead & clean `dmesg`**: Keeps `/dev/bsp_lcd` mapped persistently and flushes only the dirty bounding rectangle on change.
- **Non-invasive & reversible**: Leaves `/usr/sbin/mmi_lcd` completely untouched, backs up `/etc/syslaunchd.conf` (commenting out only the `mmi_lcd` stanza to eliminate the boot splash), leaves `/` mounted read-only, and includes a zero-polling crash supervisor with automatic circuit-breaker fallback to stock `mmi_lcd`.
- **Privacy-first**: Displays Wi-Fi SSIDs and connection counts only — no passwords and no QR codes. Never switches SIM slots or modifies network selection settings.

## Tested Hardware & Firmware

- **Device**: M5606 5G CPE (`M5606-CU_V1.2`, Unisoc UDX710, `aarch64`, Linux `4.14.98`)
- **Firmware**: `20250918.1219` (`20250918035525`)

> **Note for other firmware builds**: Always run `--test-pattern` first to verify visible boundaries, RGB565 byte order, and backlight GPIO before enabling boot auto-start.

## Hardware ABI

| Component | Details |
|---|---|
| Panel / Driver | `ST7735S` on `spi0.0` (`spi_lcd`, max 50 MHz) |
| Device Node | `/dev/bsp_lcd` (char `235:0`; no `/dev/fb0`) |
| Resolution | `128 × 160` portrait, `mmap(NULL, 0xa000, PROT_READ\|PROT_WRITE, MAP_SHARED, fd, 0)` |
| Pixel Format | 16-bit **RGB565 big-endian** (`[hi, lo]`), dirty rect packed contiguously from `mmap[0]` |
| Refresh IOCTL | `ioctl(fd, 0x5d09, &area)` with `struct { uint16_t x1, y1, x2, y2; }` (inclusive) |
| Backlight Control | `/sys/class/gpio/gpio222/value` (`gpiochip128 + gpio-bl 94 = 222`), plus `ioctl(fd, 0x5d02)` on wake |
| Physical Button | `/dev/input/event0` (`gpio-keys`): `KEY_MENU` (`139`, `Wps Key`) and `KEY_POWER` (`116`) |

## Pages & Single-Button Controls

1. **Overview**: RAT pill (`5G SA`/`4G`/`NO SVC`), signal bars, operator, unread SMS badge, `EXT` SIM lock badge, live DL/UL speed, band pill, total data used, online device count (Wi-Fi + LAN), max temperature.
2. **Cellular**: `NR5G-SA`/`LTE`, band, PCI, ARFCN, PLMN, RSRP / SINR / RSRQ color bars, online status & session duration.
3. **System**: CPU %, RAM used/total, `SoC` / `NRCP` / `PA5G` temperatures, `PERF`/`ECO` mode, `EXT` lock badge, optional `CF` badge (`cloud_filter_badge=auto`), uptime.
4. **Wi-Fi**: 5 GHz & 2.4 GHz on/off, SSID, STA counts, LAN IP, wired LAN client count & total devices (no passwords, no QR codes).

**Button behavior**:
- Screen off + **short press**: wake screen only (does not skip page).
- Screen on + **short press**: cycle pages (`1 → 2 → 3 → 4 → 1`).
- **Long press** (`2s` default): manual sleep immediately (never powers off the CPE).
- Auto screen-off after `60s` of inactivity; resets to Page 1 on next wake.

## Quick Install (from Release)

Download `m5606-lcd-ui-<version>-aarch64-musl.tar.gz` from GitHub Releases, copy it to `/tmp` on your M5606 (via SSH/SCP), then run:

```sh
cd /tmp
tar -xzf m5606-lcd-ui-*-aarch64-musl.tar.gz
cd m5606-lcd-ui-*-aarch64-musl
sh scripts/install.sh
```

The installer verifies `aarch64` and `/dev/bsp_lcd`, backs up stock `/usr/sbin/mmi_lcd` and `/etc/syslaunchd.conf` into `/mnt/data/m5606-lcd-ui/backup/`, comments out only the `mmi_lcd` daemon stanza in `/etc/syslaunchd.conf` (preventing stock UI flash on boot), preserves any existing `config.conf`, installs the boot hook (`/etc/init.d/m5606-lcd-ui` + `/etc/rc5.d/S99zz-m5606-lcd-ui`), remounts `/` read-only, and starts the supervised UI.

## Build from Source

Requires Rust with the `aarch64-unknown-linux-musl` target (uses bundled `rust-lld` configured in `.cargo/config.toml`):

```bash
rustup target add aarch64-unknown-linux-musl
cargo build --release --locked --target aarch64-unknown-linux-musl

# Optional: generate offline PPM previews and contact sheet
cargo run --locked -- --dump-ppm preview
python3 make_sheet.py
```

Artifact: `target/aarch64-unknown-linux-musl/release/m5606-lcd-ui`

## Configuration (`/mnt/data/m5606-lcd-ui/config.conf`)

| Key | Default | Description |
|---|---|---|
| `screen_timeout_sec` | `60` | Auto screen-off timeout (`10..3600` s) |
| `long_press_ms` | `2000` | Long-press threshold for manual sleep (`500..5000` ms) |
| `refresh_ms` | `1000` | UI refresh interval while screen is on (`250..5000` ms) |
| `wan_iface` | `sipa_eth0` | Cellular WAN interface for DL/UL throughput |
| `backlight_gpio` | `/sys/class/gpio/gpio222/value` | Backlight sysfs GPIO path |
| `cloud_filter_badge` | `auto` | Optional `CF` badge on System page: `auto` \| `show` \| `hide` |

Restart after editing: `/etc/init.d/m5606-lcd-ui restart`

## Service Management & Rollback

```sh
/etc/init.d/m5606-lcd-ui status
/etc/init.d/m5606-lcd-ui restart
/etc/init.d/m5606-lcd-ui stop
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh test       # Alignment & color test pattern
```

To uninstall and restore stock `/usr/sbin/mmi_lcd`:

```sh
/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh rollback
# Or remove /mnt/data/m5606-lcd-ui completely:
sh scripts/uninstall.sh --purge
```

## Disclaimer & License

Use at your own risk. This is an independent community project not affiliated with the device manufacturer or chipset vendor. No proprietary firmware binaries, fonts, or assets are included.

Copyright (C) 2026 m5606-lcd-ui contributors

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

You should have received a copy of the GNU General Public License along with this program. If not, see <https://www.gnu.org/licenses/>.

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full license text.
