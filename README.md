<p align="center">
  <img src="assets/logo.svg" alt="rustmaker logo" width="84" height="84" />
</p>

# rustmaker

A fast, lightweight, config-only Rust + [GPUI](https://gpui.rs) desktop studio and CLI for **Epomaker Hall-Effect keyboards** on the RongYuan (`0x3151`) platform — no bloated Electron background services, no firmware flashing risk.

## Supported hardware

| Device | Connection | VID:PID | Status |
|---|---|---|---|
| **Epomaker HE75 V2** | Wired USB | `3151:5054` | Tested live |
| **Epomaker HE75 V2** | 2.4 GHz dongle | `3151:5038` | Tested live (with battery readout) |
| **Epomaker HE75 / HE68 Lite / HE65 / HE80** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **Epomaker × AULA F75 / F65 / F87 / F99 / F108** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **AULA HERO68 HE / WIN60 HE / WIN68 HE** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **MonsGeek FUN60 / M1 HE / M3 HE / MG75** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **Akko MOD007 HE / TAC75 HE** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **Attack Shark X68 HE / X60 HE** | Wired USB | `3151:*` | Auto-detected (unverified) |
| **Ajazz AK820 / Yunzii RT68–RT80** | Wired USB | `3151:*` | Auto-detected (unverified) |
| Other RongYuan HE boards | USB / 2.4 GHz | `3151:*` | Generic auto-detection (`0xFFFF:0x0002`, unverified) |

> **Tip:** Close the official `EPOMAKER Driver v4` app (and its background helpers `iot_manager_rs.exe`, `common_hid_rs.exe`, and `rhythm_service.exe`) before running `rustmaker`, otherwise both apps will contend for the same HID feature-report endpoint.

## Features

- **Modern GPUI desktop UI** (GPU-accelerated, zero background daemons):
  - **Actuation & RT** — interactive 2D drag-select keyboard map (`75%` HE75 V2 and `68%` HE68 Lite layouts), quick selection pills (`All`, `WASD`, `Arrows`, `Alphas`), a **3D isometric MX switch visualizer** with a vertical stroke slider, and a second **live key-press depth switch** (`0x1B`) that plunges in real time when you press any physical key.
  - **Overview** — device summary cards, live connection/battery status, and one-click lighting themes.
  - **Lighting** — all 26 built-in LED modes grouped by category (`Static`, `Dynamic`, `Reactive`, `Ambient`), brightness (`0–4`), speed (`0–4`), direction/style (`0–3`), color swatches, R/G/B fine-tune steppers, Rainbow/Dazzle toggle, and one-click **Restore**.
  - **Performance** — USB polling rate (`8000`–`125 Hz`), onboard profiles (`1–4`), and key debounce (`0–50 ms`).
  - **Options & Sleep** — WASD/arrow swap (`Fn + W`), anti-mistouch filter, secondary Fn layer, RT stability (`0–5`), and Bluetooth / 2.4 GHz sleep timers.
  - **Presets & Log** — save, load, and delete local `.rmpreset` configs under `%APPDATA%\rustmaker\presets\`, plus a live activity log.
- **Multi-device switcher** — automatically lists and switches between connected supported boards/dongles.
- **Full CLI** — scriptable read/write commands with explicit `--live` flag for writes.

## Safety by design

`rustmaker` strictly allowlists fixed-size configuration opcodes in `src/protocol.rs`. It contains **zero** firmware update, bootloader, factory reset, memory peek/poke, or unbounded chunked write (`SET_KEYMATRIX` / `SET_MACRO` / `SET_FN`) commands.

- Sensor reads (`GET_MULTI_MAGNETISM 0xE5`) and live key-depth monitoring (`0x1B`) are active.
- Per-key actuation/RT writes (`SET_MULTI_MAGNETISM 0x65`) and Snap Key (SOCD) pair binding (`0x65/0x07` + `0x65/0x09`) are verified live on HE75 V2 (wired and 2.4 GHz).

## Build & run

Requires Rust (stable) on Windows.

```powershell
# Launch the GPUI desktop app (release build recommended for fastest startup)
cargo run --release

# Run unit tests
cargo test
```

### CLI usage

```powershell
cargo run -- scan
cargo run -- status --live

# Lighting (omit --live for dry-run preview)
cargo run -- led
cargo run -- led set --mode constant --color 38BDF8 --brightness 3 --live

# Performance & options
cargo run -- polling set 4000
cargo run -- profile set 1
cargo run -- debounce set 0
cargo run -- options set --wasd-swap 1 --rt-stability 1
cargo run -- sleep set --bt 5 --rf 5

# Hall-Effect sensor dump (read-only)
cargo run -- mag --sub press --profile 0 --page 0
cargo run -- mag --sub rt-press --profile 0 --page 0
cargo run -- mag --sub mode --profile 0 --page 0
```

## License

Licensed under the [MIT License](LICENSE).
