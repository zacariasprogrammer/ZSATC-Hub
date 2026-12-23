//! ZSATC Hub — one fast Rust desktop app with three modules:
//! 1. Hub: ZaquiMessenger server status (.app principal, .xyz backup) + cert countdown
//! 2. KDP Money Tracker: editable royalty rows, live totals, saved to JSON
//! 3. Lenovo Boost: RAM/CPU meter, top processes, one-click background-app cleanup
//!
//! Built with eframe/egui. No Electron, no WebView, no Node — instant startup.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessesToUpdate, System};

const NEON_BLUE: egui::Color32 = egui::Color32::from_rgb(0, 200, 255);
const NEON_RED: egui::Color32 = egui::Color32::from_rgb(255, 45, 85);
const NEON_GREEN: egui::Color32 = egui::Color32::from_rgb(60, 255, 140);
const DIM: egui::Color32 = egui::Color32::from_rgb(160, 170, 190);

const APP_URL: &str = "https://zaquimessengermobile-server.ethiodeploy.app/";
const XYZ_URL: &str = "https://zaquimessengermobile-server.ethiodeploy.xyz/";
const ZMM_WEB: &str = "https://zacariasprogrammer.github.io/ZaquiMessenger-Mobile/";
const ZMM_DASHBOARD: &str = "https://zacariasprogrammer.github.io/ZaquiMessenger-Mobile/dashboard.html";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([760.0, 520.0])
            .with_title("ZSATC Hub"),
        ..Default::default()
    };
    eframe::run_native(
        "ZSATC Hub",
        options,
        Box::new(|_cc| Ok(Box::new(HubApp::new()))),
    )
}

// ---------------------------------------------------------------- tabs

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Hub,
    Kdp,
    Boost,
}

// ---------------------------------------------------------------- hub status

#[derive(Clone)]
struct ServerStatus {
    label: String,
    url: String,
    state: StatusState,
}

#[derive(Clone)]
enum StatusState {
    Checking,
    Online { version: String },
    Down { error: String },
}

fn check_server(label: &str, url: &str) -> ServerStatus {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build();
    let agent: ureq::Agent = config.into();
    let state = match agent.get(url).call() {
        Ok(mut response) => {
            let code = response.status().as_u16();
            match response.body_mut().read_to_string() {
                Ok(body) => {
                    let ok = body.contains("\"ok\":true") || body.contains("\"ok\": true");
                    if code == 200 && ok {
                        StatusState::Online {
                            version: extract_version(&body)
                                .unwrap_or_else(|| "unknown".to_string()),
                        }
                    } else {
                        StatusState::Down {
                            error: format!("HTTP {code}: {}", truncate(&body, 120)),
                        }
                    }
                }
                Err(e) => StatusState::Down {
                    error: format!("Could not read reply: {e}"),
                },
            }
        }
        Err(e) => StatusState::Down {
            error: e.to_string(),
        },
    };
    ServerStatus {
        label: label.to_string(),
        url: url.to_string(),
        state,
    }
}

fn extract_version(body: &str) -> Option<String> {
    let key = "\"version\"";
    let start = body.find(key)? + key.len();
    let rest = &body[start..];
    let first_quote = rest.find('"')? + 1;
    let rest = &rest[first_quote..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}...")
    }
}

/// Days from today (UTC) until 2026-12-27. Negative once it has passed.
fn days_until_cert_expiry() -> i64 {
    // Days since Unix epoch for a civil date (Howard Hinnant's algorithm).
    fn days_from_civil(y: i64, m: u64, d: u64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
    let now_days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    days_from_civil(2026, 12, 27) - now_days
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

// ---------------------------------------------------------------- KDP

#[derive(Clone, Serialize, Deserialize)]
struct BookRow {
    title: String,
    format: String,
    price: f64,
    royalty_per_sale: f64,
    quantity: u32,
}

impl BookRow {
    fn earnings(&self) -> f64 {
        self.royalty_per_sale * self.quantity as f64
    }
}

fn preset_books() -> Vec<BookRow> {
    vec![
        BookRow {
            title: "The Night We Saved Christmas".into(),
            format: "Kindle ebook".into(),
            price: 9.99,
            royalty_per_sale: 6.12,
            quantity: 0,
        },
        BookRow {
            title: "The Night We Saved Christmas".into(),
            format: "Paperback".into(),
            price: 14.99,
            royalty_per_sale: 4.79,
            quantity: 0,
        },
        BookRow {
            title: "The Night We Saved Christmas".into(),
            format: "Hardcover".into(),
            price: 17.99,
            royalty_per_sale: 0.20,
            quantity: 0,
        },
        BookRow {
            title: "The Little Blue Backpack".into(),
            format: "Paperback".into(),
            price: 12.99,
            royalty_per_sale: 0.0,
            quantity: 0,
        },
        BookRow {
            title: "The Boy Who Built a Robot Friend".into(),
            format: "Kindle ebook".into(),
            price: 9.99,
            royalty_per_sale: 0.0,
            quantity: 0,
        },
    ]
}

fn kdp_save_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("zsatc-kdp-money.json");
        }
    }
    PathBuf::from("zsatc-kdp-money.json")
}

fn money(v: f64) -> String {
    format!("${v:.2}")
}

// ---------------------------------------------------------------- boost

struct ProcRow {
    pid: u32,
    name: String,
    memory: u64,
    cpu: f32,
}

const BOOST_TARGETS: [&str; 3] = ["vantage", "widgets", "radeon"];

fn is_boost_target(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.contains("muse") || lower.contains("zsatc") {
        return false;
    }
    BOOST_TARGETS.iter().any(|t| lower.contains(t))
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

// ---------------------------------------------------------------- app

struct HubApp {
    tab: Tab,
    // Hub
    servers: Vec<ServerStatus>,
    status_rx: Option<Receiver<Vec<ServerStatus>>>,
    last_checked: Option<String>,
    // KDP
    books: Vec<BookRow>,
    kdp_message: String,
    // Boost
    sys: Option<System>,
    sys_error: Option<String>,
    top_processes: Vec<ProcRow>,
    last_boost_refresh: Option<Instant>,
    boost_message: String,
}

impl HubApp {
    fn new() -> Self {
        let books = load_books();
        let (sys, sys_error) = match System::new_all() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("Could not read system info: {e}"))),
        };
        let mut app = Self {
            tab: Tab::Hub,
            servers: vec![
                ServerStatus {
                    label: "Principal (.app)".into(),
                    url: APP_URL.into(),
                    state: StatusState::Checking,
                },
                ServerStatus {
                    label: "Backup (.xyz)".into(),
                    url: XYZ_URL.into(),
                    state: StatusState::Checking,
                },
            ],
            status_rx: None,
            last_checked: None,
            books,
            kdp_message: String::new(),
            sys,
            sys_error,
            top_processes: Vec::new(),
            last_boost_refresh: None,
            boost_message: String::new(),
        };
        app.start_status_check();
        app.refresh_boost();
        app
    }

    fn start_status_check(&mut self) {
        for s in &mut self.servers {
            s.state = StatusState::Checking;
        }
        let (tx, rx): (Sender<Vec<ServerStatus>>, Receiver<Vec<ServerStatus>>) = channel();
        self.status_rx = Some(rx);
        std::thread::spawn(move || {
            let results = vec![
                check_server("Principal (.app)", APP_URL),
                check_server("Backup (.xyz)", XYZ_URL),
            ];
            let _ = tx.send(results);
        });
    }

    fn poll_status(&mut self) {
        if let Some(rx) = &self.status_rx {
            if let Ok(results) = rx.try_recv() {
                self.servers = results;
                self.status_rx = None;
                self.last_checked = Some("just now".to_string());
            }
        }
    }

    fn refresh_boost(&mut self) {
        if let Some(sys) = &mut self.sys {
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let mut rows: Vec<ProcRow> = sys
                .processes()
                .iter()
                .map(|(pid, p)| ProcRow {
                    pid: pid.as_u32(),
                    name: p.name().to_string_lossy().into_owned(),
                    memory: p.memory(),
                    cpu: p.cpu_usage(),
                })
                .collect();
            rows.sort_by(|a, b| b.memory.cmp(&a.memory));
            rows.truncate(12);
            self.top_processes = rows;
        }
        self.last_boost_refresh = Some(Instant::now());
    }

    fn run_boost(&mut self) {
        let own_pid = std::process::id();
        let mut killed: Vec<String> = Vec::new();
        if let Some(sys) = &mut self.sys {
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let targets: Vec<(sysinfo::Pid, String)> = sys
                .processes()
                .iter()
                .filter(|(pid, p)| {
                    pid.as_u32() != own_pid
                        && is_boost_target(&p.name().to_string_lossy())
                })
                .map(|(pid, p)| (*pid, p.name().to_string_lossy().into_owned()))
                .collect();
            for (pid, name) in targets {
                if let Some(process) = sys.process(pid) {
                    if process.kill() {
                        killed.push(name);
                    }
                }
            }
        }
        self.boost_message = if killed.is_empty() {
            "Boost done: no Vantage / Widgets / Radeon background apps were running. Clean already.".to_string()
        } else {
            format!("Boost done. Closed: {}", killed.join(", "))
        };
        self.refresh_boost();
    }
}

fn load_books() -> Vec<BookRow> {
    let path = kdp_save_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(rows) = serde_json::from_str::<Vec<BookRow>>(&text) {
            if !rows.is_empty() {
                return rows;
            }
        }
    }
    preset_books()
}

impl eframe::App for HubApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_status();
        if self.status_rx.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        if self.tab == Tab::Boost {
            let due = self
                .last_boost_refresh
                .map(|t| t.elapsed() >= Duration::from_secs(2))
                .unwrap_or(true);
            if due {
                self.refresh_boost();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ZSATC")
                        .size(30.0)
                        .strong()
                        .color(NEON_BLUE),
                );
                ui.label(
                    egui::RichText::new("HUB")
                        .size(30.0)
                        .strong()
                        .color(NEON_RED),
                );
                ui.label(
                    egui::RichText::new("  Rust desktop — instant startup")
                        .color(DIM),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Hub, "🏢 Hub");
                ui.selectable_value(&mut self.tab, Tab::Kdp, "💰 KDP Money");
                ui.selectable_value(&mut self.tab, Tab::Boost, "⚡ Lenovo Boost");
            });
            ui.separator();
            ui.add_space(8.0);

            match self.tab {
                Tab::Hub => self.hub_ui(ui),
                Tab::Kdp => self.kdp_ui(ui),
                Tab::Boost => self.boost_ui(ui),
            }
        });
    }
}

impl HubApp {
    fn hub_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("ZaquiMessenger server status")
                .size(20.0)
                .strong()
                .color(NEON_BLUE),
        );
        ui.label(
            egui::RichText::new(".app is the principal door. .xyz is backup only.")
                .color(DIM),
        );
        ui.add_space(10.0);

        for server in &self.servers {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot, text, color) = match &server.state {
                        StatusState::Checking => ("●", "Checking...".to_string(), DIM),
                        StatusState::Online { version } => {
                            ("●", format!("ONLINE — version {version}"), NEON_GREEN)
                        }
                        StatusState::Down { error } => {
                            ("●", format!("DOWN — {error}"), NEON_RED)
                        }
                    };
                    ui.label(egui::RichText::new(dot).size(20.0).color(color));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&server.label).strong().size(16.0));
                        ui.label(egui::RichText::new(&server.url).color(DIM).small());
                        ui.label(egui::RichText::new(text).color(color));
                    });
                });
            });
            ui.add_space(8.0);
        }

        ui.horizontal(|ui| {
            if ui
                .button(egui::RichText::new("↻ Check again").strong())
                .clicked()
            {
                self.start_status_check();
            }
            if ui.button("Open ZaquiMessenger Web").clicked() {
                open_in_browser(ZMM_WEB);
            }
            if ui.button("Open Dashboard").clicked() {
                open_in_browser(ZMM_DASHBOARD);
            }
        });

        ui.add_space(16.0);
        let days = days_until_cert_expiry();
        let (cert_text, cert_color) = if days > 4 {
            (
                format!("zsatcapps certificate: expires Dec 27, 2026 — {days} days left"),
                NEON_GREEN,
            )
        } else if days >= 0 {
            (
                format!(
                    "zsatcapps certificate: expires Dec 27, 2026 — only {days} day(s) left. Renew soon."
                ),
                NEON_RED,
            )
        } else {
            (
                format!(
                    "zsatcapps certificate: expired Dec 27, 2026 ({} day(s) ago). Renew it.",
                    -days
                ),
                NEON_RED,
            )
        };
        ui.label(egui::RichText::new(cert_text).color(cert_color).size(15.0));

        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("One app, three jobs: Hub status, KDP money, Lenovo Boost. Pick a tab up top.")
                .color(DIM),
        );
    }

    fn kdp_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("KDP Money Tracker")
                .size(20.0)
                .strong()
                .color(NEON_BLUE),
        );
        ui.label(
            egui::RichText::new(
                "Type how many sold. Earnings update live. Ebooks always use the 70% royalty.",
            )
            .color(DIM),
        );
        ui.add_space(10.0);

        let mut remove_index: Option<usize> = None;
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                egui::Grid::new("kdp_grid")
                    .striped(true)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Book").strong().color(NEON_BLUE));
                        ui.label(egui::RichText::new("Format").strong().color(NEON_BLUE));
                        ui.label(egui::RichText::new("Price").strong().color(NEON_BLUE));
                        ui.label(
                            egui::RichText::new("Royalty / sale")
                                .strong()
                                .color(NEON_BLUE),
                        );
                        ui.label(egui::RichText::new("Sold").strong().color(NEON_BLUE));
                        ui.label(egui::RichText::new("Earned").strong().color(NEON_GREEN));
                        ui.label("");
                        ui.end_row();

                        for (i, row) in self.books.iter_mut().enumerate() {
                            ui.add(
                                egui::TextEdit::singleline(&mut row.title)
                                    .desired_width(240.0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut row.format)
                                    .desired_width(110.0),
                            );
                            ui.add(
                                egui::DragValue::new(&mut row.price)
                                    .speed(0.05)
                                    .range(0.0..=999.0)
                                    .prefix("$"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut row.royalty_per_sale)
                                    .speed(0.01)
                                    .range(0.0..=999.0)
                                    .prefix("$"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut row.quantity)
                                    .speed(1.0)
                                    .range(0..=1_000_000),
                            );
                            ui.label(
                                egui::RichText::new(money(row.earnings()))
                                    .strong()
                                    .color(NEON_GREEN),
                            );
                            if ui.button("✕").clicked() {
                                remove_index = Some(i);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(i) = remove_index {
            if i < self.books.len() {
                self.books.remove(i);
            }
        }

        let total_books: u32 = self.books.iter().map(|b| b.quantity).sum();
        let total_money: f64 = self.books.iter().map(|b| b.earnings()).sum();

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("TOTAL EARNED:").size(20.0).strong());
            ui.label(
                egui::RichText::new(money(total_money))
                    .size(26.0)
                    .strong()
                    .color(NEON_GREEN),
            );
            ui.label(
                egui::RichText::new(format!("({total_books} book(s) sold)")).color(DIM),
            );
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("＋ Add a book").clicked() {
                self.books.push(BookRow {
                    title: "New book".into(),
                    format: "Paperback".into(),
                    price: 0.0,
                    royalty_per_sale: 0.0,
                    quantity: 0,
                });
            }
            if ui
                .button(egui::RichText::new("💾 Save numbers").strong())
                .clicked()
            {
                self.kdp_message = match save_books(&self.books) {
                    Ok(path) => format!("Saved. Your numbers will still be here next time. ({})", path.display()),
                    Err(e) => format!("Save failed: {e}"),
                };
            }
            if ui.button("Reset to my books").clicked() {
                self.books = preset_books();
                self.kdp_message = "Back to the preset books. Press Save to keep this.".into();
            }
        });
        if !self.kdp_message.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.kdp_message).color(DIM));
        }
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "Tip: royalty per sale is what YOU keep from one sale. Christmas ebook keeps about $6.12 of the $9.99.",
            )
            .color(DIM)
            .small(),
        );
    }

    fn boost_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Lenovo Boost")
                .size(20.0)
                .strong()
                .color(NEON_BLUE),
        );
        ui.label(
            egui::RichText::new("Works on any Windows PC — it reads your real RAM and apps live.")
                .color(DIM),
        );
        ui.add_space(10.0);

        if let Some(error) = &self.sys_error {
            ui.label(egui::RichText::new(error).color(NEON_RED));
            return;
        }

        let (total, used, free, cpu) = match &self.sys {
            Some(sys) => (
                sys.total_memory(),
                sys.used_memory(),
                sys.free_memory(),
                sys.global_cpu_usage(),
            ),
            None => (0, 0, 0, 0.0),
        };
        let ram_pct = if total > 0 {
            used as f32 / total as f32
        } else {
            0.0
        };
        let ram_label = if ram_pct < 0.60 {
            ("RAM: HAPPY 😄", NEON_GREEN)
        } else if ram_pct < 0.85 {
            ("RAM: OKAY 🙂", NEON_BLUE)
        } else {
            ("RAM: FULL 😵 — hit Boost", NEON_RED)
        };

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(ram_label.0)
                    .size(22.0)
                    .strong()
                    .color(ram_label.1),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.1} GB used of {:.1} GB  •  {:.1} GB free  •  {:.0}%",
                    gb(used),
                    gb(total),
                    gb(free),
                    ram_pct * 100.0
                ))
                .size(15.0),
            );
        });
        ui.add(
            egui::ProgressBar::new(ram_pct.clamp(0.0, 1.0))
                .desired_width(640.0)
                .fill(ram_label.1),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("CPU:").strong());
            ui.add(
                egui::ProgressBar::new((cpu / 100.0).clamp(0.0, 1.0))
                    .desired_width(300.0)
                    .fill(NEON_BLUE),
            );
            ui.label(format!("{cpu:.0}%"));
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui
                .button(
                    egui::RichText::new("⚡ BOOST — close Vantage / Widgets / Radeon")
                        .strong()
                        .size(16.0),
                )
                .clicked()
            {
                self.run_boost();
            }
            if ui.button("↻ Refresh").clicked() {
                self.refresh_boost();
            }
        });
        if !self.boost_message.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.boost_message).color(NEON_GREEN));
        }

        ui.add_space(14.0);
        ui.label(
            egui::RichText::new("Top apps by RAM right now")
                .strong()
                .color(NEON_BLUE),
        );
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                egui::Grid::new("proc_grid")
                    .striped(true)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("App").strong());
                        ui.label(egui::RichText::new("RAM").strong());
                        ui.label(egui::RichText::new("CPU").strong());
                        ui.label(egui::RichText::new("PID").strong().color(DIM));
                        ui.end_row();
                        for p in &self.top_processes {
                            let color = if is_boost_target(&p.name) {
                                NEON_RED
                            } else {
                                egui::Color32::WHITE
                            };
                            ui.label(egui::RichText::new(&p.name).color(color));
                            ui.label(format!("{:.0} MB", p.memory as f64 / 1_048_576.0));
                            ui.label(format!("{:.1}%", p.cpu));
                            ui.label(egui::RichText::new(p.pid.to_string()).color(DIM));
                            ui.end_row();
                        }
                    });
            });
        ui.label(
            egui::RichText::new("Red names are the ones Boost closes. Nothing else gets touched.")
                .color(DIM)
                .small(),
        );
    }
}

fn save_books(books: &[BookRow]) -> Result<PathBuf, String> {
    let path = kdp_save_path();
    let text = serde_json::to_string_pretty(books).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}
