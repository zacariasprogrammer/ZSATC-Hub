//! ZSATC Hub v2 — login, real in-app server control, KDP Money, Lenovo Boost.
//! No Electron, no WebView, no Chrome needed for control. Instant startup.
//! Security: only allowlisted usernames can log in; passwords are set inside
//! the app on first run and stored only as salted hashes locally. Nothing
//! secret is hardcoded in this (public) repo.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, ProcessesToUpdate, System};

const NEON_BLUE: egui::Color32 = egui::Color32::from_rgb(0, 200, 255);
const NEON_RED: egui::Color32 = egui::Color32::from_rgb(255, 45, 85);
const NEON_GREEN: egui::Color32 = egui::Color32::from_rgb(60, 255, 140);
const NEON_PURPLE: egui::Color32 = egui::Color32::from_rgb(180, 90, 255);
const DIM: egui::Color32 = egui::Color32::from_rgb(160, 170, 190);
const DARK: egui::Color32 = egui::Color32::from_rgb(8, 12, 24);

const APP_URL: &str = "https://zaquimessengermobile-server.ethiodeploy.app/";
const XYZ_URL: &str = "https://zaquimessengermobile-server.ethiodeploy.xyz/";
const GLOBAL_CONFIG_URL: &str =
    "https://zacariasprogrammer.github.io/ZaquiMessenger-Mobile/config.json";
const GITHUB_CONFIG_API: &str =
    "https://api.github.com/repos/zacariasprogrammer/ZaquiMessenger-Mobile/contents/config.json";
const ALLOWED_USERS: [&str; 2] = ["ZaquitoTheBest", "Wally Meta"];
const SUPPORT_EMAIL: &str = "zacariasallen@proton.me";

/// Open the default mail app addressed to ZMM support (no Chrome needed).
fn open_support_email() -> String {
    let mailto = format!("mailto:{SUPPORT_EMAIL}?subject=ZaquiMessenger%20Support");
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd")
        .args(["/C", "start", "", &mailto]).spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(&mailto).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(&mailto).spawn();
    match result {
        Ok(_) => format!("Opening your mail app to {SUPPORT_EMAIL}..."),
        Err(e) => format!("Could not open your mail app: {e}. Copy the email and send it yourself."),
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 760.0])
            .with_min_inner_size([820.0, 560.0])
            .with_title("ZSATC Hub"),
        ..Default::default()
    };
    eframe::run_native("ZSATC Hub", options, Box::new(|_cc| Ok(Box::new(HubApp::new()))))
}

fn app_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.to_path_buf();
        }
    }
    PathBuf::from(".")
}
fn config_path() -> PathBuf { app_dir().join("zsatc-hub-config.json") }
fn auth_path() -> PathBuf { app_dir().join("zsatc-hub-auth.json") }
fn kdp_save_path() -> PathBuf { app_dir().join("zsatc-kdp-money.json") }

// ---------------------------------------------------------------- config
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct HubConfig {
    door: String, // main | backup | auto
    theme: String, // blue | red | purple
    splash: bool,
    auto_check_secs: u64,
    remember_username: String,
    github_token: String, // entered in-app only, stored only on this PC
    start_with_windows: bool,
}
impl Default for HubConfig {
    fn default() -> Self {
        Self { door: "auto".into(), theme: "blue".into(), splash: true,
               auto_check_secs: 30, remember_username: String::new(),
               github_token: String::new(), start_with_windows: false }
    }
}
fn load_config() -> HubConfig {
    std::fs::read_to_string(config_path()).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn save_config(c: &HubConfig) -> Result<(), String> {
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
    std::fs::write(config_path(), text).map_err(|e| e.to_string())
}
fn accent(theme: &str) -> egui::Color32 {
    match theme { "red" => NEON_RED, "purple" => NEON_PURPLE, _ => NEON_BLUE }
}

// ---------------------------------------------------------------- auth
#[derive(Clone, Serialize, Deserialize)]
struct AuthEntry { salt: String, hash: String }
type AuthStore = HashMap<String, AuthEntry>;
fn load_auth() -> AuthStore {
    std::fs::read_to_string(auth_path()).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn save_auth(a: &AuthStore) -> Result<(), String> {
    let text = serde_json::to_string_pretty(a).map_err(|e| e.to_string())?;
    std::fs::write(auth_path(), text).map_err(|e| e.to_string())
}
fn hash_password(salt: &str, password: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes()); h.update(b":"); h.update(password.as_bytes());
    format!("{:x}", h.finalize())
}
fn make_salt() -> String {
    let n = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos()).unwrap_or(0);
    hash_password(&format!("{}-{}", std::process::id(), n), "zsatc-salt")[..32].to_string()
}

// ---------------------------------------------------------------- logo
/// Drawn vector ZSATC logo: neon hexagon shield with a glitch Z.
fn draw_logo(ui: &mut egui::Ui, size: f32, accent_color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center(); let r = size * 0.46;
    let pts: Vec<egui::Pos2> = (0..6).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_3;
        egui::pos2(c.x + r * a.cos(), c.y - r * a.sin())
    }).collect();
    p.add(egui::Shape::convex_polygon(pts.clone(), DARK,
        egui::Stroke::new(2.5, accent_color)));
    let font = egui::FontId::monospace(size * 0.52);
    p.text(c + egui::vec2(-2.0, 1.0), egui::Align2::CENTER_CENTER, "Z", font.clone(), NEON_RED);
    p.text(c + egui::vec2(2.0, -1.0), egui::Align2::CENTER_CENTER, "Z", font.clone(), NEON_BLUE);
    p.text(c, egui::Align2::CENTER_CENTER, "Z", font, egui::Color32::WHITE);
}

// ---------------------------------------------------------------- tabs
#[derive(PartialEq, Clone, Copy)]
enum Tab { Hub, Kdp, Boost, Settings }

// ---------------------------------------------------------------- status
#[derive(Clone)]
struct ServerStatus { label: String, url: String, state: StatusState, latency_ms: Option<u128> }
#[derive(Clone)]
enum StatusState { Checking, Online { version: String }, Down { error: String } }
impl ServerStatus {
    fn online(&self) -> bool { matches!(self.state, StatusState::Online { .. }) }
}
fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false).build().into()
}
fn check_server(label: &str, url: &str) -> ServerStatus {
    let started = Instant::now();
    let state = match http_agent().get(url).call() {
        Ok(mut resp) => {
            let code = resp.status().as_u16();
            match resp.body_mut().read_to_string() {
                Ok(body) => {
                    let ok = body.contains("\"ok\":true") || body.contains("\"ok\": true");
                    if code == 200 && ok {
                        StatusState::Online { version: extract_version(&body).unwrap_or_else(|| "unknown".into()) }
                    } else { StatusState::Down { error: format!("HTTP {code}: {}", truncate(&body, 110)) } }
                }
                Err(e) => StatusState::Down { error: format!("Could not read reply: {e}") },
            }
        }
        Err(e) => StatusState::Down { error: e.to_string() },
    };
    ServerStatus { label: label.into(), url: url.into(), state,
                   latency_ms: Some(started.elapsed().as_millis()) }
}
fn extract_version(body: &str) -> Option<String> {
    let start = body.find("\"version\"")? + 9;
    let rest = &body[start..];
    let q = rest.find('"')? + 1;
    let rest = &rest[q..];
    Some(rest[..rest.find('"')?].to_string())
}
fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() }
    else { format!("{}...", s.chars().take(max).collect::<String>()) }
}
fn clock_now_utc() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{:02}:{:02}:{:02} UTC", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
}
fn days_until_cert_expiry() -> i64 {
    fn days_from_civil(y: i64, m: u64, d: u64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| (d.as_secs() / 86_400) as i64).unwrap_or(0);
    days_from_civil(2026, 12, 27) - now
}

// ------------------------------------------------- global config (GitHub)
fn fetch_global_config() -> Result<String, String> {
    let mut resp = http_agent().get(GLOBAL_CONFIG_URL)
        .header("User-Agent", "ZSATC-Hub").call().map_err(|e| e.to_string())?;
    let code = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if code != 200 { return Err(format!("HTTP {code}: {}", truncate(&body, 140))); }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(v.get("server").and_then(|s| s.as_str()).unwrap_or("unknown").to_string())
}
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}
fn apply_global_config(token: &str, server: &str) -> Result<String, String> {
    let agent = http_agent();
    let auth = format!("Bearer {}", token.trim());
    // 1) current file SHA
    let mut resp = agent.get(&format!("{GITHUB_CONFIG_API}?ref=main"))
        .header("Authorization", &auth).header("Accept", "application/vnd.github+json")
        .header("User-Agent", "ZSATC-Hub").call().map_err(|e| e.to_string())?;
    let code = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if code != 200 { return Err(format!("GitHub read failed HTTP {code}: {}", truncate(&body, 220))); }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let sha = v.get("sha").and_then(|s| s.as_str()).ok_or("GitHub reply had no file SHA")?.to_string();
    // 2) PUT new content
    let content = format!("{{\"server\":\"{server}\"}}");
    let payload = serde_json::json!({
        "message": format!("ZSATC Hub: set global server door to {server}"),
        "content": base64_encode(content.as_bytes()),
        "sha": sha, "branch": "main"
    });
    let mut resp = agent.put(GITHUB_CONFIG_API)
        .header("Authorization", &auth).header("Accept", "application/vnd.github+json")
        .header("User-Agent", "ZSATC-Hub").header("Content-Type", "application/json")
        .send(payload.to_string()).map_err(|e| e.to_string())?;
    let code = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if code == 200 || code == 201 {
        Ok(format!("Global door set to '{server}'. Apps pick it up on next launch."))
    } else {
        Err(format!("GitHub write failed HTTP {code}: {}", truncate(&body, 260)))
    }
}

// ---------------------------------------------------------------- KDP
#[derive(Clone, Serialize, Deserialize)]
struct BookRow { title: String, format: String, price: f64, royalty_per_sale: f64, quantity: u32 }
impl BookRow { fn earnings(&self) -> f64 { self.royalty_per_sale * self.quantity as f64 } }
#[derive(Clone, Serialize, Deserialize, Default)]
struct SaleEntry { date: String, title: String, quantity: u32, amount: f64 }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct KdpData { books: Vec<BookRow>, sales: Vec<SaleEntry>, goal: f64 }
fn preset_books() -> Vec<BookRow> {
    let b = |t: &str, f: &str, p: f64, r: f64| BookRow {
        title: t.into(), format: f.into(), price: p, royalty_per_sale: r, quantity: 0 };
    vec![
        b("The Night We Saved Christmas", "Kindle ebook", 9.99, 6.12),
        b("The Night We Saved Christmas", "Paperback", 14.99, 4.79),
        b("The Night We Saved Christmas", "Hardcover", 17.99, 0.20),
        b("The Little Blue Backpack", "Paperback", 12.99, 0.0),
        b("The Boy Who Built a Robot Friend", "Kindle ebook", 9.99, 0.0),
    ]
}
fn load_kdp() -> KdpData {
    if let Ok(text) = std::fs::read_to_string(kdp_save_path()) {
        if let Ok(mut d) = serde_json::from_str::<KdpData>(&text) {
            if !d.books.is_empty() { if d.goal <= 0.0 { d.goal = 100.0; } return d; }
        }
        // v1 format: plain list of books
        if let Ok(rows) = serde_json::from_str::<Vec<BookRow>>(&text) {
            if !rows.is_empty() { return KdpData { books: rows, sales: vec![], goal: 100.0 }; }
        }
    }
    KdpData { books: preset_books(), sales: vec![], goal: 100.0 }
}
fn save_kdp(d: &KdpData) -> Result<PathBuf, String> {
    let path = kdp_save_path();
    std::fs::write(&path, serde_json::to_string_pretty(d).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(path)
}
fn money(v: f64) -> String { format!("${v:.2}") }
fn cover_color(title: &str) -> egui::Color32 {
    if title.contains("Christmas") { egui::Color32::from_rgb(20, 90, 45) }
    else if title.contains("Backpack") { egui::Color32::from_rgb(25, 70, 150) }
    else if title.contains("Robot") { egui::Color32::from_rgb(90, 45, 140) }
    else { egui::Color32::from_rgb(60, 60, 80) }
}

// ---------------------------------------------------------------- boost
struct ProcRow { pid: u32, name: String, memory: u64, cpu: f32 }
struct DiskRow { mount: String, total: u64, available: u64 }
const BOOST_TARGETS: [&str; 3] = ["vantage", "widgets", "radeon"];
fn is_boost_target(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.contains("muse") || lower.contains("zsatc") { return false; }
    BOOST_TARGETS.iter().any(|t| lower.contains(t))
}
fn is_protected(name: &str) -> bool {
    let l = name.to_lowercase();
    ["system", "registry", "smss", "csrss", "wininit", "winlogon", "services",
     "lsass", "svchost", "dwm", "explorer", "muse", "zsatc"]
        .iter().any(|p| l.contains(p))
}
fn gb(bytes: u64) -> f64 { bytes as f64 / 1_073_741_824.0 }

fn service_status(name: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        match std::process::Command::new("sc.exe").args(["query", name]).output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).to_string()
                    + &String::from_utf8_lossy(&out.stderr);
                if text.contains("RUNNING") { "RUNNING".into() }
                else if text.contains("STOPPED") { "STOPPED".into() }
                else if text.contains("1060") || text.to_lowercase().contains("does not exist") {
                    "NOT INSTALLED".into()
                } else { truncate(text.trim(), 90) }
            }
            Err(e) => format!("Could not check: {e}"),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = name; "Windows only".into() }
}
fn service_elevated(name: &str, enable: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let inner = if enable {
            format!("Set-Service {name} -StartupType Automatic; Start-Service {name}")
        } else {
            format!("Stop-Service {name} -Force; Set-Service {name} -StartupType Disabled")
        };
        let arg = format!(
            "Start-Process powershell -Verb RunAs -ArgumentList '-Command','{inner}'");
        match std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &arg]).spawn() {
            Ok(_) => format!("Windows is asking for admin (UAC). Approve it to {} {name}.",
                             if enable { "start" } else { "stop" }),
            Err(e) => format!("Could not launch admin PowerShell: {e}"),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = (name, enable); "Service toggles work on Windows only.".into() }
}
fn dir_size(path: &std::path::Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for e in entries.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_dir() { total += dir_size(&e.path()); } else { total += m.len(); }
            }
        }
    }
    total
}
fn clean_dir(path: &std::path::Path) -> (u64, u64) {
    let (mut freed, mut failed) = (0u64, 0u64);
    if let Ok(entries) = std::fs::read_dir(path) {
        for e in entries.flatten() {
            let size = if e.path().is_dir() { dir_size(&e.path()) }
                       else { e.metadata().map(|m| m.len()).unwrap_or(0) };
            let res = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) }
                      else { std::fs::remove_file(e.path()) };
            match res { Ok(_) => freed += size, Err(_) => failed += 1 }
        }
    }
    (freed, failed)
}
fn set_start_with_windows(on: bool) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let out = if on {
            std::process::Command::new("reg.exe")
                .args(["add", key, "/v", "ZSATC-Hub", "/t", "REG_SZ", "/d",
                       &format!("\"{}\"", exe.display()), "/f"]).output()
        } else {
            std::process::Command::new("reg.exe")
                .args(["delete", key, "/v", "ZSATC-Hub", "/f"]).output()
        }.map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(if on { "ZSATC Hub will start with Windows.".into() }
               else { "ZSATC Hub will not start with Windows.".into() })
        } else {
            Err(format!("Registry change failed: {}",
                truncate(&String::from_utf8_lossy(&out.stderr), 160)))
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = on; Err("Start-with-Windows works on Windows only.".into()) }
}

// ---------------------------------------------------------------- splash
const SPLASH_SECONDS: f32 = 1.2;
const SPLASH_FADE_SECONDS: f32 = 0.25;
fn splash_color(color: egui::Color32, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(),
        (255.0 * alpha.clamp(0.0, 1.0)) as u8)
}
fn splash_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    x ^= x << 13; x ^= x >> 17; x ^= x << 5;
    (x % 10_000) as f32 / 10_000.0
}
fn draw_glitch_splash(ctx: &egui::Context, elapsed: f32) {
    let progress = (elapsed / SPLASH_SECONDS).clamp(0.0, 1.0);
    let fade = if elapsed > SPLASH_SECONDS - SPLASH_FADE_SECONDS {
        1.0 - (elapsed - (SPLASH_SECONDS - SPLASH_FADE_SECONDS)) / SPLASH_FADE_SECONDS
    } else { 1.0 };
    let tick = (elapsed * 24.0) as u32;
    let flicker = if splash_rand(tick.wrapping_mul(7) + 3) < 0.08 { 0.35 } else { 1.0 };
    let alpha = fade * flicker;
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground, egui::Id::unique("zsatc_glitch_splash")));
    let rect = ctx.viewport_rect();
    let center = rect.center();
    painter.rect_filled(rect, 0.0, splash_color(egui::Color32::from_rgb(5, 8, 18), fade));
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            egui::Stroke::new(1.0, splash_color(NEON_BLUE, alpha * 0.05)));
        y += 6.0;
    }
    for i in 0..7u32 {
        if splash_rand(tick.wrapping_mul(31) + i * 101) < 0.45 { continue; }
        let slice_y = rect.top() + splash_rand(tick + i * 57) * rect.height();
        let slice_h = 2.0 + splash_rand(tick + i * 13) * 10.0;
        let shift = (splash_rand(tick + i * 71) - 0.5) * 60.0;
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(rect.left() + shift, slice_y),
                egui::vec2(rect.width(), slice_h)),
            0.0, splash_color(if i % 2 == 0 { NEON_BLUE } else { NEON_RED }, alpha * 0.16));
    }
    // Logo hexagon above title
    let lc = egui::pos2(center.x, center.y - 130.0);
    let pts: Vec<egui::Pos2> = (0..6).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_3;
        egui::pos2(lc.x + 44.0 * a.cos(), lc.y - 44.0 * a.sin())
    }).collect();
    painter.add(egui::Shape::convex_polygon(pts, splash_color(DARK, alpha),
        egui::Stroke::new(3.0, splash_color(NEON_BLUE, alpha))));
    painter.text(lc + egui::vec2(-2.0, 1.0), egui::Align2::CENTER_CENTER, "Z",
        egui::FontId::monospace(52.0), splash_color(NEON_RED, alpha));
    painter.text(lc, egui::Align2::CENTER_CENTER, "Z",
        egui::FontId::monospace(52.0), splash_color(egui::Color32::WHITE, alpha));

    let grow = (elapsed / 0.3).clamp(0.0, 1.0);
    let grow = 1.0 - (1.0 - grow) * (1.0 - grow);
    let title_font = egui::FontId::monospace(52.0 + 22.0 * grow);
    let title_pos = egui::pos2(center.x, center.y - 30.0);
    let burst = splash_rand(tick.wrapping_mul(17) + 5);
    let split = if burst < 0.35 { 3.0 + burst * 22.0 } else { 2.0 };
    let jitter_y = (splash_rand(tick.wrapping_mul(19) + 9) - 0.5) * split;
    painter.text(title_pos + egui::vec2(-split, jitter_y), egui::Align2::CENTER_CENTER,
        "ZSATC HUB", title_font.clone(), splash_color(NEON_BLUE, alpha * 0.85));
    painter.text(title_pos + egui::vec2(split, -jitter_y), egui::Align2::CENTER_CENTER,
        "ZSATC HUB", title_font.clone(), splash_color(NEON_RED, alpha * 0.85));
    painter.text(title_pos, egui::Align2::CENTER_CENTER, "ZSATC HUB",
        title_font, splash_color(egui::Color32::WHITE, alpha));
    painter.text(egui::pos2(center.x, center.y + 30.0), egui::Align2::CENTER_CENTER,
        "Z S A T C   C l o u d   S e c u r i t y",
        egui::FontId::proportional(17.0), splash_color(DIM, alpha));
    let bar_w = 340.0;
    let bar_rect = egui::Rect::from_center_size(
        egui::pos2(center.x, center.y + 80.0), egui::vec2(bar_w, 8.0));
    painter.rect_filled(bar_rect, 4.0, splash_color(egui::Color32::from_rgb(30, 40, 60), alpha));
    let fill_w = bar_w * progress;
    if fill_w > 2.0 {
        let blue_w = fill_w * 0.7;
        painter.rect_filled(egui::Rect::from_min_size(bar_rect.min, egui::vec2(blue_w, 8.0)),
            4.0, splash_color(NEON_BLUE, alpha));
        if fill_w > blue_w {
            painter.rect_filled(egui::Rect::from_min_size(
                egui::pos2(bar_rect.min.x + blue_w, bar_rect.min.y),
                egui::vec2(fill_w - blue_w, 8.0)), 4.0, splash_color(NEON_RED, alpha));
        }
    }
    painter.text(egui::pos2(center.x, center.y + 108.0), egui::Align2::CENTER_CENTER,
        format!("LOADING {:.0}%", progress * 100.0),
        egui::FontId::monospace(13.0), splash_color(NEON_GREEN, alpha));
}

// ---------------------------------------------------------------- app
struct HubApp {
    tab: Tab,
    config: HubConfig,
    splash_start: Instant,
    splash_done: bool,
    // login
    logged_in: Option<String>,
    login_user: String,
    login_pass: String,
    login_confirm: String,
    login_error: String,
    shake_start: Option<Instant>,
    // hub control
    servers: Vec<ServerStatus>,
    status_rx: Option<Receiver<Vec<ServerStatus>>>,
    last_checked: Option<String>,
    last_check_start: Option<Instant>,
    history: Vec<(bool, bool)>,
    global_current: Option<String>,
    global_rx: Option<Receiver<Result<String, String>>>,
    global_message: String,
    token_input: String,
    pending_global: Option<String>,
    hub_message: String,
    support_message: String,
    // kdp
    kdp: KdpData,
    kdp_message: String,
    sale_date: String,
    sale_book: usize,
    sale_qty: u32,
    author_copies: u32,
    author_cost: f64,
    // boost
    sys: Option<System>,
    sys_error: Option<String>,
    top_processes: Vec<ProcRow>,
    disks: Vec<DiskRow>,
    last_boost_refresh: Option<Instant>,
    boost_message: String,
    tailscale_status: String,
    warp_status: String,
    temp_size: Option<u64>,
    pending_kill: Option<(u32, String)>,
    pending_temp_clean: bool,
    // settings
    settings_message: String,
}

impl HubApp {
    fn new() -> Self {
        let config = load_config();
        let (sys, sys_error) = match System::new_all() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("Could not read system info: {e}"))),
        };
        let mut app = Self {
            tab: Tab::Hub,
            splash_done: !config.splash,
            config: config.clone(),
            splash_start: Instant::now(),
            logged_in: None,
            login_user: config.remember_username.clone(),
            login_pass: String::new(), login_confirm: String::new(),
            login_error: String::new(), shake_start: None,
            servers: vec![
                ServerStatus { label: "Principal (.app)".into(), url: APP_URL.into(),
                               state: StatusState::Checking, latency_ms: None },
                ServerStatus { label: "Backup (.xyz)".into(), url: XYZ_URL.into(),
                               state: StatusState::Checking, latency_ms: None },
            ],
            status_rx: None, last_checked: None, last_check_start: None,
            history: Vec::new(), global_current: None, global_rx: None,
            global_message: String::new(), token_input: String::new(),
            pending_global: None, hub_message: String::new(),
            support_message: String::new(),
            kdp: load_kdp(), kdp_message: String::new(),
            sale_date: String::new(), sale_book: 0, sale_qty: 1,
            author_copies: 10, author_cost: 5.0,
            sys, sys_error, top_processes: Vec::new(), disks: Vec::new(),
            last_boost_refresh: None, boost_message: String::new(),
            tailscale_status: "not checked yet".into(),
            warp_status: "not checked yet".into(),
            temp_size: None, pending_kill: None, pending_temp_clean: false,
            settings_message: String::new(),
        };
        app.start_status_check();
        app.refresh_global();
        app.refresh_boost();
        app.refresh_services();
        app
    }
    fn accent(&self) -> egui::Color32 { accent(&self.config.theme) }
    fn save_cfg(&mut self) {
        if let Err(e) = save_config(&self.config) {
            self.hub_message = format!("Could not save Hub settings: {e}");
        }
    }

    // ---- login
    fn try_login(&mut self) {
        let user = self.login_user.trim().to_string();
        if !ALLOWED_USERS.contains(&user.as_str()) {
            self.login_error = "That username is not allowed in ZSATC Hub. Only ZaquitoTheBest and Wally Meta.".into();
            self.shake_start = Some(Instant::now());
            return;
        }
        let mut auth = load_auth();
        match auth.get(&user).cloned() {
            None => {
                // first run: set password inside the app
                if self.login_pass.len() < 6 {
                    self.login_error = "Choose a fresh password with at least 6 characters. Never share it in chat.".into();
                    self.shake_start = Some(Instant::now()); return;
                }
                if self.login_pass != self.login_confirm {
                    self.login_error = "Passwords do not match. Type the same one twice.".into();
                    self.shake_start = Some(Instant::now()); return;
                }
                let salt = make_salt();
                let hash = hash_password(&salt, &self.login_pass);
                auth.insert(user.clone(), AuthEntry { salt, hash });
                if let Err(e) = save_auth(&auth) {
                    self.login_error = format!("Could not save login on this PC: {e}");
                    return;
                }
                self.finish_login(user);
            }
            Some(entry) => {
                if hash_password(&entry.salt, &self.login_pass) == entry.hash {
                    self.finish_login(user);
                } else {
                    self.login_error = "Wrong password. Try again.".into();
                    self.shake_start = Some(Instant::now());
                }
            }
        }
    }
    fn finish_login(&mut self, user: String) {
        self.config.remember_username = user.clone();
        self.save_cfg();
        self.logged_in = Some(user);
        self.login_pass.clear(); self.login_confirm.clear(); self.login_error.clear();
    }
    fn login_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        let shake = self.shake_start.map(|t| {
            let e = t.elapsed().as_secs_f32();
            if e < 0.45 { (e * 55.0).sin() * 9.0 * (1.0 - e / 0.45) } else { 0.0 }
        }).unwrap_or(0.0);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(46.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() / 2.0 - 44.0 + shake).max(0.0));
                    draw_logo(ui, 88.0, acc);
                });
                ui.label(egui::RichText::new("ZSATC HUB").size(34.0).strong().color(acc));
                ui.label(egui::RichText::new("ZSATC Cloud Security — owners only").color(DIM));
                ui.add_space(18.0);
                let user = self.login_user.trim().to_string();
                let first_run = ALLOWED_USERS.contains(&user.as_str())
                    && !load_auth().contains_key(&user);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() / 2.0 - 150.0 + shake).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.label("Username");
                        ui.add(egui::TextEdit::singleline(&mut self.login_user)
                            .desired_width(300.0).hint_text("ZaquitoTheBest or Wally Meta"));
                        ui.add_space(6.0);
                        ui.label(if first_run { "Create your password (first time)" } else { "Password" });
                        ui.add(egui::TextEdit::singleline(&mut self.login_pass)
                            .password(true).desired_width(300.0));
                        if first_run {
                            ui.add_space(6.0);
                            ui.label("Type it again");
                            ui.add(egui::TextEdit::singleline(&mut self.login_confirm)
                                .password(true).desired_width(300.0));
                            ui.label(egui::RichText::new(
                                "Pick a FRESH password here in the app. Never share it in chat.")
                                .color(NEON_GREEN).small());
                        }
                        ui.add_space(12.0);
                        let label = if first_run { "🔐 Create login + enter" } else { "🔐 Log in" };
                        if ui.add_sized([300.0, 38.0],
                            egui::Button::new(egui::RichText::new(label).strong().size(16.0))).clicked() {
                            self.try_login();
                        }
                        if !self.login_error.is_empty() {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(&self.login_error).color(NEON_RED));
                        }
                    });
                });
                ui.add_space(26.0);
                ui.label(egui::RichText::new(format!("🆘 ZaquiMessenger Support: {SUPPORT_EMAIL}"))
                    .color(DIM).small());
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() / 2.0 - 118.0).max(0.0));
                    if ui.small_button("📋 Copy email").clicked() {
                        ui.ctx().copy_text(SUPPORT_EMAIL.to_string());
                        self.support_message = "Support email copied.".into();
                    }
                    if ui.small_button("✉️ Email support").clicked() {
                        self.support_message = open_support_email();
                    }
                });
                if !self.support_message.is_empty() {
                    ui.label(egui::RichText::new(&self.support_message).color(NEON_GREEN).small());
                }
            });
        });
        if self.shake_start.map(|t| t.elapsed().as_secs_f32() < 0.5).unwrap_or(false) {
            ui.ctx().request_repaint();
        }
        if ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) { self.try_login(); }
    }

    // ---- status / global
    fn start_status_check(&mut self) {
        for s in &mut self.servers { s.state = StatusState::Checking; }
        self.last_check_start = Some(Instant::now());
        let (tx, rx) = channel();
        self.status_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(vec![check_server("Principal (.app)", APP_URL),
                                 check_server("Backup (.xyz)", XYZ_URL)]);
        });
    }
    fn poll_status(&mut self) {
        if let Some(rx) = &self.status_rx {
            if let Ok(results) = rx.try_recv() {
                self.history.push((results[0].online(), results[1].online()));
                if self.history.len() > 30 { self.history.remove(0); }
                self.servers = results;
                self.status_rx = None;
                self.last_checked = Some(clock_now_utc());
            }
        }
        if let Some(rx) = &self.global_rx {
            if let Ok(result) = rx.try_recv() {
                match result {
                    Ok(v) => {
                        // fetch result is a door name; apply result is a sentence
                        if ["main", "backup", "auto"].contains(&v.as_str()) {
                            self.global_current = Some(v);
                        } else {
                            self.global_message = v;
                            self.refresh_global();
                        }
                    }
                    Err(e) => self.global_message = e,
                }
                self.global_rx = None;
            }
        }
        // auto-check
        let due = self.last_check_start
            .map(|t| t.elapsed() >= Duration::from_secs(self.config.auto_check_secs.max(10)))
            .unwrap_or(true);
        if due && self.status_rx.is_none() { self.start_status_check(); }
    }
    fn refresh_global(&mut self) {
        let (tx, rx): (Sender<Result<String, String>>, Receiver<Result<String, String>>) = channel();
        self.global_rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(fetch_global_config()); });
    }
    fn apply_global(&mut self, server: String) {
        let token = if !self.token_input.trim().is_empty() {
            self.token_input.trim().to_string()
        } else { self.config.github_token.clone() };
        if token.is_empty() {
            self.global_message = "Token needed: paste your GitHub fine-grained token in the masked field below (inside this app only, never in chat), then try again.".into();
            return;
        }
        // remember token locally on this PC only
        self.config.github_token = token.clone();
        self.save_cfg();
        self.global_message = format!("Setting global door to '{server}'...");
        let (tx, rx) = channel();
        self.global_rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(apply_global_config(&token, &server)); });
    }
    fn active_door_label(&self) -> String {
        match self.config.door.as_str() {
            "main" => "Main (.app)".into(),
            "backup" => "Backup (.xyz)".into(),
            _ => {
                if self.servers[0].online() { "Auto → Main (.app)".into() }
                else if self.servers[1].online() { "Auto → Backup (.xyz)".into() }
                else { "Auto → checking".into() }
            }
        }
    }

    // ---- boost
    fn refresh_services(&mut self) {
        self.tailscale_status = service_status("Tailscale");
        self.warp_status = service_status("CloudflareWARP");
    }
    fn refresh_boost(&mut self) {
        if let Some(sys) = &mut self.sys {
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let mut rows: Vec<ProcRow> = sys.processes().iter().map(|(pid, p)| ProcRow {
                pid: pid.as_u32(), name: p.name().to_string_lossy().into_owned(),
                memory: p.memory(), cpu: p.cpu_usage(),
            }).collect();
            rows.sort_by(|a, b| b.memory.cmp(&a.memory));
            rows.truncate(12);
            self.top_processes = rows;
        }
        if let Ok(disks) = Disks::new_with_refreshed_list() {
            self.disks = disks.iter().map(|d| DiskRow {
                mount: d.mount_point().display().to_string(),
                total: d.total_space(), available: d.available_space(),
            }).filter(|d| d.total > 0).collect();
        }
        self.last_boost_refresh = Some(Instant::now());
    }
    fn kill_pid(&mut self, pid: u32, name: &str) {
        let mut done = false;
        if let Some(sys) = &mut self.sys {
            sys.refresh_processes(ProcessesToUpdate::All, true);
            if let Some(p) = sys.process(sysinfo::Pid::from_u32(pid)) { done = p.kill(); }
        }
        self.boost_message = if done { format!("Closed {name} (PID {pid}).") }
            else { format!("Could not close {name}. It may need admin, or it already closed.") };
        self.refresh_boost();
    }
    fn run_boost(&mut self) {
        let own = std::process::id();
        let mut killed = Vec::new();
        if let Some(sys) = &mut self.sys {
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let targets: Vec<(sysinfo::Pid, String)> = sys.processes().iter()
                .filter(|(pid, p)| pid.as_u32() != own && is_boost_target(&p.name().to_string_lossy()))
                .map(|(pid, p)| (*pid, p.name().to_string_lossy().into_owned())).collect();
            for (pid, name) in targets {
                if let Some(p) = sys.process(pid) { if p.kill() { killed.push(name); } }
            }
        }
        self.boost_message = if killed.is_empty() {
            "Boost done: no Vantage / Widgets / Radeon background apps were running. Clean already.".into()
        } else { format!("Boost done. Closed: {}", killed.join(", ")) };
        self.refresh_boost();
    }
}

impl eframe::App for HubApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_status();
        if !self.splash_done {
            let elapsed = self.splash_start.elapsed().as_secs_f32();
            let skip = ui.ctx().input(|i| i.pointer.any_pressed()
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
            if skip || elapsed >= SPLASH_SECONDS {
                self.splash_done = true;
            } else {
                ui.ctx().request_repaint();
                if elapsed < SPLASH_SECONDS - SPLASH_FADE_SECONDS {
                    draw_glitch_splash(ui.ctx(), elapsed);
                    return;
                }
                if self.logged_in.is_none() { self.login_ui(ui); } else { self.main_ui(ui); }
                draw_glitch_splash(ui.ctx(), elapsed);
                return;
            }
        }
        if self.logged_in.is_none() { self.login_ui(ui); } else { self.main_ui(ui); }
    }
}

impl HubApp {
    fn main_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        ui.ctx().request_repaint_after(Duration::from_millis(600));
        if self.tab == Tab::Boost {
            let due = self.last_boost_refresh
                .map(|t| t.elapsed() >= Duration::from_secs(2)).unwrap_or(true);
            if due { self.refresh_boost(); }
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_logo(ui, 46.0, acc);
                ui.label(egui::RichText::new("ZSATC").size(28.0).strong().color(acc));
                ui.label(egui::RichText::new("HUB").size(28.0).strong().color(NEON_RED));
                ui.label(egui::RichText::new(" v2").color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("🔒 Lock").clicked() {
                        self.logged_in = None;
                        self.login_pass.clear();
                    }
                    if let Some(user) = &self.logged_in {
                        ui.label(egui::RichText::new(format!("👑 {user}"))
                            .strong().color(NEON_GREEN));
                    }
                });
            });
            // overview widgets
            let ram_pct = self.sys.as_ref().map(|s| {
                if s.total_memory() > 0 { s.used_memory() as f32 / s.total_memory() as f32 } else { 0.0 }
            }).unwrap_or(0.0);
            let kdp_total: f64 = self.kdp.books.iter().map(|b| b.earnings()).sum();
            ui.horizontal(|ui| {
                let widget = |ui: &mut egui::Ui, title: &str, value: String, color: egui::Color32| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_min_width(170.0);
                        ui.label(egui::RichText::new(title).small().color(DIM));
                        ui.label(egui::RichText::new(value).strong().color(color));
                    });
                };
                widget(ui, "🚪 ACTIVE DOOR", self.active_door_label(), acc);
                widget(ui, "🧠 RAM", format!("{:.0}% used", ram_pct * 100.0),
                       if ram_pct < 0.85 { NEON_GREEN } else { NEON_RED });
                widget(ui, "💰 KDP EARNED", money(kdp_total), NEON_GREEN);
                let days = days_until_cert_expiry();
                widget(ui, "🔑 CERT", format!("{days} day(s) left"),
                       if days > 4 { NEON_GREEN } else { NEON_RED });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Hub, "🏢 Hub Control");
                ui.selectable_value(&mut self.tab, Tab::Kdp, "💰 KDP Money");
                ui.selectable_value(&mut self.tab, Tab::Boost, "⚡ Lenovo Boost");
                ui.selectable_value(&mut self.tab, Tab::Settings, "⚙️ Settings");
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                match self.tab {
                    Tab::Hub => self.hub_ui(ui),
                    Tab::Kdp => self.kdp_ui(ui),
                    Tab::Boost => self.boost_ui(ui),
                    Tab::Settings => self.settings_ui(ui),
                }
            });
        });
        self.confirm_dialogs(ui);
    }

    fn confirm_dialogs(&mut self, ui: &mut egui::Ui) {
        if let Some(server) = self.pending_global.clone() {
            egui::Window::new("Change global door?").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
                    ui.label(format!("Set the GLOBAL ZaquiMessenger door to '{server}' for every app on next launch?"));
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("✅ Yes, apply").strong()).clicked() {
                            self.pending_global = None;
                            self.apply_global(server.clone());
                        }
                        if ui.button("Cancel").clicked() { self.pending_global = None; }
                    });
                });
        }
        if let Some((pid, name)) = self.pending_kill.clone() {
            egui::Window::new("Close this app?").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
                    ui.label(format!("Force-close {name} (PID {pid})? Unsaved work in it will be lost."));
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("✕ Close it").strong()).clicked() {
                            self.pending_kill = None;
                            self.kill_pid(pid, &name);
                        }
                        if ui.button("Cancel").clicked() { self.pending_kill = None; }
                    });
                });
        }
        if self.pending_temp_clean {
            let size = self.temp_size.unwrap_or(0);
            egui::Window::new("Clean temp files?").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
                    ui.label(format!("Delete temp files ({:.1} MB measured)? Files in use will be skipped.",
                                     size as f64 / 1_048_576.0));
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("🧹 Clean now").strong()).clicked() {
                            self.pending_temp_clean = false;
                            let tmp = std::env::temp_dir();
                            let (freed, failed) = clean_dir(&tmp);
                            self.boost_message = format!(
                                "Temp cleaned: freed {:.1} MB, {failed} item(s) skipped (in use).",
                                freed as f64 / 1_048_576.0);
                            self.temp_size = Some(dir_size(&tmp));
                        }
                        if ui.button("Cancel").clicked() { self.pending_temp_clean = false; }
                    });
                });
        }
    }

    fn hub_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        let any_down = self.servers.iter().any(|s| matches!(s.state, StatusState::Down { .. }));
        if any_down {
            egui::Frame::group(ui.style()).fill(egui::Color32::from_rgb(70, 15, 25)).show(ui, |ui| {
                ui.label(egui::RichText::new("🚨 A door is DOWN — check the cards below. Backup door keeps ZaquiMessenger alive.")
                    .strong().color(egui::Color32::WHITE));
            });
            ui.add_space(8.0);
        }
        ui.label(egui::RichText::new("🏢 Server Control — change stuff right here, no dashboard, no Chrome")
            .size(19.0).strong().color(acc));
        ui.add_space(8.0);

        // door switcher (local Hub choice)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("🚪 My door (this Hub)").strong().size(16.0));
            ui.label(egui::RichText::new(format!("Active: {}", self.active_door_label())).color(NEON_GREEN));
            ui.horizontal(|ui| {
                for (value, label) in [("main", "Main (.app)"), ("backup", "Backup (.xyz)"), ("auto", "Auto")] {
                    if ui.selectable_label(self.config.door == value, label).clicked() {
                        self.config.door = value.into();
                        self.save_cfg();
                        self.hub_message = format!("Hub door saved: {label}");
                    }
                }
            });
        });
        ui.add_space(8.0);

        for server in &self.servers {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_logo(ui, 34.0, acc);
                    let (text, color) = match &server.state {
                        StatusState::Checking => ("Checking...".to_string(), DIM),
                        StatusState::Online { version } => (format!("ONLINE — version {version}"), NEON_GREEN),
                        StatusState::Down { error } => (format!("DOWN — {error}"), NEON_RED),
                    };
                    ui.label(egui::RichText::new("●").size(20.0).color(color));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&server.label).strong().size(16.0));
                        ui.label(egui::RichText::new(&server.url).color(DIM).small());
                        ui.label(egui::RichText::new(text).color(color));
                        if let Some(ms) = server.latency_ms {
                            ui.label(egui::RichText::new(format!("⚡ {ms} ms")).color(acc).small());
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }

        ui.horizontal(|ui| {
            if ui.button(egui::RichText::new("↻ Check now").strong()).clicked() {
                self.start_status_check();
            }
            if let Some(t) = &self.last_checked {
                ui.label(egui::RichText::new(format!("Last checked {t} • auto every {}s",
                    self.config.auto_check_secs)).color(DIM));
            }
        });
        if !self.history.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new("History (last checks): .app top row, .xyz bottom row").color(DIM).small());
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2((self.history.len() as f32 * 14.0).max(60.0), 34.0), egui::Sense::hover());
            let p = ui.painter();
            for (i, (app_ok, xyz_ok)) in self.history.iter().enumerate() {
                let x = rect.left() + i as f32 * 14.0 + 6.0;
                p.circle_filled(egui::pos2(x, rect.top() + 8.0), 5.0,
                    if *app_ok { NEON_GREEN } else { NEON_RED });
                p.circle_filled(egui::pos2(x, rect.top() + 24.0), 5.0,
                    if *xyz_ok { NEON_GREEN } else { NEON_RED });
            }
        }

        ui.add_space(14.0);
        // global config control
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("🌍 Global door (every ZaquiMessenger app)").strong().size(16.0));
            let current = self.global_current.clone().unwrap_or_else(|| "checking...".into());
            ui.label(egui::RichText::new(format!("Global setting right now: {current}"))
                .color(NEON_GREEN).strong());
            ui.horizontal(|ui| {
                for (value, label) in [("main", "Set Main"), ("backup", "Set Backup"), ("auto", "Set Auto")] {
                    if ui.button(label).clicked() { self.pending_global = Some(value.into()); }
                }
                if ui.button("↻ Re-read global").clicked() { self.refresh_global(); }
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new(
                "Changing the global door needs your GitHub fine-grained token. Paste it here in the app only — masked, stored only on this PC, never in chat.")
                .color(DIM).small());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.token_input)
                    .password(true).desired_width(340.0).hint_text("GitHub token (app only)"));
                if ui.button("Save token on this PC").clicked() {
                    if self.token_input.trim().is_empty() {
                        self.global_message = "Paste a token first.".into();
                    } else {
                        self.config.github_token = self.token_input.trim().to_string();
                        self.save_cfg();
                        self.token_input.clear();
                        self.global_message = "Token saved on this PC only.".into();
                    }
                }
                if !self.config.github_token.is_empty() && ui.button("Forget token").clicked() {
                    self.config.github_token.clear();
                    self.save_cfg();
                    self.global_message = "Token forgotten on this PC.".into();
                }
            });
            if !self.config.github_token.is_empty() {
                ui.label(egui::RichText::new("🔑 Token saved on this PC (hidden).").color(DIM).small());
            }
            if !self.global_message.is_empty() {
                ui.label(egui::RichText::new(&self.global_message).color(acc));
            }
        });

        ui.add_space(14.0);
        // ZMM support card
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("🆘 ZaquiMessenger Support").strong().size(16.0).color(acc));
            ui.label(egui::RichText::new(
                "Locked out, a door is down, or something looks wrong? Email support — a real person reads it.")
                .color(DIM));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(SUPPORT_EMAIL).strong().size(16.0).color(NEON_GREEN));
                if ui.button("📋 Copy email").clicked() {
                    ui.ctx().copy_text(SUPPORT_EMAIL.to_string());
                    self.support_message = "Support email copied — paste it anywhere.".into();
                }
                if ui.button(egui::RichText::new("✉️ Email support").strong()).clicked() {
                    self.support_message = open_support_email();
                }
            });
            if !self.support_message.is_empty() {
                ui.label(egui::RichText::new(&self.support_message).color(acc));
            }
        });

        ui.add_space(14.0);
        let days = days_until_cert_expiry();
        let (cert_text, cert_color) = if days > 4 {
            (format!("🔑 zsatcapps certificate: expires Dec 27, 2026 — {days} days left"), NEON_GREEN)
        } else if days >= 0 {
            (format!("🔑 zsatcapps certificate: only {days} day(s) left. Renew soon."), NEON_RED)
        } else {
            (format!("🔑 zsatcapps certificate: expired {} day(s) ago. Renew it.", -days), NEON_RED)
        };
        ui.label(egui::RichText::new(cert_text).color(cert_color).size(15.0).strong());
        ui.label(egui::RichText::new(
            "Renew checklist: 1) InfinityFree → SSL Certificates  2) zsatcapps domain  3) Request/renew free cert  4) Wait for green/active  5) Check here again.")
            .color(DIM));
        if !self.hub_message.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.hub_message).color(acc));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(
            "Domain status + switching only. No watching messages or calls — ever.").color(DIM).small());
    }
}

impl HubApp {
    fn kdp_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        ui.label(egui::RichText::new("💰 KDP Money Tracker").size(20.0).strong().color(acc));
        ui.label(egui::RichText::new("Type how many sold. Earnings update live. Ebooks always use the 70% royalty.").color(DIM));
        ui.add_space(8.0);

        // cover cards
        ui.horizontal_wrapped(|ui| {
            for book in &self.kdp.books {
                egui::Frame::group(ui.style()).fill(cover_color(&book.title)).show(ui, |ui| {
                    ui.set_width(150.0);
                    ui.set_height(86.0);
                    ui.label(egui::RichText::new("📚").size(20.0));
                    ui.label(egui::RichText::new(&book.title).strong().color(egui::Color32::WHITE).small());
                    ui.label(egui::RichText::new(&book.format).color(DIM).small());
                    ui.label(egui::RichText::new(money(book.earnings())).strong().color(NEON_GREEN));
                });
            }
        });
        ui.add_space(10.0);

        let mut remove_index: Option<usize> = None;
        egui::Grid::new("kdp_grid").striped(true).spacing([10.0, 8.0]).show(ui, |ui| {
            for h in ["Book", "Format", "Price", "Royalty / sale", "Sold"] {
                ui.label(egui::RichText::new(h).strong().color(acc));
            }
            ui.label(egui::RichText::new("Earned").strong().color(NEON_GREEN));
            ui.label(""); ui.end_row();
            for (i, row) in self.kdp.books.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut row.title).desired_width(230.0));
                ui.add(egui::TextEdit::singleline(&mut row.format).desired_width(110.0));
                ui.add(egui::DragValue::new(&mut row.price).speed(0.05).range(0.0..=999.0).prefix("$"));
                ui.add(egui::DragValue::new(&mut row.royalty_per_sale).speed(0.01).range(0.0..=999.0).prefix("$"));
                ui.add(egui::DragValue::new(&mut row.quantity).speed(1.0).range(0..=1_000_000));
                ui.label(egui::RichText::new(money(row.earnings())).strong().color(NEON_GREEN));
                if ui.button("✕").clicked() { remove_index = Some(i); }
                ui.end_row();
            }
        });
        if let Some(i) = remove_index {
            if i < self.kdp.books.len() { self.kdp.books.remove(i); }
        }

        let total_books: u32 = self.kdp.books.iter().map(|b| b.quantity).sum();
        let total_money: f64 = self.kdp.books.iter().map(|b| b.earnings()).sum();
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("TOTAL EARNED:").size(19.0).strong());
            ui.label(egui::RichText::new(money(total_money)).size(26.0).strong().color(NEON_GREEN));
            ui.label(egui::RichText::new(format!("({total_books} book(s) sold)")).color(DIM));
        });
        ui.horizontal(|ui| {
            ui.label("🎯 Monthly goal $");
            ui.add(egui::DragValue::new(&mut self.kdp.goal).speed(1.0).range(1.0..=100_000.0));
            let pct = if self.kdp.goal > 0.0 { (total_money / self.kdp.goal) as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(pct.clamp(0.0, 1.0)).desired_width(260.0).fill(NEON_GREEN));
            ui.label(format!("{:.0}% of goal", pct * 100.0));
        });
        ui.horizontal(|ui| {
            if ui.button("＋ Add a book").clicked() {
                self.kdp.books.push(BookRow { title: "New book".into(), format: "Paperback".into(),
                    price: 0.0, royalty_per_sale: 0.0, quantity: 0 });
            }
            if ui.button(egui::RichText::new("💾 Save numbers").strong()).clicked() {
                self.kdp_message = match save_kdp(&self.kdp) {
                    Ok(p) => format!("Saved. Numbers survive restarts. ({})", p.display()),
                    Err(e) => format!("Save failed: {e}"),
                };
            }
            if ui.button("📄 Export CSV").clicked() {
                self.kdp_message = match export_csv(&self.kdp) {
                    Ok(p) => format!("Exported: {}", p.display()),
                    Err(e) => format!("Export failed: {e}"),
                };
            }
            if ui.button("Reset to my books").clicked() {
                self.kdp.books = preset_books();
                self.kdp_message = "Back to preset books. Press Save to keep this.".into();
            }
        });

        ui.add_space(14.0);
        ui.label(egui::RichText::new("🧾 Sales log").size(17.0).strong().color(acc));
        ui.horizontal(|ui| {
            ui.label("Date");
            ui.add(egui::TextEdit::singleline(&mut self.sale_date).desired_width(110.0).hint_text("2026-12-23"));
            let titles: Vec<String> = self.kdp.books.iter()
                .map(|b| format!("{} ({})", b.title, b.format)).collect();
            if self.sale_book >= titles.len() { self.sale_book = 0; }
            egui::ComboBox::from_id_salt("sale_book")
                .selected_text(titles.get(self.sale_book).cloned().unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (i, t) in titles.iter().enumerate() {
                        ui.selectable_value(&mut self.sale_book, i, t);
                    }
                });
            ui.label("Qty");
            ui.add(egui::DragValue::new(&mut self.sale_qty).range(1..=100_000));
            if ui.button("＋ Log sale").clicked() {
                if let Some(book) = self.kdp.books.get(self.sale_book).cloned() {
                    let date = if self.sale_date.trim().is_empty() {
                        "today".to_string()
                    } else { self.sale_date.trim().to_string() };
                    let amount = book.royalty_per_sale * self.sale_qty as f64;
                    self.kdp.sales.push(SaleEntry {
                        date, title: format!("{} ({})", book.title, book.format),
                        quantity: self.sale_qty, amount });
                    self.kdp_message = "Sale logged. Press Save numbers to keep it.".into();
                }
            }
        });
        let mut remove_sale: Option<usize> = None;
        for (i, s) in self.kdp.sales.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{} — {} × {} = {}", s.date, s.title, s.quantity, money(s.amount)));
                if ui.button("✕").clicked() { remove_sale = Some(i); }
            });
        }
        if let Some(i) = remove_sale { self.kdp.sales.remove(i); }

        // earnings chart by log date
        if !self.kdp.sales.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("📊 Earnings by date").strong().color(acc));
            let mut by_date: Vec<(String, f64)> = Vec::new();
            for s in &self.kdp.sales {
                if let Some(e) = by_date.iter_mut().find(|(d, _)| *d == s.date) { e.1 += s.amount; }
                else { by_date.push((s.date.clone(), s.amount)); }
            }
            let max = by_date.iter().map(|(_, v)| *v).fold(0.01f64, f64::max);
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2((by_date.len() as f32 * 74.0).max(200.0), 130.0), egui::Sense::hover());
            let p = ui.painter();
            for (i, (date, value)) in by_date.iter().enumerate() {
                let h = (*value / max) as f32 * 86.0;
                let x = rect.left() + i as f32 * 74.0 + 10.0;
                p.rect_filled(egui::Rect::from_min_size(
                    egui::pos2(x, rect.bottom() - 28.0 - h), egui::vec2(46.0, h)),
                    4.0, if i % 2 == 0 { acc } else { NEON_GREEN });
                p.text(egui::pos2(x + 23.0, rect.bottom() - 34.0 - h),
                    egui::Align2::CENTER_BOTTOM, money(*value),
                    egui::FontId::proportional(11.0), egui::Color32::WHITE);
                p.text(egui::pos2(x + 23.0, rect.bottom() - 12.0),
                    egui::Align2::CENTER_CENTER, date,
                    egui::FontId::proportional(10.0), DIM);
            }
        }

        ui.add_space(14.0);
        ui.label(egui::RichText::new("📦 Author-copy calculator").size(17.0).strong().color(acc));
        ui.horizontal(|ui| {
            ui.label("Copies");
            ui.add(egui::DragValue::new(&mut self.author_copies).range(0..=100_000));
            ui.label("Cost each $");
            ui.add(egui::DragValue::new(&mut self.author_cost).speed(0.05).range(0.0..=999.0));
            let total = self.author_copies as f64 * self.author_cost;
            ui.label(egui::RichText::new(format!("Total cost: {}", money(total))).strong());
            ui.label(egui::RichText::new(format!("(earned {} so far)", money(total_money))).color(DIM));
        });
        if !self.kdp_message.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.kdp_message).color(acc));
        }
    }
}
fn export_csv(d: &KdpData) -> Result<PathBuf, String> {
    let path = app_dir().join("zsatc-kdp-export.csv");
    let mut out = String::from("title,format,price,royalty_per_sale,quantity,earned\n");
    for b in &d.books {
        out += &format!("\"{}\",\"{}\",{:.2},{:.2},{},{:.2}\n",
            b.title.replace('"', "'"), b.format.replace('"', "'"),
            b.price, b.royalty_per_sale, b.quantity, b.earnings());
    }
    out += "\ndate,title,quantity,amount\n";
    for s in &d.sales {
        out += &format!("\"{}\",\"{}\",{},{:.2}\n",
            s.date.replace('"', "'"), s.title.replace('"', "'"), s.quantity, s.amount);
    }
    std::fs::write(&path, out).map_err(|e| e.to_string())?;
    Ok(path)
}

impl HubApp {
    fn boost_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        ui.label(egui::RichText::new("⚡ Lenovo Boost").size(20.0).strong().color(acc));
        ui.label(egui::RichText::new("Real RAM, disks, services and apps — controlled right here.").color(DIM));
        ui.add_space(10.0);
        if let Some(error) = &self.sys_error {
            ui.label(egui::RichText::new(error).color(NEON_RED));
            return;
        }
        let (total, used, free, cpu) = match &self.sys {
            Some(s) => (s.total_memory(), s.used_memory(), s.free_memory(), s.global_cpu_usage()),
            None => (0, 0, 0, 0.0),
        };
        let ram_pct = if total > 0 { used as f32 / total as f32 } else { 0.0 };
        let (ram_label, ram_color) = if ram_pct < 0.60 { ("RAM: HAPPY 😄", NEON_GREEN) }
            else if ram_pct < 0.85 { ("RAM: OKAY 🙂", acc) }
            else { ("RAM: FULL 😵 — hit Boost", NEON_RED) };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(ram_label).size(22.0).strong().color(ram_color));
            ui.label(format!("{:.1} GB used of {:.1} GB • {:.1} GB free • {:.0}%",
                gb(used), gb(total), gb(free), ram_pct * 100.0));
        });
        ui.add(egui::ProgressBar::new(ram_pct.clamp(0.0, 1.0)).desired_width(640.0).fill(ram_color));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("CPU:").strong());
            ui.add(egui::ProgressBar::new((cpu / 100.0).clamp(0.0, 1.0)).desired_width(300.0).fill(acc));
            ui.label(format!("{cpu:.0}%"));
        });

        ui.add_space(10.0);
        ui.label(egui::RichText::new("💾 Disks").strong().color(acc));
        for d in &self.disks {
            let used_d = d.total.saturating_sub(d.available);
            let pct = if d.total > 0 { used_d as f32 / d.total as f32 } else { 0.0 };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&d.mount).strong());
                ui.add(egui::ProgressBar::new(pct.clamp(0.0, 1.0)).desired_width(300.0)
                    .fill(if pct < 0.85 { NEON_GREEN } else { NEON_RED }));
                ui.label(format!("{:.1} GB free of {:.1} GB", gb(d.available), gb(d.total)));
            });
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button(egui::RichText::new("⚡ BOOST — close Vantage / Widgets / Radeon")
                .strong().size(15.0)).clicked() { self.run_boost(); }
            if ui.button("↻ Refresh").clicked() {
                self.refresh_boost(); self.refresh_services();
            }
        });
        if !self.boost_message.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.boost_message).color(NEON_GREEN));
        }

        ui.add_space(14.0);
        ui.label(egui::RichText::new("🛠️ Services").size(17.0).strong().color(acc));
        for (label, svc, status) in [
            ("Tailscale", "Tailscale", self.tailscale_status.clone()),
            ("Cloudflare WARP", "CloudflareWARP", self.warp_status.clone()),
        ] {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).strong());
                let color = if status == "RUNNING" { NEON_GREEN }
                    else if status == "STOPPED" { DIM } else { NEON_RED };
                ui.label(egui::RichText::new(&status).color(color).strong());
                if ui.button("▶ Start + enable").clicked() {
                    self.boost_message = service_elevated(svc, true);
                }
                if ui.button("⏹ Stop + disable").clicked() {
                    self.boost_message = service_elevated(svc, false);
                }
            });
        }
        ui.label(egui::RichText::new("Start/stop asks Windows for admin (UAC) — approve the popup, then Refresh.")
            .color(DIM).small());

        ui.add_space(14.0);
        ui.label(egui::RichText::new("🧹 Temp cleaner").size(17.0).strong().color(acc));
        ui.horizontal(|ui| {
            if ui.button("Measure temp size").clicked() {
                self.temp_size = Some(dir_size(&std::env::temp_dir()));
            }
            if let Some(size) = self.temp_size {
                ui.label(format!("Temp is {:.1} MB", size as f64 / 1_048_576.0));
                if ui.button("Clean temp...").clicked() { self.pending_temp_clean = true; }
            }
        });

        ui.add_space(14.0);
        ui.label(egui::RichText::new("Top apps by RAM right now").strong().color(acc));
        let own = std::process::id();
        egui::Grid::new("proc_grid").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for h in ["App", "RAM", "CPU", "PID"] { ui.label(egui::RichText::new(h).strong()); }
            ui.label(""); ui.end_row();
            for p in &self.top_processes {
                let color = if is_boost_target(&p.name) { NEON_RED } else { egui::Color32::WHITE };
                ui.label(egui::RichText::new(&p.name).color(color));
                ui.label(format!("{:.0} MB", p.memory as f64 / 1_048_576.0));
                ui.label(format!("{:.1}%", p.cpu));
                ui.label(egui::RichText::new(p.pid.to_string()).color(DIM));
                if p.pid != own && !is_protected(&p.name) {
                    if ui.button("✕ Close").clicked() {
                        self.pending_kill = Some((p.pid, p.name.clone()));
                    }
                } else {
                    ui.label(egui::RichText::new("protected").color(DIM).small());
                }
                ui.end_row();
            }
        });
        ui.label(egui::RichText::new("Red names are what BOOST closes. System apps, Muse and ZSATC Hub are protected.")
            .color(DIM).small());
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let acc = self.accent();
        ui.label(egui::RichText::new("⚙️ Settings").size(20.0).strong().color(acc));
        ui.add_space(10.0);
        ui.label(egui::RichText::new("🎨 Theme accent").strong());
        ui.horizontal(|ui| {
            for (value, label) in [("blue", "Neon blue"), ("red", "Neon red"), ("purple", "Neon purple")] {
                if ui.selectable_label(self.config.theme == value, label).clicked() {
                    self.config.theme = value.into();
                    self.save_cfg();
                    self.settings_message = format!("Theme saved: {label}");
                }
            }
        });
        ui.add_space(10.0);
        let mut splash = self.config.splash;
        if ui.checkbox(&mut splash, "Glitch opening animation").changed() {
            self.config.splash = splash;
            self.save_cfg();
            self.settings_message = "Splash setting saved.".into();
        }
        ui.horizontal(|ui| {
            ui.label("Auto-check servers every");
            let mut secs = self.config.auto_check_secs;
            if ui.add(egui::DragValue::new(&mut secs).range(10..=600).suffix("s")).changed() {
                self.config.auto_check_secs = secs;
                self.save_cfg();
            }
        });
        let mut start_win = self.config.start_with_windows;
        if ui.checkbox(&mut start_win, "Start ZSATC Hub with Windows").changed() {
            match set_start_with_windows(start_win) {
                Ok(msg) => {
                    self.config.start_with_windows = start_win;
                    self.save_cfg();
                    self.settings_message = msg;
                }
                Err(e) => self.settings_message = e,
            }
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("🔐 Login").strong());
        ui.label(egui::RichText::new(
            "Only ZaquitoTheBest and Wally Meta can log in. Passwords are set inside this app and stored only as salted hashes on this PC. Choose a fresh password in the app — never share it in chat, never hardcode it.")
            .color(DIM));
        if ui.button("🔒 Lock now").clicked() {
            self.logged_in = None;
            self.login_pass.clear();
        }
        if !self.settings_message.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.settings_message).color(acc));
        }
    }
}
