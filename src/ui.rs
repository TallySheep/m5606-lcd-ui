// SPDX-License-Identifier: GPL-3.0-or-later
use crate::config::BadgeMode;
use crate::gfx::*;
use crate::lcd::{Framebuffer, LCD_H, LCD_W};
use crate::telemetry::Telemetry;

pub const NUM_PAGES: usize = 4;

pub fn render_page(fb: &mut Framebuffer, page: usize, t: &Telemetry, cf_mode: BadgeMode) {
    fb.clear(COL_BG);
    draw_status_bar(fb, t);
    match page % NUM_PAGES {
        0 => draw_page_overview(fb, t),
        1 => draw_page_cellular(fb, t),
        2 => draw_page_system(fb, t, cf_mode),
        _ => draw_page_wifi(fb, t),
    }
    draw_pager(fb, page % NUM_PAGES);
}

fn draw_status_bar(fb: &mut Framebuffer, t: &Telemetry) {
    // Top bar: y=2..16
    let rat_str = if t.rat.is_empty() { "..." } else { &t.rat };
    let rat_disp = trunc_str(rat_str, 6);
    let rat_w = text_width(&rat_disp, 1) + 6;
    let rat_col = if rat_str.starts_with("5G") {
        COL_CYAN
    } else if rat_str.starts_with("4G") {
        COL_OK
    } else {
        COL_ERR
    };
    fill_round_rect(fb, 4, 2, rat_w, 13, COL_PILL_BG, None);
    draw_text(fb, 7, 5, &rat_disp, rat_col, 1);

    // Signal bars
    let sig_x = 4 + rat_w + 3;
    let sig_col = match t.signal_bars {
        3..=4 => COL_OK,
        2 => COL_WARN,
        1 => COL_ERR,
        _ => COL_DIM,
    };
    draw_signal_bars(fb, sig_x, 4, t.signal_bars, sig_col, COL_BAR_BG);

    // Operator short code
    let op = if t.oper_short.is_empty() { "--" } else { &t.oper_short };
    draw_text(fb, sig_x + 13, 5, op, COL_TEXT, 1);

    // Right side: SMS unread badge (if >0) + EXT SIM indicator
    let mut rx = 124;
    if t.sim_ext_locked {
        let bw = 22;
        rx -= bw;
        fill_round_rect(fb, rx, 3, bw, 11, COL_CARD, Some(COL_OK));
        draw_text(fb, rx + 2, 5, "EXT", COL_OK, 1);
        rx -= 3;
    }
    if t.unread_sms > 0 {
        let cnt = if t.unread_sms > 9 {
            "9+".to_string()
        } else {
            t.unread_sms.to_string()
        };
        let cw = text_width(&cnt, 1);
        rx -= cw;
        draw_text(fb, rx, 5, &cnt, COL_WARN, 1);
        rx -= 11;
        draw_sms_icon(fb, rx, 5, COL_WARN);
    }

    draw_hline(fb, 4, 18, 120, COL_BORDER);
}

fn draw_pager(fb: &mut Framebuffer, page: usize) {
    // Bottom indicator: y=145..153 (safe inside y<=153), centered horizontally
    // Total width: 12 + 3*4 + 3*4 = 36 px -> start at (128 - 36) / 2 = 46
    let mut x = 46;
    for i in 0..NUM_PAGES {
        if i == page {
            fill_round_rect(fb, x, 147, 12, 4, COL_CYAN, None);
            x += 16;
        } else {
            fill_round_rect(fb, x, 147, 4, 4, COL_DIM, None);
            x += 8;
        }
    }
}

fn draw_page_overview(fb: &mut Framebuffer, t: &Telemetry) {
    // Hero Speed Card: x=4, y=21, w=120, h=68
    fill_round_rect(fb, 4, 21, 120, 68, COL_CARD, Some(COL_BORDER));

    // Downlink header + band pill
    draw_arrow_down(fb, 10, 27, COL_CYAN);
    draw_text(fb, 18, 27, "DL", COL_MUTED, 1);

    let band = if t.band.is_empty() { "--" } else { &t.band };
    let bw = (text_width(band, 1) + 8).min(46);
    fill_round_rect(fb, 120 - bw, 25, bw, 11, COL_PILL_BG, None);
    draw_text(fb, 124 - bw, 27, &trunc_str(band, 6), COL_CYAN, 1);

    // Big Downlink number (scale 2) + unit (scale 1)
    let (dl_num, dl_unit) = format_speed(t.rx_bps);
    draw_text(fb, 10, 39, &dl_num, COL_TEXT, 2);
    draw_text_right(fb, 119, 46, dl_unit, COL_CYAN, 1);

    // Divider inside hero card
    draw_hline(fb, 10, 58, 108, COL_BORDER);

    // Uplink row
    draw_arrow_up(fb, 10, 64, COL_OK);
    draw_text(fb, 18, 64, "UL", COL_MUTED, 1);
    let (ul_num, ul_unit) = format_speed(t.tx_bps);
    let ul_full = format!("{} {}", ul_num, ul_unit);
    draw_text_right(fb, 119, 64, &ul_full, COL_OK, 1);

    // Subtle DL speed bar (log-ish scale up to 500 Mbps)
    let dl_mbps = (t.rx_bps as f64) * 8.0 / 1_000_000.0;
    let bar_pct = ((dl_mbps / 300.0) * 100.0).clamp(0.0, 100.0) as u8;
    draw_bar(fb, 10, 78, 108, 4, bar_pct, COL_CYAN, COL_BAR_BG);

    // Bottom 3 metric cards: y=94..141 (h=47)
    // Card A: DATA
    fill_round_rect(fb, 4, 94, 38, 47, COL_CARD, Some(COL_BORDER));
    draw_text_center(fb, 23, 99, "DATA", COL_MUTED, 1);
    let data_str = format_traffic(t.traffic_mb);
    draw_text_center(fb, 23, 114, &data_str, COL_TEXT, 1);
    draw_text_center(fb, 23, 129, "USED", COL_DIM, 1);

    // Card B: DEV (Wi-Fi + wired LAN)
    fill_round_rect(fb, 45, 94, 38, 47, COL_CARD, Some(COL_BORDER));
    draw_text_center(fb, 64, 99, "DEV", COL_MUTED, 1);
    let dev_str = format!("{}", t.sta5 + t.sta24 + t.lan_sta);
    draw_text_center(fb, 64, 110, &dev_str, COL_CYAN, 2);
    draw_text_center(fb, 64, 129, "CONN", COL_DIM, 1);

    // Card C: TEMP
    fill_round_rect(fb, 86, 94, 38, 47, COL_CARD, Some(COL_BORDER));
    draw_text_center(fb, 105, 99, "TEMP", COL_MUTED, 1);
    let temp_col = temp_color(t.temp_max);
    let temp_str = format!("{}C", t.temp_max);
    draw_text_center(fb, 105, 114, &temp_str, temp_col, 1);
    draw_text_center(fb, 105, 129, "MAX", COL_DIM, 1);
}

fn draw_page_cellular(fb: &mut Framebuffer, t: &Telemetry) {
    // Section title
    draw_text(fb, 5, 22, "CELLULAR", COL_TEXT, 1);
    let rat_r = if t.rat_raw.is_empty() { "--" } else { &t.rat_raw };
    draw_text_right(fb, 123, 22, &trunc_str(rat_r, 10), COL_CYAN, 1);

    // Card 1: Band / PCI / ARFCN / PLMN
    fill_round_rect(fb, 4, 34, 120, 32, COL_CARD, Some(COL_BORDER));
    draw_text(fb, 9, 39, "BND", COL_MUTED, 1);
    let bnd = if t.band.is_empty() { "--" } else { &t.band };
    draw_text(fb, 30, 39, &trunc_str(bnd, 5), COL_CYAN, 1);

    draw_text(fb, 68, 39, "PCI", COL_MUTED, 1);
    let pci = if t.pci.is_empty() { "--" } else { &t.pci };
    draw_text_right(fb, 119, 39, &trunc_str(pci, 4), COL_TEXT, 1);

    draw_text(fb, 9, 53, "CH", COL_MUTED, 1);
    let ch = if t.arfcn.is_empty() { "--" } else { &t.arfcn };
    draw_text(fb, 24, 53, &trunc_str(ch, 7), COL_TEXT, 1);

    draw_text_right(fb, 119, 53, &trunc_str(&t.plmn, 6), COL_MUTED, 1);

    // Card 2: RSRP / SINR / RSRQ with color bars
    fill_round_rect(fb, 4, 70, 120, 54, COL_CARD, Some(COL_BORDER));

    // RSRP (-130..-65)
    let (rsrp_txt, rsrp_pct, rsrp_col) = match t.rsrp {
        Some(v) => {
            let p = (((v + 130) * 100) / 65).clamp(0, 100) as u8;
            let c = if v >= -85 { COL_OK } else if v >= -105 { COL_WARN } else { COL_ERR };
            (format!("{} dBm", v), p, c)
        }
        None => ("-- dBm".into(), 0, COL_DIM),
    };
    draw_text(fb, 9, 75, "RSRP", COL_MUTED, 1);
    draw_text_right(fb, 119, 75, &rsrp_txt, rsrp_col, 1);
    draw_bar(fb, 9, 85, 110, 4, rsrp_pct, rsrp_col, COL_BAR_BG);

    // SINR (-5..30)
    let (sinr_txt, sinr_pct, sinr_col) = match t.sinr {
        Some(v) => {
            let p = (((v + 5) * 100) / 35).clamp(0, 100) as u8;
            let c = if v >= 15 { COL_OK } else if v >= 5 { COL_WARN } else { COL_ERR };
            (format!("{} dB", v), p, c)
        }
        None => ("-- dB".into(), 0, COL_DIM),
    };
    draw_text(fb, 9, 92, "SINR", COL_MUTED, 1);
    draw_text_right(fb, 119, 92, &sinr_txt, sinr_col, 1);
    draw_bar(fb, 9, 102, 110, 4, sinr_pct, sinr_col, COL_BAR_BG);

    // RSRQ (-20..-3)
    let (rsrq_txt, rsrq_pct, rsrq_col) = match t.rsrq {
        Some(v) => {
            let p = (((v + 20) * 100) / 17).clamp(0, 100) as u8;
            let c = if v >= -10 { COL_OK } else if v >= -15 { COL_WARN } else { COL_ERR };
            (format!("{} dB", v), p, c)
        }
        None => ("-- dB".into(), 0, COL_DIM),
    };
    draw_text(fb, 9, 109, "RSRQ", COL_MUTED, 1);
    draw_text_right(fb, 119, 109, &rsrq_txt, rsrq_col, 1);
    draw_bar(fb, 9, 119, 110, 4, rsrq_pct, rsrq_col, COL_BAR_BG);

    // Footer: Online status + session duration
    fill_round_rect(fb, 4, 128, 120, 14, COL_CARD_ALT, Some(COL_BORDER));
    let st_col = if t.online { COL_OK } else { COL_ERR };
    fill_rect(fb, 9, 133, 4, 4, st_col);
    draw_text(fb, 16, 132, if t.online { "ONLINE" } else { "OFFLINE" }, st_col, 1);
    draw_text_right(fb, 119, 132, &format_hms(t.connect_sec), COL_MUTED, 1);
}

fn draw_page_system(fb: &mut Framebuffer, t: &Telemetry, cf_mode: BadgeMode) {
    draw_text(fb, 5, 22, "SYSTEM", COL_TEXT, 1);
    let (mode_txt, mode_col) = if t.perf_mode {
        ("PERF", COL_CYAN)
    } else {
        ("ECO", COL_OK)
    };
    let mw = text_width(mode_txt, 1) + 6;
    fill_round_rect(fb, 124 - mw, 20, mw, 11, COL_PILL_BG, None);
    draw_text(fb, 127 - mw, 22, mode_txt, mode_col, 1);

    // Card 1: CPU & RAM
    fill_round_rect(fb, 4, 34, 120, 42, COL_CARD, Some(COL_BORDER));
    let cpu_col = if t.cpu_pct < 60 {
        COL_CYAN
    } else if t.cpu_pct < 85 {
        COL_WARN
    } else {
        COL_ERR
    };
    draw_text(fb, 9, 39, "CPU", COL_MUTED, 1);
    draw_text_right(fb, 119, 39, &format!("{}%", t.cpu_pct), cpu_col, 1);
    draw_bar(fb, 9, 49, 110, 4, t.cpu_pct, cpu_col, COL_BAR_BG);

    let mem_pct = if t.mem_total_mb > 0 {
        ((t.mem_used_mb * 100) / t.mem_total_mb).min(100) as u8
    } else {
        0
    };
    let mem_col = if mem_pct < 75 {
        COL_ACCENT
    } else if mem_pct < 90 {
        COL_WARN
    } else {
        COL_ERR
    };
    draw_text(fb, 9, 57, "RAM", COL_MUTED, 1);
    draw_text_right(
        fb,
        119,
        57,
        &format!("{}/{}M", t.mem_used_mb, t.mem_total_mb),
        mem_col,
        1,
    );
    draw_bar(fb, 9, 67, 110, 4, mem_pct, mem_col, COL_BAR_BG);

    // Card 2: Thermals (SoC / NRCP / PA5G)
    fill_round_rect(fb, 4, 80, 120, 36, COL_CARD, Some(COL_BORDER));
    draw_text(fb, 9, 84, "THERMAL", COL_MUTED, 1);

    draw_text_center(fb, 24, 95, "SoC", COL_DIM, 1);
    draw_text_center(fb, 24, 105, &format!("{}C", t.temp_soc), temp_color(t.temp_soc), 1);

    draw_text_center(fb, 64, 95, "NRCP", COL_DIM, 1);
    draw_text_center(fb, 64, 105, &format!("{}C", t.temp_nrcp), temp_color(t.temp_nrcp), 1);

    draw_text_center(fb, 104, 95, "PA5G", COL_DIM, 1);
    draw_text_center(fb, 104, 105, &format!("{}C", t.temp_pa5g), temp_color(t.temp_pa5g), 1);

    // Card 3: Security/Tweaks status + uptime
    fill_round_rect(fb, 4, 120, 120, 22, COL_CARD_ALT, Some(COL_BORDER));
    let sim_col = if t.sim_ext_locked { COL_OK } else { COL_WARN };
    fill_round_rect(fb, 8, 125, 24, 12, COL_CARD, Some(sim_col));
    draw_text(fb, 11, 128, if t.sim_ext_locked { "EXT" } else { "INT" }, sim_col, 1);

    let cf_state = match cf_mode {
        BadgeMode::Hide => None,
        BadgeMode::Show => Some(t.cloud_filter == Some(true)),
        BadgeMode::Auto => t.cloud_filter,
    };
    if let Some(ok) = cf_state {
        let cf_col = if ok { COL_OK } else { COL_ERR };
        fill_round_rect(fb, 36, 125, 20, 12, COL_CARD, Some(cf_col));
        draw_text(fb, 40, 128, "CF", cf_col, 1);
    }

    draw_text_right(fb, 119, 128, &format!("UP {}", format_uptime(t.uptime_sec)), COL_MUTED, 1);
}

fn draw_page_wifi(fb: &mut Framebuffer, t: &Telemetry) {
    // Strictly NO passwords, NO QR codes
    draw_text(fb, 5, 22, "WI-FI", COL_TEXT, 1);
    let ip = if t.lan_ip.is_empty() { "192.168.1.1" } else { &t.lan_ip };
    draw_text_right(fb, 123, 22, &trunc_str(ip, 15), COL_CYAN, 1);

    // Card 1: 5 GHz
    fill_round_rect(fb, 4, 35, 120, 41, COL_CARD, Some(COL_BORDER));
    draw_text(fb, 9, 40, "5GHz", COL_CYAN, 1);
    let (s5_txt, s5_col) = if t.wifi5_on { ("ON", COL_OK) } else { ("OFF", COL_ERR) };
    fill_round_rect(fb, 38, 38, 22, 11, COL_CARD_ALT, Some(s5_col));
    draw_text_center(fb, 49, 40, s5_txt, s5_col, 1);
    draw_text_right(fb, 119, 40, &format!("{} STA", t.sta5), COL_MUTED, 1);

    draw_hline(fb, 9, 53, 110, COL_BORDER);
    let ssid5 = if t.ssid5.is_empty() { "(none)" } else { &t.ssid5 };
    draw_text(fb, 9, 60, &trunc_str(ssid5, 18), if t.wifi5_on { COL_TEXT } else { COL_DIM }, 1);

    // Card 2: 2.4 GHz
    fill_round_rect(fb, 4, 80, 120, 41, COL_CARD, Some(COL_BORDER));
    draw_text(fb, 9, 85, "2.4G", COL_ACCENT, 1);
    let (s2_txt, s2_col) = if t.wifi24_on { ("ON", COL_OK) } else { ("OFF", COL_ERR) };
    fill_round_rect(fb, 38, 83, 22, 11, COL_CARD_ALT, Some(s2_col));
    draw_text_center(fb, 49, 85, s2_txt, s2_col, 1);
    draw_text_right(fb, 119, 85, &format!("{} STA", t.sta24), COL_MUTED, 1);

    draw_hline(fb, 9, 98, 110, COL_BORDER);
    let ssid24 = if t.ssid24.is_empty() { "(none)" } else { &t.ssid24 };
    draw_text(fb, 9, 105, &trunc_str(ssid24, 18), if t.wifi24_on { COL_TEXT } else { COL_DIM }, 1);

    // Footer: LAN / Total devices (Wi-Fi + LAN)
    fill_round_rect(fb, 4, 125, 120, 17, COL_CARD_ALT, Some(COL_BORDER));
    let eth_col = if t.eth_up { COL_OK } else { COL_DIM };
    fill_rect(fb, 9, 132, 4, 4, eth_col);
    let lan_txt = if t.eth_up {
        format!("LAN:{}", t.lan_sta)
    } else {
        "LAN:--".to_string()
    };
    draw_text(fb, 16, 130, &lan_txt, eth_col, 1);

    draw_text_right(
        fb,
        119,
        130,
        &format!("ALL:{}", t.sta5 + t.sta24 + t.lan_sta),
        COL_CYAN,
        1,
    );
}

/// Hardware alignment & color verification pattern (`--test-pattern`).
pub fn render_test_pattern(fb: &mut Framebuffer) {
    fb.clear(COL_BG);
    // Outer full 128x160 border in white
    draw_rect(fb, 0, 0, LCD_W as i32, LCD_H as i32, COL_TEXT);
    // Safe-area box (x=4..123, y=2..153) in cyan
    draw_rect(fb, 4, 2, 120, 152, COL_CYAN);
    draw_text_center(fb, 64, 12, "M5606 LCD", COL_TEXT, 2);
    draw_text_center(fb, 64, 34, "128x160 RGB565", COL_CYAN, 1);

    // Color swatches: R, G, B, Cyan, Amber, White
    let swatches = [
        (rgb565(255, 0, 0), "R"),
        (rgb565(0, 255, 0), "G"),
        (rgb565(0, 0, 255), "B"),
        (COL_CYAN, "C"),
        (COL_WARN, "Y"),
        (COL_TEXT, "W"),
    ];
    for (i, &(col, lbl)) in swatches.iter().enumerate() {
        let x = 8 + (i as i32) * 19;
        fill_rect(fb, x, 50, 16, 26, col);
        draw_text_center(fb, x + 8, 80, lbl, COL_TEXT, 1);
    }
    draw_text(fb, 8, 98, "OUTER: 0..127", COL_MUTED, 1);
    draw_text(fb, 8, 110, "SAFE:  4..123", COL_CYAN, 1);
    draw_text(fb, 8, 122, "Y-MAX: 0..153", COL_CYAN, 1);
    draw_text_center(fb, 64, 140, "RUST MUSL OK", COL_OK, 1);
}

fn temp_color(c: i32) -> u16 {
    if c <= 0 {
        COL_DIM
    } else if c < 55 {
        COL_OK
    } else if c < 70 {
        COL_WARN
    } else {
        COL_ERR
    }
}

fn format_speed(bps: u64) -> (String, &'static str) {
    let bits = (bps as f64) * 8.0;
    if bits >= 1_000_000_000.0 {
        (format!("{:.2}", bits / 1_000_000_000.0), "Gbps")
    } else if bits >= 100_000_000.0 {
        (format!("{:.0}", bits / 1_000_000.0), "Mbps")
    } else if bits >= 1_000_000.0 {
        (format!("{:.1}", bits / 1_000_000.0), "Mbps")
    } else if bits >= 1_000.0 {
        (format!("{:.0}", bits / 1_000.0), "Kbps")
    } else {
        ("0.0".to_string(), "Kbps")
    }
}

fn format_traffic(mb: u64) -> String {
    if mb >= 1024 * 100 {
        format!("{:.0}G", mb as f64 / 1024.0)
    } else if mb >= 1024 {
        format!("{:.1}G", mb as f64 / 1024.0)
    } else {
        format!("{}M", mb)
    }
}

fn format_hms(sec: u64) -> String {
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h >= 100 {
        format!("{}h{:02}m", h, m)
    } else {
        format!("{:02}:{:02}:{:02}", h, m, s)
    }
}

fn format_uptime(sec: u64) -> String {
    let d = sec / 86400;
    let h = (sec % 86400) / 3600;
    let m = (sec % 3600) / 60;
    if d > 0 {
        format!("{}d{:02}h", d, h)
    } else {
        format!("{:02}:{:02}", h, m)
    }
}
