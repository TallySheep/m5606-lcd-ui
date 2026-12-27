// SPDX-License-Identifier: GPL-3.0-or-later
mod config;
mod gfx;
mod input;
mod lcd;
mod telemetry;
mod ui;

use std::env;
use std::fs;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};

use config::Config;
use input::{ButtonAction, PowerButton};
use lcd::{BspLcd, Framebuffer};
use telemetry::{Collector, Telemetry};
use ui::NUM_PAGES;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut cfg_path = "/mnt/data/m5606-lcd-ui/config.conf".to_string();
    let mut test_pattern = false;
    let mut dump_dir: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                if i + 1 < args.len() {
                    cfg_path = args[i + 1].clone();
                    i += 1;
                }
            }
            "--test-pattern" => test_pattern = true,
            "--dump-ppm" => {
                if i + 1 < args.len() {
                    dump_dir = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            "--help" | "-h" => {
                println!("m5606-lcd-ui [--config PATH] [--test-pattern] [--dump-ppm DIR]");
                return;
            }
            _ => {}
        }
        i += 1;
    }

    // Offline PPM preview generator (for visual verification on build host)
    if let Some(dir) = dump_dir {
        let _ = fs::create_dir_all(&dir);
        let mut fb = Framebuffer::new();
        let demo = Telemetry::sample_demo();
        for p in 0..NUM_PAGES {
            ui::render_page(&mut fb, p, &demo, config::BadgeMode::Auto);
            let out = format!("{}/page{}.ppm", dir, p + 1);
            if let Err(e) = fb.write_ppm(&out) {
                eprintln!("write {} failed: {}", out, e);
                std::process::exit(1);
            }
        }
        ui::render_test_pattern(&mut fb);
        let _ = fb.write_ppm(&format!("{}/test_pattern.ppm", dir));
        println!("dumped {} pages + test_pattern to {}", NUM_PAGES, dir);
        return;
    }

    let cfg = Config::load(&cfg_path);
    let mut lcd = match BspLcd::open(&cfg.backlight_gpio) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("failed to open /dev/bsp_lcd: {}", e);
            std::process::exit(1);
        }
    };
    let mut fb = Framebuffer::new();
    lcd.set_backlight(true);

    if test_pattern {
        ui::render_test_pattern(&mut fb);
        fb.invalidate();
        if let Err(e) = lcd.flush(&mut fb) {
            eprintln!("flush failed: {}", e);
            std::process::exit(1);
        }
        println!("test pattern flushed to /dev/bsp_lcd");
        return;
    }

    let mut btn = match PowerButton::open(cfg.long_press_ms) {
        Ok(b) => Some(b),
        Err(e) => {
            eprintln!("warning: cannot open /dev/input/event0 ({}), running display-only", e);
            None
        }
    };

    let shared_tel = Arc::new(Mutex::new(Telemetry::default()));
    let screen_on_flag = Arc::new(AtomicBool::new(true));
    let force_slow_flag = Arc::new(AtomicBool::new(true));

    // Background telemetry worker thread so button presses never stall on ubus/AT
    {
        let shared = Arc::clone(&shared_tel);
        let on_flag = Arc::clone(&screen_on_flag);
        let slow_flag = Arc::clone(&force_slow_flag);
        let wan = cfg.wan_iface.clone();
        let tick = Duration::from_millis(cfg.refresh_ms);
        thread::spawn(move || {
            let mut collector = Collector::new(&wan);
            let mut local = Telemetry::default();
            loop {
                let is_on = on_flag.load(Ordering::Relaxed);
                let force = slow_flag.swap(false, Ordering::Relaxed);
                collector.update(&mut local, is_on, force);
                if let Ok(mut guard) = shared.lock() {
                    *guard = local.clone();
                }
                if is_on {
                    thread::sleep(tick);
                } else {
                    thread::sleep(Duration::from_secs(5));
                }
            }
        });
    }

    let timeout_dur = Duration::from_secs(cfg.screen_timeout_sec);
    let refresh_dur = Duration::from_millis(cfg.refresh_ms);
    let mut page: usize = 0;
    let mut last_activity = Instant::now();
    let mut last_draw = Instant::now() - refresh_dur;
    let mut need_redraw = true;

    loop {
        let action = if let Some(ref mut b) = btn {
            b.poll_action(100)
        } else {
            thread::sleep(Duration::from_millis(100));
            ButtonAction::None
        };

        match action {
            ButtonAction::ShortPress => {
                last_activity = Instant::now();
                if !lcd.is_on() {
                    // Wake only; do not skip page
                    lcd.set_backlight(true);
                    screen_on_flag.store(true, Ordering::Relaxed);
                    force_slow_flag.store(true, Ordering::Relaxed);
                    fb.invalidate();
                    need_redraw = true;
                } else {
                    // Cycle pages 0 -> 1 -> 2 -> 3 -> 0
                    page = (page + 1) % NUM_PAGES;
                    if page == 1 {
                        force_slow_flag.store(true, Ordering::Relaxed);
                    }
                    need_redraw = true;
                }
            }
            ButtonAction::LongPress => {
                if lcd.is_on() {
                    // Manual sleep (never poweroff)
                    lcd.set_backlight(false);
                    screen_on_flag.store(false, Ordering::Relaxed);
                    page = 0;
                    need_redraw = false;
                } else {
                    last_activity = Instant::now();
                    lcd.set_backlight(true);
                    screen_on_flag.store(true, Ordering::Relaxed);
                    fb.invalidate();
                    need_redraw = true;
                }
            }
            ButtonAction::None => {}
        }

        // Auto screen-off after inactivity
        if lcd.is_on() && last_activity.elapsed() >= timeout_dur {
            lcd.set_backlight(false);
            screen_on_flag.store(false, Ordering::Relaxed);
            page = 0; // Reset to Page 1 for next wake
            need_redraw = false;
            continue;
        }

        if lcd.is_on() && (need_redraw || last_draw.elapsed() >= refresh_dur) {
            let snap = shared_tel
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            ui::render_page(&mut fb, page, &snap, cfg.cloud_filter_badge);
            let _ = lcd.flush(&mut fb);
            last_draw = Instant::now();
            need_redraw = false;
        }
    }
}
