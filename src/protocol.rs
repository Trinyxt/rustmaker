//! Safe, allowlisted framing for RongYuan (`0x3151`) 64-byte HID feature reports.
//!
//! Only fixed-size configuration commands are implemented. Firmware update,
//! bootloader, pairing, memory peek/poke, factory reset, and unbounded chunked
//! write commands (`SET_KEYMATRIX`/`SET_MACRO`/`SET_FN`) are intentionally excluded.

pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0x00;
pub const VENDOR_USAGE_PAGE: u16 = 0xFFFF;
pub const CONFIG_USAGE: u16 = 0x0002;

/// Polling rates supported by RongYuan HE keyboards (index 0..=6).
pub const POLLING_RATES_HZ: [u16; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];

/// Built-in LED effect modes (0..=25) with friendly category tags.
pub const LED_MODES: &[(u8, &str, &str)] = &[
    (0, "off", "Static"),
    (1, "constant", "Static"),
    (13, "user-picture", "Static"),
    (25, "per-key-color", "Static"),
    (2, "breathing", "Dynamic"),
    (3, "neon", "Dynamic"),
    (4, "wave", "Dynamic"),
    (6, "raindrop", "Dynamic"),
    (7, "snake", "Dynamic"),
    (9, "converge", "Dynamic"),
    (10, "sine-wave", "Dynamic"),
    (11, "kaleidoscope", "Dynamic"),
    (12, "line-wave", "Dynamic"),
    (15, "circle-wave", "Dynamic"),
    (16, "rainbow", "Dynamic"),
    (17, "rain-down", "Dynamic"),
    (18, "meteor", "Dynamic"),
    (23, "train", "Dynamic"),
    (24, "fireworks", "Dynamic"),
    (5, "ripple", "Reactive"),
    (8, "reactive", "Reactive"),
    (14, "laser", "Reactive"),
    (19, "reactive-off", "Reactive"),
    (20, "music-patterns", "Ambient"),
    (21, "screen-sync", "Ambient"),
    (22, "music-bars", "Ambient"),
];

pub const LED_CATEGORIES: &[&str] = &["Static", "Dynamic", "Reactive", "Ambient"];

/// Strictly allowlisted read-only opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ReadOnlyCmd {
    GetReportRate = 0x83,
    GetProfile = 0x84,
    GetDebounce = 0x86,
    GetLedParam = 0x87,
    GetSledParam = 0x88,
    GetKbOption = 0x89,
    GetInfo = 0x8F,
    GetSleepTime = 0x91,
    GetMultiMagnetism = 0xE5,
    GetDongleStatus = 0xF7,
    GetCachedResponse = 0xFC,
}

impl ReadOnlyCmd {
    pub const STANDARD_STATUS: [ReadOnlyCmd; 7] = [
        ReadOnlyCmd::GetInfo,
        ReadOnlyCmd::GetReportRate,
        ReadOnlyCmd::GetProfile,
        ReadOnlyCmd::GetDebounce,
        ReadOnlyCmd::GetLedParam,
        ReadOnlyCmd::GetKbOption,
        ReadOnlyCmd::GetSleepTime,
    ];

    pub fn opcode(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            ReadOnlyCmd::GetReportRate => "GET_REPORTRATE (0x83)",
            ReadOnlyCmd::GetProfile => "GET_PROFILE (0x84)",
            ReadOnlyCmd::GetDebounce => "GET_DEBOUNCE (0x86)",
            ReadOnlyCmd::GetLedParam => "GET_LEDPARAM (0x87)",
            ReadOnlyCmd::GetSledParam => "GET_SLEDPARAM (0x88)",
            ReadOnlyCmd::GetKbOption => "GET_KBOPTION (0x89)",
            ReadOnlyCmd::GetInfo => "GET_INFO (0x8F)",
            ReadOnlyCmd::GetSleepTime => "GET_SLEEPTIME (0x91)",
            ReadOnlyCmd::GetMultiMagnetism => "GET_MULTI_MAGNETISM (0xE5)",
            ReadOnlyCmd::GetDongleStatus => "GET_DONGLE_STATUS (0xF7)",
            ReadOnlyCmd::GetCachedResponse => "GET_CACHED_RESPONSE (0xFC)",
        }
    }
}

/// Strictly allowlisted configuration SET opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ConfigWriteCmd {
    SetReportRate = 0x03,
    SetProfile = 0x04,
    SetDebounce = 0x06,
    SetLedParam = 0x07,
    SetSledParam = 0x08,
    SetKbOption = 0x09,
    SetSleepTime = 0x11,
    SetMagnetismReport = 0x1B,
    SetMultiMagnetism = 0x65,
}

impl ConfigWriteCmd {
    pub fn opcode(self) -> u8 {
        self as u8
    }
}

/// Magnetism sub-commands for `GET_MULTI_MAGNETISM (0xE5)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MagSubCmd {
    PressTravel = 0x00,
    LiftTravel = 0x01,
    RtPress = 0x02,
    RtLift = 0x03,
    BottomDeadzone = 0x06,
    KeyMode = 0x07,
    SnapPair = 0x09,
    TopDeadzone = 0xFB,
}

impl MagSubCmd {
    pub fn name(self) -> &'static str {
        match self {
            MagSubCmd::PressTravel => "press_travel",
            MagSubCmd::LiftTravel => "lift_travel",
            MagSubCmd::RtPress => "rt_press",
            MagSubCmd::RtLift => "rt_lift",
            MagSubCmd::BottomDeadzone => "bottom_deadzone",
            MagSubCmd::KeyMode => "key_mode",
            MagSubCmd::SnapPair => "snap_pair",
            MagSubCmd::TopDeadzone => "top_deadzone",
        }
    }

    pub fn is_u16(self) -> bool {
        matches!(
            self,
            MagSubCmd::PressTravel
                | MagSubCmd::LiftTravel
                | MagSubCmd::RtPress
                | MagSubCmd::RtLift
                | MagSubCmd::BottomDeadzone
                | MagSubCmd::TopDeadzone
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedParams {
    pub mode: u8,
    /// Actual speed `0..=4` (wire byte is inverted: `4 - speed`).
    pub speed: u8,
    /// Brightness `0..=4`.
    pub brightness: u8,
    /// Options byte: high nibble = direction/style, low nibble = 7 (solid) / 8 (dazzle) / 4 (solid base).
    pub options: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl LedParams {
    pub fn mode_name(&self) -> &'static str {
        led_mode_name(self.mode)
    }

    pub fn dazzle(&self) -> bool {
        (self.options & 0x0F) == 8
    }

    pub fn direction(&self) -> u8 {
        self.options >> 4
    }

    pub fn hex_rgb(&self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KbOptions {
    pub os_mode: u8,
    pub fn_layer: u8,
    pub anti_mistouch: u8,
    pub rt_stability: u8,
    pub wasd_swap: u8,
}

/// Decoded 9-byte response from `GET_DONGLE_STATUS (0xF7)` (2.4 GHz dongle only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DongleStatus {
    pub has_response: bool,
    pub battery_pct: u8,
    pub charging: bool,
    pub rf_ready: bool,
    pub pairing_mode: bool,
    pub paired: bool,
}

pub fn led_mode_name(mode: u8) -> &'static str {
    LED_MODES
        .iter()
        .find(|(id, _, _)| *id == mode)
        .map(|(_, name, _)| *name)
        .unwrap_or("unknown")
}

pub fn led_modes_in_category(category: &str) -> Vec<(u8, &'static str)> {
    LED_MODES
        .iter()
        .filter(|(_, _, cat)| *cat == category)
        .map(|(id, name, _)| (*id, *name))
        .collect()
}

pub fn parse_led_mode(input: &str) -> Option<u8> {
    if let Ok(n) = input.parse::<u8>()
        && n <= 25
    {
        return Some(n);
    }
    let lower = input.to_ascii_lowercase();
    LED_MODES
        .iter()
        .find(|(_, name, _)| *name == lower)
        .map(|(id, _, _)| *id)
}

pub fn polling_rate_hz(code: u8) -> Option<u16> {
    POLLING_RATES_HZ.get(code as usize).copied()
}

pub fn polling_rate_code(hz: u16) -> Option<u8> {
    POLLING_RATES_HZ
        .iter()
        .position(|&rate| rate == hz)
        .map(|idx| idx as u8)
}

/// Bit7 checksum: `0xFF - (sum(bytes[0..7]) & 0xFF)`. Stored at payload byte 7 (`buf[8]`).
pub fn checksum_bit7(data: &[u8]) -> u8 {
    let sum: u32 = data.iter().map(|&b| b as u32).sum();
    0xFFu8.wrapping_sub((sum & 0xFF) as u8)
}

/// Builds a 65-byte Bit7-checksummed feature report (`[report_id, payload[0..64]]`).
pub fn build_bit7_report(cmd: u8, params: &[u8]) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = cmd;

    let copy_len = params.len().min(6);
    if copy_len > 0 {
        buf[2..2 + copy_len].copy_from_slice(&params[..copy_len]);
    }
    buf[8] = checksum_bit7(&buf[1..8]);
    buf
}

/// Builds a 65-byte Bit8-checksummed feature report (used by `SET_LEDPARAM 0x07`).
pub fn build_bit8_report(cmd: u8, params: &[u8]) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = cmd;

    let copy_len = params.len().min(7);
    if copy_len > 0 {
        buf[2..2 + copy_len].copy_from_slice(&params[..copy_len]);
    }
    buf[9] = checksum_bit7(&buf[1..9]);
    buf
}

pub fn build_read_only_report(cmd: ReadOnlyCmd, params: &[u8]) -> [u8; 1 + REPORT_LEN] {
    build_bit7_report(cmd.opcode(), params)
}

pub fn build_set_led_report(p: LedParams) -> [u8; 1 + REPORT_LEN] {
    let wire_speed = 4u8.saturating_sub(p.speed.min(4));
    let brightness = p.brightness.min(4);
    build_bit8_report(
        ConfigWriteCmd::SetLedParam.opcode(),
        &[p.mode, wire_speed, brightness, p.options, p.r, p.g, p.b],
    )
}

pub fn build_set_sled_report(p: LedParams) -> [u8; 1 + REPORT_LEN] {
    let wire_speed = 4u8.saturating_sub(p.speed.min(4));
    let brightness = p.brightness.min(4);
    build_bit8_report(
        ConfigWriteCmd::SetSledParam.opcode(),
        &[p.mode, wire_speed, brightness, p.options, p.r, p.g, p.b],
    )
}

pub fn build_set_report_rate(hz_code: u8) -> Result<[u8; 1 + REPORT_LEN], &'static str> {
    if hz_code as usize >= POLLING_RATES_HZ.len() {
        return Err("polling rate code must be 0..=6 (8000..=125 Hz)");
    }
    // Byte after command is reserved (0x00); polling rate code lives at payload[2] (buf[3]).
    Ok(build_bit7_report(
        ConfigWriteCmd::SetReportRate.opcode(),
        &[0x00, hz_code],
    ))
}

pub fn build_set_profile(profile: u8) -> Result<[u8; 1 + REPORT_LEN], &'static str> {
    if profile > 3 {
        return Err("profile must be 0..=3");
    }
    Ok(build_bit7_report(
        ConfigWriteCmd::SetProfile.opcode(),
        &[profile],
    ))
}

pub fn build_set_debounce(ms: u8) -> Result<[u8; 1 + REPORT_LEN], &'static str> {
    if ms > 50 {
        return Err("debounce ms must be 0..=50");
    }
    Ok(build_bit7_report(
        ConfigWriteCmd::SetDebounce.opcode(),
        &[ms],
    ))
}

pub fn build_set_kb_option(opts: KbOptions) -> [u8; 1 + REPORT_LEN] {
    build_bit7_report(
        ConfigWriteCmd::SetKbOption.opcode(),
        &[
            opts.os_mode & 0x03,
            opts.fn_layer & 0x01,
            opts.anti_mistouch & 0x01,
            opts.rt_stability.min(5),
            opts.wasd_swap & 0x01,
        ],
    )
}

pub fn build_set_sleep_time(bt_min: u8, rf_min: u8) -> [u8; 1 + REPORT_LEN] {
    build_bit7_report(ConfigWriteCmd::SetSleepTime.opcode(), &[bt_min, rf_min])
}

/// Parses `GET_SLEEPTIME (0x91)` response (`(bt_min, rf_min)`).
pub fn parse_sleep_time(rx: &[u8]) -> Option<(u8, u8)> {
    if rx.len() >= 4 && rx[1] == ReadOnlyCmd::GetSleepTime.opcode() {
        return Some((rx[2], rx[3]));
    }
    None
}

pub fn build_set_magnetism_report(enable: bool) -> [u8; 1 + REPORT_LEN] {
    build_bit7_report(
        ConfigWriteCmd::SetMagnetismReport.opcode(),
        &[u8::from(enable)],
    )
}

/// Parses a vendor input report (`Report ID 0x05`, event `0x1B`) carrying live key depth.
/// Returns `(depth_raw, key_index)`.
pub fn parse_key_depth_event(rx: &[u8]) -> Option<(u16, u8)> {
    if rx.len() >= 5 && rx[0] == 0x05 && rx[1] == 0x1B {
        let depth = u16::from_le_bytes([rx[2], rx[3]]);
        return Some((depth, rx[4]));
    }
    None
}

/// `GET_MULTI_MAGNETISM (0xE5)` paged query: `[0xE5, sub_cmd, 0x01, page]`.
pub fn build_get_magnetism(sub: MagSubCmd, page: u8) -> [u8; 1 + REPORT_LEN] {
    build_read_only_report(ReadOnlyCmd::GetMultiMagnetism, &[sub as u8, 0x01, page])
}

/// `SET_MULTI_MAGNETISM (0x65)` paged bulk write (`flag=1`, up to 56 payload bytes per page).
pub fn build_set_magnetism_paged(
    sub: MagSubCmd,
    page: u8,
    commit: bool,
    chunk: &[u8],
) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = ConfigWriteCmd::SetMultiMagnetism.opcode();
    buf[2] = sub as u8;
    buf[3] = 0x01; // paged form
    buf[4] = page;
    buf[5] = u8::from(commit);
    buf[6] = 0x00;
    buf[7] = 0x00;
    buf[8] = checksum_bit7(&buf[1..8]);
    let copy_len = chunk.len().min(56);
    buf[9..9 + copy_len].copy_from_slice(&chunk[..copy_len]);
    buf
}

/// `SET_MULTI_MAGNETISM (0x65)` per-key u16 write (`flag=0`, `page=key_index`).
pub fn build_set_magnetism_u16_per_key(
    sub: MagSubCmd,
    key_index: u8,
    value_raw: u16,
    commit: bool,
) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = ConfigWriteCmd::SetMultiMagnetism.opcode();
    buf[2] = sub as u8;
    buf[3] = 0x00; // per-key form
    buf[4] = key_index;
    buf[5] = u8::from(commit);
    buf[6] = 0x00;
    buf[7] = 0x00;
    buf[8] = checksum_bit7(&buf[1..8]);
    let [lo, hi] = value_raw.to_le_bytes();
    buf[9] = lo;
    buf[10] = hi;
    buf
}

/// `SET_MULTI_MAGNETISM (0x65)` per-key u8 `KEY_MODE` write (`flag=0`, `sub=0x07`).
pub fn build_set_magnetism_mode_per_key(
    key_index: u8,
    mode_byte: u8,
    commit: bool,
) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = ConfigWriteCmd::SetMultiMagnetism.opcode();
    buf[2] = MagSubCmd::KeyMode as u8;
    buf[3] = 0x00; // per-key form
    buf[4] = key_index;
    buf[5] = u8::from(commit);
    buf[6] = 0x00;
    buf[7] = 0x00;
    buf[8] = checksum_bit7(&buf[1..8]);
    buf[9] = mode_byte;
    buf
}

/// `SET_MULTI_MAGNETISM (0x65)` per-key u8 `SNAP_PAIR` write (`flag=0`, `sub=0x09`).
/// Official HE75 V2 protocol from `hub.epomaker.com`: binds `key_index -> paired_index`.
pub fn build_set_magnetism_snap_pair(
    key_index: u8,
    paired_index: u8,
    commit: bool,
) -> [u8; 1 + REPORT_LEN] {
    let mut buf = [0u8; 1 + REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = ConfigWriteCmd::SetMultiMagnetism.opcode();
    buf[2] = MagSubCmd::SnapPair as u8;
    buf[3] = 0x00; // per-key form
    buf[4] = key_index;
    buf[5] = u8::from(commit);
    buf[6] = 0x00;
    buf[7] = 0x00;
    buf[8] = checksum_bit7(&buf[1..8]);
    buf[9] = paired_index;
    buf
}

/// Parses `GET_INFO (0x8F)` response bytes (leading report ID at index 0).
pub fn parse_get_info(rx: &[u8]) -> Option<(u16, u16)> {
    if rx.len() < 10 || rx[1] != ReadOnlyCmd::GetInfo.opcode() {
        return None;
    }
    let device_id = u16::from_le_bytes([rx[2], rx[3]]);
    let fw_version = u16::from_be_bytes([rx[8], rx[9]]);
    Some((device_id, fw_version))
}

/// Parses `GET_LEDPARAM (0x87)` response bytes (leading report ID at index 0).
pub fn parse_led_params(rx: &[u8]) -> Option<LedParams> {
    parse_led_params_for(rx, ReadOnlyCmd::GetLedParam.opcode())
}

/// Parses `GET_SLEDPARAM (0x88)` response bytes (leading report ID at index 0).
pub fn parse_sled_params(rx: &[u8]) -> Option<LedParams> {
    parse_led_params_for(rx, ReadOnlyCmd::GetSledParam.opcode())
}

fn parse_led_params_for(rx: &[u8], expected_opcode: u8) -> Option<LedParams> {
    if rx.len() < 9 || rx[1] != expected_opcode {
        return None;
    }
    let mode = rx[2];
    let wire_speed = rx[3];
    let speed = 4u8.saturating_sub(wire_speed.min(4));
    let brightness = rx[4];
    let options = rx[5];
    let r = rx[6];
    let g = rx[7];
    let b = rx[8];
    Some(LedParams {
        mode,
        speed,
        brightness,
        options,
        r,
        g,
        b,
    })
}

/// Parses `GET_KBOPTION (0x89)` response bytes (leading report ID at index 0).
pub fn parse_kb_options(rx: &[u8]) -> Option<KbOptions> {
    if rx.len() < 7 || rx[1] != ReadOnlyCmd::GetKbOption.opcode() {
        return None;
    }
    Some(KbOptions {
        os_mode: rx[2],
        fn_layer: rx[3],
        anti_mistouch: rx[4],
        rt_stability: rx[5],
        wasd_swap: rx[6],
    })
}

/// Parses `GET_DONGLE_STATUS (0xF7)` response bytes (leading report ID at index 0).
pub fn parse_dongle_status(rx: &[u8]) -> Option<DongleStatus> {
    if rx.len() < 10 {
        return None;
    }
    Some(DongleStatus {
        has_response: rx[1] != 0,
        battery_pct: rx[2].min(100),
        charging: rx[4] != 0,
        rf_ready: rx[6] != 0,
        pairing_mode: rx[8] != 0,
        paired: rx[9] != 0,
    })
}

/// Formats bytes as rows of 16 hex bytes with an ASCII sidebar.
pub fn format_hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (row, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("{:04X}: ", row * 16));
        for i in 0..16 {
            if let Some(b) = chunk.get(i) {
                out.push_str(&format!("{b:02X} "));
            } else {
                out.push_str("   ");
            }
        }
        out.push(' ');
        for &b in chunk {
            let ch = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_info_frame_has_expected_opcode_and_checksum() {
        let report = build_read_only_report(ReadOnlyCmd::GetInfo, &[]);
        assert_eq!(report[0], 0x00);
        assert_eq!(report[1], 0x8F);
        assert_eq!(report[8], 0x70);
        assert_eq!(report.len(), 65);
    }

    #[test]
    fn parses_he75_v2_get_info_response() {
        let mut rx = [0u8; 65];
        rx[1] = 0x8F;
        rx[2] = 0xBE;
        rx[3] = 0x0D;
        rx[8] = 0x05;
        rx[9] = 0x05;
        assert_eq!(parse_get_info(&rx), Some((0x0DBE, 0x0505)));
    }

    #[test]
    fn parses_and_encodes_led_params_with_bit8_checksum() {
        let mut rx = [0u8; 65];
        rx[1] = 0x87;
        rx[2] = 0x16;
        rx[3] = 0x04;
        rx[4] = 0x02;
        rx[5] = 0x04;
        rx[6] = 0xFF;
        rx[7] = 0x00;
        rx[8] = 0x00;

        let p = parse_led_params(&rx).unwrap();
        assert_eq!(p.mode, 22);
        assert_eq!(p.mode_name(), "music-bars");
        assert_eq!(p.speed, 0);
        assert_eq!(p.brightness, 2);
        assert_eq!((p.r, p.g, p.b), (255, 0, 0));

        let tx = build_set_led_report(p);
        assert_eq!(tx[1], 0x07);
        assert_eq!(&tx[2..9], &[0x16, 0x04, 0x02, 0x04, 0xFF, 0x00, 0x00]);
        assert_eq!(tx[9], checksum_bit7(&tx[1..9]));
    }

    #[test]
    fn polling_rate_mapping_roundtrips() {
        assert_eq!(polling_rate_hz(0), Some(8000));
        assert_eq!(polling_rate_hz(3), Some(1000));
        assert_eq!(polling_rate_code(8000), Some(0));
        assert_eq!(polling_rate_code(125), Some(6));
        assert!(build_set_report_rate(7).is_err());
    }

    #[test]
    fn kb_option_roundtrips() {
        let mut rx = [0u8; 65];
        rx[1] = 0x89;
        rx[2] = 0;
        rx[3] = 1;
        rx[4] = 1;
        rx[5] = 2;
        rx[6] = 1;
        let opts = parse_kb_options(&rx).unwrap();
        let tx = build_set_kb_option(opts);
        assert_eq!(tx[1], 0x09);
        assert_eq!(&tx[2..7], &[0, 1, 1, 2, 1]);
        assert_eq!(tx[8], checksum_bit7(&tx[1..8]));
    }

    #[test]
    fn parses_dongle_status_f7() {
        let mut rx = [0u8; 65];
        rx[1] = 0;
        rx[2] = 84;
        rx[4] = 1;
        rx[6] = 1;
        rx[8] = 0;
        rx[9] = 1;
        let st = parse_dongle_status(&rx).unwrap();
        assert_eq!(st.battery_pct, 84);
        assert!(st.charging);
        assert!(st.rf_ready);
        assert!(st.paired);
    }

    #[test]
    fn parses_key_depth_event_0x1b() {
        assert_eq!(parse_key_depth_event(&[0x05, 0x1B, 0x69, 0x01, 41]), Some((361, 41)));
        assert_eq!(parse_key_depth_event(&[0x05, 0x1B, 0x00, 0x00, 41]), Some((0, 41)));
        assert_eq!(parse_key_depth_event(&[0x05, 0x03, 0x01, 0x01]), None);
    }

    #[test]
    fn builds_exact_get_and_set_multi_magnetism_frames() {
        let get = build_get_magnetism(MagSubCmd::PressTravel, 2);
        assert_eq!(&get[1..5], &[0xE5, 0x00, 0x01, 0x02]);
        assert_eq!(get[8], checksum_bit7(&get[1..8]));

        let set_u16 = build_set_magnetism_u16_per_key(MagSubCmd::PressTravel, 5, 160, true);
        assert_eq!(&set_u16[1..6], &[0x65, 0x00, 0x00, 5, 1]);
        assert_eq!(set_u16[8], checksum_bit7(&set_u16[1..8]));
        assert_eq!(&set_u16[9..11], &160u16.to_le_bytes());

        let set_mode = build_set_magnetism_mode_per_key(5, 0x80, true);
        assert_eq!(&set_mode[1..6], &[0x65, 0x07, 0x00, 5, 1]);
        assert_eq!(set_mode[8], checksum_bit7(&set_mode[1..8]));
        assert_eq!(set_mode[9], 0x80);

        let paged = build_set_magnetism_paged(MagSubCmd::PressTravel, 1, true, &[0xA0, 0x00, 0xB4, 0x00]);
        assert_eq!(&paged[1..6], &[0x65, 0x00, 0x01, 1, 1]);
        assert_eq!(paged[8], checksum_bit7(&paged[1..8]));
        assert_eq!(&paged[9..13], &[0xA0, 0x00, 0xB4, 0x00]);
    }

    #[test]
    fn all_led_modes_are_categorized() {
        assert_eq!(LED_MODES.len(), 26);
        assert!(!led_modes_in_category("Static").is_empty());
        assert!(!led_modes_in_category("Dynamic").is_empty());
        assert!(!led_modes_in_category("Reactive").is_empty());
        assert!(!led_modes_in_category("Ambient").is_empty());
    }
}
