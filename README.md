# ZSATC Hub 🦀 v2

One fast Rust desktop app. No Electron, no WebView, no Chrome needed for control.

## 🔐 Login (owners only)

Only two usernames can log in: **ZaquitoTheBest** and **Wally Meta**. Any other
username is rejected.

- First run for an allowlisted username: **choose a fresh password inside the
  app** (type it twice). Only a salted hash is stored locally on that PC
  (`zsatc-hub-auth.json` next to the exe) — never the password itself.
- **Never share your password in chat. Never hardcode passwords in this public
  repo.** A password that was ever typed in chat should be treated as burned —
  pick a different, fresh one in the app.
- Remembered username only; you always type your password. **Lock** button
  returns to the login screen. Wrong password = glitch shake + real error.
- The GitHub token for global door switching is entered only inside the app
  (masked field), stored only locally on your PC, never in code or chat.

## 🏢 Hub Control — change stuff inside the app

- Glitch opening animation + drawn ZSATC logo (splash, login, header, exe icon).
- Door switcher **Main (.app) / Backup (.xyz) / Auto**, saved in the Hub,
  active door always shown. Live latency (ms), last-checked time, auto-check
  (default 30s), status history dots, down-door alert banner.
- **Global door** for every ZaquiMessenger app: reads the live
  `config.json`, and can change it right here via the GitHub API with your
  in-app token (confirm dialog first, real API errors shown).
- zsatcapps certificate countdown + renew checklist.
- Domain status + switching only. No watching messages or calls — ever.

## 💰 KDP Money Tracker

Preset books with cover cards, editable price/royalty/quantity, live totals,
monthly goal progress, sales log (date + book + qty), earnings-by-date chart,
author-copy calculator, **Export CSV** (`zsatc-kdp-export.csv`), save/load
JSON next to the exe. Ebooks always use the 70% royalty.

## ⚡ Lenovo Boost

RAM: HAPPY meter, CPU, disk meters (C:/D:), top apps by RAM with per-app
Close (confirm first; system/Muse/Hub protected), one-click BOOST for
Vantage/Widgets/Radeon, Tailscale + Cloudflare WARP service start/stop
(admin UAC popup), temp cleaner with size preview + confirm.

## ⚙️ Settings

Theme accent (neon blue/red/purple), splash on/off, auto-check interval,
start-with-Windows toggle — saved locally and loaded at startup.
Overview widgets up top: active door, RAM %, KDP earned, cert days.

## 🆘 ZaquiMessenger Support

Need help with ZaquiMessenger (ZMM)? Email **zacariasallen@proton.me**.

The Hub tab has a Support card with **Copy email** and **Email support**
(opens your default mail app with the subject prefilled). The login screen
shows the support email too, so you can reach support even when locked out.

## Build

GitHub Actions (`.github/workflows/build-windows.yml`) builds
`ZSATC-Hub.exe` on `windows-latest` on every push — download it from the
run's **ZSATC-Hub** artifact. Local build needs Rust + MSVC Build Tools
(C++ workload): `cargo build --release`.

Release exe opens clean with no console/log window
(`#![windows_subsystem = "windows"]`).
