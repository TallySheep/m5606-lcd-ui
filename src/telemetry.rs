// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;
use std::process::Command;
use std::time::{Instant, SystemTime};

#[derive(Debug, Clone, Default)]
pub struct Telemetry {
    // Cellular
    pub rat: String,          // e.g. "5G SA", "4G LTE", "NO SVC"
    pub rat_raw: String,      // e.g. "NR5G-SA"
    pub oper_short: String,   // "CT", "CM", "CU", "CBN", "--"
    pub plmn: String,         // "46011"
    pub band: String,         // "N78", "B3"
    pub arfcn: String,        // "627264"
    pub pci: String,          // "123"
    pub rsrp: Option<i32>,    // dBm, e.g. -84
    pub rsrq: Option<i32>,    // dB, e.g. -10
    pub sinr: Option<i32>,    // dB, e.g. 18
    pub signal_bars: u8,      // 0..=4
    pub online: bool,
    pub sim_absent: bool,
    pub connect_sec: u64,
    pub sim_ext_locked: bool, // sim_select == 0 && auto_select == 0

    // Traffic & Speed
    pub rx_bps: u64,          // bytes/sec
    pub tx_bps: u64,          // bytes/sec
    pub traffic_mb: u64,      // total used MB

    // SMS
    pub unread_sms: u32,

    // System
    pub cpu_pct: u8,
    pub mem_used_mb: u32,
    pub mem_total_mb: u32,
    pub temp_soc: i32,        // °C
    pub temp_nrcp: i32,       // °C
    pub temp_pa5g: i32,       // °C
    pub temp_max: i32,        // °C
    pub uptime_sec: u64,
    pub perf_mode: bool,      // speedtest_enable==1 or performance gov
    pub cloud_filter: Option<bool>, // Some(true)=running, Some(false)=installed/stopped, None=not installed

    // Wi-Fi & LAN (NO passwords, NO QR)
    pub wifi5_on: bool,
    pub wifi24_on: bool,
    pub ssid5: String,
    pub ssid24: String,
    pub sta5: u32,
    pub sta24: u32,
    pub lan_sta: u32,
    pub lan_ip: String,
    pub eth_up: bool,
}

impl Telemetry {
    pub fn sample_demo() -> Self {
        Self {
            rat: "5G SA".into(),
            rat_raw: "NR5G-SA".into(),
            oper_short: "CT".into(),
            plmn: "46011".into(),
            band: "N78".into(),
            arfcn: "627264".into(),
            pci: "128".into(),
            rsrp: Some(-84),
            rsrq: Some(-10),
            sinr: Some(21),
            signal_bars: 4,
            online: true,
            sim_absent: false,
            connect_sec: 6135,
            sim_ext_locked: true,
            rx_bps: 38_400_000, // ~307.2 Mbps
            tx_bps: 6_250_000,  // ~50.0 Mbps
            traffic_mb: 14_820, // 14.5 GB
            unread_sms: 1,
            cpu_pct: 18,
            mem_used_mb: 118,
            mem_total_mb: 194,
            temp_soc: 44,
            temp_nrcp: 45,
            temp_pa5g: 41,
            temp_max: 45,
            uptime_sec: 95200,
            perf_mode: true,
            cloud_filter: Some(true),
            wifi5_on: true,
            wifi24_on: true,
            ssid5: "M5606-5G".into(),
            ssid24: "M5606-2.4G".into(),
            sta5: 3,
            sta24: 2,
            lan_sta: 1,
            lan_ip: "192.168.1.1".into(),
            eth_up: true,
        }
    }
}

pub struct Collector {
    wan_iface: String,
    prev_rx: u64,
    prev_tx: u64,
    prev_net_ts: Option<Instant>,
    prev_cpu_total: u64,
    prev_cpu_idle: u64,
    last_med_ts: Option<Instant>,
    last_slow_ts: Option<Instant>,
    last_sms_mtime: Option<SystemTime>,
}

impl Collector {
    pub fn new(wan_iface: &str) -> Self {
        Self {
            wan_iface: wan_iface.to_string(),
            prev_rx: 0,
            prev_tx: 0,
            prev_net_ts: None,
            prev_cpu_total: 0,
            prev_cpu_idle: 0,
            last_med_ts: None,
            last_slow_ts: None,
            last_sms_mtime: None,
        }
    }

    pub fn update(&mut self, t: &mut Telemetry, screen_on: bool, force_slow: bool) {
        self.read_net_speed(t);
        self.read_cpu(t);
        self.read_mem(t);
        self.read_thermals(t);
        self.read_uptime(t);

        let med_interval = if screen_on { 3 } else { 20 };
        let do_med = self
            .last_med_ts
            .map(|ts| ts.elapsed().as_secs() >= med_interval)
            .unwrap_or(true);
        if do_med {
            self.last_med_ts = Some(Instant::now());
            self.read_uci_configs(t);
            self.read_lan_and_links(t);
            self.read_sys_flags(t);
            self.read_ubus_sta(t);
            t.lan_sta = if t.eth_up {
                count_tether_arp_macs().saturating_sub(t.sta5 + t.sta24)
            } else {
                0
            };
            self.read_ubus_nwinfo(t);
            self.read_sms_unread(t);
        }

        let slow_interval = if screen_on { 6 } else { 30 };
        let do_slow = force_slow
            || self
                .last_slow_ts
                .map(|ts| ts.elapsed().as_secs() >= slow_interval)
                .unwrap_or(true);
        if do_slow {
            self.last_slow_ts = Some(Instant::now());
            self.read_qeng(t);
            self.read_ubus_status_info(t);
        }
    }

    fn read_net_speed(&mut self, t: &mut Telemetry) {
        let Ok(content) = fs::read_to_string("/proc/net/dev") else {
            return;
        };
        let mut rx = 0u64;
        let mut tx = 0u64;
        let mut found = false;
        for line in content.lines() {
            if let Some((iface, rest)) = line.split_once(':') {
                if iface.trim() == self.wan_iface {
                    let cols: Vec<&str> = rest.split_whitespace().collect();
                    if cols.len() >= 9 {
                        rx = cols[0].parse().unwrap_or(0);
                        tx = cols[8].parse().unwrap_or(0);
                        found = true;
                        break;
                    }
                }
            }
        }
        if !found {
            return;
        }
        let now = Instant::now();
        if let Some(prev_ts) = self.prev_net_ts {
            let dt = now.duration_since(prev_ts).as_secs_f64();
            if dt >= 0.2 {
                let drx = rx.saturating_sub(self.prev_rx);
                let dtx = tx.saturating_sub(self.prev_tx);
                t.rx_bps = (drx as f64 / dt) as u64;
                t.tx_bps = (dtx as f64 / dt) as u64;
            }
        }
        self.prev_rx = rx;
        self.prev_tx = tx;
        self.prev_net_ts = Some(now);
    }

    fn read_cpu(&mut self, t: &mut Telemetry) {
        let Ok(content) = fs::read_to_string("/proc/stat") else {
            return;
        };
        let Some(first) = content.lines().next() else {
            return;
        };
        let nums: Vec<u64> = first
            .split_whitespace()
            .skip(1)
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() < 4 {
            return;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();
        if self.prev_cpu_total > 0 && total > self.prev_cpu_total {
            let dt = total - self.prev_cpu_total;
            let di = idle.saturating_sub(self.prev_cpu_idle);
            let busy = dt.saturating_sub(di);
            t.cpu_pct = ((busy * 100) / dt).min(100) as u8;
        }
        self.prev_cpu_total = total;
        self.prev_cpu_idle = idle;
    }

    fn read_mem(&self, t: &mut Telemetry) {
        let Ok(content) = fs::read_to_string("/proc/meminfo") else {
            return;
        };
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        let mut free_kb = 0u64;
        let mut cached_kb = 0u64;
        for line in content.lines() {
            let mut it = line.split_whitespace();
            let Some(k) = it.next() else { continue };
            let val: u64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            match k {
                "MemTotal:" => total_kb = val,
                "MemAvailable:" => avail_kb = val,
                "MemFree:" => free_kb = val,
                "Cached:" => cached_kb = val,
                _ => {}
            }
        }
        if total_kb > 0 {
            let avail = if avail_kb > 0 { avail_kb } else { free_kb + cached_kb };
            t.mem_total_mb = (total_kb / 1024) as u32;
            t.mem_used_mb = (total_kb.saturating_sub(avail) / 1024) as u32;
        }
    }

    fn read_thermals(&self, t: &mut Telemetry) {
        let mut max_c = 0i32;
        for i in 0..10 {
            let base = format!("/sys/class/thermal/thermal_zone{}", i);
            let Ok(kind) = fs::read_to_string(format!("{}/type", base)) else {
                continue;
            };
            let Ok(raw) = fs::read_to_string(format!("{}/temp", base)) else {
                continue;
            };
            let Ok(milli) = raw.trim().parse::<i32>() else {
                continue;
            };
            let c = (milli + 500) / 1000;
            if c > max_c && c < 130 {
                max_c = c;
            }
            let kind = kind.trim();
            if kind.starts_with("soc") {
                t.temp_soc = c;
            } else if kind.starts_with("nrcp") {
                t.temp_nrcp = c;
            } else if kind.starts_with("pa5g") {
                t.temp_pa5g = c;
            }
        }
        if max_c > 0 {
            t.temp_max = max_c;
        }
    }

    fn read_uptime(&self, t: &mut Telemetry) {
        if let Ok(s) = fs::read_to_string("/proc/uptime") {
            if let Some(first) = s.split_whitespace().next() {
                if let Ok(f) = first.parse::<f64>() {
                    t.uptime_sec = f as u64;
                }
            }
        }
    }

    fn read_uci_configs(&self, t: &mut Telemetry) {
        // Parse /mnt/data/mifi/modem for sim_select, auto_select_network, traffic stats
        if let Ok(s) = fs::read_to_string("/mnt/data/mifi/modem") {
            let sim_sel = parse_uci_opt(&s, "main", "sim_select").unwrap_or_default();
            let auto_sel = parse_uci_opt(&s, "main", "auto_select_network").unwrap_or_default();
            t.sim_ext_locked = sim_sel == "0" && auto_sel == "0";
            if t.online {
                if let Some(ot) = parse_uci_opt(&s, "traffic", "online_time") {
                    if let Ok(n) = ot.parse::<u64>() {
                        if n > 0 {
                            t.connect_sec = n;
                        }
                    }
                }
            } else {
                t.connect_sec = 0;
            }
        }
        // Parse /mnt/data/mifi/wireless (ONLY enabled & ssid — NEVER read passphrase!)
        if let Ok(s) = fs::read_to_string("/mnt/data/mifi/wireless") {
            if let Some(ssid) = parse_uci_opt(&s, "w5g", "ssid") {
                t.ssid5 = ssid;
            }
            if let Some(ssid) = parse_uci_opt(&s, "w24g", "ssid") {
                t.ssid24 = ssid;
            }
            if let Some(en) = parse_uci_opt(&s, "w5g", "enabled") {
                t.wifi5_on = en == "1";
            }
            if let Some(en) = parse_uci_opt(&s, "w24g", "enabled") {
                t.wifi24_on = en == "1";
            }
        }
    }

    fn read_lan_and_links(&self, t: &mut Telemetry) {
        if let Ok(s) = fs::read_to_string("/mnt/data/quec_lan.ini") {
            for line in s.lines() {
                let line = line.trim();
                if let Some(v) = line.strip_prefix("host_ip=") {
                    t.lan_ip = v.trim().to_string();
                    break;
                }
            }
        }
        if t.lan_ip.is_empty() {
            t.lan_ip = "192.168.1.1".to_string();
        }
        t.eth_up = fs::read_to_string("/sys/class/net/eth0/carrier")
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
    }

    fn read_sys_flags(&self, t: &mut Telemetry) {
        t.perf_mode = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
            .map(|s| s.trim() == "performance")
            .unwrap_or(false);
        // Check if optional m5606-cloud-filter service is installed and running
        let cf_running = check_process_running("m5606-cloud-filter");
        let cf_installed = std::path::Path::new("/etc/init.d/m5606-cloud-filter").exists();
        t.cloud_filter = if cf_running {
            Some(true)
        } else if cf_installed {
            Some(false)
        } else {
            None
        };
    }

    fn read_ubus_sta(&self, t: &mut Telemetry) {
        let Some(out) = run_cmd("ubus", &["-t", "2", "call", "topapp.sta_mgr", "get_state", "{}"]) else {
            return;
        };
        if let Some(v) = json_get_int(&out, "enable24") {
            t.wifi24_on = v != 0;
        }
        if let Some(v) = json_get_int(&out, "enable5") {
            t.wifi5_on = v != 0;
        }
        if let Some(v) = json_get_int(&out, "stanum24") {
            t.sta24 = v.max(0) as u32;
        }
        if let Some(v) = json_get_int(&out, "stanum5") {
            t.sta5 = v.max(0) as u32;
        }
    }

    fn read_ubus_nwinfo(&self, t: &mut Telemetry) {
        if t.sim_absent {
            t.rat = "NO SIM".into();
            t.rat_raw = "NO SIM".into();
            t.oper_short = "--".into();
            t.plmn.clear();
            t.band = "--".into();
            t.pci = "--".into();
            t.arfcn = "--".into();
            t.online = false;
            t.connect_sec = 0;
            t.signal_bars = 0;
            t.rsrp = None;
            t.rsrq = None;
            t.sinr = None;
            return;
        }
        let Some(out) = run_cmd("ubus", &["-t", "2", "call", "topapp.modem_mgr", "get_nwinfo", "{}"]) else {
            return;
        };
        if let Some(act) = json_get_str(&out, "act") {
            let a = act.trim().to_string();
            let au = a.to_ascii_uppercase();
            t.rat_raw = a.clone();
            t.rat = if au.contains("NR5G-SA") {
                "5G SA".into()
            } else if au.contains("NR5G") || au.contains("EN-DC") {
                "5G NSA".into()
            } else if au.contains("LTE") {
                "4G LTE".into()
            } else if au.is_empty()
                || au.contains("NO")
                || au.contains("LIM")
                || au.contains("SEARCH")
            {
                t.signal_bars = 0;
                t.online = false;
                t.band = "--".into();
                t.rsrp = None;
                t.rsrq = None;
                t.sinr = None;
                "NO SVC".into()
            } else {
                au.chars().take(6).collect()
            };
        }
        if let Some(oper) = json_get_str(&out, "oper") {
            let op = oper.trim().to_string();
            t.oper_short = match op.as_str() {
                "46011" | "46003" | "46005" => "CT".into(),
                "46000" | "46002" | "46004" | "46007" | "46008" => "CM".into(),
                "46001" | "46006" | "46009" => "CU".into(),
                "46015" => "CBN".into(),
                _ if !op.is_empty() => op.chars().take(5).collect(),
                _ => "--".into(),
            };
            t.plmn = op;
        }
        if let Some(band) = json_get_str(&out, "band") {
            let b = band.trim().replace("NR ", "").replace("LTE BAND ", "B").replace("LTE ", "");
            if !b.is_empty() {
                t.band = b;
            }
        }
        if let Some(ch) = json_get_str(&out, "channel") {
            let c = ch.trim().to_string();
            if !c.is_empty() {
                t.arfcn = c;
            }
        }
    }

    fn read_qeng(&self, t: &mut Telemetry) {
        if t.sim_absent {
            return;
        }
        let Some(out) = run_cmd(
            "ubus",
            &[
                "-t",
                "2",
                "call",
                "topapp.modem_mgr",
                "send_at",
                r#"{"cmd":"AT+QENG=\"servingcell\""}"#,
            ],
        ) else {
            return;
        };
        let Some(resp) = json_get_str(&out, "resp") else {
            return;
        };
        for raw_line in resp.split("\\n") {
            let line = raw_line.replace("\\r", "").replace("\\\"", "\"");
            if !line.contains("+QENG:") || !line.contains("servingcell") {
                continue;
            }
            let parts: Vec<String> = line
                .split(',')
                .map(|p| p.trim().trim_matches('"').to_string())
                .collect();
            let state = parts.get(1).map(|s| s.as_str()).unwrap_or("");
            if state != "NOCONN" && state != "CONNECT" {
                t.online = false;
                t.signal_bars = 0;
                t.rsrp = None;
                t.rsrq = None;
                t.sinr = None;
                return;
            }
            if parts.len() >= 15 && parts[2] == "NR5G-SA" {
                t.pci = parts[7].clone();
                if !parts[9].is_empty() {
                    t.arfcn = parts[9].clone();
                }
                if !parts[10].is_empty() {
                    t.band = format!("N{}", parts[10]);
                }
                t.rsrp = parts[12].parse::<i32>().ok();
                t.rsrq = parts[13].parse::<i32>().ok();
                t.sinr = parts[14].parse::<i32>().ok();
                t.signal_bars = rsrp_to_bars(t.rsrp);
                t.online = true;
                return;
            } else if parts.len() >= 17 && parts[2] == "LTE" {
                t.pci = parts[7].clone();
                if !parts[8].is_empty() {
                    t.arfcn = parts[8].clone();
                }
                if !parts[9].is_empty() {
                    t.band = format!("B{}", parts[9]);
                }
                t.rsrp = parts[13].parse::<i32>().ok();
                t.rsrq = parts[14].parse::<i32>().ok();
                t.sinr = parts[16].parse::<i32>().ok();
                t.signal_bars = rsrp_to_bars(t.rsrp);
                t.online = true;
                return;
            }
        }
    }

    fn read_ubus_status_info(&self, t: &mut Telemetry) {
        let Some(out) = run_cmd(
            "ubus",
            &[
                "-t",
                "2",
                "call",
                "topapp.modem_mgr",
                "get_data",
                r#"{"data":"status_info"}"#,
            ],
        ) else {
            return;
        };
        if let Some(v) = json_get_int(&out, "traffic_use") {
            if v >= 0 {
                t.traffic_mb = v as u64;
            }
        }
        if let Some(v) = json_get_int(&out, "sim_status") {
            t.sim_absent = v == 0;
        }
        let registered = json_get_int(&out, "reg_status")
            .map(|v| v == 1 || v == 5)
            .unwrap_or(false);
        t.online = registered && !t.sim_absent;

        if t.sim_absent {
            t.rat = "NO SIM".into();
            t.rat_raw = "NO SIM".into();
            t.oper_short = "--".into();
            t.plmn.clear();
            t.band = "--".into();
            t.pci = "--".into();
            t.arfcn = "--".into();
            t.signal_bars = 0;
            t.rsrp = None;
            t.rsrq = None;
            t.sinr = None;
            t.connect_sec = 0;
            return;
        }
        if t.online {
            if let Some(v) = json_get_int(&out, "connect_time") {
                if v > 0 {
                    t.connect_sec = v as u64;
                }
            }
        } else {
            t.connect_sec = 0;
        }
        if t.rsrp.is_none() {
            if let Some(lv) = json_get_int(&out, "signal_level") {
                if lv > 0 {
                    t.signal_bars = (lv as u8).min(4);
                }
            }
        }
    }

    fn read_sms_unread(&mut self, t: &mut Telemetry) {
        let db = "/mnt/data/mifi_sms.db";
        let mtime = fs::metadata(db).and_then(|m| m.modified()).ok();
        if mtime.is_some() && mtime == self.last_sms_mtime {
            return;
        }
        self.last_sms_mtime = mtime;
        if let Some(out) = run_cmd(
            "sqlite3",
            &[db, "SELECT count(*) FROM sms_list WHERE state='REC UNREAD';"],
        ) {
            if let Ok(n) = out.trim().parse::<u32>() {
                t.unread_sms = n;
            }
        }
    }
}

fn rsrp_to_bars(rsrp: Option<i32>) -> u8 {
    match rsrp {
        Some(v) if v >= -85 => 4,
        Some(v) if v >= -98 => 3,
        Some(v) if v >= -110 => 2,
        Some(v) if v >= -125 => 1,
        _ => 0,
    }
}

fn run_cmd(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_uci_opt(content: &str, section: &str, option: &str) -> Option<String> {
    let mut in_sec = false;
    let sec_marker1 = format!("'{}'", section);
    let sec_marker2 = format!("\"{}\"", section);
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with("config ") {
            in_sec = line.ends_with(&sec_marker1)
                || line.ends_with(&sec_marker2)
                || line.ends_with(&format!(" {}", section));
            continue;
        }
        if in_sec && line.starts_with("option ") {
            let rest = line.strip_prefix("option ")?.trim();
            if let Some(after) = rest.strip_prefix(option) {
                if after.starts_with(' ') || after.starts_with('\t') {
                    let val = after.trim().trim_matches('\'').trim_matches('"');
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn json_get_str(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut i = 1;
    let mut out = String::new();
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            out.push('\\');
            out.push(bytes[i + 1] as char);
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            return Some(out);
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    None
}

fn json_get_int(json: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{}\":", key);
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

fn check_process_running(substr: &str) -> bool {
    let Ok(rd) = fs::read_dir("/proc") else {
        return false;
    };
    for ent in rd.flatten() {
        let name = ent.file_name();
        let s = name.to_string_lossy();
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(cmd) = fs::read(ent.path().join("cmdline")) {
            let text = String::from_utf8_lossy(&cmd);
            if text.contains(substr) {
                return true;
            }
        }
    }
    false
}

/// Count unique active ARP entries (Flags == 0x2) on the `tether` bridge.
fn count_tether_arp_macs() -> u32 {
    let Ok(content) = fs::read_to_string("/proc/net/arp") else {
        return 0;
    };
    let mut macs: Vec<String> = Vec::new();
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 6 {
            continue;
        }
        let flags = cols[2];
        let mac = cols[3].to_ascii_lowercase();
        let dev = cols[5];
        if dev == "tether" && flags == "0x2" && mac != "00:00:00:00:00:00" && !macs.contains(&mac) {
            macs.push(mac);
        }
    }
    macs.len() as u32
}
