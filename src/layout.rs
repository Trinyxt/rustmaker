//! Physical keycap layouts for Epomaker HE75 V2 (75%) and HE68 Lite (68%).
//!
//! Each key carries its legend, relative width in key units (`1.0u` = standard key),
//! and a visual index used for selection and per-key actuation/RT preview.

use crate::device::DeviceModel;

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub index: usize,
    pub label: &'static str,
    pub width_u: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyState {
    /// Actuation point in 0.01 mm units (e.g. 161 = 1.61 mm).
    pub press_cmm: u16,
    /// Release point in 0.01 mm units.
    pub lift_cmm: u16,
    /// Rapid Trigger press sensitivity in 0.01 mm units.
    pub rt_press_cmm: u16,
    /// Rapid Trigger lift sensitivity in 0.01 mm units.
    pub rt_lift_cmm: u16,
    /// Bottom dead zone in 0.01 mm units (subcmd 0x06).
    pub bottom_dz_cmm: u16,
    /// Top dead zone in 0.01 mm units (subcmd 0xFB).
    pub top_dz_cmm: u16,
    /// Base trigger mode (low 7 bits of KEY_MODE: 0=Normal, 2=DKS, 3=ModTap, 4=Toggle, 7=SnapTap).
    pub base_mode: u8,
    /// Whether Rapid Trigger (`0x80`) is enabled on this key.
    pub rt_enabled: bool,
}

impl Default for KeyState {
    fn default() -> Self {
        Self {
            press_cmm: 161,
            lift_cmm: 161,
            rt_press_cmm: 40,
            rt_lift_cmm: 40,
            bottom_dz_cmm: 0,
            top_dz_cmm: 0,
            base_mode: 0,
            rt_enabled: true,
        }
    }
}

impl KeyState {
    pub fn mode_byte(self) -> u8 {
        (self.base_mode & 0x7F) | if self.rt_enabled { 0x80 } else { 0x00 }
    }
}

pub fn layout_rows(model: DeviceModel) -> Vec<Vec<KeyDef>> {
    let raw: &[&[(&str, f32)]] = match model {
        DeviceModel::He68Lite
        | DeviceModel::He65
        | DeviceModel::AttackSharkX68He
        | DeviceModel::AulaF65
        | DeviceModel::AulaHero68He
        | DeviceModel::AulaWin68He => HE68_LITE_ROWS,
        DeviceModel::MonsGeekFun60 | DeviceModel::AttackSharkX60He | DeviceModel::AulaWin60He => {
            HE60_ROWS
        }
        _ => HE75_V2_ROWS,
    };

    let mut idx = 0usize;
    raw.iter()
        .map(|row| {
            row.iter()
                .map(|&(label, width_u)| {
                    let def = KeyDef {
                        index: idx,
                        label,
                        width_u,
                    };
                    idx += 1;
                    def
                })
                .collect()
        })
        .collect()
}

pub fn total_keys(model: DeviceModel) -> usize {
    layout_rows(model).iter().map(Vec::len).sum()
}

pub fn matching_indices(model: DeviceModel, group: &str) -> Vec<usize> {
    let rows = layout_rows(model);
    let mut out = Vec::new();
    for row in rows {
        for key in row {
            let match_key = match group {
                "all" => true,
                "wasd" => matches!(key.label, "W" | "A" | "S" | "D"),
                "arrows" => matches!(key.label, "↑" | "↓" | "←" | "→"),
                "alphas" => {
                    key.label.len() == 1
                        && key
                            .label
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_alphabetic())
                }
                _ => false,
            };
            if match_key {
                out.push(key.index);
            }
        }
    }
    out
}

const HE75_V2_ROWS: &[&[(&str, f32)]] = &[
    &[
        ("ESC", 1.0),
        ("F1", 1.0),
        ("F2", 1.0),
        ("F3", 1.0),
        ("F4", 1.0),
        ("F5", 1.0),
        ("F6", 1.0),
        ("F7", 1.0),
        ("F8", 1.0),
        ("F9", 1.0),
        ("F10", 1.0),
        ("F11", 1.0),
        ("F12", 1.0),
        ("DEL", 1.0),
        ("KNB", 1.0),
    ],
    &[
        ("`", 1.0),
        ("1", 1.0),
        ("2", 1.0),
        ("3", 1.0),
        ("4", 1.0),
        ("5", 1.0),
        ("6", 1.0),
        ("7", 1.0),
        ("8", 1.0),
        ("9", 1.0),
        ("0", 1.0),
        ("-", 1.0),
        ("=", 1.0),
        ("BS", 2.0),
        ("HOM", 1.0),
    ],
    &[
        ("TAB", 1.5),
        ("Q", 1.0),
        ("W", 1.0),
        ("E", 1.0),
        ("R", 1.0),
        ("T", 1.0),
        ("Y", 1.0),
        ("U", 1.0),
        ("I", 1.0),
        ("O", 1.0),
        ("P", 1.0),
        ("[", 1.0),
        ("]", 1.0),
        ("\\", 1.5),
        ("PGU", 1.0),
    ],
    &[
        ("CAP", 1.75),
        ("A", 1.0),
        ("S", 1.0),
        ("D", 1.0),
        ("F", 1.0),
        ("G", 1.0),
        ("H", 1.0),
        ("J", 1.0),
        ("K", 1.0),
        ("L", 1.0),
        (";", 1.0),
        ("'", 1.0),
        ("ENT", 2.25),
        ("PGD", 1.0),
    ],
    &[
        ("SHF", 2.25),
        ("Z", 1.0),
        ("X", 1.0),
        ("C", 1.0),
        ("V", 1.0),
        ("B", 1.0),
        ("N", 1.0),
        ("M", 1.0),
        (",", 1.0),
        (".", 1.0),
        ("/", 1.0),
        ("SHF", 1.75),
        ("↑", 1.0),
        ("END", 1.0),
    ],
    &[
        ("CTL", 1.25),
        ("WIN", 1.25),
        ("ALT", 1.25),
        ("SPACE", 6.25),
        ("ALT", 1.0),
        ("FN", 1.0),
        ("←", 1.0),
        ("↓", 1.0),
        ("→", 1.0),
    ],
];

const HE68_LITE_ROWS: &[&[(&str, f32)]] = &[
    &[
        ("ESC", 1.0),
        ("1", 1.0),
        ("2", 1.0),
        ("3", 1.0),
        ("4", 1.0),
        ("5", 1.0),
        ("6", 1.0),
        ("7", 1.0),
        ("8", 1.0),
        ("9", 1.0),
        ("0", 1.0),
        ("-", 1.0),
        ("=", 1.0),
        ("BS", 2.0),
        ("INS", 1.0),
    ],
    &[
        ("TAB", 1.5),
        ("Q", 1.0),
        ("W", 1.0),
        ("E", 1.0),
        ("R", 1.0),
        ("T", 1.0),
        ("Y", 1.0),
        ("U", 1.0),
        ("I", 1.0),
        ("O", 1.0),
        ("P", 1.0),
        ("[", 1.0),
        ("]", 1.0),
        ("\\", 1.5),
        ("DEL", 1.0),
    ],
    &[
        ("CAP", 1.75),
        ("A", 1.0),
        ("S", 1.0),
        ("D", 1.0),
        ("F", 1.0),
        ("G", 1.0),
        ("H", 1.0),
        ("J", 1.0),
        ("K", 1.0),
        ("L", 1.0),
        (";", 1.0),
        ("'", 1.0),
        ("ENT", 2.25),
        ("PGU", 1.0),
    ],
    &[
        ("SHF", 2.25),
        ("Z", 1.0),
        ("X", 1.0),
        ("C", 1.0),
        ("V", 1.0),
        ("B", 1.0),
        ("N", 1.0),
        ("M", 1.0),
        (",", 1.0),
        (".", 1.0),
        ("/", 1.0),
        ("SHF", 1.75),
        ("↑", 1.0),
        ("PGD", 1.0),
    ],
    &[
        ("CTL", 1.25),
        ("WIN", 1.25),
        ("ALT", 1.25),
        ("SPACE", 6.25),
        ("ALT", 1.0),
        ("FN", 1.0),
        ("CTL", 1.0),
        ("←", 1.0),
        ("↓", 1.0),
        ("→", 1.0),
    ],
];

const HE60_ROWS: &[&[(&str, f32)]] = &[
    &[
        ("ESC", 1.0),
        ("1", 1.0),
        ("2", 1.0),
        ("3", 1.0),
        ("4", 1.0),
        ("5", 1.0),
        ("6", 1.0),
        ("7", 1.0),
        ("8", 1.0),
        ("9", 1.0),
        ("0", 1.0),
        ("-", 1.0),
        ("=", 1.0),
        ("BS", 2.0),
    ],
    &[
        ("TAB", 1.5),
        ("Q", 1.0),
        ("W", 1.0),
        ("E", 1.0),
        ("R", 1.0),
        ("T", 1.0),
        ("Y", 1.0),
        ("U", 1.0),
        ("I", 1.0),
        ("O", 1.0),
        ("P", 1.0),
        ("[", 1.0),
        ("]", 1.0),
        ("\\", 1.5),
    ],
    &[
        ("CAP", 1.75),
        ("A", 1.0),
        ("S", 1.0),
        ("D", 1.0),
        ("F", 1.0),
        ("G", 1.0),
        ("H", 1.0),
        ("J", 1.0),
        ("K", 1.0),
        ("L", 1.0),
        (";", 1.0),
        ("'", 1.0),
        ("ENT", 2.25),
    ],
    &[
        ("SHF", 2.25),
        ("Z", 1.0),
        ("X", 1.0),
        ("C", 1.0),
        ("V", 1.0),
        ("B", 1.0),
        ("N", 1.0),
        ("M", 1.0),
        (",", 1.0),
        (".", 1.0),
        ("/", 1.0),
        ("SHF", 2.75),
    ],
    &[
        ("CTL", 1.25),
        ("WIN", 1.25),
        ("ALT", 1.25),
        ("SPACE", 6.25),
        ("ALT", 1.25),
        ("WIN", 1.25),
        ("FN", 1.25),
        ("CTL", 1.25),
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_expected_key_counts_and_wasd() {
        assert_eq!(total_keys(DeviceModel::He75V2), 82);
        assert_eq!(total_keys(DeviceModel::He68Lite), 68);
        assert_eq!(total_keys(DeviceModel::MonsGeekFun60), 61);
        assert_eq!(matching_indices(DeviceModel::He75V2, "wasd").len(), 4);
        assert_eq!(matching_indices(DeviceModel::He68Lite, "wasd").len(), 4);
        assert_eq!(matching_indices(DeviceModel::He68Lite, "arrows").len(), 4);
        assert_eq!(matching_indices(DeviceModel::MonsGeekFun60, "wasd").len(), 4);
    }

    #[test]
    fn he75_v2_firmware_matrix_matches_verified_snap_keys() {
        assert_eq!(he75_v2_fw_index_by_label("A"), Some(9));
        assert_eq!(he75_v2_fw_index_by_label("D"), Some(21));
        assert_eq!(he75_v2_fw_index_by_label("W"), Some(14));
        assert_eq!(he75_v2_fw_index_by_label("S"), Some(15));
    }
}

/// Verified HE75 V2 firmware matrix indices (6-row column-major: `col * 6 + row`).
/// Confirmed live via `GET_MULTI_MAGNETISM (0xE5)` `key_mode` after enabling Snap Key
/// on `hub.epomaker.com/advanced-key`: `A` = `9` (`0x87`), `D` = `21` (`0x87`).
pub fn he75_v2_fw_index_by_label(label: &str) -> Option<usize> {
    let (col, row): (usize, usize) = match label.to_ascii_uppercase().as_str() {
        "ESC" => (0, 0),
        "`" => (0, 1),
        "TAB" => (0, 2),
        "CAP" => (0, 3),
        "LSHF" => (0, 4),
        "LCTL" => (0, 5),
        "F1" => (1, 0),
        "1" => (1, 1),
        "Q" => (1, 2),
        "A" => (1, 3),
        "Z" => (1, 4),
        "WIN" => (1, 5),
        "F2" => (2, 0),
        "2" => (2, 1),
        "W" => (2, 2),
        "S" => (2, 3),
        "X" => (2, 4),
        "LALT" => (2, 5),
        "F3" => (3, 0),
        "3" => (3, 1),
        "E" => (3, 2),
        "D" => (3, 3),
        "C" => (3, 4),
        "SPACE" => (3, 5),
        "F4" => (4, 0),
        "4" => (4, 1),
        "R" => (4, 2),
        "F" => (4, 3),
        "V" => (4, 4),
        "F5" => (5, 0),
        "5" => (5, 1),
        "T" => (5, 2),
        "G" => (5, 3),
        "B" => (5, 4),
        "F6" => (6, 0),
        "6" => (6, 1),
        "Y" => (6, 2),
        "H" => (6, 3),
        "N" => (6, 4),
        "F7" => (7, 0),
        "7" => (7, 1),
        "U" => (7, 2),
        "J" => (7, 3),
        "M" => (7, 4),
        "F8" => (8, 0),
        "8" => (8, 1),
        "I" => (8, 2),
        "K" => (8, 3),
        "," => (8, 4),
        "F9" => (9, 0),
        "9" => (9, 1),
        "O" => (9, 2),
        "L" => (9, 3),
        "." => (9, 4),
        "F10" => (10, 0),
        "0" => (10, 1),
        "P" => (10, 2),
        ";" => (10, 3),
        "/" => (10, 4),
        "RALT" => (10, 5),
        "F11" => (11, 0),
        "-" => (11, 1),
        "[" => (11, 2),
        "'" => (11, 3),
        "RSHF" => (11, 4),
        "FN" => (11, 5),
        "F12" => (12, 0),
        "=" => (12, 1),
        "]" => (12, 2),
        "ENT" => (12, 3),
        "←" => (12, 5),
        "DEL" => (13, 0),
        "BS" => (13, 1),
        "\\" => (13, 2),
        "↑" => (13, 4),
        "↓" => (13, 5),
        "KNB" => (14, 0),
        "HOM" => (14, 1),
        "PGU" => (14, 2),
        "PGD" => (14, 3),
        "END" => (14, 4),
        "→" => (14, 5),
        _ => return None,
    };
    Some(col * 6 + row)
}
