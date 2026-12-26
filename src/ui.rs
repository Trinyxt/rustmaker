use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{
    App, Application, Bounds, ClipboardItem, Context, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, ScrollHandle, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, relative, rgb, size,
};

use crate::ai::{
    AiAction, AiConfig, AiProvider, ChatMessage, ChatRole, chat_assistant, config_path,
    fetch_models, load_config, open_config_in_explorer, parse_assistant_reply,
};
use crate::device::{
    ConfigPreset, ConnectionKind, DEFAULT_PID, DEFAULT_VID, DepthMonitor, DetectedDevice,
    DeviceModel, KeyboardState, MagSnapshot, delete_preset, list_presets, read_all_state_for,
    read_magnetism_snapshot, save_preset, write_both_leds, write_debounce, write_key_modes_fw,
    write_led, write_magnetism_keys_mapped, write_options, write_polling, write_profile,
    write_sled, write_sleep, write_snap_pair,
};
use crate::layout::{
    KeyState, he75_v2_fw_index_by_label, layout_rows, matching_indices, total_keys,
};
use crate::protocol::{
    DongleStatus, KbOptions, LED_CATEGORIES, LedParams, POLLING_RATES_HZ, led_modes_in_category,
    parse_led_mode, polling_rate_code, polling_rate_hz,
};
use crate::switch3d::{render_iso_switch, render_logo_mark};

// Machined graphite neutral ramp (per unslop tokens) + single anodized copper accent
const BG_DEEP: u32 = 0x0F0F10;
const BG_BASE: u32 = 0x141415;
const BG_CARD: u32 = 0x19191B;
const BG_RAISED: u32 = 0x232325;
const BG_RAISED_HOVER: u32 = 0x2C2C30;
const BG_TRACK: u32 = 0x2E2E32;

const BORDER_SUBTLE: u32 = 0x252528;
const BORDER_STRONG: u32 = 0x35353A;

const TEXT_PRIMARY: u32 = 0xEDEDED;
const TEXT_SECONDARY: u32 = 0xA1A1A6;
const TEXT_MUTED: u32 = 0x7A7A82;

// Primary action on dark: crisp off-white with dark text
const PRIMARY_BG: u32 = 0xEDEDED;
const PRIMARY_HOVER: u32 = 0xFFFFFF;
const PRIMARY_TEXT: u32 = 0x141415;

// Single copper/amber instrument accent (selection, active indicator, actuation threshold)
const ACCENT: u32 = 0xE5984E;
const ACCENT_BG: u32 = 0x241C14;
const ACCENT_BORDER: u32 = 0x8F5E30;

// Toned semantic colors
const OK_GREEN: u32 = 0x4CC38A;
const ERR_RED: u32 = 0xE5484D;

const MONO_FONT: &str = "Consolas";

const SWATCHES: &[(&str, u8, u8, u8)] = &[
    ("White", 245, 247, 250),
    ("Warm", 255, 214, 165),
    ("Ice", 186, 230, 253),
    ("Cobalt", 59, 130, 246),
    ("Sky", 56, 189, 248),
    ("Cyan", 34, 211, 238),
    ("Mint", 90, 212, 192),
    ("Emerald", 16, 185, 129),
    ("Lime", 148, 232, 92),
    ("Yellow", 250, 204, 21),
    ("Amber", 245, 158, 11),
    ("Copper", 229, 152, 78),
    ("Orange", 249, 115, 22),
    ("Coral", 251, 113, 133),
    ("Red", 239, 68, 68),
    ("Violet", 139, 92, 246),
];

const RATE_LATENCY: &[&str] = &[
    "0.125 ms", "0.25 ms", "0.5 ms", "1 ms", "2 ms", "4 ms", "8 ms",
];

// Fine-grained horizontal slider stops (smooth click + drag across responsive width)
const ACT_STOPS_CMM: &[u16] = &[
    10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 161, 170, 180, 190, 200,
    210, 220, 235, 250, 265, 280, 300, 320, 340, 360, 380,
];
const RT_STOPS_CMM: &[u16] = &[
    5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 70, 80, 90, 100, 110, 120, 135, 150, 165, 180,
    200,
];
const DZ_STOPS_CMM: &[u16] = &[
    0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100,
];
const RGB_STOPS: &[u16] = &[
    0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120, 128, 136, 144, 152, 160, 168,
    176, 184, 192, 200, 208, 216, 224, 232, 240, 248, 255,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Actuation,
    Lighting,
    Performance,
    Profiles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LedZone {
    Main,
    Side,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CustomEffect {
    DualFade,
    SunsetCycle,
    Campfire,
    Heartbeat,
    Alternating,
    Strobe,
    AuroraDrift,
    Police,
}

impl CustomEffect {
    const ALL: [CustomEffect; 8] = [
        CustomEffect::DualFade,
        CustomEffect::SunsetCycle,
        CustomEffect::Campfire,
        CustomEffect::Heartbeat,
        CustomEffect::Alternating,
        CustomEffect::Strobe,
        CustomEffect::AuroraDrift,
        CustomEffect::Police,
    ];

    fn label(self) -> &'static str {
        match self {
            CustomEffect::DualFade => "Dual fade",
            CustomEffect::SunsetCycle => "Sunset cycle",
            CustomEffect::Campfire => "Campfire",
            CustomEffect::Heartbeat => "Heartbeat",
            CustomEffect::Alternating => "Alternating",
            CustomEffect::Strobe => "Strobe",
            CustomEffect::AuroraDrift => "Aurora drift",
            CustomEffect::Police => "Police",
        }
    }

    fn desc(self) -> &'static str {
        match self {
            CustomEffect::DualFade => "Crossfade between Color A and Color B",
            CustomEffect::SunsetCycle => "Multi-stop amber, coral, and violet cycle",
            CustomEffect::Campfire => "Flickering amber and ember tones",
            CustomEffect::Heartbeat => "Double-thump pulse in Color A",
            CustomEffect::Alternating => "Swaps Color A and Color B across main and side",
            CustomEffect::Strobe => "Rhythmic flash between Color A and Color B",
            CustomEffect::AuroraDrift => "Slow teal, emerald, and violet drift",
            CustomEffect::Police => "Alternating crimson and cobalt strobe",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CustomTarget {
    Both,
    Main,
    Side,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragSlider {
    None,
    Actuation,
    Release,
    RtPress,
    RtLift,
    TopDz,
    BottomDz,
    Red,
    Green,
    Blue,
    Hue,
}

#[derive(Clone)]
struct LogEntry {
    tag: &'static str,
    message: String,
    color: u32,
}

pub struct RustmakerApp {
    tab: Tab,
    led_zone: LedZone,
    led_category: &'static str,
    busy: bool,
    unsaved_he: bool,

    // Connection state
    connected: bool,
    vid: u16,
    pid: u16,
    kind: ConnectionKind,
    model: DeviceModel,
    product: String,
    device_id: u16,
    fw_version: u16,
    dongle: Option<DongleStatus>,
    available: Vec<DetectedDevice>,

    // Status & activity log
    status_line: String,
    status_is_err: bool,
    log: Vec<LogEntry>,

    // Backup for LED restore
    original_led: Option<LedParams>,
    original_sled: Option<LedParams>,

    // Editable config
    led: LedParams,
    sled: LedParams,
    polling_code: u8,
    profile: u8,
    debounce_ms: u8,
    options: KbOptions,
    sleep_bt: u8,
    sleep_rf: u8,

    // Hall-Effect interactive state
    mag: Option<MagSnapshot>,
    key_states: Vec<KeyState>,
    selected_keys: BTreeSet<usize>,
    dragging_select: bool,
    dragging_slider: DragSlider,

    // Live key-depth monitor (0x1B)
    depth_monitor: Option<DepthMonitor>,
    live_depth_cmm: u16,
    live_key_idx: u8,
    monitor_enabled: bool,

    // Live animated RGB preview
    rgb_phase: f32,
    rgb_anim_playing: bool,
    rgb_anim_running: bool,
    rgb_ripple_origin: Option<(f32, f32, f32)>,
    rgb_rand_seed: u32,

    // PC-driven custom RGB effects
    custom_fx: CustomEffect,
    custom_target: CustomTarget,
    custom_color_a: (u8, u8, u8),
    custom_color_b: (u8, u8, u8),
    custom_speed: u8,
    custom_running: bool,
    custom_phase: f32,
    custom_in_flight: bool,

    // Presets
    presets: Vec<ConfigPreset>,
    next_preset_slot: usize,

    // Docked Assistant side panel
    ai_open: bool,
    ai_settings_open: bool,
    ai_cfg: AiConfig,
    ai_busy: bool,
    ai_fetching_models: bool,
    ai_models: Vec<String>,
    ai_messages: Vec<ChatMessage>,
    ai_input: String,
    ai_cursor: usize,
    ai_focus: FocusHandle,
    ai_scroll: ScrollHandle,
}

impl RustmakerApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let presets = list_presets();
        let next_preset_slot = presets.len() + 1;
        let mut selected_keys = BTreeSet::new();
        for idx in matching_indices(DeviceModel::He75V2, "wasd") {
            selected_keys.insert(idx);
        }
        let ai_cfg = load_config();
        let ai_models = ai_cfg.fallback_models();
        let ai_focus = cx.focus_handle();

        let mut app = Self {
            tab: Tab::Actuation,
            led_zone: LedZone::Main,
            led_category: "Static",
            busy: false,
            unsaved_he: false,
            connected: false,
            vid: DEFAULT_VID,
            pid: DEFAULT_PID,
            kind: ConnectionKind::Wired,
            model: DeviceModel::He75V2,
            product: "Epomaker HE75 V2".to_string(),
            device_id: 0,
            fw_version: 0,
            dongle: None,
            available: Vec::new(),
            status_line: "Connecting".to_string(),
            status_is_err: false,
            log: Vec::new(),
            original_led: None,
            original_sled: None,
            led: LedParams {
                mode: 1,
                speed: 2,
                brightness: 2,
                options: 0x07,
                r: 229,
                g: 152,
                b: 78,
            },
            sled: LedParams {
                mode: 1,
                speed: 2,
                brightness: 3,
                options: 0x07,
                r: 229,
                g: 152,
                b: 78,
            },
            polling_code: 0,
            profile: 0,
            debounce_ms: 0,
            options: KbOptions {
                os_mode: 0,
                fn_layer: 0,
                anti_mistouch: 0,
                rt_stability: 0,
                wasd_swap: 0,
            },
            sleep_bt: 5,
            sleep_rf: 5,
            mag: None,
            key_states: vec![KeyState::default(); total_keys(DeviceModel::He75V2)],
            selected_keys,
            dragging_select: false,
            dragging_slider: DragSlider::None,
            depth_monitor: None,
            live_depth_cmm: 0,
            live_key_idx: 0,
            monitor_enabled: false,
            rgb_phase: 0.0,
            rgb_anim_playing: true,
            rgb_anim_running: false,
            rgb_ripple_origin: None,
            rgb_rand_seed: 0x5A17_C3E1,
            custom_fx: CustomEffect::DualFade,
            custom_target: CustomTarget::Both,
            custom_color_a: (229, 152, 78),
            custom_color_b: (59, 130, 246),
            custom_speed: 1,
            custom_running: false,
            custom_phase: 0.0,
            custom_in_flight: false,
            presets,
            next_preset_slot,
            ai_open: false,
            ai_settings_open: false,
            ai_cfg,
            ai_busy: false,
            ai_fetching_models: false,
            ai_models,
            ai_messages: Vec::new(),
            ai_input: String::new(),
            ai_cursor: 0,
            ai_focus,
            ai_scroll: ScrollHandle::new(),
        };
        app.refresh(cx);
        app
    }

    fn push_log(&mut self, tag: &'static str, message: impl Into<String>, color: u32) {
        self.log.insert(
            0,
            LogEntry {
                tag,
                message: message.into(),
                color,
            },
        );
        self.log.truncate(16);
    }

    fn apply_state(&mut self, state: KeyboardState) {
        self.connected = true;
        self.vid = state.vid;
        self.pid = state.pid;
        self.kind = state.kind;
        self.model = state.model;
        self.product = state.product;
        self.device_id = state.device_id;
        self.fw_version = state.fw_version;
        self.polling_code = state.polling_code;
        self.profile = state.profile;
        self.debounce_ms = state.debounce_ms;
        self.led = state.led;
        self.original_led = Some(state.led);
        if let Some(s) = state.sled {
            self.sled = s;
            self.original_sled = Some(s);
        }
        self.options = state.options;
        if let Some(bt) = state.sleep_bt {
            self.sleep_bt = bt;
        }
        if let Some(rf) = state.sleep_rf {
            self.sleep_rf = rf;
        }
        self.dongle = state.dongle;
        self.available = state.available;
        self.mag = None;
        self.unsaved_he = false;
        self.key_states = vec![KeyState::default(); total_keys(state.model)];
        self.selected_keys.clear();
        for idx in matching_indices(state.model, "wasd") {
            self.selected_keys.insert(idx);
        }
        self.status_is_err = false;
        self.status_line = format!(
            "Profile {} · {} Hz",
            self.profile + 1,
            polling_rate_hz(state.polling_code).unwrap_or(0)
        );
        self.push_log(
            "Read",
            format!("{} · FW {:04X}", self.model.label(), state.fw_version),
            OK_GREEN,
        );
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_device(Some((self.vid, self.pid)), cx);
    }

    fn refresh_device(&mut self, target: Option<(u16, u16)>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_err = false;
        self.status_line = "Syncing keyboard".to_string();
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { read_all_state_for(target) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.busy = false;
                match result {
                    Ok(state) => {
                        app.apply_state(state);
                        if app.tab == Tab::Actuation {
                            app.refresh_mag(cx);
                        }
                    }
                    Err(err) => {
                        app.connected = false;
                        app.status_is_err = true;
                        app.status_line = err.clone();
                        app.push_log("Error", err, ERR_RED);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_mag(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.connected {
            return;
        }
        let (vid, pid, profile) = (self.vid, self.pid, self.profile);
        self.busy = true;
        self.status_is_err = false;
        self.status_line = "Reading Hall sensors".to_string();
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { read_magnetism_snapshot(vid, pid, profile) });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.busy = false;
                match result {
                    Ok(snap) => {
                        let rows = layout_rows(app.model);
                        let def_p = snap.press_u16.iter().copied().find(|&v| v > 0).unwrap_or(161);
                        let def_l = snap.lift_u16.iter().copied().find(|&v| v > 0).unwrap_or(161);
                        let def_rp = snap.rt_press_u16.iter().copied().find(|&v| v > 0).unwrap_or(40);
                        let def_rl = snap.rt_lift_u16.iter().copied().find(|&v| v > 0).unwrap_or(40);
                        let def_rt = snap.key_modes.iter().any(|&m| (m & 0x80) != 0);
                        for r in &rows {
                            for k in r {
                                let fw_i = if matches!(
                                    app.model,
                                    DeviceModel::He75V2 | DeviceModel::Dongle24G
                                ) {
                                    he75_v2_fw_index_by_label(k.label).unwrap_or(k.index)
                                } else {
                                    k.index
                                };
                                let p = snap.press_u16.get(fw_i).copied().unwrap_or(0);
                                let m_byte = snap
                                    .key_modes
                                    .get(fw_i)
                                    .copied()
                                    .unwrap_or(if def_rt { 0x80 } else { 0 });
                                if let Some(slot) = app.key_states.get_mut(k.index) {
                                    *slot = KeyState {
                                        press_cmm: if p > 0 { p } else { def_p },
                                        lift_cmm: snap
                                            .lift_u16
                                            .get(fw_i)
                                            .copied()
                                            .filter(|&v| v > 0)
                                            .unwrap_or(def_l),
                                        rt_press_cmm: snap
                                            .rt_press_u16
                                            .get(fw_i)
                                            .copied()
                                            .filter(|&v| v > 0)
                                            .unwrap_or(def_rp),
                                        rt_lift_cmm: snap
                                            .rt_lift_u16
                                            .get(fw_i)
                                            .copied()
                                            .filter(|&v| v > 0)
                                            .unwrap_or(def_rl),
                                        bottom_dz_cmm: snap
                                            .bottom_dz_u16
                                            .get(fw_i)
                                            .copied()
                                            .unwrap_or(0),
                                        top_dz_cmm: snap.top_dz_u16.get(fw_i).copied().unwrap_or(0),
                                        base_mode: m_byte & 0x7F,
                                        rt_enabled: (m_byte & 0x80) != 0,
                                    };
                                }
                            }
                        }
                        app.mag = Some(snap);
                        app.unsaved_he = false;
                        app.status_line = format!(
                            "Profile {} · {} Hz",
                            app.profile + 1,
                            polling_rate_hz(app.polling_code).unwrap_or(0)
                        );
                    }
                    Err(err) => {
                        app.status_is_err = true;
                        app.status_line = format!("Sensor read failed: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_rgb_anim(&mut self, cx: &mut Context<Self>) {
        if self.rgb_anim_running || !self.rgb_anim_playing || self.tab != Tab::Lighting {
            return;
        }
        self.rgb_anim_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let keep = this.update(cx, |app, cx| {
                    if app.tab != Tab::Lighting || !app.rgb_anim_playing {
                        app.rgb_anim_running = false;
                        return false;
                    }
                    app.rgb_phase += 0.033;
                    if let Some((_, _, start)) = app.rgb_ripple_origin
                        && app.rgb_phase - start > 3.5
                    {
                        app.rgb_ripple_origin = None;
                    }
                    cx.notify();
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_custom_fx(&mut self, cx: &mut Context<Self>) {
        if self.custom_running {
            return;
        }
        self.custom_running = true;
        self.custom_phase = 0.0;
        self.custom_in_flight = false;
        let rate_label = match self.kind {
            ConnectionKind::Wired => "10 fps wired",
            ConnectionKind::Dongle24G => "3 fps 2.4 GHz",
        };
        self.status_is_err = false;
        self.status_line = format!("Custom FX · {} · {}", self.custom_fx.label(), rate_label);
        self.push_log(
            "FX",
            format!("Started {} ({rate_label})", self.custom_fx.label()),
            ACCENT,
        );

        let tick_ms = match self.kind {
            ConnectionKind::Wired => 100,
            ConnectionKind::Dongle24G => 330,
        };
        let dt = tick_ms as f32 / 1000.0;

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(tick_ms))
                    .await;

                let step = this.update(cx, |app, cx| {
                    if !app.custom_running {
                        return None;
                    }
                    app.custom_phase += dt;
                    let (m, s) = eval_custom_fx(
                        app.custom_fx,
                        app.custom_phase,
                        app.custom_speed,
                        app.custom_color_a,
                        app.custom_color_b,
                    );
                    let main_p = LedParams {
                        mode: 1,
                        speed: 2,
                        brightness: m.3,
                        options: 0x07,
                        r: m.0,
                        g: m.1,
                        b: m.2,
                    };
                    let side_p = LedParams {
                        mode: 1,
                        speed: 2,
                        brightness: s.3,
                        options: 0x07,
                        r: s.0,
                        g: s.1,
                        b: s.2,
                    };
                    if matches!(app.custom_target, CustomTarget::Both | CustomTarget::Main) {
                        app.led = main_p;
                    }
                    if matches!(app.custom_target, CustomTarget::Both | CustomTarget::Side) {
                        app.sled = side_p;
                    }
                    cx.notify();

                    if !app.connected || app.custom_in_flight || app.busy {
                        return Some(None);
                    }
                    app.custom_in_flight = true;
                    Some(Some((app.vid, app.pid, app.custom_target, main_p, side_p)))
                });

                match step {
                    Ok(Some(Some((vid, pid, target, main_p, side_p)))) => {
                        let task = cx.background_executor().spawn(async move {
                            match target {
                                CustomTarget::Both => write_both_leds(vid, pid, main_p, side_p),
                                CustomTarget::Main => write_led(vid, pid, main_p),
                                CustomTarget::Side => write_sled(vid, pid, side_p),
                            }
                        });
                        let res = task.await;
                        let _ = this.update(cx, |app, cx| {
                            app.custom_in_flight = false;
                            if let Err(err) = res {
                                app.custom_running = false;
                                app.status_is_err = true;
                                app.status_line = format!("Custom FX stopped: {err}");
                                app.push_log("Error", err, ERR_RED);
                                cx.notify();
                            }
                        });
                    }
                    Ok(Some(None)) => {}
                    _ => break,
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn stop_custom_fx(&mut self, cx: &mut Context<Self>) {
        if !self.custom_running {
            return;
        }
        self.custom_running = false;
        self.status_is_err = false;
        self.status_line = "Custom FX stopped".to_string();
        self.push_log("FX", "Stopped", TEXT_MUTED);
        cx.notify();
    }

    fn next_rand_color(&mut self) -> (u8, u8, u8) {
        let mut x = self.rgb_rand_seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rgb_rand_seed = x;
        let hue = (x % 360) as f32;
        let sat = 0.78 + ((x >> 12) % 22) as f32 / 100.0;
        hsv_to_rgb(hue, sat, 1.0)
    }

    fn toggle_depth_monitor(&mut self, cx: &mut Context<Self>) {
        if self.monitor_enabled {
            self.monitor_enabled = false;
            self.depth_monitor = None;
            self.live_depth_cmm = 0;
            cx.notify();
            return;
        }
        if !self.connected {
            return;
        }
        self.monitor_enabled = true;
        self.depth_monitor = Some(DepthMonitor::start(self.vid, self.pid));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let keep = this.update(cx, |app, cx| {
                    if !app.monitor_enabled {
                        return false;
                    }
                    if let Some(mon) = &app.depth_monitor {
                        let d = mon.depth_cmm.load(Ordering::Relaxed);
                        let k = mon.key_index.load(Ordering::Relaxed);
                        if d != app.live_depth_cmm || k != app.live_key_idx {
                            app.live_depth_cmm = d;
                            app.live_key_idx = k;
                            cx.notify();
                        }
                    }
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn run_write<F>(&mut self, label: String, work: F, cx: &mut Context<Self>)
    where
        F: FnOnce() -> Result<(), String> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_err = false;
        self.status_line = format!("Writing {label}");
        cx.notify();

        let task = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.busy = false;
                match result {
                    Ok(()) => {
                        app.status_is_err = false;
                        app.unsaved_he = false;
                        app.status_line = format!("Saved · {label}");
                        app.push_log("Saved", label, OK_GREEN);
                    }
                    Err(err) => {
                        app.status_is_err = true;
                        app.status_line = format!("Write failed: {err}");
                        app.push_log("Error", err, ERR_RED);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_to_selected(&mut self, mut f: impl FnMut(&mut KeyState)) {
        if self.selected_keys.is_empty() {
            return;
        }
        let selected: Vec<usize> = self.selected_keys.iter().copied().collect();
        for idx in selected {
            if let Some(ks) = self.key_states.get_mut(idx) {
                f(ks);
            }
        }
        self.unsaved_he = true;
    }

    fn selected_fw_entries(&self) -> Vec<(u8, KeyState)> {
        let rows = layout_rows(self.model);
        let mut out = Vec::new();
        for r in &rows {
            for k in r {
                if self.selected_keys.contains(&k.index)
                    && let Some(&ks) = self.key_states.get(k.index)
                {
                    let fw_i =
                        if matches!(self.model, DeviceModel::He75V2 | DeviceModel::Dongle24G) {
                            he75_v2_fw_index_by_label(k.label).unwrap_or(k.index)
                        } else {
                            k.index
                        };
                    out.push((fw_i as u8, ks));
                }
            }
        }
        out
    }

    fn active_key_state(&self) -> KeyState {
        self.selected_keys
            .iter()
            .next()
            .and_then(|&idx| self.key_states.get(idx).copied())
            .or_else(|| self.key_states.first().copied())
            .unwrap_or_default()
    }

    fn save_current_preset(&mut self, cx: &mut Context<Self>) {
        let name = format!("Preset-{}", self.next_preset_slot);
        let preset = ConfigPreset {
            name: name.clone(),
            led: self.led,
            sled: Some(self.sled),
            polling_code: self.polling_code,
            profile: self.profile,
            debounce_ms: self.debounce_ms,
            options: self.options,
            sleep_bt: self.sleep_bt,
            sleep_rf: self.sleep_rf,
        };
        match save_preset(&preset) {
            Ok(_) => {
                self.next_preset_slot += 1;
                self.presets = list_presets();
                self.status_line = format!("Saved {name}");
                self.push_log("Preset", format!("Saved {name}"), OK_GREEN);
            }
            Err(err) => {
                self.status_is_err = true;
                self.status_line = err.clone();
                self.push_log("Error", err, ERR_RED);
            }
        }
        cx.notify();
    }

    fn refresh_ai_models(&mut self, cx: &mut Context<Self>) {
        if self.ai_fetching_models {
            return;
        }
        let cfg = self.ai_cfg.clone();
        if !cfg.active_key_present() {
            self.ai_models = cfg.fallback_models();
            cx.notify();
            return;
        }
        self.ai_fetching_models = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { fetch_models(&cfg) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.ai_fetching_models = false;
                match result {
                    Ok(models) => {
                        if !models.iter().any(|m| m == app.ai_cfg.active_model())
                            && let Some(first) = models.first()
                        {
                            app.ai_cfg.set_active_model(first.clone());
                        }
                        app.status_is_err = false;
                        app.status_line = format!("Loaded {} models", models.len());
                        app.ai_models = models;
                    }
                    Err(err) => {
                        app.ai_models = app.ai_cfg.fallback_models();
                        app.status_is_err = true;
                        app.status_line = format!("Model fetch failed: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_ai_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ai_open = !self.ai_open;
        if !self.ai_open {
            self.ai_settings_open = false;
        } else {
            self.ai_focus.focus(window);
            if self.ai_cfg.active_key_present() && self.ai_models.len() <= 3 {
                self.refresh_ai_models(cx);
            }
        }
        cx.notify();
    }

    fn ai_cursor_byte_index(&self) -> usize {
        self.ai_input
            .char_indices()
            .nth(self.ai_cursor)
            .map(|(i, _)| i)
            .unwrap_or(self.ai_input.len())
    }

    fn handle_ai_key_down(
        &mut self,
        ev: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ai_open {
            return;
        }
        let ks = &ev.keystroke;
        let mods = ks.modifiers;
        let key = ks.key.as_str();
        let char_len = self.ai_input.chars().count();
        self.ai_cursor = self.ai_cursor.min(char_len);

        if key == "escape" {
            if self.ai_settings_open {
                self.ai_settings_open = false;
            } else {
                self.ai_open = false;
            }
            cx.notify();
            return;
        }

        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("v") {
            if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let clean: String = clip
                    .chars()
                    .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
                    .collect();
                let byte_idx = self.ai_cursor_byte_index();
                self.ai_input.insert_str(byte_idx, &clean);
                self.ai_cursor += clean.chars().count();
                cx.notify();
            }
            return;
        }

        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("c") {
            if !self.ai_input.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(self.ai_input.clone()));
            }
            return;
        }

        if (mods.control || mods.platform) && (key.eq_ignore_ascii_case("u") || key.eq_ignore_ascii_case("l")) {
            self.ai_input.clear();
            self.ai_cursor = 0;
            cx.notify();
            return;
        }

        match key {
            "left" => {
                if self.ai_cursor > 0 {
                    self.ai_cursor -= 1;
                    cx.notify();
                }
            }
            "right" => {
                if self.ai_cursor < char_len {
                    self.ai_cursor += 1;
                    cx.notify();
                }
            }
            "home" => {
                self.ai_cursor = 0;
                cx.notify();
            }
            "end" => {
                self.ai_cursor = char_len;
                cx.notify();
            }
            "enter" => {
                if !mods.shift {
                    let msg = self.ai_input.trim().to_string();
                    if !msg.is_empty() && !self.ai_busy {
                        self.ai_input.clear();
                        self.ai_cursor = 0;
                        self.send_ai_message(msg, cx);
                    }
                } else {
                    let byte_idx = self.ai_cursor_byte_index();
                    self.ai_input.insert(byte_idx, ' ');
                    self.ai_cursor += 1;
                    cx.notify();
                }
            }
            "backspace" => {
                if self.ai_cursor > 0 {
                    if mods.control {
                        let before_byte = self.ai_cursor_byte_index();
                        let before = &self.ai_input[..before_byte];
                        let trimmed = before.trim_end();
                        let new_byte = trimmed.rfind(' ').map(|p| p + 1).unwrap_or(0);
                        self.ai_input.replace_range(new_byte..before_byte, "");
                        self.ai_cursor = self.ai_input[..new_byte].chars().count();
                    } else {
                        let end_byte = self.ai_cursor_byte_index();
                        self.ai_cursor -= 1;
                        let start_byte = self.ai_cursor_byte_index();
                        self.ai_input.replace_range(start_byte..end_byte, "");
                    }
                    cx.notify();
                }
            }
            "delete" => {
                if self.ai_cursor < char_len {
                    let start_byte = self.ai_cursor_byte_index();
                    let next_byte = self
                        .ai_input
                        .char_indices()
                        .nth(self.ai_cursor + 1)
                        .map(|(i, _)| i)
                        .unwrap_or(self.ai_input.len());
                    self.ai_input.replace_range(start_byte..next_byte, "");
                    cx.notify();
                }
            }
            "space" if !mods.control && !mods.platform && !mods.alt => {
                let byte_idx = self.ai_cursor_byte_index();
                self.ai_input.insert(byte_idx, ' ');
                self.ai_cursor += 1;
                cx.notify();
            }
            _ if !mods.control && !mods.platform && !mods.alt => {
                if let Some(ch) = &ks.key_char {
                    let mut pushed = 0usize;
                    let mut byte_idx = self.ai_cursor_byte_index();
                    for c in ch.chars() {
                        if !c.is_control() {
                            self.ai_input.insert(byte_idx, c);
                            byte_idx += c.len_utf8();
                            pushed += 1;
                        }
                    }
                    if pushed > 0 {
                        self.ai_cursor += pushed;
                        cx.notify();
                    }
                }
            }
            _ => {}
        }
    }

    fn build_ai_system_prompt(&self) -> String {
        let ks = self.active_key_state();
        let bat = self
            .dongle
            .map(|d| format!("{}% (charging={})", d.battery_pct, d.charging))
            .unwrap_or_else(|| "wired".to_string());
        let tab_name = match self.tab {
            Tab::Actuation => "actuation",
            Tab::Lighting => "lighting",
            Tab::Performance => "performance",
            Tab::Profiles => "profiles",
        };
        let preset_names: Vec<&str> = self.presets.iter().map(|p| p.name.as_str()).collect();
        let presets_str = if preset_names.is_empty() {
            "none".to_string()
        } else {
            preset_names.join(", ")
        };

        format!(
            "You are rustmaker's built-in keyboard assistant.\n\
             \n\
             ABOUT THIS APP:\n\
             - rustmaker is a config-only Rust + GPUI desktop utility for Epomaker Hall-Effect keyboards (HE75 V2, HE68 Lite, and compatible RongYuan 0x3151 boards).\n\
             - Config-only: lighting, actuation/Rapid Trigger, polling, profiles, debounce, options, sleep timers, and local presets. Firmware flashing, macros, and keymatrix remapping are intentionally unsupported.\n\
             \n\
             CURRENT STATE:\n\
             - Connected: {} | Model: {} ({}) | FW: {:04X} | Battery: {}\n\
             - Active tab: {} | Selected keys: {} | Live depth monitor: {}\n\
             - Actuation (active key): press={:.2} mm, release={:.2} mm, Rapid Trigger={}, RT press={:.2} mm, RT lift={:.2} mm, top_dz={:.2} mm, bottom_dz={:.2} mm\n\
             - Main LED: mode={} color=#{:02X}{:02X}{:02X} brightness={}/4 speed={}/4 dir={} dazzle={}\n\
             - Side LED: mode={} color=#{:02X}{:02X}{:02X} brightness={}/4 speed={}/4 dir={} dazzle={}\n\
             - Custom PC FX: effect={} running={}\n\
             - Performance: polling={} Hz, profile={}/4, debounce={} ms\n\
             - Options: wasd_swap={}, anti_mistouch={}, fn_layer={}, rt_stability={}/5\n\
             - Sleep timers: BT={}m, 2.4G={}m (0=off)\n\
             - Saved presets: {}\n\
             \n\
             ACTIONS:\n\
             When the user asks to change, set, apply, enable, disable, switch, or configure settings (or confirms a suggestion), execute them by appending ONE fenced ```actions JSON array block at the end of your reply. Keep your visible text brief, direct, and plain text (no markdown, no exclamation marks).\n\
             Supported action objects:\n\
             1. {{\"action\":\"switch_tab\",\"tab\":\"actuation|lighting|performance|profiles\"}}\n\
             2. {{\"action\":\"set_led\",\"zone\":\"main|side|both\",\"mode\":\"off|constant|breathing|neon|wave|ripple|raindrop|snake|reactive|converge|sine-wave|kaleidoscope|line-wave|user-picture|laser|circle-wave|rainbow|rain-down|meteor|reactive-off|music-patterns|screen-sync|music-bars|train|fireworks|per-key-color\",\"color\":\"#RRGGBB\",\"brightness\":0..4,\"speed\":0..4,\"direction\":0..3,\"dazzle\":true|false,\"apply\":true}}\n\
             3. {{\"action\":\"set_custom_fx\",\"effect\":\"dual_fade|sunset_cycle|campfire|heartbeat|alternating|strobe|aurora_drift|police\",\"target\":\"both|main|side\",\"color_a\":\"#RRGGBB\",\"color_b\":\"#RRGGBB\",\"speed\":0..3,\"running\":true|false}}\n\
             4. {{\"action\":\"set_actuation\",\"keys\":\"all|wasd|arrows|alphas|selected\" or [\"W\",\"A\",\"S\",\"D\",\"SPACE\"],\"actuation_mm\":0.10..3.80,\"release_mm\":0.10..3.80,\"rt_enabled\":true|false,\"rt_press_mm\":0.05..2.00,\"rt_lift_mm\":0.05..2.00,\"top_dz_mm\":0.0..1.0,\"bottom_dz_mm\":0.0..1.0,\"apply\":true}}\n\
             5. {{\"action\":\"set_polling\",\"hz\":8000|4000|2000|1000|500|250|125}}\n\
             6. {{\"action\":\"set_profile\",\"profile\":1..4}}\n\
             7. {{\"action\":\"set_debounce\",\"ms\":0..50}}\n\
             8. {{\"action\":\"set_options\",\"os_mode\":0|1,\"wasd_swap\":true|false,\"anti_mistouch\":true|false,\"fn_layer\":true|false,\"rt_stability\":0..5}}\n\
             9. {{\"action\":\"set_snap_key\",\"keys\":[\"A\",\"D\"] or \"ad|ws|lr|ud\",\"enabled\":true|false}}\n\
             10. {{\"action\":\"set_sleep\",\"bt_min\":0..255,\"rf_min\":0..255}}\n\
             11. {{\"action\":\"save_preset\",\"name\":\"optional name\"}}\n\
             12. {{\"action\":\"toggle_live_monitor\",\"enabled\":true|false}}\n\
             Omit optional fields you do not want to change. Only include ```actions when changes are requested.",
            self.connected,
            self.model.label(),
            self.kind.label(),
            self.fw_version,
            bat,
            tab_name,
            self.selected_keys.len(),
            self.monitor_enabled,
            ks.press_cmm as f32 / 100.0,
            ks.lift_cmm as f32 / 100.0,
            if ks.rt_enabled { "ON" } else { "OFF" },
            ks.rt_press_cmm as f32 / 100.0,
            ks.rt_lift_cmm as f32 / 100.0,
            ks.top_dz_cmm as f32 / 100.0,
            ks.bottom_dz_cmm as f32 / 100.0,
            self.led.mode_name(),
            self.led.r,
            self.led.g,
            self.led.b,
            self.led.brightness,
            self.led.speed,
            self.led.direction(),
            self.led.dazzle(),
            self.sled.mode_name(),
            self.sled.r,
            self.sled.g,
            self.sled.b,
            self.sled.brightness,
            self.sled.speed,
            self.sled.direction(),
            self.sled.dazzle(),
            self.custom_fx.label(),
            self.custom_running,
            polling_rate_hz(self.polling_code).unwrap_or(0),
            self.profile + 1,
            self.debounce_ms,
            self.options.wasd_swap != 0,
            self.options.anti_mistouch != 0,
            self.options.fn_layer != 0,
            self.options.rt_stability,
            self.sleep_bt,
            self.sleep_rf,
            presets_str,
        )
    }

    fn execute_ai_actions(&mut self, actions: Vec<AiAction>, cx: &mut Context<Self>) -> Vec<String> {
        let mut summaries = Vec::new();
        let mut hid_ops: Vec<Box<dyn FnOnce() -> Result<(), String> + Send>> = Vec::new();
        let (vid, pid, connected) = (self.vid, self.pid, self.connected);

        for act in actions {
            match act {
                AiAction::SwitchTab(tab_str) => {
                    let target = match tab_str.to_ascii_lowercase().as_str() {
                        "actuation" | "rt" | "keys" => Some((Tab::Actuation, "Actuation")),
                        "lighting" | "led" | "rgb" => Some((Tab::Lighting, "Lighting")),
                        "performance" | "perf" | "options" => {
                            Some((Tab::Performance, "Performance"))
                        }
                        "profiles" | "presets" => Some((Tab::Profiles, "Profiles")),
                        _ => None,
                    };
                    if let Some((tab, label)) = target {
                        self.tab = tab;
                        if tab == Tab::Lighting {
                            self.ensure_rgb_anim(cx);
                        }
                        summaries.push(format!("Tab → {label}"));
                    }
                }
                AiAction::SetLed {
                    zone,
                    mode,
                    color,
                    brightness,
                    speed,
                    direction,
                    dazzle,
                    apply,
                } => {
                    self.stop_custom_fx(cx);
                    let z = zone.to_ascii_lowercase();
                    let do_main = z == "main" || z == "both" || z == "all";
                    let do_side = z == "side" || z == "both" || z == "all";
                    let apply_fields = |p: &mut LedParams| {
                        if let Some(m_str) = &mode
                            && let Some(m) = parse_led_mode(m_str)
                        {
                            p.mode = m;
                        }
                        if let Some((r, g, b)) = color {
                            p.r = r;
                            p.g = g;
                            p.b = b;
                            p.options = (p.options & 0xF0) | 0x07;
                        }
                        if let Some(b) = brightness {
                            p.brightness = b.min(4);
                        }
                        if let Some(s) = speed {
                            p.speed = s.min(4);
                        }
                        if let Some(d) = direction {
                            p.options = ((d.min(3)) << 4) | (p.options & 0x0F);
                        }
                        if let Some(dz) = dazzle {
                            p.options = (p.options & 0xF0) | if dz { 0x08 } else { 0x07 };
                        }
                    };
                    if do_main {
                        apply_fields(&mut self.led);
                    }
                    if do_side {
                        apply_fields(&mut self.sled);
                    }
                    let zone_label = if do_main && do_side {
                        "Main & Side LED"
                    } else if do_side {
                        "Side LED"
                    } else {
                        "Main LED"
                    };
                    let ref_p = if do_main { self.led } else { self.sled };
                    summaries.push(format!(
                        "{zone_label} → {} #{:02X}{:02X}{:02X} ({}/4)",
                        ref_p.mode_name(),
                        ref_p.r,
                        ref_p.g,
                        ref_p.b,
                        ref_p.brightness
                    ));
                    if apply && connected {
                        let mp = self.led;
                        let sp = self.sled;
                        if do_main && do_side {
                            hid_ops.push(Box::new(move || write_both_leds(vid, pid, mp, sp)));
                        } else if do_main {
                            hid_ops.push(Box::new(move || write_led(vid, pid, mp)));
                        } else if do_side {
                            hid_ops.push(Box::new(move || write_sled(vid, pid, sp)));
                        }
                    }
                }
                AiAction::SetCustomFx {
                    effect,
                    target,
                    color_a,
                    color_b,
                    speed,
                    running,
                } => {
                    if let Some(eff) = effect {
                        let norm = eff.to_ascii_lowercase().replace([' ', '-'], "_");
                        let parsed = match norm.as_str() {
                            "dual_fade" | "dualfade" => Some(CustomEffect::DualFade),
                            "sunset_cycle" | "sunset" => Some(CustomEffect::SunsetCycle),
                            "campfire" | "fire" => Some(CustomEffect::Campfire),
                            "heartbeat" | "pulse" => Some(CustomEffect::Heartbeat),
                            "alternating" | "alt" => Some(CustomEffect::Alternating),
                            "strobe" => Some(CustomEffect::Strobe),
                            "aurora_drift" | "aurora" => Some(CustomEffect::AuroraDrift),
                            "police" => Some(CustomEffect::Police),
                            _ => None,
                        };
                        if let Some(fx) = parsed {
                            self.custom_fx = fx;
                        }
                    }
                    if let Some(t) = target {
                        self.custom_target = match t.to_ascii_lowercase().as_str() {
                            "main" => CustomTarget::Main,
                            "side" => CustomTarget::Side,
                            _ => CustomTarget::Both,
                        };
                    }
                    if let Some(ca) = color_a {
                        self.custom_color_a = ca;
                    }
                    if let Some(cb) = color_b {
                        self.custom_color_b = cb;
                    }
                    if let Some(s) = speed {
                        self.custom_speed = s.min(3);
                    }
                    match running {
                        Some(false) => {
                            self.stop_custom_fx(cx);
                            summaries.push("Stopped Custom FX".to_string());
                        }
                        Some(true) | None => {
                            self.start_custom_fx(cx);
                            summaries.push(format!("Custom FX → {}", self.custom_fx.label()));
                        }
                    }
                }
                AiAction::SetActuation {
                    group,
                    keys,
                    actuation_mm,
                    release_mm,
                    rt_enabled,
                    rt_press_mm,
                    rt_lift_mm,
                    top_dz_mm,
                    bottom_dz_mm,
                    apply,
                } => {
                    if let Some(grp) = &group {
                        if grp != "selected" {
                            let idxs = matching_indices(self.model, grp);
                            if !idxs.is_empty() {
                                self.selected_keys.clear();
                                for i in idxs {
                                    self.selected_keys.insert(i);
                                }
                            }
                        }
                    } else if let Some(key_labels) = &keys {
                        let rows = layout_rows(self.model);
                        let mut matched = Vec::new();
                        for row in rows {
                            for k in row {
                                if key_labels
                                    .iter()
                                    .any(|want| want.eq_ignore_ascii_case(k.label))
                                {
                                    matched.push(k.index);
                                }
                            }
                        }
                        if !matched.is_empty() {
                            self.selected_keys.clear();
                            for i in matched {
                                self.selected_keys.insert(i);
                            }
                        }
                    }

                    if self.selected_keys.is_empty() {
                        for i in matching_indices(self.model, "all") {
                            self.selected_keys.insert(i);
                        }
                    }

                    let to_cmm = |mm: f32, lo: u16, hi: u16| -> u16 {
                        (mm * 100.0).round().clamp(lo as f32, hi as f32) as u16
                    };
                    self.apply_to_selected(|k| {
                        if let Some(v) = actuation_mm {
                            k.press_cmm = to_cmm(v, 10, 380);
                        }
                        if let Some(v) = release_mm {
                            k.lift_cmm = to_cmm(v, 10, 380);
                        } else if let Some(v) = actuation_mm {
                            k.lift_cmm = to_cmm(v, 10, 380);
                        }
                        if let Some(rt) = rt_enabled {
                            k.rt_enabled = rt;
                        }
                        if let Some(v) = rt_press_mm {
                            k.rt_press_cmm = to_cmm(v, 5, 200);
                        }
                        if let Some(v) = rt_lift_mm {
                            k.rt_lift_cmm = to_cmm(v, 5, 200);
                        }
                        if let Some(v) = top_dz_mm {
                            k.top_dz_cmm = to_cmm(v, 0, 100);
                        }
                        if let Some(v) = bottom_dz_mm {
                            k.bottom_dz_cmm = to_cmm(v, 0, 100);
                        }
                    });

                    let count = self.selected_keys.len();
                    let ks = self.active_key_state();
                    summaries.push(format!(
                        "{count} keys → {:.2} mm · RT {}",
                        ks.press_cmm as f32 / 100.0,
                        if ks.rt_enabled { "on" } else { "off" }
                    ));
                    if apply && connected {
                        let entries = self.selected_fw_entries();
                        hid_ops.push(Box::new(move || {
                            write_magnetism_keys_mapped(vid, pid, &entries)
                        }));
                    }
                }
                AiAction::SetPolling { hz } => {
                    if let Some(code) = polling_rate_code(hz) {
                        self.polling_code = code;
                        summaries.push(format!("Polling → {hz} Hz"));
                        if connected {
                            hid_ops.push(Box::new(move || write_polling(vid, pid, code)));
                        }
                    }
                }
                AiAction::SetProfile { profile_1based } => {
                    let p0 = profile_1based.clamp(1, 4) - 1;
                    self.profile = p0;
                    summaries.push(format!("Profile → {}", p0 + 1));
                    if connected {
                        hid_ops.push(Box::new(move || write_profile(vid, pid, p0)));
                    }
                }
                AiAction::SetDebounce { ms } => {
                    let clamped = ms.min(50);
                    self.debounce_ms = clamped;
                    summaries.push(format!("Debounce → {clamped} ms"));
                    if connected {
                        hid_ops.push(Box::new(move || write_debounce(vid, pid, clamped)));
                    }
                }
                AiAction::SetOptions {
                    os_mode,
                    wasd_swap,
                    anti_mistouch,
                    fn_layer,
                    rt_stability,
                } => {
                    if let Some(v) = os_mode {
                        self.options.os_mode = v & 0x01;
                    }
                    if let Some(v) = wasd_swap {
                        self.options.wasd_swap = u8::from(v);
                    }
                    if let Some(v) = anti_mistouch {
                        self.options.anti_mistouch = u8::from(v);
                    }
                    if let Some(v) = fn_layer {
                        self.options.fn_layer = u8::from(v);
                    }
                    if let Some(v) = rt_stability {
                        self.options.rt_stability = v.min(5);
                    }
                    let opts = self.options;
                    summaries.push(format!(
                        "Options → {} · stability {}",
                        if opts.os_mode == 0 { "Win" } else { "Mac" },
                        opts.rt_stability
                    ));
                    if connected {
                        hid_ops.push(Box::new(move || write_options(vid, pid, opts)));
                    }
                }
                AiAction::SetSnapKey { keys, enabled } => {
                    let rows = layout_rows(self.model);
                    let mut updates: Vec<(u8, u8)> = Vec::new();
                    self.selected_keys.clear();
                    for r in &rows {
                        for k in r {
                            if keys.iter().any(|w| w.eq_ignore_ascii_case(k.label)) {
                                self.selected_keys.insert(k.index);
                                if let Some(ks) = self.key_states.get_mut(k.index) {
                                    ks.base_mode = if enabled { 7 } else { 0 };
                                    let fw_i = if matches!(
                                        self.model,
                                        DeviceModel::He75V2 | DeviceModel::Dongle24G
                                    ) {
                                        he75_v2_fw_index_by_label(k.label).unwrap_or(k.index)
                                    } else {
                                        k.index
                                    };
                                    updates.push((fw_i as u8, ks.mode_byte()));
                                }
                            }
                        }
                    }
                    if !updates.is_empty() {
                        summaries.push(format!(
                            "Snap Key {} → {}",
                            keys.join("+"),
                            if enabled { "on" } else { "off" }
                        ));
                        if connected {
                            if updates.len() == 2 {
                                let (k1, m1) = updates[0];
                                let (k2, m2) = updates[1];
                                hid_ops.push(Box::new(move || {
                                    write_snap_pair(vid, pid, k1, m1, k2, m2, enabled)
                                }));
                            } else {
                                hid_ops.push(Box::new(move || {
                                    write_key_modes_fw(vid, pid, &updates)
                                }));
                            }
                        }
                    }
                }
                AiAction::SetSleep { bt_min, rf_min } => {
                    if let Some(v) = bt_min {
                        self.sleep_bt = v;
                    }
                    if let Some(v) = rf_min {
                        self.sleep_rf = v;
                    }
                    let (bt, rf) = (self.sleep_bt, self.sleep_rf);
                    summaries.push(format!("Sleep → BT {bt}m / 2.4G {rf}m"));
                    if connected {
                        hid_ops.push(Box::new(move || write_sleep(vid, pid, bt, rf)));
                    }
                }
                AiAction::SavePreset { name } => {
                    let preset_name = name
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| format!("Preset-{}", self.next_preset_slot));
                    let preset = ConfigPreset {
                        name: preset_name.clone(),
                        led: self.led,
                        sled: Some(self.sled),
                        polling_code: self.polling_code,
                        profile: self.profile,
                        debounce_ms: self.debounce_ms,
                        options: self.options,
                        sleep_bt: self.sleep_bt,
                        sleep_rf: self.sleep_rf,
                    };
                    if save_preset(&preset).is_ok() {
                        self.next_preset_slot += 1;
                        self.presets = list_presets();
                        summaries.push(format!("Saved preset {preset_name}"));
                    }
                }
                AiAction::ToggleLiveMonitor { enabled } => {
                    if self.monitor_enabled != enabled {
                        self.toggle_depth_monitor(cx);
                    }
                    summaries.push(format!(
                        "Live monitor → {}",
                        if enabled { "on" } else { "off" }
                    ));
                }
            }
        }

        if !hid_ops.is_empty() {
            let summary_label = format!(
                "Assistant ({} change{})",
                hid_ops.len(),
                if hid_ops.len() == 1 { "" } else { "s" }
            );
            self.run_write(
                summary_label,
                move || {
                    for op in hid_ops {
                        op()?;
                    }
                    Ok(())
                },
                cx,
            );
        } else if !summaries.is_empty() {
            self.push_log("AI", summaries.join(" · "), ACCENT);
        }

        summaries
    }

    fn send_ai_message(&mut self, user_text: String, cx: &mut Context<Self>) {
        if self.ai_busy || user_text.trim().is_empty() {
            return;
        }
        self.ai_messages.push(ChatMessage {
            role: ChatRole::User,
            text: user_text,
            actions: Vec::new(),
        });
        if self.ai_messages.len() > 24 {
            let excess = self.ai_messages.len() - 24;
            self.ai_messages.drain(0..excess);
        }
        self.ai_scroll.scroll_to_bottom();

        let cfg = self.ai_cfg.clone();
        let sys = self.build_ai_system_prompt();
        let history = self.ai_messages.clone();
        self.ai_busy = true;
        self.status_is_err = false;
        self.status_line = format!("Querying {}", cfg.provider.label());
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { chat_assistant(&cfg, &sys, &history) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.ai_busy = false;
                match result {
                    Ok(raw_reply) => {
                        let parsed = parse_assistant_reply(&raw_reply);
                        let applied = if parsed.actions.is_empty() {
                            Vec::new()
                        } else {
                            app.execute_ai_actions(parsed.actions, cx)
                        };
                        let text = if parsed.text.is_empty() && !applied.is_empty() {
                            "Updated the requested settings.".to_string()
                        } else {
                            clean_chat_text(&parsed.text)
                        };
                        app.ai_messages.push(ChatMessage {
                            role: ChatRole::Assistant,
                            text,
                            actions: applied,
                        });
                        app.ai_scroll.scroll_to_bottom();
                        if !app.busy {
                            app.status_line = "Assistant ready".to_string();
                        }
                    }
                    Err(err) => {
                        app.ai_messages.push(ChatMessage {
                            role: ChatRole::Assistant,
                            text: format!("Error: {err}"),
                            actions: Vec::new(),
                        });
                        app.ai_scroll.scroll_to_bottom();
                        app.status_is_err = true;
                        app.status_line = err;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = [
            (Tab::Actuation, "Actuation"),
            (Tab::Lighting, "Lighting"),
            (Tab::Performance, "Performance"),
            (Tab::Profiles, "Profiles"),
        ];
        let key_ok = self.ai_cfg.active_key_present();

        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(56.0))
            .px_6()
            .flex_shrink_0()
            .bg(rgb(BG_DEEP))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            // Brand + navigation
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_8()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(20.0)).child(render_logo_mark()))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("rustmaker"),
                            ),
                    )
                    .child(div().flex().items_center().gap_1().children(tabs.into_iter().map(
                        |(tab, label)| {
                            let active = self.tab == tab;
                            div()
                                .id(label)
                                .cursor_pointer()
                                .h(px(56.0))
                                .px_3()
                                .flex()
                                .items_center()
                                .border_b_2()
                                .border_color(rgb(if active { ACCENT } else { BG_DEEP }))
                                .text_sm()
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_MUTED }))
                                .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.tab = tab;
                                    if tab == Tab::Actuation && app.mag.is_none() && app.connected {
                                        app.refresh_mag(cx);
                                    }
                                    if tab == Tab::Lighting {
                                        app.ensure_rgb_anim(cx);
                                    }
                                    cx.notify();
                                }))
                                .child(label)
                        },
                    ))),
            )
            // Device status + assistant toggle + sync
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(self.available.iter().enumerate().map(|(i, dev)| {
                        let selected = dev.vid == self.vid && dev.pid == self.pid;
                        let (dv, dp) = (dev.vid, dev.pid);
                        let mut label = dev.model.label().to_string();
                        if selected && let Some(d) = self.dongle {
                            label = format!("{label} · {}%", d.battery_pct);
                        } else if dev.kind == ConnectionKind::Wired {
                            label = format!("{label} · Wired");
                        }
                        div()
                            .id(("dev", i))
                            .cursor_pointer()
                            .h(px(32.0))
                            .px_3()
                            .rounded(px(8.0))
                            .bg(rgb(if selected { BG_RAISED } else { BG_DEEP }))
                            .hover(|s| s.bg(rgb(BG_RAISED)))
                            .border_1()
                            .border_color(rgb(if selected {
                                BORDER_STRONG
                            } else {
                                BORDER_SUBTLE
                            }))
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(rgb(if selected { TEXT_PRIMARY } else { TEXT_MUTED }))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.refresh_device(Some((dv, dp)), cx);
                            }))
                            .child(div().size(px(6.0)).rounded_full().bg(rgb(if selected {
                                OK_GREEN
                            } else {
                                TEXT_MUTED
                            })))
                            .child(label)
                    }))
                    .children(if self.available.is_empty() {
                        vec![
                            div()
                                .h(px(32.0))
                                .px_3()
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(div().size(px(6.0)).rounded_full().bg(rgb(ERR_RED)))
                                .child("No device"),
                        ]
                    } else {
                        Vec::new()
                    })
                    .child(div().w(px(1.0)).h(px(16.0)).mx_1().bg(rgb(BORDER_SUBTLE)))
                    .child(
                        div()
                            .id("open-ai-panel")
                            .cursor_pointer()
                            .h(px(32.0))
                            .px_3()
                            .rounded(px(8.0))
                            .bg(rgb(if self.ai_open { BG_RAISED } else { BG_DEEP }))
                            .hover(|s| s.bg(rgb(BG_RAISED)))
                            .border_1()
                            .border_color(rgb(if self.ai_open {
                                ACCENT_BORDER
                            } else {
                                BORDER_SUBTLE
                            }))
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(rgb(if self.ai_open {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            }))
                            .on_click(cx.listener(|app, _, window, cx| {
                                app.toggle_ai_panel(window, cx);
                            }))
                            .child(div().size(px(6.0)).rounded_full().bg(rgb(if self.ai_busy {
                                ACCENT
                            } else if key_ok {
                                OK_GREEN
                            } else {
                                TEXT_MUTED
                            })))
                            .child("Assistant"),
                    )
                    .child(
                        div()
                            .id("btn-sync")
                            .cursor_pointer()
                            .h(px(32.0))
                            .px_3()
                            .rounded(px(8.0))
                            .bg(rgb(BG_RAISED))
                            .hover(|s| s.bg(rgb(BG_RAISED_HOVER)))
                            .border_1()
                            .border_color(rgb(BORDER_STRONG))
                            .flex()
                            .items_center()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .on_click(cx.listener(|app, _, _, cx| app.refresh(cx)))
                            .child(if self.busy { "Syncing" } else { "Sync" }),
                    ),
            )
    }

    fn render_switch_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ks = self.active_key_state();
        let depth_mm = (self.live_depth_cmm as f32 / 100.0).clamp(0.0, 4.0);
        let press_mm = (ks.press_cmm as f32 / 100.0).clamp(0.10, 3.80);
        let actuated = self.monitor_enabled && depth_mm >= press_mm;
        let display_travel = if self.monitor_enabled {
            depth_mm
        } else {
            press_mm
        };
        let threshold_ratio = (press_mm / 4.0).clamp(0.02, 0.98);
        let live_ratio = (depth_mm / 4.0).clamp(0.0, 1.0);

        div()
            .w(px(264.0))
            .flex_shrink_0()
            .p_5()
            .rounded(px(12.0))
            .bg(rgb(BG_CARD))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Switch travel"),
                    )
                    .child(chip_btn(
                        "toggle-live-mon",
                        if self.monitor_enabled {
                            "Stop live"
                        } else {
                            "Live test"
                        },
                        self.monitor_enabled,
                        cx.listener(|app, _, _, cx| app.toggle_depth_monitor(cx)),
                    )),
            )
            // Single focused 3D isometric switch + vertical travel gauge
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .py_2()
                    .child(
                        div()
                            .w(px(172.0))
                            .h(px(156.0))
                            .child(render_iso_switch(display_travel, actuated)),
                    )
                    // Vertical 0..4mm gauge
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(px(10.0))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("0.0"),
                            )
                            .child(
                                div()
                                    .relative()
                                    .w(px(8.0))
                                    .h(px(116.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(BG_DEEP))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE))
                                    .overflow_hidden()
                                    // Live depth fill
                                    .children(if self.monitor_enabled {
                                        vec![
                                            div()
                                                .w_full()
                                                .h(relative(live_ratio))
                                                .bg(rgb(if actuated { ACCENT } else { TEXT_SECONDARY })),
                                        ]
                                    } else {
                                        Vec::new()
                                    })
                                    // Actuation threshold tick
                                    .child(
                                        div()
                                            .absolute()
                                            .top(relative(threshold_ratio))
                                            .left_0()
                                            .w_full()
                                            .h(px(2.0))
                                            .bg(rgb(ACCENT)),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(px(10.0))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("4.0"),
                            ),
                    ),
            )
            // Clean tabular telemetry footer
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("Actuation"),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_sm()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!("{press_mm:.2} mm")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(if self.monitor_enabled { "Live" } else { "Sensor" }),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_sm()
                                    .text_color(rgb(if actuated {
                                        ACCENT
                                    } else if self.monitor_enabled {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_MUTED
                                    }))
                                    .child(if self.monitor_enabled {
                                        format!("{depth_mm:.2} mm")
                                    } else {
                                        "Idle".to_string()
                                    }),
                            ),
                    ),
            )
    }

    fn render_actuation(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = layout_rows(self.model);
        let selected_count = self.selected_keys.len();
        let ks = self.active_key_state();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Actuation"),
                    )
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{selected_count} selected")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(
                        [
                            ("sel-all", "All", "all"),
                            ("sel-wasd", "WASD", "wasd"),
                            ("sel-arrows", "Arrows", "arrows"),
                        ]
                        .into_iter()
                        .map(|(id, label, group)| {
                            chip_btn(
                                id,
                                label,
                                false,
                                cx.listener(move |app, _, _, cx| {
                                    app.selected_keys.clear();
                                    for idx in matching_indices(app.model, group) {
                                        app.selected_keys.insert(idx);
                                    }
                                    cx.notify();
                                }),
                            )
                        }),
                    )
                    .child(chip_btn(
                        "sel-clear",
                        "Clear",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.selected_keys.clear();
                            cx.notify();
                        }),
                    )),
            );

        // Recessed anodized keyboard matrix (strict 4px grid)
        let unit_px: f32 = 48.0;
        let gap_px: f32 = 4.0;
        let keyboard_card = div()
            .p_5()
            .rounded(px(12.0))
            .bg(rgb(BG_DEEP))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(gap_px))
            .children(rows.into_iter().map(|row| {
                div()
                    .flex()
                    .gap(px(gap_px))
                    .children(row.into_iter().map(|key| {
                        let selected = self.selected_keys.contains(&key.index);
                        let ks_opt = self.key_states.get(key.index);
                        let rt = ks_opt.map(|k| k.rt_enabled).unwrap_or(false);
                        let base_mode = ks_opt.map(|k| k.base_mode).unwrap_or(0);
                        let fw_i =
                            if matches!(self.model, DeviceModel::He75V2 | DeviceModel::Dongle24G) {
                                he75_v2_fw_index_by_label(key.label).unwrap_or(key.index)
                            } else {
                                key.index
                            };
                        let live_hit = self.monitor_enabled
                            && self.live_depth_cmm > 15
                            && fw_i == self.live_key_idx as usize;
                        let mode_dot_color = match base_mode {
                            7 => Some(OK_GREEN),
                            2 => Some(0xD9A74A),
                            3 => Some(0xA78BFA),
                            4 => Some(ERR_RED),
                            _ if rt => Some(ACCENT),
                            _ => None,
                        };
                        let w = key.width_u * unit_px + (key.width_u - 1.0) * gap_px;
                        let idx = key.index;
                        div()
                            .id(("k", idx))
                            .cursor_pointer()
                            .relative()
                            .w(px(w))
                            .h(px(44.0))
                            .rounded(px(6.0))
                            .bg(rgb(if live_hit {
                                ACCENT
                            } else if selected {
                                ACCENT_BG
                            } else {
                                BG_CARD
                            }))
                            .hover(|s| {
                                s.bg(rgb(if live_hit {
                                    ACCENT
                                } else if selected {
                                    ACCENT_BG
                                } else {
                                    BG_RAISED
                                }))
                            })
                            .border_1()
                            .border_color(rgb(if live_hit {
                                ACCENT
                            } else if selected {
                                ACCENT_BORDER
                            } else {
                                BORDER_SUBTLE
                            }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(rgb(if live_hit {
                                PRIMARY_TEXT
                            } else if selected {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |app, ev: &gpui::MouseDownEvent, _, cx| {
                                    app.dragging_select = true;
                                    if ev.modifiers.shift {
                                        if !app.selected_keys.remove(&idx) {
                                            app.selected_keys.insert(idx);
                                        }
                                    } else {
                                        app.selected_keys.clear();
                                        app.selected_keys.insert(idx);
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_mouse_move(cx.listener(move |app, _, _, cx| {
                                if app.dragging_select && app.selected_keys.insert(idx) {
                                    cx.notify();
                                }
                            }))
                            .children(if let Some(dot_color) = mode_dot_color {
                                vec![
                                    div()
                                        .absolute()
                                        .top(px(5.0))
                                        .right(px(5.0))
                                        .size(px(4.0))
                                        .rounded_full()
                                        .bg(rgb(if live_hit { PRIMARY_TEXT } else { dot_color })),
                                ]
                            } else {
                                Vec::new()
                            })
                            .child(key.label)
                    }))
            }));

        // Unified Trigger & Rapid Trigger card (no duplicate toggle!)
        let trigger_card = section_card("Trigger & Rapid Trigger")
            .flex_1()
            .child(h_slider_row(
                "Actuation point",
                ks.press_cmm,
                10,
                380,
                ACT_STOPS_CMM,
                DragSlider::Actuation,
                "sl-act",
                cx,
                |app, v| app.apply_to_selected(|k| k.press_cmm = v),
            ))
            .child(h_slider_row(
                "Release point",
                ks.lift_cmm,
                10,
                380,
                ACT_STOPS_CMM,
                DragSlider::Release,
                "sl-rel",
                cx,
                |app, v| app.apply_to_selected(|k| k.lift_cmm = v),
            ))
            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_SUBTLE)))
            .child(pill_toggle_row(
                "Rapid Trigger",
                "Reset actuation dynamically on key lift",
                ks.rt_enabled,
                "toggle-rt",
                cx.listener(|app, _, _, cx| {
                    let next = !app.active_key_state().rt_enabled;
                    app.apply_to_selected(|k| k.rt_enabled = next);
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when(!ks.rt_enabled, |d| d.opacity(0.45))
                    .child(h_slider_row(
                        "Press sensitivity",
                        ks.rt_press_cmm,
                        5,
                        200,
                        RT_STOPS_CMM,
                        DragSlider::RtPress,
                        "sl-rtp",
                        cx,
                        |app, v| app.apply_to_selected(|k| k.rt_press_cmm = v),
                    ))
                    .child(h_slider_row(
                        "Lift sensitivity",
                        ks.rt_lift_cmm,
                        5,
                        200,
                        RT_STOPS_CMM,
                        DragSlider::RtLift,
                        "sl-rtl",
                        cx,
                        |app, v| app.apply_to_selected(|k| k.rt_lift_cmm = v),
                    )),
            );

        // Dead zones card
        let deadzone_card = section_card("Dead zones")
            .flex_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(chip_btn(
                        "dz-zero",
                        "Zero",
                        ks.top_dz_cmm == 0 && ks.bottom_dz_cmm == 0,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.top_dz_cmm = 0;
                                k.bottom_dz_cmm = 0;
                            });
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "dz-safe",
                        "0.10 mm",
                        ks.top_dz_cmm == 10 && ks.bottom_dz_cmm == 10,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.top_dz_cmm = 10;
                                k.bottom_dz_cmm = 10;
                            });
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "dz-heavy",
                        "0.25 mm",
                        ks.top_dz_cmm == 25 && ks.bottom_dz_cmm == 25,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.top_dz_cmm = 25;
                                k.bottom_dz_cmm = 25;
                            });
                            cx.notify();
                        }),
                    )),
            )
            .child(h_slider_row(
                "Top dead zone",
                ks.top_dz_cmm,
                0,
                100,
                DZ_STOPS_CMM,
                DragSlider::TopDz,
                "sl-tdz",
                cx,
                |app, v| app.apply_to_selected(|k| k.top_dz_cmm = v),
            ))
            .child(h_slider_row(
                "Bottom dead zone",
                ks.bottom_dz_cmm,
                0,
                100,
                DZ_STOPS_CMM,
                DragSlider::BottomDz,
                "sl-bdz",
                cx,
                |app, v| app.apply_to_selected(|k| k.bottom_dz_cmm = v),
            ));

        // Key mode + Snap Key card
        let rows_for_snap = layout_rows(self.model);
        let find_key_idx = |want: &str| -> Option<usize> {
            for r in &rows_for_snap {
                for k in r {
                    if k.label.eq_ignore_ascii_case(want) {
                        return Some(k.index);
                    }
                }
            }
            None
        };
        let is_snap_on = |idxs: &[usize]| -> bool {
            !idxs.is_empty()
                && idxs
                    .iter()
                    .all(|&i| self.key_states.get(i).map(|k| k.base_mode == 7).unwrap_or(false))
        };
        let snap_pairs: Vec<(&'static str, Vec<usize>)> = vec![
            (
                "A + D",
                ["A", "D"].into_iter().filter_map(&find_key_idx).collect(),
            ),
            (
                "W + S",
                ["W", "S"].into_iter().filter_map(&find_key_idx).collect(),
            ),
            (
                "← + →",
                ["←", "→"].into_iter().filter_map(&find_key_idx).collect(),
            ),
            (
                "↑ + ↓",
                ["↑", "↓"].into_iter().filter_map(&find_key_idx).collect(),
            ),
        ];

        let keymode_card = section_card("Trigger mode & Snap Key")
            .flex_1()
            .child(div().flex().flex_wrap().gap_2().children(
                [
                    (0u8, "Normal"),
                    (2, "DKS"),
                    (3, "Mod-Tap"),
                    (4, "Toggle"),
                    (7, "SnapTap"),
                ]
                .into_iter()
                .map(|(code, label)| {
                    let active = ks.base_mode == code;
                    chip_btn(
                        ("kmode", code as usize),
                        label,
                        active,
                        cx.listener(move |app, _, _, cx| {
                            app.apply_to_selected(|k| k.base_mode = code);
                            cx.notify();
                        }),
                    )
                }),
            ))
            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_SUBTLE)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Snap Key pairs (SOCD)"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(chip_btn(
                                "snap-clear",
                                "Clear",
                                false,
                                cx.listener(|app, _, _, cx| {
                                    let mut changed = false;
                                    for ks in &mut app.key_states {
                                        if ks.base_mode == 7 {
                                            ks.base_mode = 0;
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        app.unsaved_he = true;
                                        app.status_line = "Cleared Snap Key pairs".to_string();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(chip_btn(
                                "snap-apply",
                                if self.busy { "Applying" } else { "Write pairs" },
                                false,
                                cx.listener(|app, _, _, cx| {
                                    let rows = layout_rows(app.model);
                                    let mut updates: Vec<(u8, u8)> = Vec::new();
                                    for r in &rows {
                                        for k in r {
                                            if let Some(ks) = app.key_states.get(k.index) {
                                                let fw_opt = if matches!(
                                                    app.model,
                                                    DeviceModel::He75V2 | DeviceModel::Dongle24G
                                                ) {
                                                    he75_v2_fw_index_by_label(k.label)
                                                } else {
                                                    Some(k.index)
                                                };
                                                if let Some(fw_idx) = fw_opt {
                                                    let snap_bit = ks.base_mode == 7;
                                                    if snap_bit
                                                        || app.selected_keys.contains(&k.index)
                                                    {
                                                        updates.push((fw_idx as u8, ks.mode_byte()));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if updates.is_empty() {
                                        app.status_is_err = true;
                                        app.status_line = "Select a Snap Key pair first".to_string();
                                        cx.notify();
                                        return;
                                    }
                                    let count = updates.len();
                                    let (vid, pid) = (app.vid, app.pid);
                                    if updates.len() == 2 {
                                        let (k1, m1) = updates[0];
                                        let (k2, m2) = updates[1];
                                        let enabled = (m1 & 0x7F) == 7 && (m2 & 0x7F) == 7;
                                        app.run_write(
                                            format!(
                                                "Snap Key ({})",
                                                if enabled { "on" } else { "off" }
                                            ),
                                            move || {
                                                write_snap_pair(vid, pid, k1, m1, k2, m2, enabled)
                                            },
                                            cx,
                                        );
                                    } else {
                                        app.run_write(
                                            format!("Snap Key ({count} keys)"),
                                            move || write_key_modes_fw(vid, pid, &updates),
                                            cx,
                                        );
                                    }
                                }),
                            )),
                    ),
            )
            .child(div().flex().flex_wrap().gap_2().children(
                snap_pairs.into_iter().enumerate().map(|(pi, (label, idxs))| {
                    let active = is_snap_on(&idxs);
                    chip_btn(
                        ("snap-pair", pi),
                        label,
                        active,
                        cx.listener(move |app, _, _, cx| {
                            let next = if active { 0 } else { 7 };
                            app.selected_keys.clear();
                            for &idx in &idxs {
                                app.selected_keys.insert(idx);
                                if let Some(ks) = app.key_states.get_mut(idx) {
                                    ks.base_mode = next;
                                }
                            }
                            app.unsaved_he = true;
                            app.status_line = format!(
                                "{} Snap Key {label}",
                                if next == 7 { "Staged" } else { "Cleared" }
                            );
                            cx.notify();
                        }),
                    )
                }),
            ));

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(header)
            .child(keyboard_card)
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(self.render_switch_preview(cx))
                    .child(trigger_card),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(deadzone_card)
                    .child(keymode_card),
            )
    }

    fn render_actuation_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(px(56.0))
            .px_6()
            .flex_shrink_0()
            .bg(rgb(BG_DEEP))
            .border_t_1()
            .border_color(rgb(BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(6.0)).rounded_full().bg(rgb(
                        if self.status_is_err {
                            ERR_RED
                        } else if self.unsaved_he {
                            ACCENT
                        } else {
                            TEXT_MUTED
                        },
                    )))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if self.status_is_err {
                                ERR_RED
                            } else {
                                TEXT_SECONDARY
                            }))
                            .child(if self.unsaved_he {
                                format!("Unsaved changes · Profile {}", self.profile + 1)
                            } else {
                                self.status_line.clone()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(chip_btn(
                        "he-fps",
                        "FPS 0.40 mm",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.press_cmm = 40;
                                k.lift_cmm = 40;
                                k.rt_press_cmm = 15;
                                k.rt_lift_cmm = 15;
                                k.rt_enabled = true;
                            });
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "he-bal",
                        "Balanced 1.61 mm",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.press_cmm = 161;
                                k.lift_cmm = 161;
                                k.rt_press_cmm = 40;
                                k.rt_lift_cmm = 40;
                                k.rt_enabled = true;
                            });
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "he-type",
                        "Typing 2.20 mm",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                k.press_cmm = 220;
                                k.lift_cmm = 220;
                                k.rt_enabled = false;
                            });
                            cx.notify();
                        }),
                    ))
                    .child(div().w(px(1.0)).h(px(16.0)).mx_1().bg(rgb(BORDER_SUBTLE)))
                    .child(secondary_btn(
                        "reset-key",
                        "Reset",
                        cx.listener(|app, _, _, cx| {
                            app.apply_to_selected(|k| {
                                *k = KeyState {
                                    press_cmm: 161,
                                    lift_cmm: 161,
                                    rt_press_cmm: 40,
                                    rt_lift_cmm: 40,
                                    bottom_dz_cmm: 0,
                                    top_dz_cmm: 0,
                                    base_mode: 0,
                                    rt_enabled: true,
                                };
                            });
                            cx.notify();
                        }),
                    ))
                    .child(primary_btn(
                        "apply-he",
                        if self.busy { "Applying" } else { "Apply" },
                        cx.listener(|app, _, _, cx| {
                            if app.selected_keys.is_empty() {
                                app.status_is_err = true;
                                app.status_line = "Select at least one key first".to_string();
                                cx.notify();
                                return;
                            }
                            let entries = app.selected_fw_entries();
                            let count = entries.len();
                            let (vid, pid) = (app.vid, app.pid);
                            app.run_write(
                                format!("Actuation ({count} keys)"),
                                move || write_magnetism_keys_mapped(vid, pid, &entries),
                                cx,
                            );
                        }),
                    )),
            )
    }

    fn active_led(&self) -> LedParams {
        match self.led_zone {
            LedZone::Main => self.led,
            LedZone::Side => self.sled,
        }
    }

    fn active_led_mut(&mut self) -> &mut LedParams {
        match self.led_zone {
            LedZone::Main => &mut self.led,
            LedZone::Side => &mut self.sled,
        }
    }

    fn render_rgb_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = layout_rows(self.model);
        let row_count = rows.len().max(1) as f32;
        let t = self.rgb_phase;
        let main_led = self.led;
        let side_led = self.sled;
        let ripple = self.rgb_ripple_origin;

        let key_rows = rows.iter().enumerate().map(|(r_idx, row)| {
            let y_norm = (r_idx as f32 + 0.5) / row_count;
            let total_w: f32 = row.iter().map(|k| k.width_u).sum::<f32>().max(1.0);
            let mut cursor_w: f32 = 0.0;
            let row_keys = row.iter().map(|k| {
                let x_norm = (cursor_w + k.width_u * 0.5) / total_w;
                cursor_w += k.width_u;
                let color_hex = sample_led_rgb(main_led, x_norm, y_norm, t, ripple);
                let luma = ((((color_hex >> 16) & 0xFF) as f32) * 0.299
                    + (((color_hex >> 8) & 0xFF) as f32) * 0.587
                    + ((color_hex & 0xFF) as f32) * 0.114) as u8;
                let border_hex = mix_rgb(color_hex, BG_DEEP, 0.35);
                let cap_bg = mix_rgb(color_hex, BG_BASE, 0.22);
                let label_color = if luma > 135 { BG_DEEP } else { TEXT_PRIMARY };
                let kw = (k.width_u * 36.0).max(24.0);
                let key_idx = k.index;

                div()
                    .id(("rgb-k", key_idx))
                    .cursor_pointer()
                    .w(px(kw))
                    .h(px(32.0))
                    .rounded(px(5.0))
                    .bg(rgb(cap_bg))
                    .border_1()
                    .border_color(rgb(border_hex))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.0))
                    .text_color(rgb(label_color))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.rgb_ripple_origin = Some((x_norm, y_norm, app.rgb_phase));
                        if !app.rgb_anim_playing {
                            app.rgb_anim_playing = true;
                            app.ensure_rgb_anim(cx);
                        }
                        cx.notify();
                    }))
                    .child(k.label)
            });

            div().flex().items_center().gap_1().children(row_keys)
        });

        let left_strip = div().flex().flex_col().gap_1().justify_center().children(
            (0..6).map(|i| {
                let y = (i as f32 + 0.5) / 6.0;
                let c = sample_led_rgb(side_led, 0.0, y, t, ripple);
                div().w(px(6.0)).h(px(28.0)).rounded(px(3.0)).bg(rgb(c))
            }),
        );
        let right_strip = div().flex().flex_col().gap_1().justify_center().children(
            (0..6).map(|i| {
                let y = (i as f32 + 0.5) / 6.0;
                let c = sample_led_rgb(side_led, 1.0, y, t, ripple);
                div().w(px(6.0)).h(px(28.0)).rounded(px(3.0)).bg(rgb(c))
            }),
        );

        let cur = self.active_led();
        let meta = format!(
            "{} · {} · speed {}",
            match self.led_zone {
                LedZone::Main => "Main",
                LedZone::Side => "Side",
            },
            cur.mode_name(),
            cur.speed,
        );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded(px(12.0))
            .bg(rgb(BG_CARD))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Preview"),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(meta),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(chip_btn(
                                "rgb-pulse-btn",
                                "Pulse",
                                false,
                                cx.listener(|app, _, _, cx| {
                                    app.rgb_ripple_origin = Some((0.5, 0.5, app.rgb_phase));
                                    if !app.rgb_anim_playing {
                                        app.rgb_anim_playing = true;
                                        app.ensure_rgb_anim(cx);
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(chip_btn(
                                "rgb-play-btn",
                                if self.rgb_anim_playing {
                                    "Pause"
                                } else {
                                    "Play"
                                },
                                false,
                                cx.listener(|app, _, _, cx| {
                                    app.rgb_anim_playing = !app.rgb_anim_playing;
                                    if app.rgb_anim_playing {
                                        app.ensure_rgb_anim(cx);
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .py_4()
                    .rounded(px(8.0))
                    .bg(rgb(BG_DEEP))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .child(left_strip)
                    .child(div().flex().flex_col().gap_1().children(key_rows))
                    .child(right_strip),
            )
    }

    fn render_custom_fx_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rate_tag = match self.kind {
            ConnectionKind::Wired => "10 fps wired",
            ConnectionKind::Dongle24G => "3 fps 2.4 GHz",
        };
        let ca_hex = ((self.custom_color_a.0 as u32) << 16)
            | ((self.custom_color_a.1 as u32) << 8)
            | self.custom_color_a.2 as u32;
        let cb_hex = ((self.custom_color_b.0 as u32) << 16)
            | ((self.custom_color_b.1 as u32) << 8)
            | self.custom_color_b.2 as u32;

        let fx_pills = CustomEffect::ALL.into_iter().enumerate().map(|(i, fx)| {
            let active = self.custom_fx == fx;
            chip_btn(
                ("cfx", i),
                fx.label(),
                active,
                cx.listener(move |app, _, _, cx| {
                    app.custom_fx = fx;
                    app.custom_phase = 0.0;
                    cx.notify();
                }),
            )
        });

        let target_pills = [
            (CustomTarget::Both, "Both"),
            (CustomTarget::Main, "Main"),
            (CustomTarget::Side, "Side"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (t, label))| {
            chip_btn(
                ("cfx-tgt", i),
                label,
                self.custom_target == t,
                cx.listener(move |app, _, _, cx| {
                    app.custom_target = t;
                    cx.notify();
                }),
            )
        });

        let speed_pills = [(0u8, "Slow"), (1, "Med"), (2, "Fast"), (3, "Hyper")]
            .into_iter()
            .map(|(sp, label)| {
                chip_btn(
                    ("cfx-spd", sp as usize),
                    label,
                    self.custom_speed == sp,
                    cx.listener(move |app, _, _, cx| {
                        app.custom_speed = sp;
                        cx.notify();
                    }),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .rounded(px(12.0))
            .bg(rgb(BG_CARD))
            .border_1()
            .border_color(rgb(if self.custom_running {
                ACCENT_BORDER
            } else {
                BORDER_SUBTLE
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Host-driven effects"),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(rate_tag),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(self.custom_fx.desc()),
                            )
                            .child(primary_btn(
                                "cfx-toggle",
                                if self.custom_running {
                                    "Stop"
                                } else {
                                    "Start"
                                },
                                cx.listener(|app, _, _, cx| {
                                    if app.custom_running {
                                        app.stop_custom_fx(cx);
                                    } else {
                                        app.start_custom_fx(cx);
                                    }
                                }),
                            )),
                    ),
            )
            .child(div().flex().flex_wrap().gap_2().children(fx_pills))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child("A"))
                                    .child(
                                        div()
                                            .size(px(16.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(ca_hex))
                                            .border_1()
                                            .border_color(rgb(BORDER_STRONG)),
                                    )
                                    .child(chip_btn(
                                        "cfx-ca-use",
                                        "Set",
                                        false,
                                        cx.listener(|app, _, _, cx| {
                                            let c = app.active_led();
                                            app.custom_color_a = (c.r, c.g, c.b);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child("B"))
                                    .child(
                                        div()
                                            .size(px(16.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(cb_hex))
                                            .border_1()
                                            .border_color(rgb(BORDER_STRONG)),
                                    )
                                    .child(chip_btn(
                                        "cfx-cb-use",
                                        "Set",
                                        false,
                                        cx.listener(|app, _, _, cx| {
                                            let c = app.active_led();
                                            app.custom_color_b = (c.r, c.g, c.b);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(chip_btn(
                                "cfx-swap-ab",
                                "Swap",
                                false,
                                cx.listener(|app, _, _, cx| {
                                    std::mem::swap(
                                        &mut app.custom_color_a,
                                        &mut app.custom_color_b,
                                    );
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .pr_1()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child("Speed"),
                                    )
                                    .children(speed_pills),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .pr_1()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child("Zone"),
                                    )
                                    .children(target_pills),
                            ),
                    ),
            )
    }

    fn render_lighting(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.active_led();
        let preview_hex = cur.hex_rgb();
        let modes = led_modes_in_category(self.led_category);
        let has_backup = match self.led_zone {
            LedZone::Main => self.original_led.is_some(),
            LedZone::Side => self.original_sled.is_some(),
        };

        let themes: [(&str, u32, LedParams, LedParams); 12] = [
            (
                "Copper",
                0xE5984E,
                led_preset(1, 1, 3, 229, 152, 78),
                led_preset(2, 1, 3, 217, 107, 56),
            ),
            (
                "Cobalt",
                0x3B82F6,
                led_preset(1, 2, 3, 59, 130, 246),
                led_preset(1, 2, 3, 56, 189, 248),
            ),
            (
                "Mono",
                0xE4E4E7,
                led_preset(1, 2, 3, 245, 245, 247),
                led_preset(1, 2, 2, 161, 161, 170),
            ),
            (
                "Vaporwave",
                0xD946EF,
                led_preset(4, 2, 3, 217, 70, 239),
                led_preset(2, 2, 3, 56, 189, 248),
            ),
            (
                "Cyan",
                0x22D3EE,
                led_preset(10, 2, 3, 34, 211, 238),
                led_preset(3, 2, 4, 250, 204, 21),
            ),
            (
                "Crimson",
                0xEF4444,
                led_preset(2, 1, 3, 239, 68, 68),
                led_preset(1, 1, 2, 153, 27, 27),
            ),
            (
                "Emerald",
                0x10B981,
                led_preset(8, 2, 3, 16, 185, 129),
                led_preset(2, 1, 3, 52, 211, 153),
            ),
            (
                "Sunset",
                0xF97316,
                led_preset(16, 2, 3, 249, 115, 22),
                led_preset(4, 2, 3, 244, 63, 94),
            ),
            (
                "Aurora",
                0x2DD4BF,
                led_preset(12, 1, 3, 45, 212, 191),
                led_preset(10, 1, 3, 139, 92, 246),
            ),
            (
                "Matrix",
                0x22C55E,
                led_preset(17, 3, 4, 34, 197, 94),
                led_preset(6, 3, 3, 22, 163, 74),
            ),
            (
                "Ember",
                0xF59E0B,
                led_preset(24, 2, 4, 245, 158, 11),
                led_preset(18, 3, 3, 239, 68, 68),
            ),
            (
                "Off",
                0x3F3F46,
                led_preset(0, 0, 0, 0, 0, 0),
                led_preset(0, 0, 0, 0, 0, 0),
            ),
        ];

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Lighting"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .p_1()
                            .rounded(px(8.0))
                            .bg(rgb(BG_DEEP))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .child(zone_tab(
                                "zone-main",
                                "Main keys",
                                self.led_zone == LedZone::Main,
                                cx.listener(|app, _, _, cx| {
                                    app.led_zone = LedZone::Main;
                                    cx.notify();
                                }),
                            ))
                            .child(zone_tab(
                                "zone-side",
                                "Side bar",
                                self.led_zone == LedZone::Side,
                                cx.listener(|app, _, _, cx| {
                                    app.led_zone = LedZone::Side;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(chip_btn(
                        "swap-led-zones",
                        "Swap",
                        false,
                        cx.listener(|app, _, _, cx| {
                            std::mem::swap(&mut app.led, &mut app.sled);
                            app.status_line = "Swapped main and side lighting".to_string();
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "sync-led-zones",
                        match self.led_zone {
                            LedZone::Main => "Copy to side",
                            LedZone::Side => "Copy to main",
                        },
                        false,
                        cx.listener(|app, _, _, cx| {
                            match app.led_zone {
                                LedZone::Main => app.sled = app.led,
                                LedZone::Side => app.led = app.sled,
                            }
                            app.status_line = "Copied LED settings".to_string();
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "apply-both-led",
                        "Apply both",
                        false,
                        cx.listener(|app, _, _, cx| {
                            let (vid, pid, m, s) = (app.vid, app.pid, app.led, app.sled);
                            app.run_write(
                                "Main and side LED".to_string(),
                                move || write_both_leds(vid, pid, m, s),
                                cx,
                            );
                        }),
                    ))
                    .child(secondary_btn(
                        "restore-led",
                        if has_backup { "Restore" } else { "No backup" },
                        cx.listener(|app, _, _, cx| {
                            let (vid, pid) = (app.vid, app.pid);
                            match app.led_zone {
                                LedZone::Main => {
                                    if let Some(orig) = app.original_led {
                                        app.led = orig;
                                        app.run_write(
                                            format!("Restore main {}", orig.mode_name()),
                                            move || write_led(vid, pid, orig),
                                            cx,
                                        );
                                    }
                                }
                                LedZone::Side => {
                                    if let Some(orig) = app.original_sled {
                                        app.sled = orig;
                                        app.run_write(
                                            format!("Restore side {}", orig.mode_name()),
                                            move || write_sled(vid, pid, orig),
                                            cx,
                                        );
                                    }
                                }
                            }
                        }),
                    ))
                    .child(primary_btn(
                        "apply-led",
                        match self.led_zone {
                            LedZone::Main => "Apply main",
                            LedZone::Side => "Apply side",
                        },
                        cx.listener(|app, _, _, cx| {
                            app.stop_custom_fx(cx);
                            let (vid, pid) = (app.vid, app.pid);
                            match app.led_zone {
                                LedZone::Main => {
                                    let led = app.led;
                                    app.run_write(
                                        format!("Main LED {}", led.mode_name()),
                                        move || write_led(vid, pid, led),
                                        cx,
                                    );
                                }
                                LedZone::Side => {
                                    let sled = app.sled;
                                    app.run_write(
                                        format!("Side LED {}", sled.mode_name()),
                                        move || write_sled(vid, pid, sled),
                                        cx,
                                    );
                                }
                            }
                        }),
                    )),
            );

        let presets_card = section_card("Quick themes").child(
            div().flex().flex_wrap().gap_2().children(themes.iter().enumerate().map(
                |(i, &(name, dot, main_p, side_p))| {
                    div()
                        .id(("led-theme", i))
                        .cursor_pointer()
                        .w(px(140.0))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(rgb(BG_RAISED))
                        .hover(|s| s.bg(rgb(BG_RAISED_HOVER)))
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.stop_custom_fx(cx);
                            app.led = main_p;
                            app.sled = side_p;
                            let (vid, pid) = (app.vid, app.pid);
                            app.run_write(
                                format!("{name} lighting"),
                                move || write_both_leds(vid, pid, main_p, side_p),
                                cx,
                            );
                        }))
                        .child(div().size(px(8.0)).rounded_full().bg(rgb(dot)))
                        .child(div().text_xs().text_color(rgb(TEXT_PRIMARY)).child(name))
                },
            )),
        );

        let cur_hue = rgb_to_hue(cur.r, cur.g, cur.b);

        let color_card = section_card("Color")
            .child(div().flex().flex_wrap().gap_2().children(
                SWATCHES.iter().enumerate().map(|(i, (_name, r, g, b))| {
                    let hex = ((*r as u32) << 16) | ((*g as u32) << 8) | *b as u32;
                    let selected = cur.r == *r && cur.g == *g && cur.b == *b;
                    let (rr, gg, bb) = (*r, *g, *b);
                    div()
                        .id(("swatch", i))
                        .cursor_pointer()
                        .size(px(24.0))
                        .rounded(px(6.0))
                        .bg(rgb(hex))
                        .border_2()
                        .border_color(rgb(if selected { TEXT_PRIMARY } else { BG_CARD }))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            let target = app.active_led_mut();
                            target.r = rr;
                            target.g = gg;
                            target.b = bb;
                            target.options = (target.options & 0xF0) | 0x07;
                            cx.notify();
                        }))
                }),
            ))
            .child(hue_slider_row(cur_hue, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(20.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(preview_hex))
                                    .border_1()
                                    .border_color(rgb(BORDER_STRONG)),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(format!("#{:02X}{:02X}{:02X}", cur.r, cur.g, cur.b)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child("Rainbow"))
                            .child(pill_toggle_only(
                                cur.dazzle(),
                                "toggle-dazzle",
                                cx.listener(|app, _, _, cx| {
                                    let target = app.active_led_mut();
                                    let low = if target.dazzle() { 0x07 } else { 0x08 };
                                    target.options = (target.options & 0xF0) | low;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(chip_btn(
                        "clr-rand",
                        "Random",
                        false,
                        cx.listener(|app, _, _, cx| {
                            let (r, g, b) = app.next_rand_color();
                            let t = app.active_led_mut();
                            t.r = r;
                            t.g = g;
                            t.b = b;
                            t.options = (t.options & 0xF0) | 0x07;
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "clr-inv",
                        "Invert",
                        false,
                        cx.listener(|app, _, _, cx| {
                            let t = app.active_led_mut();
                            t.r = 255 - t.r;
                            t.g = 255 - t.g;
                            t.b = 255 - t.b;
                            t.options = (t.options & 0xF0) | 0x07;
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "clr-warm",
                        "Warm",
                        false,
                        cx.listener(|app, _, _, cx| {
                            let t = app.active_led_mut();
                            t.r = t.r.saturating_add(30);
                            t.b = t.b.saturating_sub(30);
                            t.options = (t.options & 0xF0) | 0x07;
                            cx.notify();
                        }),
                    ))
                    .child(chip_btn(
                        "clr-cool",
                        "Cool",
                        false,
                        cx.listener(|app, _, _, cx| {
                            let t = app.active_led_mut();
                            t.b = t.b.saturating_add(30);
                            t.r = t.r.saturating_sub(30);
                            t.options = (t.options & 0xF0) | 0x07;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(rgb_slider_row(
                        "Red",
                        cur.r,
                        0xE5484D,
                        DragSlider::Red,
                        "sl-r",
                        cx,
                        |app, v| {
                            let t = app.active_led_mut();
                            t.r = v;
                            t.options = (t.options & 0xF0) | 0x07;
                        },
                    ))
                    .child(rgb_slider_row(
                        "Green",
                        cur.g,
                        0x4CC38A,
                        DragSlider::Green,
                        "sl-g",
                        cx,
                        |app, v| {
                            let t = app.active_led_mut();
                            t.g = v;
                            t.options = (t.options & 0xF0) | 0x07;
                        },
                    ))
                    .child(rgb_slider_row(
                        "Blue",
                        cur.b,
                        0x5B9AF8,
                        DragSlider::Blue,
                        "sl-b",
                        cx,
                        |app, v| {
                            let t = app.active_led_mut();
                            t.b = v;
                            t.options = (t.options & 0xF0) | 0x07;
                        },
                    )),
            );

        let effect_card = section_card("Onboard effect")
            .child(div().flex().gap_1().children(LED_CATEGORIES.iter().enumerate().map(
                |(idx, cat)| {
                    let active = self.led_category == *cat;
                    let cat_name = *cat;
                    zone_tab(
                        match idx {
                            0 => "cat-0",
                            1 => "cat-1",
                            2 => "cat-2",
                            _ => "cat-3",
                        },
                        cat_name,
                        active,
                        cx.listener(move |app, _, _, cx| {
                            app.led_category = cat_name;
                            cx.notify();
                        }),
                    )
                },
            )))
            .child(div().flex().flex_wrap().gap_2().children(modes.into_iter().map(
                |(id, name)| {
                    chip_btn(
                        ("mode", id as usize),
                        name,
                        cur.mode == id,
                        cx.listener(move |app, _, _, cx| {
                            app.active_led_mut().mode = id;
                            cx.notify();
                        }),
                    )
                },
            )));

        let adjust_card = section_card("Parameters")
            .child(labeled_row(
                "Brightness",
                labeled_seg_u8(
                    "bright",
                    &[(0, "Off"), (1, "25%"), (2, "50%"), (3, "75%"), (4, "100%")],
                    cur.brightness,
                    cx,
                    |app, v| {
                        app.active_led_mut().brightness = v;
                    },
                ),
            ))
            .child(labeled_row(
                "Speed",
                labeled_seg_u8(
                    "speed",
                    &[(0, "1"), (1, "2"), (2, "3"), (3, "4"), (4, "5")],
                    cur.speed,
                    cx,
                    |app, v| {
                        app.active_led_mut().speed = v;
                    },
                ),
            ))
            .child(labeled_row(
                "Direction",
                labeled_seg_u8(
                    "dir",
                    &[(0, "Right"), (1, "Left"), (2, "Down"), (3, "Up")],
                    cur.direction(),
                    cx,
                    |app, v| {
                        let target = app.active_led_mut();
                        target.options = (target.options & 0x0F) | (v << 4);
                    },
                ),
            ));

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(header)
            .child(self.render_rgb_preview(cx))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .items_start()
                    .child(
                        div()
                            .w(px(332.0))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(color_card)
                            .child(presets_card),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(effect_card)
                            .child(adjust_card)
                            .child(self.render_custom_fx_card(cx)),
                    ),
            )
    }

    fn render_performance(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let polling_card = section_card("Polling rate").child(
            div().flex().flex_wrap().gap_2().children(POLLING_RATES_HZ.iter().enumerate().map(
                |(idx, hz)| {
                    let code = idx as u8;
                    let active = self.polling_code == code;
                    let hz_val = *hz;
                    let lat = RATE_LATENCY[idx];
                    div()
                        .id(("hz", idx))
                        .cursor_pointer()
                        .w(px(100.0))
                        .py_2()
                        .rounded(px(8.0))
                        .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
                        .hover(|s| {
                            s.bg(rgb(if active {
                                ACCENT_BG
                            } else {
                                BG_RAISED_HOVER
                            }))
                        })
                        .border_1()
                        .border_color(rgb(if active {
                            ACCENT_BORDER
                        } else {
                            BORDER_SUBTLE
                        }))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.polling_code = code;
                            let (vid, pid) = (app.vid, app.pid);
                            app.run_write(
                                format!("Polling {hz_val} Hz"),
                                move || write_polling(vid, pid, code),
                                cx,
                            );
                        }))
                        .child(
                            div()
                                .font_family(MONO_FONT)
                                .text_sm()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(format!("{hz_val} Hz")),
                        )
                        .child(
                            div()
                                .font_family(MONO_FONT)
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(lat),
                        )
                },
            )),
        );

        let debounce_card = section_card("Key debounce").child(labeled_row(
            "Delay",
            div().flex().gap_2().children([0u8, 2, 4, 8].into_iter().map(|ms| {
                let active = self.debounce_ms == ms;
                div()
                    .id(("deb", ms as usize))
                    .cursor_pointer()
                    .h(px(32.0))
                    .px_3()
                    .rounded(px(8.0))
                    .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
                    .hover(|s| {
                        s.bg(rgb(if active {
                            ACCENT_BG
                        } else {
                            BG_RAISED_HOVER
                        }))
                    })
                    .border_1()
                    .border_color(rgb(if active {
                        ACCENT_BORDER
                    } else {
                        BORDER_SUBTLE
                    }))
                    .flex()
                    .items_center()
                    .font_family(MONO_FONT)
                    .text_xs()
                    .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.debounce_ms = ms;
                        let (vid, pid) = (app.vid, app.pid);
                        app.run_write(
                            format!("Debounce {ms} ms"),
                            move || write_debounce(vid, pid, ms),
                            cx,
                        );
                    }))
                    .child(format!("{ms} ms"))
            })),
        ));

        let options_card = section_card("Keyboard options")
            .child(labeled_row(
                "OS layout",
                labeled_seg_u8(
                    "opt-os",
                    &[(0, "Windows"), (1, "macOS")],
                    self.options.os_mode,
                    cx,
                    |app, v| app.options.os_mode = v,
                ),
            ))
            .child(pill_toggle_row(
                "WASD / Arrow swap",
                "Swap WASD with arrow keys",
                self.options.wasd_swap != 0,
                "opt-wasd",
                cx.listener(|app, _, _, cx| {
                    app.options.wasd_swap ^= 1;
                    cx.notify();
                }),
            ))
            .child(pill_toggle_row(
                "Anti-mistouch filter",
                "Ignore brief accidental key presses",
                self.options.anti_mistouch != 0,
                "opt-mis",
                cx.listener(|app, _, _, cx| {
                    app.options.anti_mistouch ^= 1;
                    cx.notify();
                }),
            ))
            .child(pill_toggle_row(
                "Secondary Fn layer",
                "Enable alternate Fn key layer",
                self.options.fn_layer != 0,
                "opt-fn",
                cx.listener(|app, _, _, cx| {
                    app.options.fn_layer ^= 1;
                    cx.notify();
                }),
            ))
            .child(labeled_row(
                "RT stability",
                segmented_u8("rt-stab", 0..=5, self.options.rt_stability, cx, |app, v| {
                    app.options.rt_stability = v;
                }),
            ))
            .child(
                div().pt_2().flex().justify_end().child(primary_btn(
                    "apply-opt",
                    "Apply options",
                    cx.listener(|app, _, _, cx| {
                        let opts = app.options;
                        let (vid, pid) = (app.vid, app.pid);
                        app.run_write(
                            "Keyboard options".to_string(),
                            move || write_options(vid, pid, opts),
                            cx,
                        );
                    }),
                )),
            );

        let sleep_card = section_card("Wireless sleep")
            .child(labeled_row(
                "Bluetooth",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(sleep_quick_row(
                        "bt",
                        self.sleep_bt,
                        cx,
                        |app, v| app.sleep_bt = v,
                    ))
                    .child(chip_btn(
                        "bt-m",
                        "−",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.sleep_bt = app.sleep_bt.saturating_sub(1);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .w(px(36.0))
                            .flex()
                            .justify_center()
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(format!("{}m", self.sleep_bt)),
                    )
                    .child(chip_btn(
                        "bt-p",
                        "+",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.sleep_bt = app.sleep_bt.saturating_add(1);
                            cx.notify();
                        }),
                    )),
            ))
            .child(labeled_row(
                "2.4 GHz",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(sleep_quick_row(
                        "rf",
                        self.sleep_rf,
                        cx,
                        |app, v| app.sleep_rf = v,
                    ))
                    .child(chip_btn(
                        "rf-m",
                        "−",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.sleep_rf = app.sleep_rf.saturating_sub(1);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .w(px(36.0))
                            .flex()
                            .justify_center()
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(format!("{}m", self.sleep_rf)),
                    )
                    .child(chip_btn(
                        "rf-p",
                        "+",
                        false,
                        cx.listener(|app, _, _, cx| {
                            app.sleep_rf = app.sleep_rf.saturating_add(1);
                            cx.notify();
                        }),
                    )),
            ))
            .child(
                div().pt_2().flex().justify_end().child(primary_btn(
                    "apply-sleep",
                    "Apply sleep timers",
                    cx.listener(|app, _, _, cx| {
                        let (bt, rf) = (app.sleep_bt, app.sleep_rf);
                        let (vid, pid) = (app.vid, app.pid);
                        app.run_write(
                            format!("Sleep BT {bt}m / 2.4G {rf}m"),
                            move || write_sleep(vid, pid, bt, rf),
                            cx,
                        );
                    }),
                )),
            );

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("Performance"),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(polling_card)
                            .child(debounce_card)
                            .child(sleep_card),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(options_card),
                    ),
            )
    }

    fn render_profiles(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let profile_card = section_card("Onboard profile").child(
            div().flex().gap_2().children((0u8..4).map(|p| {
                let active = self.profile == p;
                div()
                    .id(("prof", p as usize))
                    .cursor_pointer()
                    .flex_1()
                    .h(px(36.0))
                    .rounded(px(8.0))
                    .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
                    .hover(|s| {
                        s.bg(rgb(if active {
                            ACCENT_BG
                        } else {
                            BG_RAISED_HOVER
                        }))
                    })
                    .border_1()
                    .border_color(rgb(if active {
                        ACCENT_BORDER
                    } else {
                        BORDER_SUBTLE
                    }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.profile = p;
                        app.mag = None;
                        let (vid, pid) = (app.vid, app.pid);
                        app.run_write(
                            format!("Profile {}", p + 1),
                            move || write_profile(vid, pid, p),
                            cx,
                        );
                    }))
                    .child(format!("Profile {}", p + 1))
            })),
        );

        let log_card = section_card("Activity").child(if self.log.is_empty() {
            div()
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
                .child("No activity yet")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.log.iter().take(10).map(|e| {
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .text_xs()
                        .child(
                            div()
                                .w(px(52.0))
                                .font_family(MONO_FONT)
                                .text_color(rgb(e.color))
                                .child(e.tag),
                        )
                        .child(div().text_color(rgb(TEXT_SECONDARY)).child(e.message.clone()))
                }))
                .into_any_element()
        });

        let presets_card = section_card("Saved presets")
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{} saved", self.presets.len())),
                    )
                    .child(primary_btn(
                        "save-preset",
                        "Save current",
                        cx.listener(|app, _, _, cx| app.save_current_preset(cx)),
                    )),
            )
            .child(if self.presets.is_empty() {
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child("Save lighting, polling, and options as a local preset")
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.presets.iter().enumerate().map(|(idx, p)| {
                        let pl = p.clone();
                        let del_name = p.name.clone();
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(rgb(BG_RAISED))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .size(px(8.0))
                                            .rounded_full()
                                            .bg(rgb(p.led.hex_rgb())),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(p.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .font_family(MONO_FONT)
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!(
                                                "{} · {} Hz",
                                                p.led.mode_name(),
                                                polling_rate_hz(p.polling_code).unwrap_or(0)
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(chip_btn(
                                        ("load", idx),
                                        "Load",
                                        false,
                                        cx.listener(move |app, _, _, cx| {
                                            app.led = pl.led;
                                            if let Some(s) = pl.sled {
                                                app.sled = s;
                                            }
                                            app.polling_code = pl.polling_code;
                                            app.profile = pl.profile;
                                            app.debounce_ms = pl.debounce_ms;
                                            app.options = pl.options;
                                            app.sleep_bt = pl.sleep_bt;
                                            app.sleep_rf = pl.sleep_rf;
                                            app.status_line = format!("Loaded {}", pl.name);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(chip_btn(
                                        ("del", idx),
                                        "Delete",
                                        false,
                                        cx.listener(move |app, _, _, cx| {
                                            let _ = delete_preset(&del_name);
                                            app.presets = list_presets();
                                            cx.notify();
                                        }),
                                    )),
                            )
                    }))
                    .into_any_element()
            });

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("Profiles"),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(profile_card)
                            .child(log_card),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(presets_card),
                    ),
            )
    }

    fn render_ai_settings_inline(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let key_ok = self.ai_cfg.active_key_present();
        let active_model = self.ai_cfg.active_model().to_string();

        div()
            .id("ai-settings-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Provider"),
                    )
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(rgb(if key_ok { OK_GREEN } else { ERR_RED }))
                            .child(if key_ok { "Key loaded" } else { "No API key" }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .p_1()
                            .rounded(px(8.0))
                            .bg(rgb(BG_BASE))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .child(zone_tab(
                                "ai-claude",
                                "Claude",
                                self.ai_cfg.provider == AiProvider::Claude,
                                cx.listener(|app, _, _, cx| {
                                    app.ai_cfg.provider = AiProvider::Claude;
                                    app.ai_models = app.ai_cfg.fallback_models();
                                    app.refresh_ai_models(cx);
                                }),
                            ))
                            .child(zone_tab(
                                "ai-nexorin",
                                "Nexorin",
                                self.ai_cfg.provider == AiProvider::Nexorin,
                                cx.listener(|app, _, _, cx| {
                                    app.ai_cfg.provider = AiProvider::Nexorin;
                                    app.ai_models = app.ai_cfg.fallback_models();
                                    app.refresh_ai_models(cx);
                                }),
                            )),
                    )
                    .child(chip_btn(
                        "ai-fetch-models",
                        if self.ai_fetching_models {
                            "Syncing"
                        } else {
                            "Refresh"
                        },
                        false,
                        cx.listener(|app, _, _, cx| app.refresh_ai_models(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Model"),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("{}", self.ai_models.len())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(self.ai_models.iter().enumerate().map(|(i, model)| {
                                let active = *model == active_model;
                                let m = model.clone();
                                div()
                                    .id(("ai-model", i))
                                    .cursor_pointer()
                                    .px_3()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(if active { ACCENT_BG } else { BG_CARD }))
                                    .hover(|s| {
                                        s.bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
                                    })
                                    .border_1()
                                    .border_color(rgb(if active {
                                        ACCENT_BORDER
                                    } else {
                                        BORDER_SUBTLE
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .font_family(MONO_FONT)
                                    .text_xs()
                                    .text_color(rgb(if active {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    }))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.ai_cfg.set_active_model(m.clone());
                                        cx.notify();
                                    }))
                                    .child(model.clone())
                                    .children(if active {
                                        vec![div().size(px(6.0)).rounded_full().bg(rgb(ACCENT))]
                                    } else {
                                        Vec::new()
                                    })
                            })),
                    ),
            )
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(chip_btn(
                                "ai-cfg",
                                "Open ai.conf",
                                false,
                                cx.listener(|app, _, _, cx| {
                                    match open_config_in_explorer() {
                                        Ok(p) => {
                                            app.ai_cfg = load_config();
                                            app.status_is_err = false;
                                            app.status_line = format!("Opened {}", p.display());
                                        }
                                        Err(e) => {
                                            app.status_is_err = true;
                                            app.status_line = e;
                                        }
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(chip_btn(
                                "ai-reload",
                                "Reload",
                                false,
                                cx.listener(|app, _, _, cx| {
                                    app.ai_cfg = load_config();
                                    app.refresh_ai_models(cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{}", config_path().display())),
                    ),
            )
    }

    fn render_ai_panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key_ok = self.ai_cfg.active_key_present();
        let active_model = self.ai_cfg.active_model().to_string();
        let is_focused = self.ai_focus.is_focused(window);
        let can_send = !self.ai_busy && !self.ai_input.trim().is_empty();

        // Build input display string with exact cursor position
        let input_display = if self.ai_input.is_empty() {
            if is_focused {
                "|".to_string()
            } else {
                "Describe a keyboard change".to_string()
            }
        } else if is_focused {
            let byte_idx = self.ai_cursor_byte_index();
            format!(
                "{}|{}",
                &self.ai_input[..byte_idx],
                &self.ai_input[byte_idx..]
            )
        } else {
            self.ai_input.clone()
        };

        div()
            .id("ai-docked-panel")
            .occlude()
            .track_focus(&self.ai_focus)
            .on_key_down(cx.listener(|app, ev: &KeyDownEvent, window, cx| {
                app.handle_ai_key_down(ev, window, cx);
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .w(px(360.0))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(BG_DEEP))
            .border_l_1()
            .border_color(rgb(BORDER_SUBTLE))
            .flex()
            .flex_col()
            // Panel header
            .child(
                div()
                    .h(px(48.0))
                    .px_4()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(if self.ai_settings_open {
                                        "Settings"
                                    } else {
                                        "Assistant"
                                    }),
                            )
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(px(11.0))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(active_model),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .children(if !self.ai_messages.is_empty() && !self.ai_settings_open {
                                vec![chip_btn(
                                    "ai-clear",
                                    "Clear",
                                    false,
                                    cx.listener(|app, _, _, cx| {
                                        app.ai_messages.clear();
                                        cx.notify();
                                    }),
                                )]
                            } else {
                                Vec::new()
                            })
                            .child(chip_btn(
                                "ai-settings-btn",
                                if self.ai_settings_open {
                                    "Back"
                                } else {
                                    "Config"
                                },
                                self.ai_settings_open,
                                cx.listener(|app, _, _, cx| {
                                    app.ai_settings_open = !app.ai_settings_open;
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .id("ai-close")
                                    .cursor_pointer()
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(BG_DEEP))
                                    .hover(|s| s.bg(rgb(BG_RAISED)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .text_color(rgb(TEXT_MUTED))
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.ai_open = false;
                                        app.ai_settings_open = false;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    ),
            )
            // Body: either inline settings OR chat transcript + composer
            .child(if self.ai_settings_open {
                self.render_ai_settings_inline(cx).into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("ai-chat-scroll")
                            .track_scroll(&self.ai_scroll)
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_4()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|app, _, window, cx| {
                                    app.ai_focus.focus(window);
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .flex_shrink_0()
                                    .children(if self.ai_messages.is_empty() {
                                        vec![
                                            div()
                                                .w_full()
                                                .flex_shrink_0()
                                                .py_6()
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .child("Keyboard command assistant"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .line_height(px(18.0))
                                                        .text_color(rgb(TEXT_MUTED))
                                                        .child(if key_ok {
                                                            "Ask about current settings or request changes to actuation, Rapid Trigger, lighting, polling, or sleep timers."
                                                        } else {
                                                            "No API key configured. Open Config above to edit ai.conf or switch provider."
                                                        }),
                                                )
                                                .into_any_element(),
                                        ]
                                    } else {
                                        self.ai_messages
                                            .iter()
                                            .map(|msg| match msg.role {
                                                ChatRole::User => div()
                                                    .w_full()
                                                    .flex_shrink_0()
                                                    .p_3()
                                                    .rounded(px(8.0))
                                                    .bg(rgb(BG_RAISED))
                                                    .border_1()
                                                    .border_color(rgb(BORDER_SUBTLE))
                                                    .text_xs()
                                                    .line_height(px(18.0))
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(msg.text.clone())
                                                    .into_any_element(),
                                                ChatRole::Assistant => div()
                                                    .w_full()
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .px_1()
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .text_xs()
                                                            .line_height(px(18.0))
                                                            .text_color(rgb(TEXT_SECONDARY))
                                                            .child(msg.text.clone()),
                                                    )
                                                    .children(if !msg.actions.is_empty() {
                                                        vec![
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .pt_1()
                                                                .children(msg.actions.iter().map(
                                                                    |act| {
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .gap_2()
                                                                            .px_2()
                                                                            .py_1()
                                                                            .rounded(px(6.0))
                                                                            .bg(rgb(BG_CARD))
                                                                            .border_1()
                                                                            .border_color(rgb(
                                                                                BORDER_SUBTLE,
                                                                            ))
                                                                            .child(
                                                                                div()
                                                                                    .size(px(5.0))
                                                                                    .rounded_full()
                                                                                    .bg(rgb(
                                                                                        OK_GREEN,
                                                                                    )),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .font_family(
                                                                                        MONO_FONT,
                                                                                    )
                                                                                    .text_size(px(
                                                                                        11.0,
                                                                                    ))
                                                                                    .text_color(
                                                                                        rgb(
                                                                                            TEXT_SECONDARY,
                                                                                        ),
                                                                                    )
                                                                                    .child(
                                                                                        act.clone(),
                                                                                    ),
                                                                            )
                                                                    },
                                                                )),
                                                        ]
                                                    } else {
                                                        Vec::new()
                                                    })
                                                    .into_any_element(),
                                            })
                                            .collect()
                                    })
                                    .children(if self.ai_busy {
                                        vec![
                                            div()
                                                .flex_shrink_0()
                                                .px_1()
                                                .text_xs()
                                                .text_color(rgb(TEXT_MUTED))
                                                .child("Working..."),
                                        ]
                                    } else {
                                        Vec::new()
                                    }),
                            ),
                    )
                    // Composer
                    .child(
                        div()
                            .p_4()
                            .flex_shrink_0()
                            .border_t_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .flex()
                            .items_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("ai-input-box")
                                    .cursor_text()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(px(36.0))
                                    .max_h(px(96.0))
                                    .overflow_y_scroll()
                                    .px_3()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(BG_CARD))
                                    .border_1()
                                    .border_color(rgb(if is_focused {
                                        ACCENT_BORDER
                                    } else {
                                        BORDER_STRONG
                                    }))
                                    .flex()
                                    .items_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|app, _, window, cx| {
                                            app.ai_focus.focus(window);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_xs()
                                            .line_height(px(18.0))
                                            .text_color(rgb(if self.ai_input.is_empty() {
                                                TEXT_MUTED
                                            } else {
                                                TEXT_PRIMARY
                                            }))
                                            .child(input_display),
                                    ),
                            )
                            .child(
                                div()
                                    .id("ai-send-btn")
                                    .cursor_pointer()
                                    .flex_shrink_0()
                                    .px_3()
                                    .h(px(36.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(if can_send { PRIMARY_BG } else { BG_RAISED }))
                                    .hover(|s| {
                                        s.bg(rgb(if can_send {
                                            PRIMARY_HOVER
                                        } else {
                                            BG_RAISED
                                        }))
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if can_send {
                                        PRIMARY_TEXT
                                    } else {
                                        TEXT_MUTED
                                    }))
                                    .on_click(cx.listener(|app, _, window, cx| {
                                        app.ai_focus.focus(window);
                                        let msg = app.ai_input.trim().to_string();
                                        if !msg.is_empty() && !app.ai_busy {
                                            app.ai_input.clear();
                                            app.ai_cursor = 0;
                                            app.send_ai_message(msg, cx);
                                        }
                                    }))
                                    .child(if self.ai_busy { "..." } else { "Send" }),
                            ),
                    )
                    .into_any_element()
            })
    }
}

impl Render for RustmakerApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            Tab::Actuation => self.render_actuation(cx).into_any_element(),
            Tab::Lighting => self.render_lighting(cx).into_any_element(),
            Tab::Performance => self.render_performance(cx).into_any_element(),
            Tab::Profiles => self.render_profiles(cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG_BASE))
            .text_color(rgb(TEXT_PRIMARY))
            // Root-level drag reset fixes stuck sliders and stuck key selection
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    if app.dragging_select || app.dragging_slider != DragSlider::None {
                        app.dragging_select = false;
                        app.dragging_slider = DragSlider::None;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    if app.dragging_select || app.dragging_slider != DragSlider::None {
                        app.dragging_select = false;
                        app.dragging_slider = DragSlider::None;
                        cx.notify();
                    }
                }),
            )
            .child(self.render_topbar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    // Main workspace column
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("main-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .px_6()
                                    .py_6()
                                    .child(
                                        div()
                                            .w_full()
                                            .max_w(px(1200.0))
                                            .mx_auto()
                                            .child(content),
                                    ),
                            )
                            .children(if self.tab == Tab::Actuation {
                                vec![self.render_actuation_bar(cx).into_any_element()]
                            } else {
                                Vec::new()
                            }),
                    )
                    // Docked Assistant panel (zero click-through, never obscures content)
                    .children(if self.ai_open {
                        vec![self.render_ai_panel(window, cx).into_any_element()]
                    } else {
                        Vec::new()
                    }),
            )
    }
}

fn clean_chat_text(raw: &str) -> String {
    raw.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            let no_hdr = trimmed.trim_start_matches('#').trim_start();
            if trimmed.starts_with('#') {
                no_hdr.replace("**", "")
            } else {
                line.replace("**", "")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn led_preset(mode: u8, speed: u8, brightness: u8, r: u8, g: u8, b: u8) -> LedParams {
    LedParams {
        mode,
        speed,
        brightness,
        options: 0x07,
        r,
        g,
        b,
    }
}

fn labeled_row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(div().text_sm().text_color(rgb(TEXT_PRIMARY)).child(label))
        .child(control)
}

fn zone_tab(
    id: &'static str,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(28.0))
        .px_3()
        .rounded(px(6.0))
        .bg(rgb(if active { BG_RAISED } else { BG_DEEP }))
        .flex()
        .items_center()
        .text_xs()
        .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_MUTED }))
        .on_click(on_click)
        .child(label)
}

fn section_card(title: &'static str) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .rounded(px(12.0))
        .bg(rgb(BG_CARD))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT_PRIMARY))
                .child(title),
        )
}

fn primary_btn(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(32.0))
        .px_4()
        .rounded(px(8.0))
        .bg(rgb(PRIMARY_BG))
        .hover(|s| s.bg(rgb(PRIMARY_HOVER)))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(PRIMARY_TEXT))
        .on_click(on_click)
        .child(label)
}

fn secondary_btn(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(32.0))
        .px_3()
        .rounded(px(8.0))
        .bg(rgb(BG_RAISED))
        .hover(|s| s.bg(rgb(BG_RAISED_HOVER)))
        .border_1()
        .border_color(rgb(BORDER_STRONG))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(rgb(TEXT_PRIMARY))
        .on_click(on_click)
        .child(label)
}

fn chip_btn(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(28.0))
        .px_2p5()
        .rounded(px(6.0))
        .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
        .hover(|s| {
            s.bg(rgb(if active {
                ACCENT_BG
            } else {
                BG_RAISED_HOVER
            }))
        })
        .border_1()
        .border_color(rgb(if active {
            ACCENT_BORDER
        } else {
            BORDER_SUBTLE
        }))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
        .on_click(on_click)
        .child(label)
}

fn pill_toggle_only(
    enabled: bool,
    id: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .w(px(36.0))
        .h(px(20.0))
        .p(px(2.0))
        .rounded_full()
        .bg(rgb(if enabled { ACCENT } else { BG_TRACK }))
        .flex()
        .items_center()
        .justify_end()
        .when(!enabled, |this| this.justify_start())
        .on_click(on_click)
        .child(div().size(px(16.0)).rounded_full().bg(rgb(if enabled {
            PRIMARY_TEXT
        } else {
            TEXT_PRIMARY
        })))
}

fn pill_toggle_row(
    label: &'static str,
    desc: &'static str,
    enabled: bool,
    id: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_sm().text_color(rgb(TEXT_PRIMARY)).child(label))
                .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child(desc)),
        )
        .child(pill_toggle_only(enabled, id, on_click))
}

fn rgb_slider_row(
    label: &'static str,
    value: u8,
    bar_color: u32,
    drag_kind: DragSlider,
    id_prefix: &'static str,
    cx: &mut Context<RustmakerApp>,
    setter: fn(&mut RustmakerApp, u8),
) -> impl IntoElement {
    let ratio = (value as f32 / 255.0).clamp(0.0, 1.0);

    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(44.0))
                .flex_shrink_0()
                .text_xs()
                .text_color(rgb(TEXT_SECONDARY))
                .child(label),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_w(px(100.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(rgb(BG_TRACK))
                        .overflow_hidden()
                        .child(div().h_full().w(relative(ratio)).bg(rgb(bar_color))),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .children(RGB_STOPS.iter().copied().enumerate().map(|(i, v)| {
                            div()
                                .id((id_prefix, i))
                                .cursor_pointer()
                                .flex_1()
                                .h_full()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |app, _, _, cx| {
                                        app.dragging_slider = drag_kind;
                                        setter(app, v as u8);
                                        cx.notify();
                                    }),
                                )
                                .on_mouse_move(cx.listener(move |app, _, _, cx| {
                                    if app.dragging_slider == drag_kind {
                                        setter(app, v as u8);
                                        cx.notify();
                                    }
                                }))
                        })),
                ),
        )
        .child(
            div()
                .w(px(32.0))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .font_family(MONO_FONT)
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
                .child(format!("{value}")),
        )
}

fn h_slider_row(
    label: &'static str,
    value_cmm: u16,
    min_cmm: u16,
    max_cmm: u16,
    stops: &'static [u16],
    drag_kind: DragSlider,
    id_prefix: &'static str,
    cx: &mut Context<RustmakerApp>,
    setter: fn(&mut RustmakerApp, u16),
) -> impl IntoElement {
    let ratio = ((value_cmm.saturating_sub(min_cmm)) as f32 / (max_cmm - min_cmm) as f32)
        .clamp(0.0, 1.0);

    div()
        .flex()
        .items_center()
        .gap_4()
        .child(
            div()
                .w(px(124.0))
                .flex_shrink_0()
                .text_sm()
                .text_color(rgb(TEXT_PRIMARY))
                .child(label),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_w(px(120.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(rgb(BG_TRACK))
                        .overflow_hidden()
                        .child(div().h_full().w(relative(ratio)).bg(rgb(ACCENT))),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .children(stops.iter().copied().enumerate().map(|(i, cmm)| {
                            div()
                                .id((id_prefix, i))
                                .cursor_pointer()
                                .flex_1()
                                .h_full()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |app, _, _, cx| {
                                        app.dragging_slider = drag_kind;
                                        setter(app, cmm);
                                        cx.notify();
                                    }),
                                )
                                .on_mouse_move(cx.listener(move |app, _, _, cx| {
                                    if app.dragging_slider == drag_kind {
                                        setter(app, cmm);
                                        cx.notify();
                                    }
                                }))
                        })),
                ),
        )
        .child(
            div()
                .w(px(64.0))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .font_family(MONO_FONT)
                .text_xs()
                .text_color(rgb(TEXT_SECONDARY))
                .child(format!("{:.2} mm", value_cmm as f32 / 100.0)),
        )
}

fn hue_slider_row(hue_deg: f32, cx: &mut Context<RustmakerApp>) -> impl IntoElement {
    let stops: usize = 24;
    let active_idx = ((hue_deg / 360.0) * stops as f32).floor() as usize % stops;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child("Hue"))
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child(format!("{:.0}°", hue_deg)),
                ),
        )
        .child(
            div()
                .h(px(12.0))
                .w_full()
                .rounded(px(4.0))
                .overflow_hidden()
                .border_1()
                .border_color(rgb(BORDER_SUBTLE))
                .flex()
                .children((0..stops).map(|i| {
                    let h = (i as f32 / stops as f32) * 360.0;
                    let (r, g, b) = hsv_to_rgb(h, 0.92, 1.0);
                    let hex = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
                    let selected = i == active_idx;
                    div()
                        .id(("hue-stop", i))
                        .cursor_pointer()
                        .flex_1()
                        .h_full()
                        .bg(rgb(hex))
                        .when(selected, |s| s.border_2().border_color(rgb(0xFFFFFF)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |app, _, _, cx| {
                                app.dragging_slider = DragSlider::Hue;
                                let t = app.active_led_mut();
                                t.r = r;
                                t.g = g;
                                t.b = b;
                                t.options = (t.options & 0xF0) | 0x07;
                                cx.notify();
                            }),
                        )
                        .on_mouse_move(cx.listener(move |app, _, _, cx| {
                            if app.dragging_slider == DragSlider::Hue {
                                let t = app.active_led_mut();
                                t.r = r;
                                t.g = g;
                                t.b = b;
                                t.options = (t.options & 0xF0) | 0x07;
                                cx.notify();
                            }
                        }))
                })),
        )
}

fn labeled_seg_u8(
    id_prefix: &'static str,
    items: &'static [(u8, &'static str)],
    current: u8,
    cx: &mut Context<RustmakerApp>,
    setter: fn(&mut RustmakerApp, u8),
) -> impl IntoElement {
    div().flex().gap_1().children(items.iter().copied().map(|(v, label)| {
        chip_btn(
            (id_prefix, v as usize),
            label,
            current == v,
            cx.listener(move |app, _, _, cx| {
                setter(app, v);
                cx.notify();
            }),
        )
    }))
}

fn segmented_u8(
    id_prefix: &'static str,
    range: std::ops::RangeInclusive<u8>,
    current: u8,
    cx: &mut Context<RustmakerApp>,
    setter: fn(&mut RustmakerApp, u8),
) -> impl IntoElement {
    div().flex().gap_1().children(range.map(|v| {
        let active = current == v;
        div()
            .id((id_prefix, v as usize))
            .cursor_pointer()
            .w(px(32.0))
            .h(px(28.0))
            .rounded(px(6.0))
            .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
            .hover(|s| {
                s.bg(rgb(if active {
                    ACCENT_BG
                } else {
                    BG_RAISED_HOVER
                }))
            })
            .border_1()
            .border_color(rgb(if active {
                ACCENT_BORDER
            } else {
                BORDER_SUBTLE
            }))
            .flex()
            .items_center()
            .justify_center()
            .font_family(MONO_FONT)
            .text_xs()
            .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
            .on_click(cx.listener(move |app, _, _, cx| {
                setter(app, v);
                cx.notify();
            }))
            .child(format!("{v}"))
    }))
}

fn sleep_quick_row(
    prefix: &'static str,
    current: u8,
    cx: &mut Context<RustmakerApp>,
    setter: fn(&mut RustmakerApp, u8),
) -> impl IntoElement {
    div()
        .flex()
        .gap_1()
        .children([5u8, 10, 30, 0].into_iter().map(|m| {
            let active = current == m;
            let label = if m == 0 {
                "Off".to_string()
            } else {
                format!("{m}m")
            };
            div()
                .id((prefix, m as usize))
                .cursor_pointer()
                .w(px(44.0))
                .h(px(28.0))
                .rounded(px(6.0))
                .bg(rgb(if active { ACCENT_BG } else { BG_RAISED }))
                .hover(|s| {
                    s.bg(rgb(if active {
                        ACCENT_BG
                    } else {
                        BG_RAISED_HOVER
                    }))
                })
                .border_1()
                .border_color(rgb(if active {
                    ACCENT_BORDER
                } else {
                    BORDER_SUBTLE
                }))
                .flex()
                .items_center()
                .justify_center()
                .font_family(MONO_FONT)
                .text_xs()
                .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                .on_click(cx.listener(move |app, _, _, cx| {
                    setter(app, m);
                    cx.notify();
                }))
                .child(label)
        }))
}

fn lerp_rgb_tuple(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 * (1.0 - t) + y as f32 * t).round().clamp(0.0, 255.0) as u8
    };
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn eval_palette(stops: &[(u8, u8, u8)], u: f32) -> (u8, u8, u8) {
    let n = stops.len();
    let pos = u.rem_euclid(1.0) * n as f32;
    let i = pos.floor() as usize % n;
    let j = (i + 1) % n;
    lerp_rgb_tuple(stops[i], stops[j], pos.fract())
}

fn eval_custom_fx(
    fx: CustomEffect,
    phase: f32,
    speed: u8,
    ca: (u8, u8, u8),
    cb: (u8, u8, u8),
) -> ((u8, u8, u8, u8), (u8, u8, u8, u8)) {
    let spd = match speed {
        0 => 0.45,
        1 => 0.9,
        2 => 1.8,
        _ => 3.2,
    };
    let t = phase * spd;

    match fx {
        CustomEffect::DualFade => {
            let m = lerp_rgb_tuple(ca, cb, (t * 1.4).sin() * 0.5 + 0.5);
            let s = lerp_rgb_tuple(ca, cb, (t * 1.4 - 0.9).sin() * 0.5 + 0.5);
            ((m.0, m.1, m.2, 4), (s.0, s.1, s.2, 4))
        }
        CustomEffect::SunsetCycle => {
            const STOPS: [(u8, u8, u8); 5] = [
                (232, 155, 76),
                (249, 115, 22),
                (244, 63, 94),
                (168, 85, 247),
                (56, 189, 248),
            ];
            let m = eval_palette(&STOPS, t * 0.22);
            let s = eval_palette(&STOPS, t * 0.22 + 0.14);
            ((m.0, m.1, m.2, 4), (s.0, s.1, s.2, 4))
        }
        CustomEffect::Campfire => {
            let f1 =
                ((t * 5.3).sin() * 0.5 + 0.5) * 0.5 + ((t * 11.7).sin() * 0.5 + 0.5) * 0.5;
            let f2 = ((t * 6.1 + 1.3).sin() * 0.5 + 0.5) * 0.5
                + ((t * 13.1).sin() * 0.5 + 0.5) * 0.5;
            let m = lerp_rgb_tuple((220, 62, 18), (255, 190, 72), f1);
            let s = lerp_rgb_tuple((160, 32, 12), (245, 118, 28), f2);
            let mb = if f1 > 0.35 { 4 } else { 3 };
            let sb = if f2 > 0.4 { 3 } else { 2 };
            ((m.0, m.1, m.2, mb), (s.0, s.1, s.2, sb))
        }
        CustomEffect::Heartbeat => {
            let cyc = (t * 0.85).rem_euclid(1.0);
            let pulse = if cyc < 0.12 {
                cyc / 0.12
            } else if cyc < 0.24 {
                1.0 - (cyc - 0.12) / 0.12
            } else if cyc < 0.34 {
                (cyc - 0.24) / 0.10 * 0.8
            } else if cyc < 0.50 {
                0.8 * (1.0 - (cyc - 0.34) / 0.16)
            } else {
                0.08
            };
            let br = (1.0 + pulse * 3.0).round().clamp(1.0, 4.0) as u8;
            let m = lerp_rgb_tuple((25, 12, 18), ca, pulse);
            let s = lerp_rgb_tuple((20, 10, 16), cb, pulse * 0.85);
            ((m.0, m.1, m.2, br), (s.0, s.1, s.2, br))
        }
        CustomEffect::Alternating => {
            let flip = ((t * 1.5).floor() as i32) % 2 == 0;
            let (m, s) = if flip { (ca, cb) } else { (cb, ca) };
            ((m.0, m.1, m.2, 4), (s.0, s.1, s.2, 4))
        }
        CustomEffect::Strobe => {
            let on = ((t * 3.2).floor() as i32) % 2 == 0;
            if on {
                ((ca.0, ca.1, ca.2, 4), (ca.0, ca.1, ca.2, 4))
            } else {
                ((cb.0, cb.1, cb.2, 1), (cb.0, cb.1, cb.2, 1))
            }
        }
        CustomEffect::AuroraDrift => {
            const STOPS: [(u8, u8, u8); 4] = [
                (45, 212, 191),
                (16, 185, 129),
                (59, 130, 246),
                (139, 92, 246),
            ];
            let m = eval_palette(&STOPS, t * 0.18);
            let s = eval_palette(&STOPS, t * 0.18 + 0.25);
            ((m.0, m.1, m.2, 3), (s.0, s.1, s.2, 4))
        }
        CustomEffect::Police => {
            let step = ((t * 3.0).floor() as i32) % 2 == 0;
            if step {
                ((239, 32, 32, 4), (30, 100, 255, 4))
            } else {
                ((30, 100, 255, 4), (239, 32, 32, 4))
            }
        }
    }
}

fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn rgb_to_hue(r: u8, g: u8, b: u8) -> f32 {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    if d < 1e-4 {
        return 0.0;
    }
    let h = if (max - rf).abs() < 1e-4 {
        ((gf - bf) / d).rem_euclid(6.0)
    } else if (max - gf).abs() < 1e-4 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (h * 60.0).rem_euclid(360.0)
}

fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let av = ((a >> shift) & 0xFF) as f32;
        let bv = ((b >> shift) & 0xFF) as f32;
        (av * t + bv * (1.0 - t)).round().clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn scale_rgb(r: u8, g: u8, b: u8, factor: f32) -> u32 {
    let f = factor.clamp(0.0, 1.0);
    let rr = (r as f32 * f).round().clamp(0.0, 255.0) as u32;
    let gg = (g as f32 * f).round().clamp(0.0, 255.0) as u32;
    let bb = (b as f32 * f).round().clamp(0.0, 255.0) as u32;
    (rr << 16) | (gg << 8) | bb
}

fn sample_led_rgb(
    p: LedParams,
    x: f32,
    y: f32,
    t: f32,
    ripple: Option<(f32, f32, f32)>,
) -> u32 {
    if p.mode == 0 || p.brightness == 0 {
        return 0x161618;
    }
    let bright = (p.brightness.min(4) as f32 / 4.0).clamp(0.18, 1.0);
    let speed_mul = 0.45 + p.speed.min(4) as f32 * 0.45;
    let tt = t * speed_mul;
    let dir_coord = match p.direction() {
        0 => x,
        1 => 1.0 - x,
        2 => y,
        _ => 1.0 - y,
    };

    let (br, bg, bb) = if p.dazzle() {
        hsv_to_rgb((dir_coord * 240.0 + tt * 90.0).rem_euclid(360.0), 0.9, 1.0)
    } else {
        (p.r, p.g, p.b)
    };

    let (r, g, b, intensity) = match p.mode {
        1 | 13 | 25 => (br, bg, bb, 1.0),
        2 => {
            let v = 0.15 + 0.85 * ((tt * 2.2).sin() * 0.5 + 0.5);
            (br, bg, bb, v)
        }
        3 => {
            let (nr, ng, nb) = hsv_to_rgb((tt * 70.0).rem_euclid(360.0), 0.92, 1.0);
            (nr, ng, nb, 0.95)
        }
        4 | 16 => {
            let (wr, wg, wb) =
                hsv_to_rgb((dir_coord * 360.0 - tt * 120.0).rem_euclid(360.0), 0.92, 1.0);
            (wr, wg, wb, 1.0)
        }
        5 => {
            let (ox, oy, age) = ripple
                .map(|(rx, ry, st)| (rx, ry, (t - st).max(0.0)))
                .unwrap_or((0.5, 0.5, (tt * 0.8).rem_euclid(1.8)));
            let dist = ((x - ox).powi(2) + (y - oy).powi(2)).sqrt();
            let ring = (1.0 - ((dist - age * 0.95).abs() * 6.5)).clamp(0.0, 1.0);
            (br, bg, bb, 0.12 + 0.88 * ring)
        }
        6 | 24 => {
            let seed = ((x * 13.7 + y * 7.3).sin() * 43758.5453).fract().abs();
            let spark = ((tt * 2.6 + seed * 6.28).sin()).max(0.0).powf(5.0);
            (br, bg, bb, 0.12 + 0.88 * spark)
        }
        7 | 23 => {
            let pos = (y + if (y * 5.0) as i32 % 2 == 0 { x } else { 1.0 - x }) / 5.0;
            let head = (tt * 0.35).rem_euclid(1.0);
            let diff = ((pos - head).rem_euclid(1.0)).min((head - pos).rem_euclid(1.0));
            let tail = (1.0 - diff * 5.0).clamp(0.0, 1.0);
            (br, bg, bb, 0.10 + 0.90 * tail)
        }
        8 | 19 => {
            let active = if let Some((ox, oy, st)) = ripple {
                let age = (t - st).max(0.0);
                let dist = ((x - ox).powi(2) + (y - oy).powi(2)).sqrt();
                (1.0 - dist * 5.5).clamp(0.0, 1.0) * (1.0 - age / 1.4).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let v = if p.mode == 8 {
                0.12 + 0.88 * active
            } else {
                1.0 - 0.88 * active
            };
            (br, bg, bb, v)
        }
        9 => {
            let d = (x - 0.5).abs() * 2.0;
            let v = ((d * 6.0 - tt * 4.5).sin() * 0.5 + 0.5).powf(2.0);
            (br, bg, bb, 0.15 + 0.85 * v)
        }
        10 => {
            let sy = 0.5 + 0.38 * (x * 6.283 + tt * 3.0).sin();
            let band = (1.0 - (y - sy).abs() * 3.8).clamp(0.0, 1.0);
            (br, bg, bb, 0.12 + 0.88 * band)
        }
        11 => {
            let dx = x - 0.5;
            let dy = y - 0.5;
            let ang = dy.atan2(dx).to_degrees();
            let (kr, kg, kb) = hsv_to_rgb((ang * 2.0 + tt * 100.0).rem_euclid(360.0), 0.9, 1.0);
            (kr, kg, kb, 0.95)
        }
        12 => {
            let band = ((dir_coord * 3.0 - tt * 2.5).sin() * 0.5 + 0.5).powf(2.5);
            (br, bg, bb, 0.14 + 0.86 * band)
        }
        14 => {
            let (_, oy, age) = ripple
                .map(|(rx, ry, st)| (rx, ry, (t - st).max(0.0)))
                .unwrap_or((0.5, 0.5, (tt * 0.9).rem_euclid(1.6)));
            let row_hit = (1.0 - (y - oy).abs() * 6.0).clamp(0.0, 1.0);
            let sweep = (1.0 - ((x - (age * 1.4).rem_euclid(1.2)).abs() * 4.5)).clamp(0.0, 1.0);
            (br, bg, bb, 0.10 + 0.90 * row_hit * sweep)
        }
        15 => {
            let dist = ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt();
            let (cr, cg, cb) =
                hsv_to_rgb((dist * 420.0 - tt * 130.0).rem_euclid(360.0), 0.92, 1.0);
            (cr, cg, cb, 1.0)
        }
        17 => {
            let col = ((x * 18.0).sin() * 43758.5).fract().abs();
            let drop = (y - (tt * 0.85 + col * 2.0).rem_euclid(1.2)).abs();
            let trail = (1.0 - drop * 3.2).clamp(0.0, 1.0);
            (br, bg, bb, 0.10 + 0.90 * trail)
        }
        18 => {
            let row_off = ((y * 9.0).sin() * 123.4).fract().abs();
            let head = (tt * 0.9 + row_off).rem_euclid(1.3);
            let trail = (1.0 - (head - dir_coord).max(0.0) * 3.2).clamp(0.0, 1.0)
                * if dir_coord <= head { 1.0 } else { 0.0 };
            (br, bg, bb, 0.10 + 0.90 * trail)
        }
        20 | 22 => {
            let bar = ((x * 14.0 + (tt * 4.2).sin() * 1.5).sin().abs() * 0.85 + 0.15)
                .clamp(0.1, 1.0);
            let lit = if (1.0 - y) <= bar { 1.0 } else { 0.10 };
            let (mr, mg, mb) =
                hsv_to_rgb(((1.0 - y) * 140.0 + tt * 40.0).rem_euclid(360.0), 0.9, 1.0);
            (mr, mg, mb, lit)
        }
        21 => {
            let (sr, sg, sb) =
                hsv_to_rgb((x * 180.0 + y * 90.0 + tt * 35.0).rem_euclid(360.0), 0.65, 0.95);
            (sr, sg, sb, 0.95)
        }
        _ => (br, bg, bb, 1.0),
    };

    mix_rgb(
        scale_rgb(r, g, b, intensity * bright),
        0x161618,
        (intensity * bright).clamp(0.0, 1.0),
    )
}

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(840.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.0), px(640.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("rustmaker".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(RustmakerApp::new),
        )
        .unwrap();
        cx.activate(true);
    });
}
