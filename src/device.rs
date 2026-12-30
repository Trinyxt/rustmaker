//! Shared HID device layer used by both the CLI and the GPUI interface.
//!
//! Only delegates to allowlisted fixed-size commands in `protocol.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering};
use std::thread;
use std::time::Duration;

use hidapi::{DeviceInfo, HidApi, HidDevice};

use crate::layout::KeyState;
use crate::protocol::{
    CONFIG_USAGE, DongleStatus, KbOptions, LedParams, MagSubCmd, ReadOnlyCmd, REPORT_ID,
    REPORT_LEN, VENDOR_USAGE_PAGE, build_get_magnetism, build_read_only_report, build_set_debounce,
    build_set_kb_option, build_set_led_report, build_set_magnetism_mode_per_key,
    build_set_magnetism_paged, build_set_magnetism_report, build_set_magnetism_snap_pair,
    build_set_magnetism_u16_per_key,
    build_set_profile, build_set_report_rate, build_set_sled_report, build_set_sleep_time,
    parse_dongle_status, parse_get_info, parse_kb_options, parse_key_depth_event, parse_led_params,
    parse_sled_params, parse_sleep_time,
};

pub const DEFAULT_VID: u16 = 0x3151;
pub const DEFAULT_PID: u16 = 0x5054;
pub const DONGLE_PID: u16 = 0x5038;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionKind {
    Wired,
    Dongle24G,
}

impl ConnectionKind {
    pub fn label(self) -> &'static str {
        match self {
            ConnectionKind::Wired => "WIRED",
            ConnectionKind::Dongle24G => "2.4G",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceModel {
    // Verified live
    He75V2,
    Dongle24G,
    // Unverified RongYuan (0x3151) HE boards expected to share 0xFFFF:0x0002
    He75,
    He68Lite,
    He65,
    He80,
    MonsGeekFun60,
    MonsGeekM1He,
    MonsGeekM3He,
    AkkoMod007He,
    AkkoTac75He,
    AttackSharkX68He,
    AttackSharkX60He,
    AjazzAk820,
    YunziiRt,
    // Epomaker x AULA (unverified RongYuan 0x3151 auto-detection)
    AulaF75,
    AulaF65,
    AulaF87,
    AulaF99,
    AulaF108,
    AulaHero68He,
    AulaWin60He,
    AulaWin68He,
    GenericRongYuan,
}

impl DeviceModel {
    pub fn label(self) -> &'static str {
        match self {
            DeviceModel::He75V2 => "HE75 V2",
            DeviceModel::Dongle24G => "2.4G Dongle",
            DeviceModel::He75 => "HE75 (unverified)",
            DeviceModel::He68Lite => "HE68 Lite",
            DeviceModel::He65 => "HE65 (unverified)",
            DeviceModel::He80 => "HE80 (unverified)",
            DeviceModel::MonsGeekFun60 => "FUN60 HE (unverified)",
            DeviceModel::MonsGeekM1He => "M1 HE (unverified)",
            DeviceModel::MonsGeekM3He => "M3 HE (unverified)",
            DeviceModel::AkkoMod007He => "MOD007 HE (unverified)",
            DeviceModel::AkkoTac75He => "TAC75 HE (unverified)",
            DeviceModel::AttackSharkX68He => "X68 HE (unverified)",
            DeviceModel::AttackSharkX60He => "X60 HE (unverified)",
            DeviceModel::AjazzAk820 => "AK820 (unverified)",
            DeviceModel::YunziiRt => "Yunzii RT (unverified)",
            DeviceModel::AulaF75 => "AULA F75 (unverified)",
            DeviceModel::AulaF65 => "AULA F65 (unverified)",
            DeviceModel::AulaF87 => "AULA F87 (unverified)",
            DeviceModel::AulaF99 => "AULA F99 (unverified)",
            DeviceModel::AulaF108 => "AULA F108 (unverified)",
            DeviceModel::AulaHero68He => "AULA HERO68 HE (unverified)",
            DeviceModel::AulaWin60He => "AULA WIN60 HE (unverified)",
            DeviceModel::AulaWin68He => "AULA WIN68 HE (unverified)",
            DeviceModel::GenericRongYuan => "RongYuan HE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedDevice {
    pub vid: u16,
    pub pid: u16,
    pub kind: ConnectionKind,
    pub model: DeviceModel,
    pub product: String,
}

pub fn classify_rongyuan_device(vid: u16, pid: u16, product: &str) -> (ConnectionKind, DeviceModel) {
    let lower = product.to_ascii_lowercase();
    if pid == DONGLE_PID || lower.contains("2.4g") || lower.contains("dongle") || lower.contains("receiver") {
        return (ConnectionKind::Dongle24G, DeviceModel::Dongle24G);
    }
    if (vid == DEFAULT_VID && pid == DEFAULT_PID) || lower.contains("he75 v2") || lower.contains("he75v2") {
        return (ConnectionKind::Wired, DeviceModel::He75V2);
    }
    if lower.contains("he75") {
        return (ConnectionKind::Wired, DeviceModel::He75);
    }
    if lower.contains("he68") {
        return (ConnectionKind::Wired, DeviceModel::He68Lite);
    }
    if lower.contains("he65") {
        return (ConnectionKind::Wired, DeviceModel::He65);
    }
    if lower.contains("he80") {
        return (ConnectionKind::Wired, DeviceModel::He80);
    }
    if lower.contains("fun60") || lower.contains("fun 60") {
        return (ConnectionKind::Wired, DeviceModel::MonsGeekFun60);
    }
    if lower.contains("m1w") || lower.contains("m1 he") || lower.contains("m1v5") || lower.contains("m1 v5") || lower.contains("mg75") {
        return (ConnectionKind::Wired, DeviceModel::MonsGeekM1He);
    }
    if lower.contains("m3w") || lower.contains("m3 he") || lower.contains("m3_he") {
        return (ConnectionKind::Wired, DeviceModel::MonsGeekM3He);
    }
    if lower.contains("mod007") || lower.contains("mod 007") {
        return (ConnectionKind::Wired, DeviceModel::AkkoMod007He);
    }
    if lower.contains("tac75") || lower.contains("tac 75") {
        return (ConnectionKind::Wired, DeviceModel::AkkoTac75He);
    }
    if lower.contains("x68") {
        return (ConnectionKind::Wired, DeviceModel::AttackSharkX68He);
    }
    if lower.contains("x60") {
        return (ConnectionKind::Wired, DeviceModel::AttackSharkX60He);
    }
    if lower.contains("ak820") {
        return (ConnectionKind::Wired, DeviceModel::AjazzAk820);
    }
    if lower.contains("rt80") || lower.contains("rt68") || lower.contains("rt75") {
        return (ConnectionKind::Wired, DeviceModel::YunziiRt);
    }
    if lower.contains("hero68") || lower.contains("hero 68") {
        return (ConnectionKind::Wired, DeviceModel::AulaHero68He);
    }
    if lower.contains("win60") || lower.contains("win 60") {
        return (ConnectionKind::Wired, DeviceModel::AulaWin60He);
    }
    if lower.contains("win68") || lower.contains("win 68") {
        return (ConnectionKind::Wired, DeviceModel::AulaWin68He);
    }
    if lower.contains("f75") {
        return (ConnectionKind::Wired, DeviceModel::AulaF75);
    }
    if lower.contains("f65") {
        return (ConnectionKind::Wired, DeviceModel::AulaF65);
    }
    if lower.contains("f87") {
        return (ConnectionKind::Wired, DeviceModel::AulaF87);
    }
    if lower.contains("f99") {
        return (ConnectionKind::Wired, DeviceModel::AulaF99);
    }
    if lower.contains("f108") {
        return (ConnectionKind::Wired, DeviceModel::AulaF108);
    }
    (ConnectionKind::Wired, DeviceModel::GenericRongYuan)
}

#[derive(Debug, Clone)]
pub struct KeyboardState {
    pub vid: u16,
    pub pid: u16,
    pub kind: ConnectionKind,
    pub model: DeviceModel,
    pub product: String,
    pub device_id: u16,
    pub fw_version: u16,
    pub polling_code: u8,
    pub profile: u8,
    pub debounce_ms: u8,
    pub led: LedParams,
    pub sled: Option<LedParams>,
    pub options: KbOptions,
    pub sleep_bt: Option<u8>,
    pub sleep_rf: Option<u8>,
    pub dongle: Option<DongleStatus>,
    pub available: Vec<DetectedDevice>,
}

#[derive(Debug, Clone)]
pub struct MagSnapshot {
    /// Multi-page flattened slots (pages 0..=2 -> 96 slots).
    pub press_u16: Vec<u16>,
    pub lift_u16: Vec<u16>,
    pub rt_press_u16: Vec<u16>,
    pub rt_lift_u16: Vec<u16>,
    pub bottom_dz_u16: Vec<u16>,
    pub top_dz_u16: Vec<u16>,
    pub key_modes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ConfigPreset {
    pub name: String,
    pub led: LedParams,
    pub sled: Option<LedParams>,
    pub polling_code: u8,
    pub profile: u8,
    pub debounce_ms: u8,
    pub options: KbOptions,
    pub sleep_bt: u8,
    pub sleep_rf: u8,
}

pub fn find_config_iface(
    api: &HidApi,
    vid: u16,
    pid: u16,
) -> Result<&DeviceInfo, Box<dyn std::error::Error>> {
    api.device_list()
        .find(|info| {
            info.vendor_id() == vid
                && info.product_id() == pid
                && info.usage_page() == VENDOR_USAGE_PAGE
                && info.usage() == CONFIG_USAGE
        })
        .ok_or_else(|| {
            format!(
                "No config interface for VID:{vid:04X} PID:{pid:04X} (0x{VENDOR_USAGE_PAGE:04X}:0x{CONFIG_USAGE:04X})."
            )
            .into()
        })
}

pub fn open_target(
    vid: u16,
    pid: u16,
) -> Result<(HidApi, HidDevice, String), Box<dyn std::error::Error>> {
    let api = HidApi::new()?;
    let info = find_config_iface(&api, vid, pid)?;
    let product = info
        .product_string()
        .unwrap_or("Epomaker_HE75 V2")
        .to_string();
    let device = info.open_device(&api)?;
    Ok((api, device, product))
}

/// Lists all connected RongYuan (`0x3151`) keyboards/dongles exposing the
/// config interface (`usage_page=0xFFFF, usage=0x0002`), wired keyboards first.
pub fn list_supported_devices() -> Result<Vec<DetectedDevice>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut devices = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != DEFAULT_VID
            || info.usage_page() != VENDOR_USAGE_PAGE
            || info.usage() != CONFIG_USAGE
        {
            continue;
        }
        let pid = info.product_id();
        if devices.iter().any(|d: &DetectedDevice| d.vid == DEFAULT_VID && d.pid == pid) {
            continue;
        }
        let product = info
            .product_string()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("RongYuan HE Keyboard")
            .to_string();
        let (kind, model) = classify_rongyuan_device(DEFAULT_VID, pid, &product);
        devices.push(DetectedDevice {
            vid: DEFAULT_VID,
            pid,
            kind,
            model,
            product,
        });
    }
    devices.sort_by_key(|d| match d.kind {
        ConnectionKind::Wired => 0u8,
        ConnectionKind::Dongle24G => 1u8,
    });
    Ok(devices)
}

/// Reads optional dongle battery/pairing status (strictly read-only `0xF7`).
pub fn try_read_dongle_status() -> Option<DongleStatus> {
    let (_api, device, _) = open_target(DEFAULT_VID, DONGLE_PID).ok()?;
    let tx = build_read_only_report(ReadOnlyCmd::GetDongleStatus, &[]);
    device.send_feature_report(&tx).ok()?;
    thread::sleep(Duration::from_millis(10));
    let mut rx = [0u8; 1 + REPORT_LEN];
    rx[0] = REPORT_ID;
    let _ = device.get_feature_report(&mut rx).ok()?;
    parse_dongle_status(&rx)
}

pub fn query_read_only(
    device: &HidDevice,
    cmd: ReadOnlyCmd,
    params: &[u8],
) -> Result<[u8; 1 + REPORT_LEN], Box<dyn std::error::Error>> {
    let tx = build_read_only_report(cmd, params);
    device.send_feature_report(&tx)?;

    let mut rx = [0u8; 1 + REPORT_LEN];
    for attempt in 0..8 {
        thread::sleep(Duration::from_millis(if attempt == 0 { 25 } else { 35 }));
        rx.fill(0);
        rx[0] = REPORT_ID;
        let _ = device.get_feature_report(&mut rx)?;
        if rx[1] == cmd.opcode() {
            return Ok(rx);
        }
    }
    Ok(rx)
}

/// Sends a command through the 2.4 GHz dongle using the RF-forward + cache protocol:
/// 1. `SET_FEATURE(cmd)` — dongle forwards over SPI/RF to keyboard
/// 2. Poll `GET_DONGLE_STATUS (0xF7)` until `has_response == 1`
/// 3. `SET_FEATURE(0xFC)` + `GET_FEATURE` — retrieves cached 64-byte keyboard reply
pub fn query_dongle_forwarded(
    device: &HidDevice,
    tx: &[u8; 1 + REPORT_LEN],
    expected_opcode: Option<u8>,
) -> Result<[u8; 1 + REPORT_LEN], Box<dyn std::error::Error>> {
    let f7 = build_read_only_report(ReadOnlyCmd::GetDongleStatus, &[]);
    let fc = build_read_only_report(ReadOnlyCmd::GetCachedResponse, &[]);
    let mut rx = [0u8; 1 + REPORT_LEN];

    for _round in 0..2 {
        device.send_feature_report(tx)?;

        // Wait for RF round-trip (~220 ms typical; poll up to ~700 ms).
        let mut ready = false;
        for _ in 0..28 {
            thread::sleep(Duration::from_millis(25));
            let _ = device.send_feature_report(&f7);
            thread::sleep(Duration::from_millis(5));
            rx.fill(0);
            rx[0] = REPORT_ID;
            if device.get_feature_report(&mut rx).is_ok() && rx[1] != 0 {
                ready = true;
                break;
            }
        }

        // Flush cached keyboard response via 0xFC even if F7 flag raced.
        device.send_feature_report(&fc)?;
        thread::sleep(Duration::from_millis(12));
        rx.fill(0);
        rx[0] = REPORT_ID;
        let _ = device.get_feature_report(&mut rx)?;

        match expected_opcode {
            Some(op) if rx[1] == op => return Ok(rx),
            None if ready || rx[1..].iter().any(|&b| b != 0) => return Ok(rx),
            Some(_) => continue,
            None => continue,
        }
    }
    Ok(rx)
}

pub fn query_for_kind(
    device: &HidDevice,
    kind: ConnectionKind,
    cmd: ReadOnlyCmd,
    params: &[u8],
) -> Result<[u8; 1 + REPORT_LEN], Box<dyn std::error::Error>> {
    match kind {
        ConnectionKind::Wired => query_read_only(device, cmd, params),
        ConnectionKind::Dongle24G => {
            let tx = build_read_only_report(cmd, params);
            query_dongle_forwarded(device, &tx, Some(cmd.opcode()))
        }
    }
}

pub fn query_raw_report(
    device: &HidDevice,
    tx: &[u8; 1 + REPORT_LEN],
) -> Result<[u8; 1 + REPORT_LEN], Box<dyn std::error::Error>> {
    device.send_feature_report(tx)?;
    thread::sleep(Duration::from_millis(35));
    let mut rx = [0u8; 1 + REPORT_LEN];
    rx[0] = REPORT_ID;
    let _ = device.get_feature_report(&mut rx)?;
    Ok(rx)
}

/// Lightweight read-only snapshot of currently attached transports + optional dongle RF status.
#[derive(Debug, Clone)]
pub struct ConnectionSnapshot {
    pub available: Vec<DetectedDevice>,
    pub dongle: Option<DongleStatus>,
}

/// Probes currently attached RongYuan HID devices and (if a dongle is attached)
/// its read-only `0xF7` status (battery / RF ready / paired).
pub fn probe_connections() -> Result<ConnectionSnapshot, String> {
    let available = list_supported_devices()?;
    let has_dongle = available.iter().any(|d| d.kind == ConnectionKind::Dongle24G);
    let dongle = if has_dongle {
        try_read_dongle_status()
    } else {
        None
    };
    Ok(ConnectionSnapshot { available, dongle })
}

fn order_candidates(
    available: &[DetectedDevice],
    preferred: Option<(u16, u16)>,
    dongle_rf_ready: Option<bool>,
) -> Vec<DetectedDevice> {
    let mut ordered = Vec::with_capacity(available.len());
    if let Some((pv, pp)) = preferred
        && let Some(pref) = available.iter().find(|d| d.vid == pv && d.pid == pp)
    {
        // If user was on 2.4G dongle, RF is down, and a Wired keyboard is now plugged in,
        // try Wired first so switching 2.4G -> USB never stalls waiting on a dead RF link.
        let skip_dead_dongle = pref.kind == ConnectionKind::Dongle24G
            && dongle_rf_ready == Some(false)
            && available.iter().any(|d| d.kind == ConnectionKind::Wired);
        if !skip_dead_dongle {
            ordered.push(pref.clone());
        }
    }
    for d in available {
        if !ordered.iter().any(|x| x.vid == d.vid && x.pid == d.pid) {
            ordered.push(d.clone());
        }
    }
    ordered
}

fn read_state_for_candidate(
    selected: &DetectedDevice,
    available: &[DetectedDevice],
    dongle: Option<DongleStatus>,
) -> Result<KeyboardState, String> {
    let (vid, pid, kind, model) = (selected.vid, selected.pid, selected.kind, selected.model);
    let (_api, device, product) = open_target(vid, pid).map_err(|e| e.to_string())?;

    let info_rx =
        query_for_kind(&device, kind, ReadOnlyCmd::GetInfo, &[]).map_err(|e| e.to_string())?;
    let (device_id, fw_version) = parse_get_info(&info_rx).unwrap_or((0, 0));

    let rate_rx = query_for_kind(&device, kind, ReadOnlyCmd::GetReportRate, &[])
        .map_err(|e| e.to_string())?;
    let prof_rx =
        query_for_kind(&device, kind, ReadOnlyCmd::GetProfile, &[]).map_err(|e| e.to_string())?;
    let deb_rx =
        query_for_kind(&device, kind, ReadOnlyCmd::GetDebounce, &[]).map_err(|e| e.to_string())?;

    let led_rx = query_for_kind(&device, kind, ReadOnlyCmd::GetLedParam, &[])
        .map_err(|e| e.to_string())?;
    let led = parse_led_params(&led_rx).ok_or_else(|| {
        format!(
            "Failed to parse LED params over {} (got opcode 0x{:02X})",
            kind.label(),
            led_rx[1]
        )
    })?;

    let sled = query_for_kind(&device, kind, ReadOnlyCmd::GetSledParam, &[])
        .ok()
        .and_then(|rx| parse_sled_params(&rx));

    let opt_rx = query_for_kind(&device, kind, ReadOnlyCmd::GetKbOption, &[])
        .map_err(|e| e.to_string())?;
    let options = parse_kb_options(&opt_rx).ok_or_else(|| {
        format!(
            "Failed to parse KB options over {} (got opcode 0x{:02X})",
            kind.label(),
            opt_rx[1]
        )
    })?;

    let (sleep_bt, sleep_rf) = query_for_kind(&device, kind, ReadOnlyCmd::GetSleepTime, &[])
        .ok()
        .and_then(|rx| parse_sleep_time(&rx))
        .filter(|&(bt, rf)| bt != 0 || rf != 0)
        .map(|(bt, rf)| (Some(bt), Some(rf)))
        .unwrap_or((None, None));

    Ok(KeyboardState {
        vid,
        pid,
        kind,
        model,
        product,
        device_id,
        fw_version,
        polling_code: rate_rx[3],
        profile: prof_rx[2],
        debounce_ms: deb_rx[2],
        led,
        sled,
        options,
        sleep_bt,
        sleep_rf,
        dongle,
        available: available.to_vec(),
    })
}

pub fn read_all_state_for(preferred: Option<(u16, u16)>) -> Result<KeyboardState, String> {
    let snap = probe_connections()?;
    if snap.available.is_empty() {
        return Err(
            "No supported Epomaker/RongYuan HE keyboard found (VID 3151, 0xFFFF:0x0002)."
                .to_string(),
        );
    }

    let rf_ready = snap.dongle.map(|d| d.rf_ready);
    let candidates = order_candidates(&snap.available, preferred, rf_ready);

    let mut last_err = String::new();
    for cand in &candidates {
        match read_state_for_candidate(cand, &snap.available, snap.dongle) {
            Ok(state) => return Ok(state),
            Err(err) => last_err = err,
        }
    }

    Err(last_err)
}

pub fn read_magnetism_snapshot(vid: u16, pid: u16, _profile: u8) -> Result<MagSnapshot, String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let kind = if pid == DONGLE_PID {
        ConnectionKind::Dongle24G
    } else {
        ConnectionKind::Wired
    };

    let read_u16_pages = |sub: MagSubCmd, pages: u8| -> Result<Vec<u16>, String> {
        let mut out = Vec::with_capacity(pages as usize * 32);
        for page in 0..pages {
            let tx = build_get_magnetism(sub, page);
            let rx = match kind {
                ConnectionKind::Wired => query_raw_report(&device, &tx),
                ConnectionKind::Dongle24G => query_dongle_forwarded(&device, &tx, None),
            }
            .map_err(|e| e.to_string())?;
            for c in rx[1..].chunks_exact(2) {
                out.push(u16::from_le_bytes([c[0], c[1]]));
            }
        }
        Ok(out)
    };

    let press_u16 = read_u16_pages(MagSubCmd::PressTravel, 3)?;
    let lift_u16 = read_u16_pages(MagSubCmd::LiftTravel, 3)?;
    let rt_press_u16 = read_u16_pages(MagSubCmd::RtPress, 3)?;
    let rt_lift_u16 = read_u16_pages(MagSubCmd::RtLift, 3)?;
    let bottom_dz_u16 = read_u16_pages(MagSubCmd::BottomDeadzone, 3).unwrap_or_default();
    let top_dz_u16 = read_u16_pages(MagSubCmd::TopDeadzone, 3).unwrap_or_default();

    let mut key_modes = Vec::with_capacity(128);
    for page in 0..2u8 {
        let tx_mode = build_get_magnetism(MagSubCmd::KeyMode, page);
        let rx_mode = match kind {
            ConnectionKind::Wired => query_raw_report(&device, &tx_mode),
            ConnectionKind::Dongle24G => query_dongle_forwarded(&device, &tx_mode, None),
        }
        .map_err(|e| e.to_string())?;
        key_modes.extend_from_slice(&rx_mode[1..]);
    }
    key_modes.truncate(96);

    Ok(MagSnapshot {
        press_u16,
        lift_u16,
        rt_press_u16,
        rt_lift_u16,
        bottom_dz_u16,
        top_dz_u16,
        key_modes,
    })
}

pub struct DepthMonitor {
    pub depth_cmm: Arc<AtomicU16>,
    pub key_index: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
}

impl DepthMonitor {
    pub fn start(vid: u16, pid: u16) -> Self {
        let depth_cmm = Arc::new(AtomicU16::new(0));
        let key_index = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));

        let d = Arc::clone(&depth_cmm);
        let k = Arc::clone(&key_index);
        let s = Arc::clone(&stop);

        thread::spawn(move || {
            let Ok(api) = HidApi::new() else {
                return;
            };
            // Enable 0x1B depth reporting on config interface (0xFFFF:0x0002).
            if let Ok(cfg_info) = find_config_iface(&api, vid, pid)
                && let Ok(cfg_dev) = cfg_info.open_device(&api)
            {
                let tx = build_set_magnetism_report(true);
                let _ = cfg_dev.send_feature_report(&tx);
            }

            // Read vendor input events (Report ID 0x05, event 0x1B) from 0xFFFF:0x0001.
            let input_info = api.device_list().find(|info| {
                info.vendor_id() == vid
                    && info.product_id() == pid
                    && info.usage_page() == VENDOR_USAGE_PAGE
                    && info.usage() == 0x0001
            });

            let Some(input_info) = input_info else {
                return;
            };
            let Ok(input_dev) = input_info.open_device(&api) else {
                return;
            };

            let mut buf = [0u8; 64];
            while !s.load(Ordering::Relaxed) {
                match input_dev.read_timeout(&mut buf, 25) {
                    Ok(n) if n >= 5 => {
                        if let Some((depth, idx)) = parse_key_depth_event(&buf[..n]) {
                            d.store(depth.min(400), Ordering::Relaxed);
                            k.store(idx, Ordering::Relaxed);
                        }
                    }
                    Ok(_) => {}
                    Err(_) => thread::sleep(Duration::from_millis(20)),
                }
            }
            d.store(0, Ordering::Relaxed);

            // Best-effort disable when stopping.
            if let Ok(cfg_info) = find_config_iface(&api, vid, pid)
                && let Ok(cfg_dev) = cfg_info.open_device(&api)
            {
                let tx = build_set_magnetism_report(false);
                let _ = cfg_dev.send_feature_report(&tx);
            }
        });

        Self {
            depth_cmm,
            key_index,
            stop,
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for DepthMonitor {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Writes Hall-Effect trigger settings using `SET_MULTI_MAGNETISM (0x65)`.
///
/// Uses fast 56-byte paged bulk writes (`flag=1`, ~18 packets total) when updating
/// more than 3 keys, or per-key writes (`flag=0`) for 1–3 keys.
pub fn write_magnetism_keys(
    vid: u16,
    pid: u16,
    all_keys: &[KeyState],
    selected: &[usize],
) -> Result<(), String> {
    if selected.is_empty() {
        return Ok(());
    }
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let is_dongle = pid == DONGLE_PID;
    let f7 = build_read_only_report(ReadOnlyCmd::GetDongleStatus, &[]);

    let send_pkt = |tx: &[u8; 1 + REPORT_LEN], is_commit: bool| -> Result<(), String> {
        device.send_feature_report(tx).map_err(|e| e.to_string())?;
        if is_dongle {
            let mut rx = [0u8; 1 + REPORT_LEN];
            thread::sleep(Duration::from_millis(if is_commit { 110 } else { 55 }));
            for _ in 0..8 {
                let _ = device.send_feature_report(&f7);
                thread::sleep(Duration::from_millis(20));
                rx.fill(0);
                rx[0] = REPORT_ID;
                if device.get_feature_report(&mut rx).is_ok() && rx[6] != 0 {
                    break;
                }
            }
            if is_commit {
                thread::sleep(Duration::from_millis(120));
            }
        } else {
            thread::sleep(Duration::from_millis(if is_commit { 120 } else { 15 }));
        }
        Ok(())
    };

    if selected.len() <= 3 {
        let total = selected.len();
        for (i, &idx) in selected.iter().enumerate() {
            let Ok(key_idx) = u8::try_from(idx) else {
                continue;
            };
            let Some(&ks) = all_keys.get(idx) else {
                continue;
            };
            let is_last = i + 1 == total;
            send_pkt(
                &build_set_magnetism_u16_per_key(MagSubCmd::PressTravel, key_idx, ks.press_cmm, false),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_u16_per_key(MagSubCmd::LiftTravel, key_idx, ks.lift_cmm, false),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_u16_per_key(MagSubCmd::RtPress, key_idx, ks.rt_press_cmm, false),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_u16_per_key(MagSubCmd::RtLift, key_idx, ks.rt_lift_cmm, false),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_u16_per_key(
                    MagSubCmd::BottomDeadzone,
                    key_idx,
                    ks.bottom_dz_cmm,
                    false,
                ),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_u16_per_key(
                    MagSubCmd::TopDeadzone,
                    key_idx,
                    ks.top_dz_cmm,
                    false,
                ),
                false,
            )?;
            send_pkt(
                &build_set_magnetism_mode_per_key(key_idx, ks.mode_byte(), is_last),
                is_last,
            )?;
        }
    } else {
        // Fast paged bulk write: 56 bytes per page (28 u16 keys or 56 u8 modes).
        let send_u16_table = |sub: MagSubCmd, vals: &[u16]| -> Result<(), String> {
            let bytes: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
            let pages = bytes.len().div_ceil(56);
            for (page, chunk) in bytes.chunks(56).enumerate() {
                let is_last = page + 1 == pages;
                let tx = build_set_magnetism_paged(sub, page as u8, is_last, chunk);
                send_pkt(&tx, is_last)?;
            }
            Ok(())
        };

        let press: Vec<u16> = all_keys.iter().map(|k| k.press_cmm).collect();
        let lift: Vec<u16> = all_keys.iter().map(|k| k.lift_cmm).collect();
        let rtp: Vec<u16> = all_keys.iter().map(|k| k.rt_press_cmm).collect();
        let rtl: Vec<u16> = all_keys.iter().map(|k| k.rt_lift_cmm).collect();
        let bdz: Vec<u16> = all_keys.iter().map(|k| k.bottom_dz_cmm).collect();
        let tdz: Vec<u16> = all_keys.iter().map(|k| k.top_dz_cmm).collect();
        let modes: Vec<u8> = all_keys.iter().map(|k| k.mode_byte()).collect();

        send_u16_table(MagSubCmd::PressTravel, &press)?;
        send_u16_table(MagSubCmd::LiftTravel, &lift)?;
        send_u16_table(MagSubCmd::RtPress, &rtp)?;
        send_u16_table(MagSubCmd::RtLift, &rtl)?;
        send_u16_table(MagSubCmd::BottomDeadzone, &bdz)?;
        send_u16_table(MagSubCmd::TopDeadzone, &tdz)?;

        let mode_pages = modes.len().div_ceil(56);
        for (page, chunk) in modes.chunks(56).enumerate() {
            let is_last = page + 1 == mode_pages;
            let tx = build_set_magnetism_paged(MagSubCmd::KeyMode, page as u8, is_last, chunk);
            send_pkt(&tx, is_last)?;
        }
    }

    // Firmware needs ~250 ms settle after final commit before GET_MULTI_MAGNETISM reads cleanly.
    thread::sleep(Duration::from_millis(250));
    Ok(())
}

/// Writes Hall-Effect trigger settings using **explicit firmware matrix indices**
/// (`(fw_idx, KeyState)`), so HE75 V2 column-major keys update the exact right switch.
pub fn write_magnetism_keys_mapped(
    vid: u16,
    pid: u16,
    entries: &[(u8, KeyState)],
) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    if entries.len() <= 3 {
        let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
        let is_dongle = pid == DONGLE_PID;
        let total = entries.len();
        for (i, &(key_idx, ks)) in entries.iter().enumerate() {
            let is_last = i + 1 == total;
            let delay = if is_dongle { 55 } else { 15 };
            let send = |tx: &[u8; 1 + REPORT_LEN], last: bool| -> Result<(), String> {
                device.send_feature_report(tx).map_err(|e| e.to_string())?;
                thread::sleep(Duration::from_millis(if last {
                    if is_dongle { 220 } else { 120 }
                } else {
                    delay
                }));
                Ok(())
            };
            send(&build_set_magnetism_u16_per_key(MagSubCmd::PressTravel, key_idx, ks.press_cmm, false), false)?;
            send(&build_set_magnetism_u16_per_key(MagSubCmd::LiftTravel, key_idx, ks.lift_cmm, false), false)?;
            send(&build_set_magnetism_u16_per_key(MagSubCmd::RtPress, key_idx, ks.rt_press_cmm, false), false)?;
            send(&build_set_magnetism_u16_per_key(MagSubCmd::RtLift, key_idx, ks.rt_lift_cmm, false), false)?;
            send(&build_set_magnetism_u16_per_key(MagSubCmd::BottomDeadzone, key_idx, ks.bottom_dz_cmm, false), false)?;
            send(&build_set_magnetism_u16_per_key(MagSubCmd::TopDeadzone, key_idx, ks.top_dz_cmm, false), false)?;
            send(&build_set_magnetism_mode_per_key(key_idx, ks.mode_byte(), is_last), is_last)?;
        }
        thread::sleep(Duration::from_millis(200));
        return Ok(());
    }

    // For bulk writes, scatter into a 96-slot firmware table so every index matches hardware.
    let snap = read_magnetism_snapshot(vid, pid, 0)?;
    let mut table = vec![KeyState::default(); 96];
    for (i, slot) in table.iter_mut().enumerate() {
        let p = snap.press_u16.get(i).copied().unwrap_or(161);
        let m = snap.key_modes.get(i).copied().unwrap_or(0x80);
        *slot = KeyState {
            press_cmm: if p > 0 { p } else { 161 },
            lift_cmm: snap.lift_u16.get(i).copied().filter(|&v| v > 0).unwrap_or(161),
            rt_press_cmm: snap.rt_press_u16.get(i).copied().filter(|&v| v > 0).unwrap_or(40),
            rt_lift_cmm: snap.rt_lift_u16.get(i).copied().filter(|&v| v > 0).unwrap_or(40),
            bottom_dz_cmm: snap.bottom_dz_u16.get(i).copied().unwrap_or(0),
            top_dz_cmm: snap.top_dz_u16.get(i).copied().unwrap_or(0),
            base_mode: m & 0x7F,
            rt_enabled: (m & 0x80) != 0,
        };
    }
    let mut selected = Vec::with_capacity(entries.len());
    for &(fw_idx, ks) in entries {
        if let Some(slot) = table.get_mut(fw_idx as usize) {
            *slot = ks;
            selected.push(fw_idx as usize);
        }
    }
    write_magnetism_keys(vid, pid, &table, &selected)
}

/// Writes the official 4-packet Snap Key (SOCD) pair binding from `hub.epomaker.com`:
/// 1. `0x65/0x07` `k1 -> mode1`
/// 2. `0x65/0x07` `k2 -> mode2`
/// 3. `0x65/0x09` `k1 -> pair1` (`k2` when enabled, `0` when cleared)
/// 4. `0x65/0x09` `k2 -> pair2` (`k1` when enabled, `0` when cleared, `commit=1`)
pub fn write_snap_pair(
    vid: u16,
    pid: u16,
    k1: u8,
    mode1: u8,
    k2: u8,
    mode2: u8,
    enabled: bool,
) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let is_dongle = pid == DONGLE_PID;
    let step_ms = if is_dongle { 90 } else { 25 };
    let final_ms = if is_dongle { 260 } else { 150 };
    let (p1, p2) = if enabled { (k2, k1) } else { (0, 0) };
    let frames = [
        build_set_magnetism_mode_per_key(k1, mode1, false),
        build_set_magnetism_mode_per_key(k2, mode2, false),
        build_set_magnetism_snap_pair(k1, p1, false),
        build_set_magnetism_snap_pair(k2, p2, true),
    ];
    for (i, tx) in frames.iter().enumerate() {
        device.send_feature_report(tx).map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_millis(if i + 1 == frames.len() {
            final_ms
        } else {
            step_ms
        }));
    }
    Ok(())
}

/// Writes ONLY per-key `KEY_MODE` (`0x65`, `sub=0x07`) bytes for the given `(fw_key_index, mode_byte)` pairs.
/// Leaves actuation, RT, and dead-zone tables untouched.
pub fn write_key_modes_fw(
    vid: u16,
    pid: u16,
    updates: &[(u8, u8)],
) -> Result<(), String> {
    if updates.is_empty() {
        return Ok(());
    }
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let is_dongle = pid == DONGLE_PID;
    let total = updates.len();
    for (i, &(fw_idx, mode_byte)) in updates.iter().enumerate() {
        let is_last = i + 1 == total;
        let tx = build_set_magnetism_mode_per_key(fw_idx, mode_byte, is_last);
        device.send_feature_report(&tx).map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_millis(if is_dongle {
            if is_last { 220 } else { 80 }
        } else if is_last {
            150
        } else {
            20
        }));
    }
    Ok(())
}

pub fn write_led(vid: u16, pid: u16, led: LedParams) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_led_report(led);
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(if pid == DONGLE_PID { 140 } else { 25 }));
    Ok(())
}

pub fn write_sled(vid: u16, pid: u16, sled: LedParams) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_sled_report(sled);
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(if pid == DONGLE_PID { 140 } else { 25 }));
    Ok(())
}

pub fn write_both_leds(vid: u16, pid: u16, led: LedParams, sled: LedParams) -> Result<(), String> {
    write_led(vid, pid, led)?;
    write_sled(vid, pid, sled)?;
    Ok(())
}

pub fn write_polling(vid: u16, pid: u16, code: u8) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_report_rate(code).map_err(str::to_string)?;
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

pub fn write_profile(vid: u16, pid: u16, profile: u8) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_profile(profile).map_err(str::to_string)?;
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

pub fn write_debounce(vid: u16, pid: u16, ms: u8) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_debounce(ms).map_err(str::to_string)?;
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

pub fn write_options(vid: u16, pid: u16, opts: KbOptions) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_kb_option(opts);
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

pub fn write_sleep(vid: u16, pid: u16, bt_min: u8, rf_min: u8) -> Result<(), String> {
    let (_api, device, _) = open_target(vid, pid).map_err(|e| e.to_string())?;
    let tx = build_set_sleep_time(bt_min, rf_min);
    device.send_feature_report(&tx).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

pub fn presets_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("rustmaker").join("presets")
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

pub fn save_preset(preset: &ConfigPreset) -> Result<PathBuf, String> {
    let dir = presets_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.rmpreset", sanitize_name(&preset.name)));
    let mut body = format!(
        "name={}\nled_mode={}\nled_speed={}\nled_brightness={}\nled_options={}\nled_r={}\nled_g={}\nled_b={}\npolling_code={}\nprofile={}\ndebounce_ms={}\nopt_os={}\nopt_fn={}\nopt_mistouch={}\nopt_rt_stab={}\nopt_wasd={}\nsleep_bt={}\nsleep_rf={}\n",
        preset.name,
        preset.led.mode,
        preset.led.speed,
        preset.led.brightness,
        preset.led.options,
        preset.led.r,
        preset.led.g,
        preset.led.b,
        preset.polling_code,
        preset.profile,
        preset.debounce_ms,
        preset.options.os_mode,
        preset.options.fn_layer,
        preset.options.anti_mistouch,
        preset.options.rt_stability,
        preset.options.wasd_swap,
        preset.sleep_bt,
        preset.sleep_rf
    );
    if let Some(s) = preset.sled {
        body.push_str(&format!(
            "sled_mode={}\nsled_speed={}\nsled_brightness={}\nsled_options={}\nsled_r={}\nsled_g={}\nsled_b={}\n",
            s.mode, s.speed, s.brightness, s.options, s.r, s.g, s.b
        ));
    }
    fs::write(&file, body).map_err(|e| e.to_string())?;
    Ok(file)
}

pub fn list_presets() -> Vec<ConfigPreset> {
    let dir = presets_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rmpreset") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path)
            && let Some(p) = parse_preset(&text)
        {
            out.push(p);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn delete_preset(name: &str) -> Result<(), String> {
    let file = presets_dir().join(format!("{}.rmpreset", sanitize_name(name)));
    if file.exists() {
        fs::remove_file(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn parse_preset(text: &str) -> Option<ConfigPreset> {
    let get_str = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(str::to_string)
    };
    let get_u8 = |k: &str, default: u8| {
        get_str(k)
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(default)
    };

    Some(ConfigPreset {
        name: get_str("name")?,
        led: LedParams {
            mode: get_u8("led_mode", 1),
            speed: get_u8("led_speed", 2),
            brightness: get_u8("led_brightness", 2),
            options: get_u8("led_options", 0x07),
            r: get_u8("led_r", 255),
            g: get_u8("led_g", 92),
            b: get_u8("led_b", 53),
        },
        sled: get_str("sled_mode").map(|_| LedParams {
            mode: get_u8("sled_mode", 1),
            speed: get_u8("sled_speed", 2),
            brightness: get_u8("sled_brightness", 3),
            options: get_u8("sled_options", 0x07),
            r: get_u8("sled_r", 232),
            g: get_u8("sled_g", 155),
            b: get_u8("sled_b", 76),
        }),
        polling_code: get_u8("polling_code", 0),
        profile: get_u8("profile", 0),
        debounce_ms: get_u8("debounce_ms", 0),
        options: KbOptions {
            os_mode: get_u8("opt_os", 0),
            fn_layer: get_u8("opt_fn", 0),
            anti_mistouch: get_u8("opt_mistouch", 0),
            rt_stability: get_u8("opt_rt_stab", 0),
            wasd_swap: get_u8("opt_wasd", 0),
        },
        sleep_bt: get_u8("sleep_bt", 5),
        sleep_rf: get_u8("sleep_rf", 5),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_he68_lite_he75_v2_and_dongle() {
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5054, "Epomaker_HE75 V2"),
            (ConnectionKind::Wired, DeviceModel::He75V2)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5040, "Epomaker HE68 Lite"),
            (ConnectionKind::Wired, DeviceModel::He68Lite)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5038, "2.4G Wireless Keyboard"),
            (ConnectionKind::Dongle24G, DeviceModel::Dongle24G)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5099, "Custom Keyboard"),
            (ConnectionKind::Wired, DeviceModel::GenericRongYuan)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5020, "MonsGeek FUN60 Pro"),
            (ConnectionKind::Wired, DeviceModel::MonsGeekFun60)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5021, "Akko MOD007 HE"),
            (ConnectionKind::Wired, DeviceModel::AkkoMod007He)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5022, "Attack Shark X68 HE"),
            (ConnectionKind::Wired, DeviceModel::AttackSharkX68He)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5023, "Epomaker HE80"),
            (ConnectionKind::Wired, DeviceModel::He80)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5030, "EPOMAKER x AULA F75"),
            (ConnectionKind::Wired, DeviceModel::AulaF75)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5031, "AULA F65 Pro"),
            (ConnectionKind::Wired, DeviceModel::AulaF65)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5032, "AULA HERO68 HE"),
            (ConnectionKind::Wired, DeviceModel::AulaHero68He)
        );
        assert_eq!(
            classify_rongyuan_device(0x3151, 0x5033, "AULA WIN60 HE"),
            (ConnectionKind::Wired, DeviceModel::AulaWin60He)
        );
    }

    #[test]
    fn prefers_wired_over_inactive_dongle_when_switching_to_usb() {
        let wired = DetectedDevice {
            vid: DEFAULT_VID,
            pid: DEFAULT_PID,
            kind: ConnectionKind::Wired,
            model: DeviceModel::He75V2,
            product: "Epomaker_HE75 V2".to_string(),
        };
        let dongle = DetectedDevice {
            vid: DEFAULT_VID,
            pid: DONGLE_PID,
            kind: ConnectionKind::Dongle24G,
            model: DeviceModel::Dongle24G,
            product: "2.4G Dongle".to_string(),
        };
        let avail = vec![wired.clone(), dongle.clone()];

        // Previously on 2.4G, RF went down because board switched to USB -> Wired first
        let ordered = order_candidates(&avail, Some((DEFAULT_VID, DONGLE_PID)), Some(false));
        assert_eq!(ordered[0].kind, ConnectionKind::Wired);
        assert_eq!(ordered[1].kind, ConnectionKind::Dongle24G);

        // Previously on 2.4G and RF is still active -> respect user's preferred 2.4G first, Wired fallback
        let ordered_active = order_candidates(&avail, Some((DEFAULT_VID, DONGLE_PID)), Some(true));
        assert_eq!(ordered_active[0].kind, ConnectionKind::Dongle24G);
        assert_eq!(ordered_active[1].kind, ConnectionKind::Wired);
    }
}
