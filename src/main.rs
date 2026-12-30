// Morph — dynamic island desktop Windows dengan maskot interaktif.
// Rust + Slint (GUI murni, renderer software) supaya ringan dan terbukti
// jalan di laptop Fathul lewat build MSVC, sama seperti Lyrion.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, Timelike};
use slint::{Color, ComponentHandle, Image, LogicalSize, ModelRc, PhysicalPosition, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel, WindowPosition, WindowSize};

slint::include_modules!();

/// Slug repo GitHub untuk cek pembaruan (GitHub Releases).
/// Repo Fathul: https://github.com/fathul-oi/morphland
/// (nama repo "morphland", nama aplikasi tetap Morph).
/// Bisa diganti tanpa build ulang lewat `update_repo=` di morph.conf.
pub const UPDATE_REPO: &str = "fathul-oi/morphland";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------- util & log ----------------
fn log_step(msg: &str) {
    let line = format!("[{}] {}\n", Local::now().format("%H:%M:%S"), msg);
    let mut paths = vec![std::env::temp_dir().join("morph.log")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() { paths.push(d.join("morph.log")); }
    }
    for p in paths {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("MORPH_CONFIG_DIR") { return PathBuf::from(d); }
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Morph");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("morph")
}

fn downloads_dir() -> PathBuf {
    let d = config_dir().join("Unduhan");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn open_path(path: &std::path::Path) {
    #[cfg(windows)]
    { let _ = std::process::Command::new("explorer").arg(path).spawn(); }
    #[cfg(not(windows))]
    { let _ = std::process::Command::new("xdg-open").arg(path).spawn(); }
}

// ---------------- konfigurasi ----------------
#[derive(Clone)]
struct Config {
    model: i32,          // 0 notch 1 dynamic 2 gelembung
    mac_desktop: bool,
    mac_window: bool,
    dock_autohide: bool,
    always_top: bool,
    autostart: bool,
    start_minimized: bool,
    always_show_music: bool,
    lyrics_on: bool,
    qr_on: bool,
    autohide_sec: i32,
    eye_range: i32,
    drink_on: bool, drink_min: i32,
    move_on: bool, move_min: i32,
    prayer_on: bool, city: usize,
    snooze_min: i32,
    style: i32,
    scale: f32,
    anger_taps: i32,
    mascot_sound: bool,
    accent: (u8, u8, u8),
    body: (u8, u8, u8),
    body_hue: f32,
    volume: f32,
    brightness: f32,
    update_repo: String,
}
impl Default for Config {
    fn default() -> Self {
        Self { model: 0, mac_desktop: false, mac_window: false, dock_autohide: true,
            always_top: true, autostart: true, start_minimized: false,
            always_show_music: true, lyrics_on: true, qr_on: true,
            autohide_sec: 8, eye_range: 320,
            drink_on: true, drink_min: 45, move_on: true, move_min: 60,
            prayer_on: true, city: 0, snooze_min: 5, style: 0, scale: 0.5,
            anger_taps: 5, mascot_sound: true, accent: (20, 184, 166), body: (38, 44, 53), body_hue: 0.0,
            volume: 0.65, brightness: 0.8, update_repo: UPDATE_REPO.to_string() }
    }
}
impl Config {
    fn path() -> PathBuf { config_dir().join("morph.conf") }
    fn load() -> Self {
        let mut c = Self::default();
        let mut old_model: Option<i32> = None;
        if let Ok(text) = std::fs::read_to_string(Self::path()) {
            for line in text.lines() {
                let Some((k, v)) = line.split_once('=') else { continue };
                let (k, v) = (k.trim(), v.trim());
                let b = v == "1" || v == "true";
                match k {
                    "model3" => c.model = v.parse().unwrap_or(0),
                    "model" => old_model = v.parse().ok(), // format v1: 0 gelembung 1 kapsul
                    "mac_desktop" => c.mac_desktop = b,
                    "mac_window" => c.mac_window = b,
                    "dock_autohide" => c.dock_autohide = b,
                    "always_top" => c.always_top = b,
                    "autostart" => c.autostart = b,
                    "start_minimized" => c.start_minimized = b,
                    "always_show_music" => c.always_show_music = b,
                    "lyrics_on" => c.lyrics_on = b,
                    "qr_on" => c.qr_on = b,
                    "autohide_sec" => c.autohide_sec = v.parse().unwrap_or(8),
                    "eye_range" => c.eye_range = v.parse().unwrap_or(320),
                    "drink_on" => c.drink_on = b,
                    "drink_min" => c.drink_min = v.parse().unwrap_or(45),
                    "move_on" => c.move_on = b,
                    "move_min" => c.move_min = v.parse().unwrap_or(60),
                    "prayer_on" => c.prayer_on = b,
                    "city" => c.city = v.parse().unwrap_or(0),
                    "snooze_min" => c.snooze_min = v.parse().unwrap_or(5),
                    "style" => c.style = v.parse().unwrap_or(0),
                    "scale" => c.scale = v.parse().unwrap_or(0.5),
                    "anger_taps" => c.anger_taps = v.parse().unwrap_or(5),
                    "mascot_sound" => c.mascot_sound = b,
                    "volume" => c.volume = v.parse().unwrap_or(0.65),
                    "brightness" => c.brightness = v.parse().unwrap_or(0.8),
                    "update_repo" => if v.contains('/') && !v.contains(char::is_whitespace) { c.update_repo = v.to_string(); },
                    "body_hue" => c.body_hue = v.parse().unwrap_or(0.0),
                    "body" => {
                        let p: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if p.len() == 3 { c.body = (p[0], p[1], p[2]); }
                    }
                    "accent" => {
                        let p: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if p.len() == 3 { c.accent = (p[0], p[1], p[2]); }
                    }
                    _ => {}
                }
            }
            // migrasi config v1 bila model3 belum ada
            if !text.contains("model3=") {
                if let Some(old) = old_model { c.model = if old == 0 { 2 } else { 0 }; }
            }
        }
        c.model = c.model.clamp(0, 2);
        c
    }
    fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        let text = format!(
            "model3={}\nmac_desktop={}\nmac_window={}\ndock_autohide={}\nalways_top={}\nautostart={}\nstart_minimized={}\nalways_show_music={}\nlyrics_on={}\nqr_on={}\nautohide_sec={}\neye_range={}\ndrink_on={}\ndrink_min={}\nmove_on={}\nmove_min={}\nprayer_on={}\ncity={}\nsnooze_min={}\nstyle={}\nscale={}\nanger_taps={}\nmascot_sound={}\nvolume={}\nbrightness={}\naccent={},{},{}\nupdate_repo={}\n",
            self.model, self.mac_desktop as i32, self.mac_window as i32, self.dock_autohide as i32,
            self.always_top as i32, self.autostart as i32, self.start_minimized as i32,
            self.always_show_music as i32, self.lyrics_on as i32, self.qr_on as i32,
            self.autohide_sec, self.eye_range,
            self.drink_on as i32, self.drink_min, self.move_on as i32, self.move_min,
            self.prayer_on as i32, self.city, self.snooze_min, self.style, self.scale,
            self.anger_taps, self.mascot_sound as i32, self.volume, self.brightness,
            self.accent.0, self.accent.1, self.accent.2, self.update_repo);
        let text = format!("{text}body={},{},{}\nbody_hue={}\n", self.body.0, self.body.1, self.body.2, self.body_hue);
        let _ = std::fs::write(Self::path(), text);
    }
}

// ---------------- jadwal shalat (Kemenag: Fajr 20°, Isha 18°, +2 mnt) ----------------
struct City { name: &'static str, lat: f64, lon: f64, tz: f64 }
const CITIES: &[City] = &[
    City { name: "Jakarta", lat: -6.2088, lon: 106.8456, tz: 7.0 },
    City { name: "Bogor", lat: -6.5971, lon: 106.8060, tz: 7.0 },
    City { name: "Bandung", lat: -6.9175, lon: 107.6191, tz: 7.0 },
    City { name: "Semarang", lat: -6.9667, lon: 110.4167, tz: 7.0 },
    City { name: "Yogyakarta", lat: -7.7956, lon: 110.3695, tz: 7.0 },
    City { name: "Surabaya", lat: -7.2575, lon: 112.7521, tz: 7.0 },
    City { name: "Medan", lat: 3.5952, lon: 98.6722, tz: 7.0 },
    City { name: "Banda Aceh", lat: 5.5577, lon: 95.3222, tz: 7.0 },
    City { name: "Padang", lat: -0.9471, lon: 100.4172, tz: 7.0 },
    City { name: "Pekanbaru", lat: 0.5071, lon: 101.4478, tz: 7.0 },
    City { name: "Batam", lat: 1.1301, lon: 104.0529, tz: 7.0 },
    City { name: "Palembang", lat: -2.9761, lon: 104.7754, tz: 7.0 },
    City { name: "Pontianak", lat: -0.0263, lon: 109.3425, tz: 7.0 },
    City { name: "Banjarmasin", lat: -3.3186, lon: 114.5944, tz: 8.0 },
    City { name: "Balikpapan", lat: -1.2379, lon: 116.8529, tz: 8.0 },
    City { name: "Samarinda", lat: -0.4948, lon: 117.1436, tz: 8.0 },
    City { name: "Makassar", lat: -5.1477, lon: 119.4327, tz: 8.0 },
    City { name: "Manado", lat: 1.4748, lon: 124.8421, tz: 8.0 },
    City { name: "Denpasar", lat: -8.6500, lon: 115.2167, tz: 8.0 },
    City { name: "Kupang", lat: -10.1772, lon: 123.6070, tz: 8.0 },
    City { name: "Ambon", lat: -3.6954, lon: 128.1814, tz: 9.0 },
    City { name: "Jayapura", lat: -2.5489, lon: 140.7017, tz: 9.0 },
];
const PRAYER_NAMES: [&str; 5] = ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"];

fn prayer_times(city: &City, date: chrono::NaiveDate) -> [i32; 5] {
    let (y, m, d) = (date.year() as f64, date.month() as f64, date.day() as f64);
    let (yy, mm) = if m <= 2.0 { (y - 1.0, m + 12.0) } else { (y, m) };
    let a = (yy / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    let jd = (365.25 * (yy + 4716.0)).floor() + (30.6001 * (mm + 1.0)).floor() + d + b - 1524.5;
    let d_ = jd - 2451545.0;
    let g = (357.529 + 0.98560028 * d_).rem_euclid(360.0).to_radians();
    let q = (280.459 + 0.98564736 * d_).rem_euclid(360.0);
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).rem_euclid(360.0).to_radians();
    let e = (23.439 - 0.00000036 * d_).to_radians();
    let ra = ((e.cos() * l.sin()).atan2(l.cos()).to_degrees()).rem_euclid(360.0) / 15.0;
    let decl = (e.sin() * l.sin()).asin();
    let eqt = q / 15.0 - ra;
    let noon = 12.0 + city.tz - city.lon / 15.0 - eqt;
    let lat = city.lat.to_radians();
    let hour_angle = |alt_deg: f64| -> f64 {
        let alt = alt_deg.to_radians();
        let cos_h = (alt.sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos());
        cos_h.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
    };
    let fajr = noon - hour_angle(-20.0);
    let asr_alt = (1.0f64 / (1.0 + (lat - decl).tan().abs())).atan().to_degrees();
    let asr = noon + hour_angle(asr_alt);
    let maghrib = noon + hour_angle(-0.833);
    let isha = noon + hour_angle(-18.0);
    let to_min = |h: f64| (h * 60.0).round() as i32 + 2;
    [to_min(fajr), to_min(noon), to_min(asr), to_min(maghrib), to_min(isha)]
}
fn fmt_min(min: i32) -> String { format!("{:02}.{:02}", (min / 60).rem_euclid(24), min.rem_euclid(60)) }

/// ("Maghrib 18.12 · 1j 23m lagi", daftar lengkap)
fn prayer_info(cfg: &Config) -> (String, String) {
    let city = &CITIES[cfg.city.min(CITIES.len() - 1)];
    let now = Local::now();
    let times = prayer_times(city, now.date_naive());
    let now_min = now.hour() as i32 * 60 + now.minute() as i32;
    let mut next = String::new();
    for (i, t) in times.iter().enumerate() {
        if *t > now_min {
            let diff = t - now_min;
            next = format!("{} {} · {}j {:02}m lagi", PRAYER_NAMES[i], fmt_min(*t), diff / 60, diff % 60);
            break;
        }
    }
    if next.is_empty() {
        let tomorrow = prayer_times(city, now.date_naive() + chrono::Duration::days(1));
        let diff = 24 * 60 - now_min + tomorrow[0];
        next = format!("Subuh {} (besok) · {}j {:02}m lagi", fmt_min(tomorrow[0]), diff / 60, diff % 60);
    }
    let list = PRAYER_NAMES.iter().zip(times.iter())
        .map(|(n, t)| format!("{n} {}", fmt_min(*t))).collect::<Vec<_>>().join("  ·  ");
    (next, list)
}

// ---------------- info & integrasi sistem ----------------
fn screen_size() -> (i32, i32) {
    if let Ok(s) = std::env::var("MORPH_SCREEN") {
        if let Some((w, h)) = s.split_once('x') {
            if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) { return (w, h); }
        }
    }
    #[cfg(windows)]
    unsafe {
        extern "system" { fn GetSystemMetrics(index: i32) -> i32; }
        let (w, h) = (GetSystemMetrics(0), GetSystemMetrics(1));
        if w > 0 && h > 0 { return (w, h); }
    }
    #[cfg(not(windows))]
    {
        if let Ok(out) = std::process::Command::new("xrandr").arg("--current").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains(" connected") {
                    for tok in line.split_whitespace() {
                        if let Some((w, rest)) = tok.split_once('x') {
                            let h: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                            if let (Ok(w), Ok(h)) = (w.parse::<i32>(), h.parse::<i32>()) {
                                if w > 200 { return (w, h); }
                            }
                        }
                    }
                }
            }
        }
    }
    (1280, 800)
}

/// Batas bawah area kerja: dock diletakkan di atas taskbar, bukan menimpanya.
fn work_bottom() -> i32 {
    #[cfg(windows)]
    unsafe {
        #[repr(C)] struct Rect { l: i32, t: i32, r: i32, b: i32 }
        #[link(name = "user32")]
        extern "system" { fn SystemParametersInfoW(action: u32, p: u32, data: *mut Rect, flags: u32) -> i32; }
        let mut rc = Rect { l: 0, t: 0, r: 0, b: 0 };
        if SystemParametersInfoW(0x30, 0, &mut rc, 0) != 0 && rc.b > 0 { return rc.b; }
    }
    screen_size().1
}

fn battery_info() -> (i32, bool) {
    #[cfg(windows)]
    unsafe {
        #[repr(C)]
        struct PowerStatus { ac: u8, battery_flag: u8, battery_life_percent: u8, system_status: u8,
            battery_life_time: u32, battery_full_life_time: u32 }
        extern "system" { fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32; }
        let mut st = PowerStatus { ac: 0, battery_flag: 0, battery_life_percent: 255, system_status: 0, battery_life_time: 0, battery_full_life_time: 0 };
        if GetSystemPowerStatus(&mut st) != 0 && st.battery_life_percent != 255 {
            return (st.battery_life_percent as i32, st.ac == 1);
        }
        return (-1, false);
    }
    #[cfg(not(windows))]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
            for e in entries.flatten() {
                let p = e.path();
                if let Ok(cap) = std::fs::read_to_string(p.join("capacity")) {
                    if let Ok(v) = cap.trim().parse::<i32>() {
                        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
                        return (v, status.trim() == "Charging");
                    }
                }
            }
        }
        (-1, false)
    }
}

fn brightness_read() -> Option<f32> {
    #[cfg(not(windows))]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/backlight") {
            for e in entries.flatten() {
                let cur: f32 = std::fs::read_to_string(e.path().join("brightness")).ok()?.trim().parse().ok()?;
                let max: f32 = std::fs::read_to_string(e.path().join("max_brightness")).ok()?.trim().parse().ok()?;
                if max > 0.0 { return Some((cur / max).clamp(0.0, 1.0)); }
            }
        }
    }
    None
}

/// Terapkan kecerahan ke layar sungguhan sebisa mungkin.
/// Windows: WMI WmiMonitorBrightnessMethods lewat PowerShell (tanpa jendela).
/// Linux: sysfs backlight (sering butuh izin; gagal = diam, nilai tetap tersimpan).
fn brightness_apply(v: f32) {
    let pct = (v.clamp(0.05, 1.0) * 100.0).round() as i32;
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let script = format!(
                "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{pct})");
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        #[cfg(not(windows))]
        {
            if let Ok(entries) = std::fs::read_dir("/sys/class/backlight") {
                for e in entries.flatten() {
                    if let Ok(max) = std::fs::read_to_string(e.path().join("max_brightness")) {
                        if let Ok(max) = max.trim().parse::<f32>() {
                            let _ = std::fs::write(e.path().join("brightness"),
                                format!("{}", (max * pct as f32 / 100.0) as i32));
                        }
                    }
                }
            }
        }
    });
}

/// Posisi kursor global (untuk mata maskot + hover peek).
fn cursor_pos() -> Option<(i32, i32)> {
    #[cfg(windows)]
    unsafe {
        #[repr(C)] struct Point { x: i32, y: i32 }
        extern "system" { fn GetCursorPos(p: *mut Point) -> i32; }
        let mut p = Point { x: 0, y: 0 };
        if GetCursorPos(&mut p) != 0 { return Some((p.x, p.y)); }
        return None;
    }
    #[cfg(not(windows))]
    {
        use std::ffi::c_void;
        use std::sync::OnceLock;
        static DISPLAY: OnceLock<usize> = OnceLock::new();
        #[link(name = "X11")]
        extern "C" {
            fn XOpenDisplay(name: *const i8) -> *mut c_void;
            fn XDefaultRootWindow(dpy: *mut c_void) -> u64;
            fn XQueryPointer(dpy: *mut c_void, w: u64, root: *mut u64, child: *mut u64,
                root_x: *mut i32, root_y: *mut i32, win_x: *mut i32, win_y: *mut i32,
                mask: *mut u32) -> i32;
        }
        let dpy = *DISPLAY.get_or_init(|| unsafe { XOpenDisplay(std::ptr::null()) as usize });
        if dpy == 0 { return None; }
        unsafe {
            let dpy = dpy as *mut c_void;
            let root = XDefaultRootWindow(dpy);
            let (mut r, mut c, mut rx, mut ry, mut wx, mut wy, mut mask) =
                (0u64, 0u64, 0i32, 0i32, 0i32, 0i32, 0u32);
            if XQueryPointer(dpy, root, &mut r, &mut c, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask) != 0 {
                return Some((rx, ry));
            }
        }
        None
    }
}

/// Autostart per-user tanpa admin.
/// Windows: HKCU\Software\Microsoft\Windows\CurrentVersion\Run "Morph".
/// Linux (uji): ~/.config/autostart/morph.desktop.
fn apply_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        fn wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain([0]).collect() }
        #[link(name = "advapi32")]
        extern "system" {
            fn RegCreateKeyExW(key: isize, sub: *const u16, reserved: u32, class: *const u16,
                options: u32, sam: u32, sec: *const std::ffi::c_void, result: *mut isize,
                disposition: *mut u32) -> i32;
            fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, typ: u32,
                data: *const u8, len: u32) -> i32;
            fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
            fn RegCloseKey(key: isize) -> i32;
        }
        const HKCU: isize = 0x8000_0001u32 as i32 as isize;
        const KEY_SET_VALUE: u32 = 0x0002;
        unsafe {
            let mut key: isize = 0;
            let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
            let rc = RegCreateKeyExW(HKCU, sub.as_ptr(), 0, std::ptr::null(), 0,
                KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut());
            if rc != 0 { return Err(format!("RegCreateKeyExW gagal ({rc})")); }
            let name = wide("Morph");
            let rc = if enabled {
                let cmd = format!("\"{}\"", exe.display());
                let data = wide(&cmd);
                RegSetValueExW(key, name.as_ptr(), 0, 1, data.as_ptr() as *const u8, (data.len() * 2) as u32)
            } else {
                let rc = RegDeleteValueW(key, name.as_ptr());
                if rc == 2 { 0 } else { rc } // 2 = tidak ada, anggap berhasil
            };
            RegCloseKey(key);
            if rc != 0 { return Err(format!("tulis registry Run gagal ({rc})")); }
        }
        log_step(if enabled { "autostart didaftarkan (HKCU Run)" } else { "autostart dihapus (HKCU Run)" });
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let dir = PathBuf::from(home).join(".config").join("autostart");
        let file = dir.join("morph.desktop");
        if enabled {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(&file, format!(
                "[Desktop Entry]\nType=Application\nName=Morph\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
                exe.display())).map_err(|e| e.to_string())?;
        } else {
            let _ = std::fs::remove_file(&file);
        }
        log_step(if enabled { "autostart didaftarkan (.desktop)" } else { "autostart dihapus (.desktop)" });
        Ok(())
    }
}

/// Rapikan jendela Morph di Windows: tanpa bingkai/title bar, bentuk mengikuti
/// isinya, dan (kecuali Pengaturan) tidak muncul di taskbar maupun Alt+Tab.
/// Semua ukuran piksel fisik. kind: 0 nempel atas, 1 membulat, 2 gelembung.
#[cfg(windows)]
fn style_window(name: &str, size: (i32, i32), radius: i32, background: bool) {
    let kind = if radius == 0 { 0 } else { 1 };
    shape_window(name, size, kind, radius, background);
}

#[cfg(windows)]
fn apply_window_region(w: i32, h: i32, kind: i32, radius: i32) {
    shape_window("Morph", (w, h), kind, radius, true);
}

#[cfg(windows)]
fn shape_window(name: &str, size: (i32, i32), kind: i32, radius: i32, background: bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    fn wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain([0]).collect() }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn SetWindowRgn(hwnd: isize, rgn: isize, redraw: i32) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, ew: i32, eh: i32) -> isize;
        fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
        fn CreateEllipticRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
    }
    let (w, h) = size;
    unsafe {
        // jendela dengan judul ini milik proses ini saja (bukan folder/tab browser lain)
        let title = wide(name);
        let mut hwnd = 0isize;
        loop {
            hwnd = FindWindowExW(0, hwnd, std::ptr::null(), title.as_ptr());
            if hwnd == 0 { return; }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == std::process::id() { break; }
        }
        const GWL_STYLE: i32 = -16;
        const GWL_EXSTYLE: i32 = -20;
        const FRAME: u32 = 0x00C0_0000 | 0x0008_0000 | 0x0004_0000 | 0x0002_0000 | 0x0001_0000;
        const REFRESH: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if style & FRAME != 0 {
            SetWindowLongW(hwnd, GWL_STYLE, ((style & !FRAME) | 0x8000_0000) as i32);
            SetWindowPos(hwnd, 0, 0, 0, 0, 0, REFRESH);
        }
        if background {
            // TOOLWINDOW = berjalan di latar; taskbar baru lupa setelah disembunyikan sebentar
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if ex & 0x80 == 0 || ex & 0x0004_0000 != 0 {
                let visible = IsWindowVisible(hwnd) != 0;
                if visible { ShowWindow(hwnd, 0); }
                SetWindowLongW(hwnd, GWL_EXSTYLE, ((ex & !0x0004_0000) | 0x80) as i32);
                SetWindowPos(hwnd, 0, 0, 0, 0, 0, REFRESH);
                if visible { ShowWindow(hwnd, 8); }
            }
        }
        let d = radius * 2;
        let rgn = match kind {
            2 => CreateEllipticRgn(0, 0, w, h),
            _ if radius == 0 => CreateRectRgn(0, 0, w, h),
            // nempel atas: sudut atas dibuang dengan memulai region di luar jendela
            0 => CreateRoundRectRgn(0, -d, w + 1, h + 1, d, d),
            _ => CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d),
        };
        if rgn != 0 { SetWindowRgn(hwnd, rgn, 1); }
    }
}

// ---------------- ikon tray (jalan di latar belakang) ----------------
const TRAY_SETTINGS: i32 = 1;
const TRAY_SHOW: i32 = 2;
const TRAY_QUIT: i32 = 3;

#[cfg(windows)]
static TRAY_TX: std::sync::OnceLock<Mutex<Sender<i32>>> = std::sync::OnceLock::new();

/// Ikon di area notifikasi dengan menu klik-kanan, di thread sendiri.
#[cfg(windows)]
fn start_tray(tx: Sender<i32>) {
    #[repr(C)] struct Point { x: i32, y: i32 }
    #[repr(C)] struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: Point }
    #[repr(C)] struct WndClass {
        style: u32, proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        cls_extra: i32, wnd_extra: i32, instance: isize, icon: isize, cursor: isize,
        background: isize, menu: *const u16, class: *const u16,
    }
    #[repr(C)] struct NotifyData {
        size: u32, hwnd: isize, id: u32, flags: u32, message: u32, icon: isize,
        tip: [u16; 128], state: u32, state_mask: u32, info: [u16; 256], version: u32,
        info_title: [u16; 64], info_flags: u32, guid: [u32; 4], balloon_icon: isize,
    }
    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const WndClass) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
            parent: isize, menu: isize, instance: isize, param: *const std::ffi::c_void) -> isize;
        fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: isize, min: u32, max: u32) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn LoadIconW(instance: isize, name: usize) -> isize;
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, item: *const u16) -> i32;
        fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, reserved: i32, hwnd: isize, rect: *const std::ffi::c_void) -> i32;
        fn DestroyMenu(menu: isize) -> i32;
        fn GetCursorPos(p: *mut Point) -> i32;
        fn SetForegroundWindow(h: isize) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" { fn GetModuleHandleW(name: *const u16) -> isize; }
    #[link(name = "shell32")]
    extern "system" { fn Shell_NotifyIconW(message: u32, data: *const NotifyData) -> i32; }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn send(v: i32) { if let Some(tx) = TRAY_TX.get() { let _ = tx.lock().unwrap().send(v); } }

    unsafe extern "system" fn proc_(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
        if msg == 0x8001 {
            match lparam as u32 {
                0x0202 | 0x0203 => send(TRAY_SETTINGS), // klik kiri
                0x0205 => {
                    let menu = CreatePopupMenu();
                    for (id, label) in [(TRAY_SHOW, "Tampilkan island"), (TRAY_SETTINGS, "Pengaturan"), (TRAY_QUIT, "Keluar dari Morph")] {
                        let text = wide(label);
                        AppendMenuW(menu, 0, id as usize, text.as_ptr());
                    }
                    let mut p = Point { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    SetForegroundWindow(hwnd);
                    // TPM_RETURNCMD | TPM_RIGHTBUTTON
                    let picked = TrackPopupMenu(menu, 0x0100 | 0x0002, p.x, p.y, 0, hwnd, std::ptr::null());
                    DestroyMenu(menu);
                    if picked != 0 { send(picked); }
                }
                _ => {}
            }
            return 0;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    if TRAY_TX.set(Mutex::new(tx)).is_err() { return; }
    std::thread::spawn(move || unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("MorphTrayClass");
        let wc = WndClass { style: 0, proc_, cls_extra: 0, wnd_extra: 0, instance, icon: 0, cursor: 0,
            background: 0, menu: std::ptr::null(), class: class.as_ptr() };
        RegisterClassW(&wc);
        let title = wide("MorphTray");
        let hwnd = CreateWindowExW(0x80, class.as_ptr(), title.as_ptr(), 0x8000_0000, 0, 0, 0, 0, 0, 0, instance, std::ptr::null());
        if hwnd == 0 { log_step("ikon tray gagal: jendela tidak terbuat"); return; }
        let mut data: NotifyData = std::mem::zeroed();
        data.size = std::mem::size_of::<NotifyData>() as u32;
        data.hwnd = hwnd;
        data.id = 1;
        data.flags = 0x1 | 0x2 | 0x4; // pesan, ikon, tooltip
        data.message = 0x8001;
        data.icon = LoadIconW(instance, 1); // ikon dari assets/icon.ico
        if data.icon == 0 { data.icon = LoadIconW(0, 32512); }
        for (d, s) in data.tip.iter_mut().zip("Morph".encode_utf16()) { *d = s; }
        if Shell_NotifyIconW(0, &data) == 0 { log_step("ikon tray gagal ditambahkan"); }
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { DispatchMessageW(&msg); }
        Shell_NotifyIconW(2, &data);
    });
}

/// Luncurkan aplikasi dari Dock sejauh OS memungkinkan.
fn launch_dock_app(idx: i32) -> Result<(), String> {
    #[cfg(windows)]
    {
        let (prog, args): (&str, &[&str]) = match idx {
            0 => ("explorer.exe", &[]),                       // Finder -> File Explorer
            1 => ("msedge.exe", &[]),                         // Safari -> Edge
            2 => ("explorer.exe", &["shell:Downloads"]),      // Files
            3 => ("outlook.exe", &[]),                        // Mail (gagal -> fallback di bawah)
            4 => ("explorer.exe", &["ms-windows-store://home"]), // App Store-ish
            5 => ("mspaint.exe", &[]),                        // Photos -> Paint
            7 => ("explorer.exe", &["ms-windows-store://video"]), // TV
            9 => ("explorer.exe", &["shell:RecycleBinFolder"]),   // Trash
            _ => return Err("ikon ini ditangani Morph sendiri".into()),
        };
        match std::process::Command::new(prog).args(args).spawn() {
            Ok(_) => Ok(()),
            Err(_) if idx == 3 => std::process::Command::new("explorer.exe")
                .arg("mailto:").spawn().map(|_| ()).map_err(|e| e.to_string()),
            Err(e) => Err(format!("{prog} tidak bisa dibuka: {e}")),
        }
    }
    #[cfg(not(windows))]
    {
        let prog = match idx {
            0 | 2 => "xdg-open",
            1 => "xdg-open",
            9 => "xdg-open",
            _ => return Err("ikon ini ditangani Morph sendiri".into()),
        };
        let arg = match idx { 1 => "https://example.org", 9 => "trash:///", _ => "." };
        std::process::Command::new(prog).arg(arg).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

// ---------------- server Kirim File (QR) ----------------
enum ServerEvent { Received(String), Status(String) }

fn local_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() { return addr.ip().to_string(); }
        }
    }
    "127.0.0.1".into()
}

/// Token acak kriptografis 128-bit (hex).
fn make_token() -> String {
    let mut buf = [0u8; 16];
    let mut filled = false;
    #[cfg(windows)]
    unsafe {
        #[link(name = "bcrypt")]
        extern "system" { fn BCryptGenRandom(alg: isize, buf: *mut u8, len: u32, flags: u32) -> i32; }
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x2
        if BCryptGenRandom(0, buf.as_mut_ptr(), 16, 0x2) == 0 { filled = true; }
    }
    #[cfg(not(windows))]
    {
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(&mut buf).is_ok() { filled = true; }
        }
    }
    if !filled {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let mut x = now ^ ((std::process::id() as u128) << 64) ^ 0x9e3779b97f4a7c15u128;
        for b in buf.iter_mut() { x ^= x << 13; x ^= x >> 7; x ^= x << 17; *b = (x & 0xff) as u8; }
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("file");
    let clean: String = base.chars().map(|c| if c.is_alphanumeric() || "._- ()".contains(c) { c } else { '_' }).collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() { "file-tanpa-nama".into() } else { clean.chars().take(120).collect() }
}

const UPLOAD_PAGE: &str = r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Kirim File ke Morph</title>
<style>body{font-family:system-ui,sans-serif;background:#0e1116;color:#e2e8f0;display:flex;min-height:100vh;align-items:center;justify-content:center;margin:0}
.card{background:#171c23;border-radius:20px;padding:28px;max-width:420px;width:90%;text-align:center}
h1{font-size:22px}button{background:#14b8a6;border:0;border-radius:999px;padding:14px 28px;font-size:16px;font-weight:700;color:#04211d;width:100%}
input{margin:18px 0;width:100%}.m{width:56px;height:56px;border-radius:50%;background:#f97316;color:#fff;font-weight:900;font-size:28px;line-height:56px;margin:0 auto}</style></head>
<body><div class="card"><div class="m">M</div><h1>Kirim File ke Laptop</h1>
<p>Pilih file dari HP ini, lalu tekan Kirim. File masuk folder unduhan Morph di laptop.</p>
<form method="post" enctype="multipart/form-data" action="/upload?t=__TOKEN__">
<input type="file" name="file" required><button type="submit">Kirim ke Morph</button></form>
</div></body></html>"#;

fn handle_conn(mut stream: TcpStream, token: &str, tx: &Sender<ServerEvent>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(match stream.try_clone() { Ok(s) => s, Err(_) => return });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() { return; }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 { return; }
    let (method, target) = (parts[0], parts[1].to_string());
    let mut content_length: usize = 0;
    let mut content_type = String::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) { Ok(0) | Err(_) => break, _ => {} }
        if line == "\r\n" || line == "\n" { break; }
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") { content_length = v.trim().parse().unwrap_or(0); }
        if lower.starts_with("content-type:") { content_type = line["content-type:".len()..].trim().to_string(); }
    }
    let respond = |stream: &mut TcpStream, code: &str, ctype: &str, body: &[u8]| {
        let head = format!("HTTP/1.1 {code}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(body);
    };
    let token_ok = target.split('?').nth(1).map(|q| q.split('&').any(|kv| kv == format!("t={token}"))).unwrap_or(false);
    if !token_ok {
        respond(&mut stream, "403 Forbidden", "text/plain; charset=utf-8", "Token tidak valid. Pindai QR terbaru dari Morph.".as_bytes());
        return;
    }
    if method == "GET" {
        let page = UPLOAD_PAGE.replace("__TOKEN__", token);
        respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes());
        return;
    }
    if method != "POST" || !target.starts_with("/upload") {
        respond(&mut stream, "404 Not Found", "text/plain", b"Tidak ditemukan");
        return;
    }
    const MAX: usize = 100 * 1024 * 1024;
    if content_length == 0 || content_length > MAX {
        respond(&mut stream, "413 Payload Too Large", "text/plain; charset=utf-8", "File terlalu besar (maks 100 MB).".as_bytes());
        return;
    }
    let mut body = vec![0u8; content_length];
    if reader.read_exact(&mut body).is_err() { return; }
    let boundary = content_type.split("boundary=").nth(1).unwrap_or("").trim().trim_matches('"').to_string();
    if boundary.is_empty() { respond(&mut stream, "400 Bad Request", "text/plain", b"Boundary tidak ada"); return; }
    let text_probe = String::from_utf8_lossy(&body[..body.len().min(8192)]).to_string();
    let filename = text_probe.split("filename=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("file").to_string();
    let header_end = body.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4);
    let Some(start) = header_end else { respond(&mut stream, "400 Bad Request", "text/plain", b"Multipart rusak"); return; };
    let end_marker = format!("\r\n--{boundary}");
    let end = body[start..].windows(end_marker.len()).position(|w| w == end_marker.as_bytes()).map(|p| start + p).unwrap_or(body.len());
    let safe = sanitize_filename(&filename);
    let dir = downloads_dir();
    let mut dest = dir.join(&safe);
    let mut n = 1;
    while dest.exists() {
        let stem = PathBuf::from(&safe);
        let ext = stem.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let base = stem.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
        dest = dir.join(format!("{base} ({n}){ext}"));
        n += 1;
    }
    match std::fs::write(&dest, &body[start..end]) {
        Ok(()) => {
            let shown = dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(safe);
            let _ = tx.send(ServerEvent::Received(shown.clone()));
            let page = format!("<!DOCTYPE html><html lang=\"id\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><body style=\"font-family:system-ui;background:#0e1116;color:#e2e8f0;text-align:center;padding:40px\"><h1>✓ Terkirim!</h1><p>{shown} sudah masuk ke laptop.</p></body></html>");
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes());
        }
        Err(e) => {
            let _ = tx.send(ServerEvent::Status(format!("Gagal menyimpan file: {e}")));
            respond(&mut stream, "500 Internal Server Error", "text/plain", b"Gagal menyimpan");
        }
    }
}

struct QrServer { port: u16, stop: Arc<AtomicBool> }

fn start_server(token: String, tx: Sender<ServerEvent>) -> Result<QrServer, String> {
    let preferred: u16 = std::env::var("MORPH_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8765);
    let listener = TcpListener::bind(("0.0.0.0", preferred))
        .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
        .map_err(|e| format!("Server tidak bisa membuka port ({e}). Kalau Windows Firewall bertanya, izinkan Morph untuk jaringan privat."))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).ok();
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    std::thread::spawn(move || {
        while !stop2.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((s, _)) => {
                    let (t, tx2) = (token.clone(), tx.clone());
                    std::thread::spawn(move || handle_conn(s, &t, &tx2));
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(200));
                }
                Err(_) => break,
            }
        }
        log_step("server Kirim File berhenti");
    });
    Ok(QrServer { port, stop })
}

fn qr_image(url: &str) -> Image {
    let code = qrcode::QrCode::new(url.as_bytes()).expect("QR gagal");
    let modules = code.to_colors();
    let n = code.width();
    let scale = 8usize;
    let quiet = 2usize;
    let size = (n + quiet * 2) * scale;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(size as u32, size as u32);
    let px = buf.make_mut_slice();
    for y in 0..size {
        for x in 0..size {
            let mx = x / scale;
            let my = y / scale;
            let dark = mx >= quiet && my >= quiet && mx < quiet + n && my < quiet + n
                && modules[(my - quiet) * n + (mx - quiet)] == qrcode::Color::Dark;
            px[y * size + x] = if dark { Rgba8Pixel { r: 10, g: 14, b: 18, a: 255 } } else { Rgba8Pixel { r: 255, g: 255, b: 255, a: 255 } };
        }
    }
    Image::from_rgba8(buf)
}

// ---------------- lirik ----------------
#[derive(Clone)]
struct LyricLine { at: f64, text: String }
fn demo_lyrics() -> Vec<LyricLine> {
    let raw = [
        (0.0, "Malam ini kita bernyanyi bersama"),
        (4.0, "Morph memakai headset kesayangan"),
        (8.0, "Lirik berjalan mengikuti irama lagu"),
        (12.0, "Kata yang dinyanyikan menyala teal"),
        (16.0, "Jangan lupa minum air yang cukup"),
        (20.0, "Bergeraklah sebentar biar badan segar"),
    ];
    raw.iter().map(|(at, t)| LyricLine { at: *at, text: t.to_string() }).collect()
}
fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('[') { continue; }
        let Some(close) = line.find(']') else { continue };
        let stamp = &line[1..close];
        let mut it = stamp.split(':');
        let (Some(m), Some(s)) = (it.next(), it.next()) else { continue };
        if let (Ok(m), Ok(s)) = (m.parse::<f64>(), s.parse::<f64>()) {
            let txt = line[close + 1..].trim().to_string();
            if !txt.is_empty() { out.push(LyricLine { at: m * 60.0 + s, text: txt }); }
        }
    }
    out.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap());
    out
}
fn karaoke(lines: &[LyricLine], pos: f64) -> (String, String, String) {
    if lines.is_empty() { return (String::new(), "♪".into(), String::new()); }
    let mut idx = 0usize;
    for (i, l) in lines.iter().enumerate() { if pos >= l.at { idx = i; } }
    let start = lines[idx].at;
    let end = lines.get(idx + 1).map(|l| l.at).unwrap_or(start + 4.0);
    let words: Vec<&str> = lines[idx].text.split_whitespace().collect();
    if words.is_empty() { return (String::new(), String::new(), String::new()); }
    let ratio = if end > start { ((pos - start) / (end - start)).clamp(0.0, 0.999) } else { 0.0 };
    let wi = (ratio * words.len() as f64) as usize;
    (words[..wi].join(" "), words[wi].to_string(), words[wi + 1..].join(" "))
}

// ---------------- cek pembaruan GitHub ----------------
#[derive(Clone, Default)]
struct UpdateState {
    status: String,
    latest_version: String,
    notes: String,
    download_url: String,
    download_size: u64,
    download_digest: String, // "sha256:..." bila API menyediakan
    progress: f32,           // -1 sembunyi, 0..1
    available: bool,
    downloaded_path: String,
    busy: bool,
}

fn version_tuple(v: &str) -> (u64, u64, u64) {
    let v = v.trim().trim_start_matches('v');
    let mut it = v.split(|c: char| c == '.' || c == '-');
    let mut next = || it.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    (next(), next(), next())
}

/// URL API rilis. Default GitHub resmi; override env HANYA untuk uji lokal
/// (http://127.0.0.1 / localhost) atau host GitHub — lihat README.
fn update_api_url(repo: &str) -> Result<String, String> {
    if let Ok(u) = std::env::var("MORPH_UPDATE_URL") {
        let ok = u.starts_with("http://127.0.0.1") || u.starts_with("http://localhost")
            || u.starts_with("https://api.github.com/") || u.starts_with("https://github.com/");
        if !ok { return Err("MORPH_UPDATE_URL ditolak: hanya GitHub HTTPS atau localhost untuk uji.".into()); }
        return Ok(u);
    }
    Ok(format!("https://api.github.com/repos/{repo}/releases/latest"))
}

fn download_url_ok(u: &str) -> bool {
    u.starts_with("https://github.com/")
        || u.starts_with("https://objects.githubusercontent.com/")
        || u.starts_with("https://release-assets.githubusercontent.com/")
        || u.starts_with("http://127.0.0.1")
        || u.starts_with("http://localhost")
}

fn ensure_tls_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Cek rilis terbaru; mengisi state. Dipanggil dari thread latar / mode uji CLI.
fn check_update(repo: &str, state: &Arc<Mutex<UpdateState>>) {
    ensure_tls_provider();
    {
        let mut s = state.lock().unwrap();
        if s.busy { return; }
        s.busy = true;
        s.status = "Mengecek pembaruan di GitHub…".into();
    }
    let result = (|| -> Result<UpdateState, String> {
        let url = update_api_url(repo)?;
        let mut resp = ureq::get(&url)
            .header("User-Agent", &format!("Morph/{VERSION}"))
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(404) => format!(
                    "Belum ada rilis di github.com/{repo} (repo/rilis belum diposting atau belum ada tag)."),
                other => format!("Gagal menghubungi GitHub: {other}"),
            })?;
        let json: serde_json::Value = resp.body_mut().read_json()
            .map_err(|e| format!("Jawaban GitHub tidak terbaca: {e}"))?;
        let tag = json["tag_name"].as_str().unwrap_or("").to_string();
        if tag.is_empty() { return Err("Rilis GitHub tidak punya tag versi.".into()); }
        let notes = json["body"].as_str().unwrap_or("").trim().to_string();
        let mut asset_url = String::new();
        let mut asset_size = 0u64;
        let mut asset_digest = String::new();
        if let Some(assets) = json["assets"].as_array() {
            for a in assets {
                let name = a["name"].as_str().unwrap_or("");
                if name.eq_ignore_ascii_case("Morph-Setup.exe") || name.to_ascii_lowercase().ends_with(".exe") {
                    asset_url = a["browser_download_url"].as_str().unwrap_or("").to_string();
                    asset_size = a["size"].as_u64().unwrap_or(0);
                    asset_digest = a["digest"].as_str().unwrap_or("").to_string();
                    break;
                }
            }
        }
        let newer = version_tuple(&tag) > version_tuple(VERSION);
        let mut s = UpdateState {
            latest_version: tag.trim_start_matches('v').to_string(),
            notes: if notes.is_empty() { "(tanpa catatan rilis)".into() } else { notes },
            download_url: asset_url,
            download_size: asset_size,
            download_digest: asset_digest,
            progress: -1.0,
            available: newer,
            ..Default::default()
        };
        s.status = if newer {
            format!("Pembaruan tersedia: Morph v{} (kamu v{VERSION}).", s.latest_version)
        } else {
            format!("Morph v{VERSION} sudah versi terbaru.")
        };
        if newer && s.download_url.is_empty() {
            s.status = format!("Morph v{} tersedia, tapi rilisnya tidak berisi Morph-Setup.exe.", s.latest_version);
            s.available = false;
        }
        Ok(s)
    })();
    let mut s = state.lock().unwrap();
    match result {
        Ok(new) => { *s = new; }
        Err(e) => { s.status = e; s.available = false; }
    }
    s.busy = false;
    log_step(&format!("cek pembaruan: {}", s.status));
}

/// Unduh installer di dalam aplikasi dengan progres + verifikasi ukuran
/// (dan SHA-256 bila digest tersedia). Tidak menjalankan apa pun.
fn download_update(state: &Arc<Mutex<UpdateState>>) {
    ensure_tls_provider();
    let (url, size, digest, version) = {
        let mut s = state.lock().unwrap();
        if s.busy || s.download_url.is_empty() { return; }
        s.busy = true;
        s.progress = 0.0;
        s.status = format!("Mengunduh Morph v{}…", s.latest_version);
        (s.download_url.clone(), s.download_size, s.download_digest.clone(), s.latest_version.clone())
    };
    let result = (|| -> Result<PathBuf, String> {
        if !download_url_ok(&url) {
            return Err("URL unduhan ditolak: bukan host GitHub resmi.".into());
        }
        let mut resp = ureq::get(&url)
            .header("User-Agent", &format!("Morph/{VERSION}"))
            .call()
            .map_err(|e| format!("Unduhan gagal: {e}"))?;
        let dir = config_dir().join("Pembaruan");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = dir.join(format!("Morph-Setup-{version}.exe"));
        let tmp = dir.join("unduhan.tmp");
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 64 * 1024];
        let mut got: u64 = 0;
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("Unduhan terputus: {e}"))?;
            if n == 0 { break; }
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            got += n as u64;
            if size > 0 {
                state.lock().unwrap().progress = (got as f32 / size as f32).clamp(0.0, 1.0);
            }
        }
        drop(file);
        if size > 0 && got != size {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Ukuran unduhan tidak cocok ({got} dari {size} byte) — dibatalkan demi keamanan."));
        }
        if let Some(hex) = digest.strip_prefix("sha256:") {
            use sha2::Digest;
            let bytes = std::fs::read(&tmp).map_err(|e| e.to_string())?;
            let actual = format!("{:x}", sha2::Sha256::digest(&bytes));
            if !actual.eq_ignore_ascii_case(hex) {
                let _ = std::fs::remove_file(&tmp);
                return Err("SHA-256 unduhan tidak cocok — dibatalkan demi keamanan.".into());
            }
        }
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    })();
    let mut s = state.lock().unwrap();
    s.busy = false;
    match result {
        Ok(path) => {
            s.progress = 1.0;
            s.downloaded_path = path.display().to_string();
            s.status = format!("Unduhan selesai & terverifikasi. Klik \"Pasang Sekarang\" untuk memasang v{}.", s.latest_version);
            log_step(&format!("pembaruan terunduh: {}", path.display()));
        }
        Err(e) => { s.progress = -1.0; s.status = e; }
    }
}

// ---------------- state aplikasi & rig animasi ----------------
struct App {
    cfg: Config,
    expanded: bool,
    peek: bool,
    hover: bool,
    demo: bool,
    reminder: i32,
    reminder_prayer_name: String,
    mood: i32,
    mood_since: Instant,
    mood_until: Option<Instant>,
    taps: i32,
    last_tap: Option<Instant>,
    last_interact: Instant,
    popup_until: Option<Instant>,
    // rig
    started: Instant,
    prop_val: f32,
    eye: (f32, f32),
    limbs: (f32, f32),
    next_drink: Instant,
    next_move: Instant,
    prayer_fired: HashSet<String>,
    prayer_snooze_until: Option<Instant>,
    drag_grab: Option<(f32, f32)>,
    settings_drag_grab: Option<(f32, f32)>,
    settings_max: bool,
    // musik
    _stream: Option<rodio::OutputStream>,
    sink: Option<rodio::Sink>,
    music_playing: bool,
    music_demo: bool,
    music_started: Option<Instant>,
    music_paused_pos: f64,
    song_title: String,
    lyrics: Vec<LyricLine>,
    // server QR
    token: String,
    server: Option<QrServer>,
    server_tx: Sender<ServerEvent>,
    server_rx: Receiver<ServerEvent>,
    last_file: String,
    qr_status: String,
    status_text: String,
    battery: i32,
    charging: bool,
    tick: u64,
    morph: Morph,
    tray_rx: Option<Receiver<i32>>,
    dock_peek: bool,
    dock_hover: bool,
    dock_last_hover: Instant,
    dock_running: [bool; 10],
    update: Arc<Mutex<UpdateState>>,
    brightness_pending: Option<(f32, Instant)>,
}

/// Keadaan bentuk island: ukuran dianimasikan seperti pegas (gaya Dynamic Island).
#[derive(Default)]
struct Morph {
    w: f32, h: f32, vw: f32, vh: f32,
    last: Option<Instant>,
    hover_at: Option<Instant>,       // terakhir kursor ada di atas island
    applied: (i32, i32, i32, i32, i32), // lebar, tinggi, x, y, mode (piksel fisik)
    float_pos: Option<(i32, i32)>,   // dynamic: (titik tengah x, atas)
    bubble_pos: Option<(i32, i32)>,  // gelembung: pojok kiri atas
}

/// Pegas sedikit teredam kurang: cepat, halus, mantul tipis.
fn spring(pos: &mut f32, vel: &mut f32, target: f32, dt: f32) {
    const STIFF: f32 = 320.0;
    const DAMP: f32 = 28.0;
    let steps = (dt / 0.004).ceil().max(1.0) as i32;
    let h = dt / steps as f32;
    for _ in 0..steps {
        *vel += (STIFF * (target - *pos) - DAMP * *vel) * h;
        *pos += *vel * h;
    }
    if (target - *pos).abs() < 0.3 && vel.abs() < 4.0 { *pos = target; *vel = 0.0; }
}

/// Island ringkas: tidak disentuh, tidak dibuka, tidak ada pengingat.
fn is_compact(app: &App) -> bool {
    let hovered = app.morph.hover_at.map(|t| t.elapsed() < Duration::from_millis(450)).unwrap_or(false);
    !hovered && !app.expanded && app.reminder == 0 && !app.peek && app.cfg.model != 2
}

#[derive(Clone, Copy, Default)]
struct Anim { squash: f32, breath: f32, blink: f32, eye_x: f32, eye_y: f32, prop: f32, arm: f32, yawn: f32 }

fn compute_anim(a: &mut App, island_center: (f32, f32), dt: f32) -> Anim {
    // faktor easing yang setara dengan `k` per 33 ms, berapa pun frame rate-nya
    let ease = |k: f32| 1.0 - (1.0 - k).powf(dt / 0.033);
    let t = a.started.elapsed().as_secs_f32();
    let age = a.mood_since.elapsed().as_secs_f32();
    let breath = (t * 1.7).sin();
    // kedip tiap ~3,7 detik selama 0,16 detik
    let phase = t % 3.7;
    let blink = if phase < 0.16 { (std::f32::consts::PI * phase / 0.16).sin() } else { 0.0 };
    let decay = (-age * 1.4).exp();
    let (squash, arm) = match a.mood {
        1 => ((age * 11.0).sin() * 0.75 * decay, (age * 13.0).sin() * decay),
        2 => ((age * 34.0).sin() * 0.18 * decay.min(1.0), 0.0),
        3 => ((t * 6.0).sin() * 0.38, (t * 6.0).sin()),
        4 => ((t * 3.2).sin() * 0.10, 0.0),
        5 => ((t * 2.3).sin() * 0.45, (t * 2.3).sin()),
        6 => (breath * 0.04, 0.0),
        7 => (breath * 0.08, 0.0),
        _ => ((t * 1.7).sin() * 0.06, (t * 1.7).sin() * 0.4),
    };
    // prop masuk/keluar dengan easing (target 1 untuk headset/gelas/gerak/sajadah)
    let target = if matches!(a.mood, 3 | 4 | 5 | 6) { 1.0 } else { 0.0 };
    a.prop_val += (target - a.prop_val) * ease(0.10);
    if (target - a.prop_val).abs() < 0.005 { a.prop_val = target; }
    let prop = 1.0 - (1.0 - a.prop_val).powi(3); // ease-out cubic
    // mata mengikuti kursor dalam jangkauan, kembali ke tengah di luar jangkauan
    let mut eye_target = (0.0f32, 0.0f32);
    if let Some((cx, cy)) = cursor_pos() {
        let range = a.cfg.eye_range.max(40) as f32;
        let dx = cx as f32 - island_center.0;
        let dy = cy as f32 - island_center.1;
        if dx.abs() <= range && dy.abs() <= range * 0.75 {
            eye_target = ((dx / range).clamp(-1.0, 1.0), (dy / (range * 0.75)).clamp(-1.0, 1.0));
        }
    }
    a.eye.0 += (eye_target.0 - a.eye.0) * ease(0.18);
    a.eye.1 += (eye_target.1 - a.eye.1) * ease(0.18);
    a.limbs.0 += (squash - a.limbs.0) * ease(0.45);
    a.limbs.1 += (arm - a.limbs.1) * ease(0.45);
    let (squash, arm) = a.limbs;
    let yawn = if a.mood == 8 { (std::f32::consts::PI * (age / 1.8).clamp(0.0, 1.0)).sin() } else { 0.0 };
    Anim { squash, breath, blink, eye_x: a.eye.0, eye_y: a.eye.1, prop, arm, yawn }
}

fn indonesia_date(now: chrono::DateTime<Local>) -> String {
    let days = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
    let months = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
    format!("{}, {} {} {}", days[now.weekday().num_days_from_monday() as usize], now.day(), months[(now.month() - 1) as usize], now.year())
}

/// Warna badan dari slider rona (0..1), dibuat agak gelap supaya mata tetap terbaca.
fn hue_rgb(h: f32) -> (u8, u8, u8) {
    let (s, v) = (0.68f32, 0.66f32);
    let h = h.clamp(0.0, 0.999) * 6.0;
    let (c, i) = (v * s, h as i32);
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match i { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let f = |u: f32| ((u + v - c) * 255.0).round() as u8;
    (f(r), f(g), f(b))
}

fn accent_color(cfg: &Config) -> Color { Color::from_rgb_u8(cfg.accent.0, cfg.accent.1, cfg.accent.2) }
fn style_name(style: i32) -> &'static str { ["3D Clay", "Flat Vector", "Pixel", "Neon Glass"][(style.rem_euclid(4)) as usize] }

fn island_size(app: &App) -> (f32, f32) {
    // isi tidak ikut diskalakan, jadi slider hanya boleh melebarkan (tidak memotong isi)
    let s = (0.8 + app.cfg.scale.clamp(0.0, 1.0) * 0.45).max(1.0);
    if app.reminder != 0 { (640.0 * s, 220.0) }
    else if app.peek && app.cfg.model != 2 { (300.0 * s, 34.0) }
    else if app.cfg.model == 2 && !app.expanded { (156.0 * s, 156.0 * s) }
    else if app.expanded {
        let mut h = 284.0;
        if !app.song_title.is_empty() { h += 30.0; }
        if !app.status_text.is_empty() { h += 28.0; }
        (800.0 * s, h)
    }
    else if is_compact(app) {
        if app.music_playing { (480.0 * s, 56.0) } else { (210.0 * s, 56.0) }
    }
    else { (660.0 * s, 68.0) }
}

/// Satu langkah animasi bentuk island; jendela hanya disentuh kalau ada yang berubah.
fn step_island(app: &Rc<RefCell<App>>, island: &IslandWindow) {
    let sf = island.window().scale_factor().max(0.5);
    let (sw, _sh) = screen_size();
    let now = Instant::now();
    let mut a = app.borrow_mut();
    let dt = a.morph.last.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(0.016).min(0.05);
    a.morph.last = Some(now);

    // hover dihitung dari posisi kursor, supaya tidak berkedip saat melewati tombol
    if !a.demo {
        if let Some((cx, cy)) = cursor_pos() {
            let (w, h, x, y, _) = a.morph.applied;
            if w > 0 && cx >= x && cx < x + w && cy >= y - 2 && cy < y + h {
                a.morph.hover_at = Some(now);
                a.hover = true;
            } else {
                a.hover = false;
            }
        }
    }

    let compact = is_compact(&a);
    let (tw, th) = island_size(&a);
    let Morph { w, h, vw, vh, .. } = &mut a.morph;
    if *w <= 0.0 { *w = tw; *h = th; }
    spring(w, vw, tw, dt);
    spring(h, vh, th, dt);
    let (w, h) = (a.morph.w, a.morph.h);
    island.set_compact(compact);
    island.set_content_w(tw);
    island.set_content_h(th);

    let model = a.cfg.model;
    let bubble = model == 2 && !a.expanded && a.reminder == 0;
    let (wp, hp) = ((w * sf).round() as i32, (h * sf).round() as i32);
    let top = if a.cfg.mac_desktop { (30.0 * sf) as i32 } else { 0 };
    let (x, y) = match model {
        1 => {
            let (cx, y) = a.morph.float_pos.unwrap_or((sw / 2, top + (14.0 * sf) as i32));
            ((cx - wp / 2).clamp(0, (sw - wp).max(0)), y)
        }
        2 if bubble => a.morph.bubble_pos.unwrap_or((sw - wp - 40, 60)),
        _ => ((sw - wp) / 2, top),
    };
    let next = (wp, hp, x, y, if bubble { 2 } else if model == 1 { 1 } else { 0 });
    if next == a.morph.applied { return; }
    a.morph.applied = next;
    drop(a);
    island.window().set_size(WindowSize::Logical(LogicalSize::new(w, h)));
    island.window().set_position(WindowPosition::Physical(PhysicalPosition::new(x, y)));
    #[cfg(windows)]
    {
        let radius = ((h / 2.0).min(26.0) * sf).round() as i32;
        apply_window_region(wp, hp, next.4, radius);
    }
}

fn layout_mac(app: &Rc<RefCell<App>>, macbar: &MacBarWindow, macdock: &MacDockWindow) {
    let a = app.borrow();
    let (sw, _sh) = screen_size();
    let sf = macbar.window().scale_factor().max(0.5);
    if a.cfg.mac_desktop {
        macbar.window().set_size(WindowSize::Logical(LogicalSize::new(sw as f32 / sf, 30.0)));
        macbar.window().set_position(WindowPosition::Physical(PhysicalPosition::new(0, 0)));
        macbar.show().ok();
        let dw: f32 = 640.0;
        let dh: f32 = if a.dock_peek { 14.0 } else { 88.0 };
        macdock.window().set_size(WindowSize::Logical(LogicalSize::new(dw, dh)));
        macdock.window().set_position(WindowPosition::Physical(PhysicalPosition::new((sw - (dw * sf) as i32) / 2, work_bottom() - ((dh + 6.0) * sf) as i32)));
        macdock.set_peek(a.dock_peek);
        macdock.show().ok();
        #[cfg(windows)]
        {
            style_window("Morph Menu Bar", (sw, (30.0 * sf) as i32), 0, true);
            style_window("Morph Dock", ((dw * sf) as i32, (dh * sf) as i32), (22.0 * sf) as i32, true);
        }
    } else {
        macbar.hide().ok();
        macdock.hide().ok();
    }
}

fn qr_url(app: &App) -> String {
    match &app.server {
        Some(s) => format!("http://{}:{}/?t={}", local_ip(), s.port, app.token),
        None => "Server mati — nyalakan saklar Server Kirim File".into(),
    }
}

fn set_mood(app: &Rc<RefCell<App>>, mood: i32, secs: Option<u64>) {
    let mut a = app.borrow_mut();
    if a.mood != mood { a.mood = mood; a.mood_since = Instant::now(); }
    a.mood_until = secs.map(|s| Instant::now() + Duration::from_secs(s));
}

fn interact(app: &Rc<RefCell<App>>) {
    let mut a = app.borrow_mut();
    a.last_interact = Instant::now();
    if a.peek { a.peek = false; }
}

fn trigger_reminder(app: &Rc<RefCell<App>>, kind: i32, prayer: &str) {
    {
        let mut a = app.borrow_mut();
        a.reminder = kind;
        a.peek = false;
        a.reminder_prayer_name = prayer.to_string();
        a.last_interact = Instant::now();
    }
    set_mood(app, match kind { 1 => 4, 2 => 5, _ => 6 }, None);
    if kind == 3 { beep(app, 660.0); }
}

// ---------------- musik ----------------
fn ensure_audio(app: &Rc<RefCell<App>>) -> bool {
    let mut a = app.borrow_mut();
    if a.sink.is_some() { return true; }
    match rodio::OutputStreamBuilder::open_default_stream() {
        Ok(stream) => {
            let sink = rodio::Sink::connect_new(stream.mixer());
            sink.set_volume(a.cfg.volume);
            a._stream = Some(stream); a.sink = Some(sink); true
        }
        Err(e) => { log_step(&format!("audio device tidak ada: {e}")); false }
    }
}

fn play_demo_melody(app: &Rc<RefCell<App>>) {
    if !ensure_audio(app) { return; }
    let a = app.borrow();
    if let Some(sink) = &a.sink {
        sink.stop();
        let notes = [523.25f32, 587.33, 659.25, 783.99, 659.25, 587.33];
        for i in 0..24 {
            let f = notes[i % notes.len()];
            use rodio::Source;
            sink.append(rodio::source::SineWave::new(f).take_duration(Duration::from_secs(1)).amplify(0.12));
        }
        sink.play();
    }
}

fn music_pos(a: &App) -> f64 {
    if !a.music_demo {
        if let Some(sink) = &a.sink { return sink.get_pos().as_secs_f64(); }
    }
    match a.music_started {
        Some(t) if a.music_playing => a.music_paused_pos + t.elapsed().as_secs_f64(),
        _ => a.music_paused_pos,
    }
}

/// Pop-up ganti lagu saat "selalu tampil" OFF.
fn track_popup(app: &Rc<RefCell<App>>) {
    let mut a = app.borrow_mut();
    a.peek = false;
    a.popup_until = Some(Instant::now() + Duration::from_secs(4));
    a.last_interact = Instant::now();
}

fn toggle_music(app: &Rc<RefCell<App>>) {
    let playing = app.borrow().music_playing;
    if playing {
        {
            let mut a = app.borrow_mut();
            a.music_playing = false;
            a.music_paused_pos = music_pos(&a);
            if let Some(sink) = &a.sink { sink.pause(); }
        }
        if app.borrow().reminder == 0 { set_mood(app, 0, None); }
    } else {
        let is_demo;
        {
            let mut a = app.borrow_mut();
            if a.song_title.is_empty() {
                a.song_title = "Lagu Demo Morph (melodi + lirik terjadwal)".into();
                a.lyrics = demo_lyrics();
                a.music_demo = true;
            }
            is_demo = a.music_demo;
            a.music_playing = true;
            a.music_started = Some(Instant::now());
        }
        if app.borrow().reminder == 0 { set_mood(app, 3, None); }
        if is_demo && app.borrow().music_paused_pos < 0.1 { play_demo_melody(app); }
        else if let Some(sink) = &app.borrow().sink { sink.play(); }
        track_popup(app);
    }
}

fn open_audio_file(app: &Rc<RefCell<App>>) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Audio", &["mp3", "flac", "wav", "ogg", "m4a", "aac"])
        .pick_file() else { return };
    if !ensure_audio(app) {
        app.borrow_mut().status_text = "Perangkat audio tidak ditemukan.".into();
        return;
    }
    let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Lagu".into());
    let lrc_path = path.with_extension("lrc");
    let lyrics = std::fs::read_to_string(&lrc_path).map(|t| parse_lrc(&t)).unwrap_or_default();
    match std::fs::File::open(&path) {
        Ok(file) => match rodio::Decoder::new(std::io::BufReader::new(file)) {
            Ok(src) => {
                {
                    let mut a = app.borrow_mut();
                    if let Some(sink) = &a.sink { sink.stop(); sink.append(src); sink.play(); }
                    a.song_title = title;
                    a.music_demo = false;
                    a.music_playing = true;
                    a.music_paused_pos = 0.0;
                    a.music_started = Some(Instant::now());
                    a.lyrics = if lyrics.is_empty() { vec![LyricLine { at: 0.0, text: "♪ (tidak ada file .lrc, lirik tidak tersedia)".into() }] } else { lyrics };
                    a.status_text = String::new();
                }
                if app.borrow().reminder == 0 { set_mood(app, 3, None); }
                track_popup(app);
            }
            Err(e) => { app.borrow_mut().status_text = format!("Format audio tidak terbaca: {e}"); }
        },
        Err(e) => { app.borrow_mut().status_text = format!("File tidak bisa dibuka: {e}"); }
    }
}

fn beep(app: &Rc<RefCell<App>>, freq: f32) {
    if !app.borrow().cfg.mascot_sound { return; }
    if app.borrow().music_playing { return; }
    if !ensure_audio(app) { return; }
    let a = app.borrow();
    if let Some(sink) = &a.sink {
        use rodio::Source;
        sink.append(rodio::source::SineWave::new(freq).take_duration(Duration::from_millis(140)).amplify(0.08));
        sink.play();
    }
}

// ---------------- sinkronisasi UI ----------------
fn sync_anim(island: &IslandWindow, settings: &SettingsWindow, anim: &Anim) {
    island.set_squash(anim.squash); island.set_breath(anim.breath); island.set_blink(anim.blink);
    island.set_eye_x(anim.eye_x); island.set_eye_y(anim.eye_y); island.set_prop(anim.prop);
    island.set_arm(anim.arm); island.set_yawn(anim.yawn);
    settings.set_squash(anim.squash); settings.set_breath(anim.breath); settings.set_blink(anim.blink);
    settings.set_eye_x(anim.eye_x); settings.set_eye_y(anim.eye_y); settings.set_prop(anim.prop);
    settings.set_arm(anim.arm); settings.set_yawn(anim.yawn);
}

fn sync_all(app: &Rc<RefCell<App>>, island: &IslandWindow, settings: &SettingsWindow, macbar: &MacBarWindow, macdock: &MacDockWindow) {
    let a = app.borrow();
    let now = Local::now();
    let clock = now.format("%H:%M").to_string();
    let date = indonesia_date(now);
    let greeting = match now.hour() {
        4..=10 => "Selamat pagi, Fathul!",
        11..=14 => "Selamat siang, Fathul!",
        15..=18 => "Selamat sore, Fathul!",
        _ => "Selamat malam, Fathul!",
    };
    let battery_text = if a.battery >= 0 { format!("{}%", a.battery) } else { "—".to_string() };
    let (prayer_next, prayer_list) = prayer_info(&a.cfg);

    island.set_mode(a.cfg.model);
    island.set_expanded(a.expanded);
    island.set_peek(a.peek);
    island.set_reminder(a.reminder);
    island.set_mood(a.mood);
    island.set_mascot_style(a.cfg.style);
    island.set_accent(accent_color(&a.cfg));
    island.set_clock(clock.clone().into());
    island.set_date_str(date.clone().into());
    island.set_greeting(greeting.into());
    island.set_volume(a.cfg.volume);
    island.set_brightness(a.cfg.brightness);
    island.set_battery_text(battery_text.clone().into());
    island.set_charging(a.charging);
    island.set_music_playing(a.music_playing);
    island.set_always_show_music(a.cfg.always_show_music);
    island.set_lyrics_on(a.cfg.lyrics_on);
    island.set_song_title(a.song_title.clone().into());
    island.set_status_text(a.status_text.clone().into());
    island.set_prayer_next(prayer_next.clone().into());
    match a.reminder {
        1 => { island.set_reminder_title("Waktunya minum! 💧".into());
               island.set_reminder_text("Morph menyodorkan segelas air untukmu. Minum dulu ya, lalu klik Sudah.".into()); }
        2 => { island.set_reminder_title("Waktunya bergerak! 🏃".into());
               island.set_reminder_text("Ikuti Morph merenggangkan badan sebentar, lalu klik Sudah.".into()); }
        3 => { island.set_reminder_title(format!("Waktu {} telah tiba ☾", a.reminder_prayer_name).into());
               island.set_reminder_text("Morph sudah membentangkan sajadah. Shalat dulu ya, lalu klik Sudah.".into()); }
        _ => {}
    }

    settings.set_mac_window(a.cfg.mac_window);
    settings.set_mac_desktop(a.cfg.mac_desktop);
    settings.set_dock_autohide(a.cfg.dock_autohide);
    settings.set_model(a.cfg.model);
    settings.set_mood(a.mood);
    settings.set_mascot_style(a.cfg.style);
    settings.set_accent(accent_color(&a.cfg));
    let body = Color::from_rgb_u8(a.cfg.body.0, a.cfg.body.1, a.cfg.body.2);
    island.global::<Skin>().set_body(body);
    settings.global::<Skin>().set_body(body);
    settings.set_body_hue(a.cfg.body_hue);
    settings.set_always_top(a.cfg.always_top);
    settings.set_autostart(a.cfg.autostart);
    settings.set_start_minimized(a.cfg.start_minimized);
    settings.set_always_show_music(a.cfg.always_show_music);
    settings.set_lyrics_on(a.cfg.lyrics_on);
    settings.set_qr_on(a.cfg.qr_on);
    settings.set_mascot_sound(a.cfg.mascot_sound);
    settings.set_drink_min(a.cfg.drink_min);
    settings.set_move_min(a.cfg.move_min);
    settings.set_snooze_min(a.cfg.snooze_min);
    settings.set_autohide_sec(a.cfg.autohide_sec);
    settings.set_eye_range(a.cfg.eye_range);
    settings.set_drink_on(a.cfg.drink_on);
    settings.set_move_on(a.cfg.move_on);
    settings.set_prayer_on(a.cfg.prayer_on);
    settings.set_city(CITIES[a.cfg.city.min(CITIES.len() - 1)].name.into());
    settings.set_prayer_next(prayer_next.into());
    settings.set_prayer_list(prayer_list.into());
    settings.set_style_name(style_name(a.cfg.style).into());
    settings.set_island_scale(a.cfg.scale);
    settings.set_anger_taps(a.cfg.anger_taps);
    settings.set_song_title(if a.song_title.is_empty() { "Belum ada lagu".into() } else { a.song_title.clone().into() });
    settings.set_music_playing(a.music_playing);
    settings.set_volume(a.cfg.volume);
    settings.set_qr_url(qr_url(&a).into());
    settings.set_qr_status(a.qr_status.clone().into());
    settings.set_last_file(a.last_file.clone().into());
    settings.set_downloads_path(downloads_dir().display().to_string().into());
    settings.set_config_path(Config::path().display().to_string().into());
    settings.set_version(VERSION.into());
    settings.set_update_repo(a.cfg.update_repo.clone().into());
    {
        let u = a.update.lock().unwrap();
        settings.set_update_status(u.status.clone().into());
        settings.set_update_notes(u.notes.clone().into());
        settings.set_update_progress(u.progress);
        settings.set_update_available(u.available);
        settings.set_update_downloaded(!u.downloaded_path.is_empty());
    }

    macbar.set_clock(clock.into());
    macbar.set_date_str(date.into());
    macbar.set_battery_text(battery_text.into());
    macdock.set_running(ModelRc::new(VecModel::from(a.dock_running.to_vec())));
    drop(a);
    layout_mac(app, macbar, macdock);
}

// ---------------- tick berkala (~60 fps) ----------------
fn tick(app: &Rc<RefCell<App>>, island: &IslandWindow, settings: &SettingsWindow, macbar: &MacBarWindow, macdock: &MacDockWindow) {
    let now = Instant::now();
    let demo = app.borrow().demo;
    let tick_no = { let mut a = app.borrow_mut(); a.tick += 1; a.tick };
    step_island(app, island);
    #[cfg(windows)]
    if tick_no % 60 == 2 {
        let (w, h, _, _, kind) = app.borrow().morph.applied;
        let sf = island.window().scale_factor();
        let radius = ((h as f32 / sf / 2.0).min(26.0) * sf).round() as i32;
        apply_window_region(w, h, kind, radius);
        if settings.window().is_visible() {
            let size = settings.window().size();
            let sf = settings.window().scale_factor();
            style_window("Pengaturan Morph", (size.width as i32, size.height as i32), (20.0 * sf) as i32, false);
        }
    }
    let picked = app.borrow().tray_rx.as_ref().and_then(|rx| rx.try_recv().ok());
    match picked {
        Some(TRAY_SETTINGS) => open_settings_page(settings, 0),
        Some(TRAY_SHOW) => { let mut a = app.borrow_mut(); a.peek = false; a.last_interact = now; a.morph.hover_at = Some(now + Duration::from_secs(3)); }
        Some(TRAY_QUIT) => { slint::quit_event_loop().ok(); }
        _ => {}
    }
    let peek = app.borrow().peek;
    // saat peek: maskot mini cukup 8x/detik supaya CPU tetap ringan
    if peek && !app.borrow().hover && tick_no % 8 != 0 { return; }

    // --- logika berkala tiap ~0,5 detik ---
    if tick_no % 30 == 1 || peek {
        let mut need_sync = false;
        {
            let mut a = app.borrow_mut();
            if tick_no % 600 == 1 {
                let (b, ch) = battery_info();
                if b >= 0 { a.battery = b; a.charging = ch; }
                if let Some(br) = brightness_read() { a.cfg.brightness = br; }
            }
            // mood sementara habis
            if let Some(until) = a.mood_until {
                if now >= until {
                    a.mood_until = None;
                    let m = if a.reminder != 0 { match a.reminder { 1 => 4, 2 => 5, _ => 6 } }
                            else if a.music_playing { 3 } else { 0 };
                    if a.mood != m { a.mood = m; a.mood_since = now; }
                    need_sync = true;
                }
            }
            // idle: menguap sesekali, tidur bila lama tidak disentuh
            if a.reminder == 0 && !a.music_playing && a.mood_until.is_none() && !demo {
                let idle = now.duration_since(a.last_interact).as_secs();
                let m = if idle > 240 { 7 }
                        else if idle > 25 && (now.duration_since(a.started).as_secs() % 55) < 2 { 8 }
                        else { 0 };
                if a.mood != m && matches!(a.mood, 0 | 7 | 8) {
                    a.mood = m; a.mood_since = now; need_sync = true;
                }
            }
            // hasil server QR
            while let Ok(ev) = a.server_rx.try_recv() {
                match ev {
                    ServerEvent::Received(name) => {
                        a.last_file = format!("Terakhir diterima: {name} → folder Unduhan Morph");
                        a.qr_status = "✓ File diterima! Pindai lagi untuk kirim berikutnya.".into();
                        a.status_text = format!("📥 File masuk: {name}");
                        need_sync = true;
                    }
                    ServerEvent::Status(s) => { a.qr_status = s; need_sync = true; }
                }
            }
            // kecerahan: terapkan setelah slider berhenti (debounce 600 ms)
            if let Some((v, at)) = a.brightness_pending {
                if now.duration_since(at) > Duration::from_millis(600) {
                    a.brightness_pending = None;
                    brightness_apply(v);
                }
            }
            // --- auto-hide / peek ---
            if !demo && a.reminder == 0 {
                if a.cfg.model == 2 {
                    if a.expanded && !a.hover
                        && now.duration_since(a.last_interact).as_secs() >= a.cfg.autohide_sec.max(2) as u64 {
                        a.expanded = false; need_sync = true;
                    }
                } else if a.expanded && !a.hover
                    && a.morph.hover_at.map(|t| t.elapsed() > Duration::from_millis(1500)).unwrap_or(false) {
                    a.expanded = false; a.last_interact = now; need_sync = true;
                } else if a.hover {
                    a.last_interact = now;
                    if a.peek { a.peek = false; need_sync = true; }
                } else if a.music_playing && a.cfg.always_show_music {
                    if a.peek { a.peek = false; need_sync = true; }
                } else if a.music_playing && !a.cfg.always_show_music {
                    let popup = a.popup_until.map(|t| now < t).unwrap_or(false);
                    if a.peek == popup { a.peek = !popup; need_sync = true; }
                } else if !a.peek
                    && now.duration_since(a.last_interact).as_secs() >= a.cfg.autohide_sec.max(2) as u64 {
                    a.peek = true; a.expanded = false; need_sync = true;
                }
            }
            // dock auto-hide
            if a.cfg.mac_desktop {
                if let Some((cx, cy)) = cursor_pos() {
                    let (sw, _) = screen_size();
                    let sf = macdock.window().scale_factor().max(0.5);
                    let half = (320.0 * sf) as i32;
                    let height = (if a.dock_peek { 22.0 } else { 100.0 } * sf) as i32;
                    a.dock_hover = (cx - sw / 2).abs() <= half && cy >= work_bottom() - height;
                    if a.dock_hover { a.dock_last_hover = now; }
                }
            }
            if a.cfg.mac_desktop && a.cfg.dock_autohide && !demo {
                let should_peek = !a.dock_hover
                    && now.duration_since(a.dock_last_hover).as_secs() >= 2;
                if a.dock_peek != should_peek { a.dock_peek = should_peek; need_sync = true; }
            } else if a.dock_peek { a.dock_peek = false; need_sync = true; }
        }
        // pengingat terjadwal
        let (drink_due, move_due) = {
            let a = app.borrow();
            (a.cfg.drink_on && a.reminder == 0 && now >= a.next_drink,
             a.cfg.move_on && a.reminder == 0 && now >= a.next_move)
        };
        if drink_due { trigger_reminder(app, 1, ""); need_sync = true; }
        else if move_due { trigger_reminder(app, 2, ""); need_sync = true; }
        // shalat
        let due_prayer = {
            let a = app.borrow();
            if !a.cfg.prayer_on || a.reminder != 0 { None }
            else if a.prayer_snooze_until.map(|t| now < t).unwrap_or(false) { None }
            else {
                let city = &CITIES[a.cfg.city.min(CITIES.len() - 1)];
                let local = Local::now();
                let times = prayer_times(city, local.date_naive());
                let now_min = local.hour() as i32 * 60 + local.minute() as i32;
                let mut found = None;
                for (i, t) in times.iter().enumerate() {
                    let key = format!("{}-{}", local.format("%Y-%m-%d"), PRAYER_NAMES[i]);
                    if now_min == *t && !a.prayer_fired.contains(&key) {
                        found = Some((PRAYER_NAMES[i].to_string(), key)); break;
                    }
                }
                found
            }
        };
        if let Some((name, key)) = due_prayer {
            app.borrow_mut().prayer_fired.insert(key);
            trigger_reminder(app, 3, &name);
            need_sync = true;
        }
        // demo musik selesai -> ulang
        let loop_demo = { let a = app.borrow(); a.music_playing && a.music_demo && music_pos(&a) > 24.0 };
        if loop_demo {
            {
                let mut a = app.borrow_mut();
                a.music_paused_pos = 0.0;
                a.music_started = Some(Instant::now());
            }
            play_demo_melody(app);
        }
        if need_sync || tick_no % 60 == 1 {
            sync_all(app, island, settings, macbar, macdock);
        }
    }

    // --- animasi rig + lirik tiap frame ---
    let center = {
        let pos = island.window().position();
        let size = island.window().size();
        (pos.x as f32 + size.width as f32 / 2.0, pos.y as f32 + size.height as f32 / 2.0)
    };
    let dt = if peek { 0.128 } else { 0.016 };
    let anim = compute_anim(&mut app.borrow_mut(), center, dt);
    sync_anim(island, settings, &anim);
    let a = app.borrow();
    if a.music_playing && a.cfg.lyrics_on {
        let (before, word, after) = karaoke(&a.lyrics, music_pos(&a));
        island.set_lyric_before(before.into());
        island.set_lyric_word(word.into());
        island.set_lyric_after(after.into());
    }
}

// ---------------- callback ----------------
fn open_settings_page(settings: &SettingsWindow, page: i32) {
    settings.set_page(page);
    let was_visible = settings.window().is_visible();
    settings.show().ok();
    if !was_visible { place_settings(settings); }
    #[cfg(windows)]
    {
        let sf = settings.window().scale_factor();
        let size = settings.window().size();
        style_window("Pengaturan Morph", (size.width as i32, size.height as i32), (20.0 * sf) as i32, false);
    }
}

fn place_settings(settings: &SettingsWindow) {
    let sf = settings.window().scale_factor().max(0.5);
    let ((sw, _), bottom) = (screen_size(), work_bottom());
    let w = 960.0f32.min(sw as f32 / sf - 16.0);
    let h = 680.0f32.min(bottom as f32 / sf - 16.0);
    settings.window().set_size(WindowSize::Logical(LogicalSize::new(w, h)));
    settings.window().set_position(WindowPosition::Physical(PhysicalPosition::new(
        ((sw - (w * sf) as i32) / 2).max(0), ((bottom - (h * sf) as i32) / 2).max(0))));
}

fn restart_qr_server(app: &Rc<RefCell<App>>, settings: &SettingsWindow, new_token: bool) {
    let (tx, on) = {
        let mut a = app.borrow_mut();
        if let Some(s) = a.server.take() { s.stop.store(true, Ordering::Relaxed); }
        if new_token { a.token = std::env::var("MORPH_TOKEN").unwrap_or_else(|_| make_token()); }
        (a.server_tx.clone(), a.cfg.qr_on)
    };
    if on {
        let token = app.borrow().token.clone();
        match start_server(token, tx) {
            Ok(s) => {
                let mut a = app.borrow_mut();
                a.qr_status = "Server aktif, menunggu HP memindai QR…".into();
                a.server = Some(s);
            }
            Err(e) => { app.borrow_mut().qr_status = e; }
        }
    } else {
        app.borrow_mut().qr_status = "Server mati. Nyalakan saklar untuk menerima file.".into();
    }
    settings.set_qr_image(qr_image(&qr_url(&app.borrow())));
}

fn wire_callbacks(app: &Rc<RefCell<App>>, island: Rc<IslandWindow>, settings: Rc<SettingsWindow>, macbar: Rc<MacBarWindow>, macdock: Rc<MacDockWindow>) {
    macro_rules! sync {
        ($app:expr, $island:expr, $settings:expr, $macbar:expr, $macdock:expr) => {
            sync_all($app, $island, $settings, $macbar, $macdock)
        };
    }
    // --- island ---
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_mascot_clicked(move || {
            interact(&app);
            let (taps, anger) = {
                let mut a = app.borrow_mut();
                let now = Instant::now();
                if a.last_tap.map(|t| now.duration_since(t) > Duration::from_secs(4)).unwrap_or(false) { a.taps = 0; }
                a.last_tap = Some(now);
                a.taps += 1;
                (a.taps, a.cfg.anger_taps.max(2))
            };
            if taps >= anger {
                app.borrow_mut().taps = 0;
                set_mood(&app, 2, Some(3));
                beep(&app, 220.0);
                app.borrow_mut().status_text = "Morph marah, jangan disentuh terus! 😤".into();
            } else {
                if app.borrow().reminder == 0 && !app.borrow().music_playing { set_mood(&app, 1, Some(2)); }
                beep(&app, 880.0);
                let mut a = app.borrow_mut();
                if a.cfg.model == 2 && !a.expanded && a.reminder == 0 { a.expanded = true; }
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let app_a = app.clone();
        island.clone().on_drag_start(move |x, y| { app_a.borrow_mut().drag_grab = Some((x, y)); });
        let (app2, island2) = (app.clone(), island.clone());
        island.clone().on_drag_move(move |x, y| {
            interact(&app2);
            let Some((gx, gy)) = app2.borrow().drag_grab else { return };
            let pos = island2.window().position();
            let sf = island2.window().scale_factor();
            let (nx, ny) = (pos.x + ((x - gx) * sf) as i32, pos.y + ((y - gy) * sf) as i32);
            let mut a = app2.borrow_mut();
            let (w, h) = (a.morph.applied.0, a.morph.applied.1);
            if a.cfg.model == 1 { a.morph.float_pos = Some((nx + w / 2, ny)); }
            else if a.cfg.model == 2 && !a.expanded { a.morph.bubble_pos = Some((nx, ny)); }
            else { return; }
            a.morph.applied = (w, h, nx, ny, a.morph.applied.4);
            drop(a);
            island2.window().set_position(WindowPosition::Physical(PhysicalPosition::new(nx, ny)));
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_toggle_expand(move || {
            interact(&app);
            { let mut a = app.borrow_mut(); a.expanded = !a.expanded; }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, settings) = (app.clone(), settings.clone());
        island.clone().on_open_settings(move || { interact(&app); open_settings_page(&settings, 0); });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_model_pick(move |m| {
            interact(&app);
            {
                let mut a = app.borrow_mut();
                a.cfg.model = m;
                a.expanded = m != 2;
                a.peek = false;
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_toggle_always_show(move || {
            interact(&app);
            {
                let mut a = app.borrow_mut();
                a.cfg.always_show_music = !a.cfg.always_show_music;
                a.cfg.save();
                a.status_text = if a.cfg.always_show_music {
                    "♪ Island selalu tampil saat musik diputar.".into()
                } else {
                    "♪ Island sembunyi saat musik diputar (hover peek untuk melihat).".into()
                };
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_icon_clicked(move |idx| {
            interact(&app);
            match idx {
                0 | 3 => { let mut a = app.borrow_mut(); a.expanded = !a.expanded; }
                1 | 7 => open_settings_page(&settings, 0),
                2 => toggle_music(&app),
                4 => open_settings_page(&settings, 2),
                5 => trigger_reminder(&app, 1, ""),
                6 => trigger_reminder(&app, 3, "Maghrib"),
                8 => open_settings_page(&settings, 5),
                9 => open_settings_page(&settings, 4),
                _ => {}
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_reminder_done(move || {
            interact(&app);
            {
                let mut a = app.borrow_mut();
                match a.reminder {
                    1 => a.next_drink = Instant::now() + Duration::from_secs((a.cfg.drink_min.max(1) * 60) as u64),
                    2 => a.next_move = Instant::now() + Duration::from_secs((a.cfg.move_min.max(1) * 60) as u64),
                    _ => {}
                }
                a.reminder = 0;
                a.expanded = false;
                a.status_text = "✓ Bagus! Morph senang.".into();
            }
            set_mood(&app, 1, Some(3));
            beep(&app, 1046.0);
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_reminder_snooze(move || {
            interact(&app);
            {
                let mut a = app.borrow_mut();
                let snooze = Duration::from_secs((a.cfg.snooze_min.max(1) * 60) as u64);
                match a.reminder {
                    1 => a.next_drink = Instant::now() + snooze,
                    2 => a.next_move = Instant::now() + snooze,
                    3 => a.prayer_snooze_until = Some(Instant::now() + snooze),
                    _ => {}
                }
                a.status_text = format!("⏰ Ditunda, Morph ingatkan lagi {} menit lagi.", a.cfg.snooze_min);
                a.reminder = 0;
                a.expanded = false;
            }
            set_mood(&app, 0, Some(1));
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        island.clone().on_music_toggle(move || {
            interact(&app);
            toggle_music(&app);
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let app2 = app.clone();
        island.clone().on_volume_changed(move |v| {
            interact(&app2);
            let mut a = app2.borrow_mut();
            a.cfg.volume = v;
            if let Some(sink) = &a.sink { sink.set_volume(v); }
            a.cfg.save();
        });
        let app3 = app.clone();
        island.clone().on_brightness_changed(move |v| {
            interact(&app3);
            let mut a = app3.borrow_mut();
            a.cfg.brightness = v;
            a.brightness_pending = Some((v, Instant::now()));
            a.cfg.save();
        });
    }

    // --- pengaturan ---
    {
        let settings2 = settings.clone();
        settings.clone().on_nav(move |p| settings2.set_page(p));
        let settings2 = settings.clone();
        settings.clone().on_close_win(move || { settings2.hide().ok(); });
        let settings2 = settings.clone();
        settings.clone().on_minimize_win(move || { settings2.hide().ok(); });
        let (app2, settings2) = (app.clone(), settings.clone());
        settings.clone().on_maximize_win(move || {
            let mut a = app2.borrow_mut();
            a.settings_max = !a.settings_max;
            let (w, h) = if a.settings_max { (1180.0, 780.0) } else { (960.0, 680.0) };
            settings2.window().set_size(WindowSize::Logical(LogicalSize::new(w, h)));
            #[cfg(windows)]
            {
                let sf = settings2.window().scale_factor();
                style_window("Pengaturan Morph", ((w * sf) as i32, (h * sf) as i32), (20.0 * sf) as i32, false);
            }
        });
        let app2 = app.clone();
        settings.clone().on_drag_start(move |x, y| { app2.borrow_mut().settings_drag_grab = Some((x, y)); });
        let (app2, settings2) = (app.clone(), settings.clone());
        settings.clone().on_drag_move(move |x, y| {
            if let Some((gx, gy)) = app2.borrow().settings_drag_grab {
                let pos = settings2.window().position();
                let sf = settings2.window().scale_factor();
                settings2.window().set_position(WindowPosition::Physical(PhysicalPosition::new(
                    pos.x + ((x - gx) * sf) as i32, pos.y + ((y - gy) * sf) as i32)));
            }
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_toggle(move |key, v| {
            let mut restart_qr = false;
            {
                let mut a = app.borrow_mut();
                match key.as_str() {
                    "always-top" => a.cfg.always_top = v,
                    "autostart" => {
                        a.cfg.autostart = v;
                        match apply_autostart(v) {
                            Ok(()) => a.status_text = if v { "✓ Morph akan mulai otomatis saat login.".into() }
                                                     else { "Autostart dimatikan.".into() },
                            Err(e) => a.status_text = format!("Autostart gagal diubah: {e}"),
                        }
                    }
                    "start-minimized" => a.cfg.start_minimized = v,
                    "always-show-music" => a.cfg.always_show_music = v,
                    "lyrics" => a.cfg.lyrics_on = v,
                    "qr" => { a.cfg.qr_on = v; restart_qr = true; }
                    "dock-autohide" => a.cfg.dock_autohide = v,
                    "drink" => { a.cfg.drink_on = v; a.next_drink = Instant::now() + Duration::from_secs((a.cfg.drink_min.max(1) * 60) as u64); }
                    "move" => { a.cfg.move_on = v; a.next_move = Instant::now() + Duration::from_secs((a.cfg.move_min.max(1) * 60) as u64); }
                    "prayer" => a.cfg.prayer_on = v,
                    "sound" => a.cfg.mascot_sound = v,
                    "mac-desktop" => { a.cfg.mac_desktop = v; }
                    "mac-window" => a.cfg.mac_window = v,
                    _ => {}
                }
                a.cfg.save();
            }
            if restart_qr { restart_qr_server(&app, &settings, false); }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_step(move |key, delta| {
            {
                let mut a = app.borrow_mut();
                match key.as_str() {
                    "drink" => { a.cfg.drink_min = (a.cfg.drink_min + delta).clamp(1, 240); a.next_drink = Instant::now() + Duration::from_secs((a.cfg.drink_min * 60) as u64); }
                    "move" => { a.cfg.move_min = (a.cfg.move_min + delta).clamp(1, 240); a.next_move = Instant::now() + Duration::from_secs((a.cfg.move_min * 60) as u64); }
                    "snooze" => a.cfg.snooze_min = (a.cfg.snooze_min + delta).clamp(1, 60),
                    "anger" => a.cfg.anger_taps = (a.cfg.anger_taps + delta).clamp(2, 20),
                    "autohide" => a.cfg.autohide_sec = (a.cfg.autohide_sec + delta).clamp(2, 120),
                    "eye-range" => a.cfg.eye_range = (a.cfg.eye_range + delta).clamp(40, 1200),
                    _ => {}
                }
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_cycle(move |key| {
            {
                let mut a = app.borrow_mut();
                match key.as_str() {
                    "city" => a.cfg.city = (a.cfg.city + 1) % CITIES.len(),
                    "style" => a.cfg.style = (a.cfg.style + 1) % 4,
                    _ => {}
                }
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_slider(move |key, v| {
            {
                let mut a = app.borrow_mut();
                match key.as_str() {
                    "volume" => { a.cfg.volume = v; if let Some(sink) = &a.sink { sink.set_volume(v); } }
                    "scale" => a.cfg.scale = v,
                    "hue" => { a.cfg.body_hue = v; a.cfg.body = hue_rgb(v); }
                    _ => {}
                }
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_accent_pick(move |c| {
            {
                let mut a = app.borrow_mut();
                a.cfg.accent = (c.red(), c.green(), c.blue());
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_body_pick(move |c| {
            {
                let mut a = app.borrow_mut();
                a.cfg.body = (c.red(), c.green(), c.blue());
                a.cfg.save();
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        settings.clone().on_action(move |key| {
            match key.as_str() {
                "quit" => { slint::quit_event_loop().ok(); return; }
                "open-audio" => open_audio_file(&app),
                "music-toggle" => toggle_music(&app),
                "test-drink" => trigger_reminder(&app, 1, ""),
                "test-move" => trigger_reminder(&app, 2, ""),
                "test-prayer" => {
                    let name = {
                        let a = app.borrow();
                        let (next, _) = prayer_info(&a.cfg);
                        next.split_whitespace().next().unwrap_or("Maghrib").to_string()
                    };
                    trigger_reminder(&app, 3, &name);
                }
                "model-notch" | "model-dynamic" | "model-bubble" => {
                    let m = match key.as_str() { "model-notch" => 0, "model-dynamic" => 1, _ => 2 };
                    let mut a = app.borrow_mut();
                    a.cfg.model = m;
                    a.expanded = m != 2;
                    a.peek = false;
                    a.last_interact = Instant::now();
                    a.cfg.save();
                        drop(a);
                }
                "new-qr" => restart_qr_server(&app, &settings, true),
                "open-downloads" => open_path(&downloads_dir()),
                "check-update" => {
                    let (repo, state) = { let a = app.borrow(); (a.cfg.update_repo.clone(), a.update.clone()) };
                    std::thread::spawn(move || check_update(&repo, &state));
                }
                "download-update" => {
                    let state = app.borrow().update.clone();
                    std::thread::spawn(move || download_update(&state));
                }
                "install-update" => {
                    let path = app.borrow().update.lock().unwrap().downloaded_path.clone();
                    if !path.is_empty() {
                        // Hanya berjalan setelah klik persetujuan pengguna di sini.
                        match std::process::Command::new(&path).spawn() {
                            Ok(_) => {
                                app.borrow_mut().status_text = "Installer pembaruan dibuka. Ikuti wizard-nya.".into();
                                log_step(&format!("installer pembaruan dijalankan atas klik pengguna: {path}"));
                            }
                            Err(e) => {
                                app.borrow_mut().status_text = format!("Installer tidak bisa dibuka ({e}). File ada di folder Pembaruan.");
                                open_path(&config_dir().join("Pembaruan"));
                            }
                        }
                    }
                }
                _ => {}
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }

    // QR awal
    settings.set_qr_image(qr_image(&qr_url(&app.borrow())));

    // --- menu bar & dock macOS ---
    {
        let (app, settings) = (app.clone(), settings.clone());
        macbar.clone().on_menu_clicked(move |idx| {
            match idx {
                1 => open_audio_file(&app),
                2 => open_settings_page(&settings, 1),
                3 => open_settings_page(&settings, 2),
                4 => open_settings_page(&settings, 5),
                _ => open_settings_page(&settings, 0),
            }
        });
    }
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        macdock.clone().on_dock_clicked(move |idx| {
            {
                let mut a = app.borrow_mut();
                if (0..10).contains(&idx) { a.dock_running[idx as usize] = true; }
                a.dock_last_hover = Instant::now();
            }
            match idx {
                6 => { toggle_music(&app); open_settings_page(&settings, 1); }
                8 => open_settings_page(&settings, 0),
                _ => match launch_dock_app(idx) {
                    Ok(()) => app.borrow_mut().status_text = "Aplikasi dibuka dari Dock.".into(),
                    Err(e) => { app.borrow_mut().status_text = e; app.borrow_mut().expanded = true; }
                },
            }
            sync!(&app, &island, &settings, &macbar, &macdock);
        });
    }
}

/// Saluran menu ikon tray (hanya Windows).
#[cfg(windows)]
fn tray_channel() -> Option<Receiver<i32>> {
    let (tx, rx) = channel();
    start_tray(tx);
    Some(rx)
}
#[cfg(not(windows))]
fn tray_channel() -> Option<Receiver<i32>> { None }

// ---------------- masuk ----------------
fn main() {
    // Windows memberi stack main thread hanya 1 MB; komponen Slint besar
    // bisa overflow. Jalankan semua di thread ber-stack 64 MB (pelajaran Lyrion).
    let child = std::thread::Builder::new()
        .name("morph-main".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(run)
        .expect("gagal membuat thread utama");
    if child.join().is_err() { log_step("thread utama panic"); }
}

fn run() {
    log_step(&format!("=== Morph v{VERSION} mulai ==="));
    let cfg = Config::load();

    // Mode uji pembaruan tanpa GUI (terdokumentasi di README):
    // MORPH_CHECK_UPDATE_CLI=1 [MORPH_UPDATE_URL=http://127.0.0.1:PORT/...] morph
    if std::env::var("MORPH_CHECK_UPDATE_CLI").is_ok() {
        let state = Arc::new(Mutex::new(UpdateState::default()));
        check_update(&cfg.update_repo, &state);
        let s = state.lock().unwrap().clone();
        println!("status: {}", s.status);
        println!("versi-terbaru: {}", s.latest_version);
        println!("catatan-rilis:\n{}", s.notes);
        if s.available {
            drop(s);
            download_update(&state);
            let s = state.lock().unwrap();
            println!("unduhan: {}", s.status);
            println!("file: {}", s.downloaded_path);
            if s.downloaded_path.is_empty() { std::process::exit(2); }
        }
        return;
    }

    std::panic::set_hook(Box::new(|info| {
        log_step(&format!("PANIC: {info}"));
        rfd::MessageDialog::new()
            .set_title("Morph bermasalah")
            .set_description(format!("Terjadi error:\n{info}\n\nDetail tersimpan di morph.log (folder temp / folder aplikasi)."))
            .show();
    }));

    // autostart default ON: pastikan registrasi sesuai config setiap mulai
    if let Err(e) = apply_autostart(cfg.autostart) {
        log_step(&format!("autostart gagal diterapkan: {e}"));
    }

    let (tx, rx) = channel::<ServerEvent>();
    let token = std::env::var("MORPH_TOKEN").unwrap_or_else(|_| make_token());
    let (server, qr_status) = if cfg.qr_on {
        match start_server(token.clone(), tx.clone()) {
            Ok(s) => {
                log_step(&format!("server Kirim File di port {}", s.port));
                (Some(s), "Server aktif, menunggu HP memindai QR…".to_string())
            }
            Err(e) => (None, e),
        }
    } else {
        (None, "Server mati. Nyalakan saklar untuk menerima file.".to_string())
    };

    let island = Rc::new(IslandWindow::new().expect("jendela island gagal dibuat"));
    let settings = Rc::new(SettingsWindow::new().expect("jendela pengaturan gagal dibuat"));
    let macbar = Rc::new(MacBarWindow::new().expect("menu bar gagal dibuat"));
    let macdock = Rc::new(MacDockWindow::new().expect("dock gagal dibuat"));
    settings.hide().ok();
    macbar.hide().ok();
    macdock.hide().ok();

    let demo_state = std::env::var("MORPH_DEMO_STATE").unwrap_or_default();
    let now_i = Instant::now();
    let start_peek = cfg.start_minimized && cfg.model != 2;
    let app = Rc::new(RefCell::new(App {
        next_drink: now_i + Duration::from_secs((cfg.drink_min.max(1) * 60) as u64),
        next_move: now_i + Duration::from_secs((cfg.move_min.max(1) * 60) as u64),
        peek: start_peek,
        demo: !demo_state.is_empty(),
        cfg,
        expanded: false, hover: false, reminder: 0, reminder_prayer_name: String::new(),
        mood: 0, mood_since: now_i, mood_until: None, taps: 0, last_tap: None,
        last_interact: now_i, popup_until: None,
        started: now_i, prop_val: 0.0, eye: (0.0, 0.0), limbs: (0.0, 0.0),
        prayer_fired: HashSet::new(), prayer_snooze_until: None,
        drag_grab: None, settings_drag_grab: None, settings_max: false,
        _stream: None, sink: None, music_playing: false, music_demo: false,
        music_started: None, music_paused_pos: 0.0,
        song_title: String::new(), lyrics: demo_lyrics(),
        token, server, server_tx: tx, server_rx: rx,
        last_file: "Belum ada file diterima".into(),
        qr_status,
        status_text: String::new(), battery: -1, charging: false, tick: 0,
        morph: Morph::default(),
        tray_rx: tray_channel(),
        dock_peek: false, dock_hover: false, dock_last_hover: now_i,
        dock_running: [true, false, false, false, false, false, false, false, false, false],
        update: Arc::new(Mutex::new(UpdateState {
            status: "Belum dicek. Klik Cek Pembaruan.".into(), progress: -1.0, ..Default::default()
        })),
        brightness_pending: None,
    }));

    // keadaan awal untuk screenshot/uji: MORPH_DEMO_STATE
    match demo_state.as_str() {
        "notch" => { app.borrow_mut().cfg.model = 0; }
        "dynamic" => { app.borrow_mut().cfg.model = 1; }
        "bubble" => { app.borrow_mut().cfg.model = 2; }
        "peek" => { let mut a = app.borrow_mut(); a.cfg.model = 0; a.peek = true; }
        "expanded" | "home" => { let mut a = app.borrow_mut(); a.cfg.model = 0; a.expanded = true; }
        "drink" => { app.borrow_mut().cfg.model = 0; trigger_reminder(&app, 1, ""); }
        "move" | "stretch" => { app.borrow_mut().cfg.model = 0; trigger_reminder(&app, 2, ""); }
        "prayer" => { app.borrow_mut().cfg.model = 0; trigger_reminder(&app, 3, "Maghrib"); }
        "music" => { app.borrow_mut().cfg.model = 0; toggle_music(&app); }
        "angry" => { app.borrow_mut().cfg.model = 0; set_mood(&app, 2, None); }
        "settings" | "settings-umum" => { settings.set_page(0); settings.show().ok(); }
        "settings-musik" => { settings.set_page(1); settings.show().ok(); }
        "settings-pengingat" => { settings.set_page(2); settings.show().ok(); }
        "settings-maskot" => { settings.set_page(3); settings.show().ok(); }
        "settings-qr" => { settings.set_page(4); settings.show().ok(); }
        "settings-tampilan" => { settings.set_page(5); settings.show().ok(); }
        "mac" => {
            let mut a = app.borrow_mut();
            a.cfg.mac_desktop = true; a.cfg.mac_window = true; a.cfg.model = 0;
            drop(a);
            settings.set_page(5); settings.show().ok();
        }
        _ => {}
    }

    wire_callbacks(&app, island.clone(), settings.clone(), macbar.clone(), macdock.clone());
    sync_all(&app, &island, &settings, &macbar, &macdock);
    island.show().ok();
    app.borrow_mut().morph.applied = (0, 0, 0, 0, 0); // paksa terapkan setelah jendela ada
    step_island(&app, &island);
    log_step("jendela island tampil");

    // cek pembaruan otomatis saat mulai (thread latar, tidak mengganggu)
    if std::env::var("MORPH_NO_UPDATE_CHECK").is_err() {
        let (repo, state) = { let a = app.borrow(); (a.cfg.update_repo.clone(), a.update.clone()) };
        std::thread::spawn(move || check_update(&repo, &state));
    }

    let timer = Timer::default();
    {
        let (app, island, settings, macbar, macdock) = (app.clone(), island.clone(), settings.clone(), macbar.clone(), macdock.clone());
        timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            tick(&app, &island, &settings, &macbar, &macdock);
        });
    }

    slint::run_event_loop().ok();
    if let Some(s) = app.borrow_mut().server.take() { s.stop.store(true, Ordering::Relaxed); }
    log_step("Morph berhenti");
}
