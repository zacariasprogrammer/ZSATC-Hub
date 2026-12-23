# ZSATC Hub 🦀

One fast Rust desktop app with all three modules Zacarias picked:

1. **🏢 Hub** — ZaquiMessenger server status: `.app` principal + `.xyz` backup
   (green = online with version, red = down with the real error), zsatcapps
   certificate countdown to Dec 27, 2026, and buttons to open ZaquiMessenger
   Web + Dashboard.
2. **💰 KDP Money Tracker** — preset rows for *The Night We Saved Christmas*
   (ebook / paperback / hardcover), *The Little Blue Backpack*, and
   *The Boy Who Built a Robot Friend*. Edit price, royalty per sale, and how
   many sold; earnings and the grand total update live. Add/remove rows.
   **Save numbers** writes `zsatc-kdp-money.json` next to the `.exe`, so your
   numbers survive restarts. Ebooks always use the 70% royalty.
3. **⚡ Lenovo Boost** — live RAM meter ("RAM: HAPPY"), CPU %, top apps by RAM,
   and one **BOOST** button that closes only Vantage / Widgets / Radeon
   background apps. Works on any Windows PC, not hardcoded to one machine.

## Why Rust?

Instant startup, tiny memory use, one single `.exe`. No Electron, no WebView,
no Node, no browser tab. Built with [eframe/egui](https://github.com/emilk/egui).

Opening animation: a ~1.2-second neon glitch boot splash (RGB-split
"ZSATC HUB", slice jitter, loading bar) that fades into the Hub — click or
press any key to skip it; startup work runs behind it, so nothing is slowed down.

**No console window:** the release build uses
`#![windows_subsystem = "windows"]`, so double-clicking `ZSATC-Hub.exe` opens
only the clean app — no black log window behind it. Logs only appear in the
terminal while *building* with cargo, never when using the app.

## Build it (on the Lenovo — Rust is already installed)

Open PowerShell in this folder and run:

```powershell
cargo build --release
```

Your app appears at:

```text
target\release\zsatc-hub.exe
```

Rename/copy it to `ZSATC-Hub.exe` anywhere you like (Desktop is fine — it's an
app). First build downloads crates and takes a few minutes; after that it's fast.

To just try it without a release build:

```powershell
cargo run
```

## Build it with GitHub Actions (green check ✅)

`.github/workflows/build-windows.yml` builds on `windows-latest` and uploads
`ZSATC-Hub.exe` as a downloadable artifact. Push this folder to a GitHub repo
and the workflow runs on every push (or run it manually from the Actions tab).

## Notes

- No passwords or API keys anywhere in this app.
- Hub status checks run on a background thread — the window never freezes.
- Boost never touches system processes, Muse, or ZSATC Hub itself.
- KDP numbers are stored locally only, in `zsatc-kdp-money.json`.
