// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeMode {
    Auto,
    Show,
    Hide,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub screen_timeout_sec: u64,
    pub long_press_ms: u64,
    pub refresh_ms: u64,
    pub x_offset: i32,
    pub y_offset: i32,
    pub wan_iface: String,
    pub backlight_gpio: String,
    pub cloud_filter_badge: BadgeMode,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            screen_timeout_sec: 60,
            long_press_ms: 2000,
            refresh_ms: 1000,
            x_offset: 0,
            y_offset: 0,
            wan_iface: "sipa_eth0".to_string(),
            backlight_gpio: "/sys/class/gpio/gpio222/value".to_string(),
            cloud_filter_badge: BadgeMode::Auto,
        }
    }
}

impl Config {
    pub fn load(path: &str) -> Self {
        let mut cfg = Self::default();
        let Ok(content) = fs::read_to_string(path) else {
            return cfg;
        };
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                match k {
                    "screen_timeout_sec" => {
                        if let Ok(n) = v.parse::<u64>() {
                            cfg.screen_timeout_sec = n.clamp(10, 3600);
                        }
                    }
                    "long_press_ms" => {
                        if let Ok(n) = v.parse::<u64>() {
                            cfg.long_press_ms = n.clamp(500, 5000);
                        }
                    }
                    "refresh_ms" => {
                        if let Ok(n) = v.parse::<u64>() {
                            cfg.refresh_ms = n.clamp(250, 5000);
                        }
                    }
                    "x_offset" => {
                        if let Ok(n) = v.parse::<i32>() {
                            cfg.x_offset = n.clamp(-16, 16);
                        }
                    }
                    "y_offset" => {
                        if let Ok(n) = v.parse::<i32>() {
                            cfg.y_offset = n.clamp(-16, 16);
                        }
                    }
                    "wan_iface" => {
                        if !v.is_empty() {
                            cfg.wan_iface = v.to_string();
                        }
                    }
                    "backlight_gpio" => {
                        if !v.is_empty() {
                            cfg.backlight_gpio = v.to_string();
                        }
                    }
                    "cloud_filter_badge" => {
                        cfg.cloud_filter_badge = match v.to_ascii_lowercase().as_str() {
                            "show" | "on" | "1" => BadgeMode::Show,
                            "hide" | "off" | "0" => BadgeMode::Hide,
                            _ => BadgeMode::Auto,
                        };
                    }
                    _ => {}
                }
            }
        }
        cfg
    }
}
