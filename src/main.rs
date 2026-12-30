mod ai;
mod device;
mod i18n;
mod layout;
mod protocol;
mod switch3d;
mod ui;

use device::{
    DEFAULT_PID, DEFAULT_VID, open_target, query_raw_report, query_read_only, read_all_state_for,
};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use protocol::{
    KbOptions, LedParams, MagSubCmd, ReadOnlyCmd, REPORT_LEN, build_get_magnetism,
    build_set_debounce, build_set_kb_option, build_set_led_report, build_set_profile,
    build_set_report_rate, build_set_sleep_time, format_hex_dump, parse_kb_options,
    parse_led_mode, parse_led_params, polling_rate_code, polling_rate_hz,
};

const KNOWN_KEYBOARD_VIDS: &[(u16, &str)] = &[
    (0x3151, "RongYuan / Epomaker / Akko / MonsGeek"),
    (0x320F, "Evision / Epomaker"),
    (0x05AC, "Apple / Keychron-compat"),
    (0x3434, "Keychron"),
    (0x258A, "SinoWealth"),
];

fn classify_usage(usage_page: u16, usage: u16) -> &'static str {
    match (usage_page, usage) {
        (0x0001, 0x0006) => "keyboard",
        (0x0001, 0x0002) => "mouse",
        (0x0001, 0x0080) => "system-control",
        (0x000C, 0x0001) => "consumer-control",
        (0xFF60, _) => "VIA raw-hid (0xFF60)",
        (p, _) if p >= 0xFF00 => "vendor-defined",
        _ => "other",
    }
}

fn known_vendor(vid: u16) -> Option<&'static str> {
    KNOWN_KEYBOARD_VIDS
        .iter()
        .find(|(v, _)| *v == vid)
        .map(|(_, name)| *name)
}

fn is_candidate(info: &DeviceInfo) -> bool {
    known_vendor(info.vendor_id()).is_some()
        || info.usage_page() == 0xFF60
        || (info.usage_page() >= 0xFF00 && info.interface_number() >= 0)
}

fn print_device(info: &DeviceInfo) {
    let vid = info.vendor_id();
    let pid = info.product_id();
    let mfg = info.manufacturer_string().unwrap_or("<unknown>");
    let prod = info.product_string().unwrap_or("<unknown>");
    let serial = info.serial_number().unwrap_or("<none>");
    let iface = info.interface_number();
    let up = info.usage_page();
    let usage = info.usage();
    let tag = classify_usage(up, usage);

    let vendor_hint = known_vendor(vid)
        .map(|n| format!(" [{n}]"))
        .unwrap_or_default();

    println!("VID:{vid:04X} PID:{pid:04X}{vendor_hint} | {mfg} - {prod} (sn: {serial})");
    println!(
        "  iface={iface} usage_page=0x{up:04X} usage=0x{usage:04X} ({tag}) release=0x{:04X}",
        info.release_number()
    );
    println!("  path={}", info.path().to_string_lossy());
}

fn open_cli(args: &[String]) -> Result<(HidApi, HidDevice, u16, u16), Box<dyn std::error::Error>> {
    let vid = parse_hex_arg(args, "--vid").unwrap_or(DEFAULT_VID);
    let pid = parse_hex_arg(args, "--pid").unwrap_or(DEFAULT_PID);
    let (api, device, _) = open_target(vid, pid)?;
    Ok((api, device, vid, pid))
}

fn send_config_write(
    device: &HidDevice,
    label: &str,
    tx: &[u8; 1 + REPORT_LEN],
    live: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Action: {label} ({})", if live { "LIVE" } else { "DRY-RUN" });
    println!("TX (65 bytes):");
    print!("{}", format_hex_dump(&tx[..16]));
    if !live {
        println!("Dry-run only: nothing was sent. Re-run with --live to apply.");
        return Ok(());
    }
    device.send_feature_report(tx)?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    println!("Sent.");
    Ok(())
}

fn cmd_scan(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let show_all = args.iter().any(|a| a == "--all");
    let vid_filter = parse_hex_arg(args, "--vid");
    let pid_filter = parse_hex_arg(args, "--pid");
    let api = HidApi::new()?;

    let mut matched = 0usize;
    let mut has_via = false;
    let mut vendor_ifaces = 0usize;

    println!("rustmaker scan (read-only)");
    println!("--------------------------------");
    for info in api.device_list() {
        if let Some(v) = vid_filter
            && info.vendor_id() != v
        {
            continue;
        }
        if let Some(p) = pid_filter
            && info.product_id() != p
        {
            continue;
        }
        if !show_all && vid_filter.is_none() && pid_filter.is_none() && !is_candidate(info) {
            continue;
        }
        if info.usage_page() == 0xFF60 {
            has_via = true;
        } else if info.usage_page() >= 0xFF00 {
            vendor_ifaces += 1;
        }
        print_device(info);
        matched += 1;
    }

    println!("--------------------------------");
    println!("Found {matched} matching HID interface(s).");
    if has_via {
        println!("Protocol hint: VIA raw-HID interface (0xFF60) detected.");
    } else if vendor_ifaces > 0 {
        println!("Protocol hint: {vendor_ifaces} vendor-defined interface(s), no VIA (0xFF60).");
    }
    Ok(())
}

fn cmd_status(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let live = args.iter().any(|a| a == "--live");
    let preferred = match (parse_hex_arg(args, "--vid"), parse_hex_arg(args, "--pid")) {
        (Some(v), Some(p)) => Some((v, p)),
        _ => None,
    };

    if !live {
        println!("rustmaker status (DRY-RUN)");
        println!("--------------------------------");
        for cmd in ReadOnlyCmd::STANDARD_STATUS {
            println!("  would query {}", cmd.name());
        }
        println!("Dry-run only: re-run with --live.");
        return Ok(());
    }

    let state = read_all_state_for(preferred)?;
    println!(
        "rustmaker status (LIVE {}, VID:{:04X} PID:{:04X})",
        state.kind.label(),
        state.vid,
        state.pid
    );
    println!("--------------------------------");
    println!("Model:        {} ({})", state.model.label(), state.product);
    println!(
        "Device:       id=0x{:04X} ({}), fw=0x{:04X}",
        state.device_id, state.device_id, state.fw_version
    );
    if let Some(d) = state.dongle {
        println!(
            "Dongle:       battery={}%, charging={}, rf_ready={}, paired={}",
            d.battery_pct, d.charging, d.rf_ready, d.paired
        );
    }
    match polling_rate_hz(state.polling_code) {
        Some(hz) => println!("Polling rate: {hz} Hz (code {})", state.polling_code),
        None => println!("Polling rate: unknown (code {})", state.polling_code),
    }
    println!("Profile:      {} (raw {})", state.profile + 1, state.profile);
    println!("Debounce:     {} ms", state.debounce_ms);
    let p = state.led;
    println!(
        "LED:          mode={} ({}), brightness={}/4, speed={}/4, options=0x{:02X} (dir={}, dazzle={}), rgb=({}, {}, {})",
        p.mode,
        p.mode_name(),
        p.brightness,
        p.speed,
        p.options,
        p.direction(),
        p.dazzle(),
        p.r,
        p.g,
        p.b
    );
    if let Some(s) = state.sled {
        println!(
            "Side LED:     mode={} ({}), brightness={}/4, speed={}/4, options=0x{:02X} (dir={}, dazzle={}), rgb=({}, {}, {})",
            s.mode,
            s.mode_name(),
            s.brightness,
            s.speed,
            s.options,
            s.direction(),
            s.dazzle(),
            s.r,
            s.g,
            s.b
        );
    }
    let o = state.options;
    println!(
        "Options:      os={}, fn_layer={}, anti_mistouch={}, rt_stability={}, wasd_swap={}",
        o.os_mode, o.fn_layer, o.anti_mistouch, o.rt_stability, o.wasd_swap
    );
    Ok(())
}

fn cmd_led(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let is_set = args.first().map(String::as_str) == Some("set");

    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetLedParam, &[])?;
    let cur = parse_led_params(&cur_rx).ok_or("failed to read current LED parameters")?;
    println!(
        "Current LED:  mode={} ({}), brightness={}/4, speed={}/4, options=0x{:02X}, rgb=({}, {}, {})",
        cur.mode, cur.mode_name(), cur.brightness, cur.speed, cur.options, cur.r, cur.g, cur.b
    );
    if !is_set {
        return Ok(());
    }

    let mode = match get_arg_value(args, "--mode") {
        Some(v) => parse_led_mode(v).ok_or_else(|| format!("unknown LED mode: {v}"))?,
        None => cur.mode,
    };
    let brightness = parse_u8_arg(args, "--brightness")
        .unwrap_or(cur.brightness)
        .min(4);
    let speed = parse_u8_arg(args, "--speed").unwrap_or(cur.speed).min(4);
    let (r, g, b) = match get_arg_value(args, "--color") {
        Some(hex) => parse_rgb_hex(hex)?,
        None => (cur.r, cur.g, cur.b),
    };
    let options = if let Some(raw_opt) = get_arg_value(args, "--options") {
        let trimmed = raw_opt
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        u8::from_str_radix(trimmed, 16)?
    } else if args.iter().any(|a| a == "--dazzle") {
        (cur.options & 0xF0) | 0x08
    } else if get_arg_value(args, "--color").is_some() {
        (cur.options & 0xF0) | 0x07
    } else {
        cur.options
    };

    let next = LedParams {
        mode,
        speed,
        brightness,
        options,
        r,
        g,
        b,
    };
    println!(
        "Next LED:     mode={} ({}), brightness={}/4, speed={}/4, options=0x{:02X}, rgb=({}, {}, {})",
        next.mode, next.mode_name(), next.brightness, next.speed, next.options, next.r, next.g, next.b
    );
    send_config_write(&device, "SET_LEDPARAM (0x07)", &build_set_led_report(next), live)
}

fn cmd_polling(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetReportRate, &[])?;
    let cur = cur_rx[3];
    println!(
        "Current polling rate: {} Hz (code {cur})",
        polling_rate_hz(cur).unwrap_or(0)
    );
    if args.first().map(String::as_str) != Some("set") {
        return Ok(());
    }
    let hz: u16 = args
        .get(1)
        .ok_or("missing Hz value (8000|4000|2000|1000|500|250|125)")?
        .parse()?;
    let code = polling_rate_code(hz)
        .ok_or("invalid polling rate; use 8000, 4000, 2000, 1000, 500, 250, or 125")?;
    send_config_write(
        &device,
        &format!("SET_REPORTRATE ({hz} Hz)"),
        &build_set_report_rate(code)?,
        live,
    )
}

fn cmd_profile(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetProfile, &[])?;
    println!("Current profile: {} (raw {})", cur_rx[2] + 1, cur_rx[2]);
    if args.first().map(String::as_str) != Some("set") {
        return Ok(());
    }
    let p: u8 = args.get(1).ok_or("missing profile index (0..=3)")?.parse()?;
    send_config_write(
        &device,
        &format!("SET_PROFILE ({p})"),
        &build_set_profile(p)?,
        live,
    )
}

fn cmd_debounce(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetDebounce, &[])?;
    println!("Current debounce: {} ms", cur_rx[2]);
    if args.first().map(String::as_str) != Some("set") {
        return Ok(());
    }
    let ms: u8 = args.get(1).ok_or("missing debounce ms (0..=50)")?.parse()?;
    send_config_write(
        &device,
        &format!("SET_DEBOUNCE ({ms} ms)"),
        &build_set_debounce(ms)?,
        live,
    )
}

fn cmd_options(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetKbOption, &[])?;
    let cur = parse_kb_options(&cur_rx).ok_or("failed to read current KB options")?;
    println!(
        "Current options: os={}, fn_layer={}, anti_mistouch={}, rt_stability={}, wasd_swap={}",
        cur.os_mode, cur.fn_layer, cur.anti_mistouch, cur.rt_stability, cur.wasd_swap
    );
    if args.first().map(String::as_str) != Some("set") {
        return Ok(());
    }
    let next = KbOptions {
        os_mode: parse_u8_arg(args, "--os").unwrap_or(cur.os_mode) & 0x01,
        fn_layer: parse_u8_arg(args, "--fn-layer").unwrap_or(cur.fn_layer) & 0x01,
        anti_mistouch: parse_u8_arg(args, "--anti-mistouch").unwrap_or(cur.anti_mistouch) & 0x01,
        rt_stability: parse_u8_arg(args, "--rt-stability")
            .unwrap_or(cur.rt_stability)
            .min(5),
        wasd_swap: parse_u8_arg(args, "--wasd-swap").unwrap_or(cur.wasd_swap) & 0x01,
    };
    send_config_write(
        &device,
        "SET_KBOPTION (0x09)",
        &build_set_kb_option(next),
        live,
    )
}

fn cmd_sleep(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (_api, device, _vid, _pid) = open_cli(args)?;
    let live = args.iter().any(|a| a == "--live");
    let cur_rx = query_read_only(&device, ReadOnlyCmd::GetSleepTime, &[])?;
    println!(
        "Current sleep raw: echo=0x{:02X} data={:02X?}",
        cur_rx[1],
        &cur_rx[2..10]
    );
    if args.first().map(String::as_str) != Some("set") {
        return Ok(());
    }
    let bt = parse_u8_arg(args, "--bt").ok_or("missing --bt <minutes>")?;
    let rf = parse_u8_arg(args, "--rf").ok_or("missing --rf <minutes>")?;
    send_config_write(
        &device,
        &format!("SET_SLEEPTIME (bt={bt}, rf={rf})"),
        &build_set_sleep_time(bt, rf),
        live,
    )
}

fn cmd_mag(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let preferred = match (parse_hex_arg(args, "--vid"), parse_hex_arg(args, "--pid")) {
        (Some(v), Some(p)) => Some((v, p)),
        _ => None,
    };
    let devs = device::list_supported_devices()?;
    let target = if let Some((pv, pp)) = preferred {
        devs.iter().find(|d| d.vid == pv && d.pid == pp)
    } else {
        devs.first()
    }
    .ok_or("No supported Epomaker/RongYuan HE keyboard found.")?;
    let (_api, device, _) = open_target(target.vid, target.pid)?;
    let _profile = parse_u8_arg(args, "--profile").unwrap_or(0).min(3);
    let page = parse_u8_arg(args, "--page").unwrap_or(0);
    let sub = match get_arg_value(args, "--sub").unwrap_or("press") {
        "press" => MagSubCmd::PressTravel,
        "lift" => MagSubCmd::LiftTravel,
        "rt-press" => MagSubCmd::RtPress,
        "rt-lift" => MagSubCmd::RtLift,
        "bottom-dz" => MagSubCmd::BottomDeadzone,
        "top-dz" => MagSubCmd::TopDeadzone,
        "mode" => MagSubCmd::KeyMode,
        "snap" => MagSubCmd::SnapPair,
        other => return Err(format!("unknown --sub: {other}").into()),
    };
    let tx = build_get_magnetism(sub, page);
    if args.first().map(String::as_str) == Some("restore-all") {
        let press_cmm: u16 = args.get(1).ok_or("missing press cmm (e.g. 161)")?.parse()?;
        let live = args.iter().any(|a| a == "--live");
        println!(
            "Restoring all keys to {:.2} mm ({press_cmm}) over {} ({})",
            press_cmm as f32 / 100.0,
            target.kind.label(),
            if live { "LIVE" } else { "DRY-RUN" }
        );
        if live {
            let ks = layout::KeyState {
                press_cmm,
                lift_cmm: press_cmm,
                rt_press_cmm: 40,
                rt_lift_cmm: 40,
                bottom_dz_cmm: 0,
                top_dz_cmm: 0,
                base_mode: 0,
                rt_enabled: true,
            };
            let all = vec![ks; 96];
            let selected: Vec<usize> = (0..96).collect();
            device::write_magnetism_keys(target.vid, target.pid, &all, &selected)?;
            println!("Restored.");
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("set") {
        let key_idx: u8 = args.get(1).ok_or("missing key index")?.parse()?;
        let val: u16 = args.get(2).ok_or("missing value (e.g. 160 or 128 for mode)")?.parse()?;
        let live = args.iter().any(|a| a == "--live");
        let wtx = if sub.is_u16() {
            protocol::build_set_magnetism_u16_per_key(sub, key_idx, val, true)
        } else if sub == MagSubCmd::SnapPair {
            protocol::build_set_magnetism_snap_pair(key_idx, val as u8, true)
        } else {
            protocol::build_set_magnetism_mode_per_key(key_idx, val as u8, true)
        };
        println!("SET_MULTI_MAGNETISM (0x65) {} key={key_idx} sub={} val={val} ({})",
            target.kind.label(), sub.name(), if live { "LIVE" } else { "DRY-RUN" });
        print!("{}", format_hex_dump(&wtx[..16]));
        if live {
            device.send_feature_report(&wtx)?;
            std::thread::sleep(std::time::Duration::from_millis(
                if target.kind == device::ConnectionKind::Dongle24G { 320 } else { 80 }
            ));
            println!("Sent.");
        }
        return Ok(());
    }
    println!(
        "GET_MULTI_MAGNETISM (0xE5) {} sub={} page={} (read-only)",
        target.kind.label(),
        sub.name(),
        page
    );
    let rx = match target.kind {
        device::ConnectionKind::Wired => query_raw_report(&device, &tx)?,
        device::ConnectionKind::Dongle24G => device::query_dongle_forwarded(&device, &tx, None)?,
    };
    let data = &rx[1..];
    print!("{}", format_hex_dump(data));
    if sub.is_u16() {
        let vals: Vec<u16> = data
            .chunks_exact(2)
            .take(16)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        println!("First 16 u16 LE values: {vals:?}");
    } else {
        println!("First 16 u8 values: {:?}", &data[..16]);
    }
    Ok(())
}

fn print_help() {
    println!("rustmaker — safe, config-only Epomaker HE75 V2 tool (GPUI + CLI)");
    println!("Usage:");
    println!("  rustmaker [ui]                    Launch GPUI desktop app");
    println!("  rustmaker scan [--all] [--vid HEX] [--pid HEX]");
    println!("  rustmaker status [--live] [--vid HEX] [--pid HEX]");
    println!("  rustmaker led [set --mode NAME|ID --brightness 0..4 --speed 0..4 --color RRGGBB [--dazzle] [--live]]");
    println!("  rustmaker polling [set <8000|4000|2000|1000|500|250|125> [--live]]");
    println!("  rustmaker profile [set <0..3> [--live]]");
    println!("  rustmaker debounce [set <0..50> [--live]]");
    println!("  rustmaker options [set [--fn-layer 0|1] [--anti-mistouch 0|1] [--rt-stability 0..5] [--wasd-swap 0|1] [--live]]");
    println!("  rustmaker sleep [set --bt <MIN> --rf <MIN> [--live]]");
    println!("  rustmaker mag [--sub press|lift|rt-press|rt-lift|bottom-dz|top-dz|mode] [--profile 0..3] [--page 0..3]");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("ui") => {
            ui::run();
            Ok(())
        }
        Some("scan") => cmd_scan(&args[1..]),
        Some("status") => cmd_status(&args[1..]),
        Some("led") => cmd_led(&args[1..]),
        Some("polling") => cmd_polling(&args[1..]),
        Some("profile") => cmd_profile(&args[1..]),
        Some("debounce") => cmd_debounce(&args[1..]),
        Some("options") => cmd_options(&args[1..]),
        Some("sleep") => cmd_sleep(&args[1..]),
        Some("mag") => cmd_mag(&args[1..]),
        Some("--help" | "-h" | "help") => {
            print_help();
            Ok(())
        }
        _ => cmd_scan(&args),
    }
}

fn get_arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let pos = args.iter().position(|a| a == flag)?;
    args.get(pos + 1).map(String::as_str)
}

fn parse_u8_arg(args: &[String], flag: &str) -> Option<u8> {
    get_arg_value(args, flag)?.parse().ok()
}

fn parse_hex_arg(args: &[String], flag: &str) -> Option<u16> {
    let raw = get_arg_value(args, flag)?;
    let trimmed = raw
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    u16::from_str_radix(trimmed, 16).ok()
}

fn parse_rgb_hex(input: &str) -> Result<(u8, u8, u8), Box<dyn std::error::Error>> {
    let clean = input.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return Err("color must be 6 hex digits (e.g. FF00AA)".into());
    }
    let r = u8::from_str_radix(&clean[0..2], 16)?;
    let g = u8::from_str_radix(&clean[2..4], 16)?;
    let b = u8::from_str_radix(&clean[4..6], 16)?;
    Ok((r, g, b))
}
