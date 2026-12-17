//! Fullscreen Checker logic (PLAN.md §4.6). Pure: the app reads the
//! registry and feeds the values in; this decides what is wrong, what a fix
//! changes, and what Undo restores. It reads only Windows settings and never
//! touches the game or its files.
//!
//! Global switch (decided with the user, see the Phase 7 commit): a plain
//! `GameDVR_FSEBehaviorMode = 2` is common on untouched systems, so it is
//! not treated as "off". Fullscreen optimizations count as disabled globally
//! only for the setups tweak tools write:
//! `GameDVR_HonorUserFSEBehaviorMode = 1` together with
//! `GameDVR_FSEBehaviorMode = 2`, or `GameDVR_DXGIHonorFSEWindowsCompatible = 1`.
//! The fix sets those two switches back to 0.

use serde::{Deserialize, Serialize};

/// `HKCU\System\GameConfigStore`.
pub const GAME_CONFIG_STORE: &str = r"System\GameConfigStore";
pub const FSE_BEHAVIOR_MODE: &str = "GameDVR_FSEBehaviorMode";
pub const HONOR_USER_FSE: &str = "GameDVR_HonorUserFSEBehaviorMode";
pub const DXGI_HONOR_FSE: &str = "GameDVR_DXGIHonorFSEWindowsCompatible";
/// Per-exe compatibility flags, under HKCU and HKLM.
pub const LAYERS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";

/// Fortnite executables the checker looks for.
pub const FORTNITE_EXES: [&str; 3] = [
    "FortniteClient-Win64-Shipping.exe",
    "FortniteClient-Win64-Shipping_EAC_EOS.exe",
    "FortniteLauncher.exe",
];

/// The flag that most directly breaks overlays in fullscreen.
pub const DISABLE_FSO_FLAG: &str = "DISABLEDXMAXIMIZEDWINDOWEDMODE";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hive {
    /// Current user: fixable directly.
    Hkcu,
    /// All users: needs administrator rights.
    Hklm,
}

/// The three global DWORDs (None = value not present).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlobalFso {
    pub fse_behavior_mode: Option<u32>,
    pub honor_user: Option<u32>,
    pub dxgi_honor: Option<u32>,
}

impl GlobalFso {
    /// True if fullscreen optimizations are switched off for every game.
    pub fn disabled(&self) -> bool {
        let honored_off = self.honor_user == Some(1) && self.fse_behavior_mode == Some(2);
        honored_off || self.dxgi_honor == Some(1)
    }
}

/// One value under a `Layers` key: the full exe path and its flag string,
/// e.g. `"~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerValue {
    pub hive: Hive,
    pub path: String,
    pub data: String,
}

impl LayerValue {
    /// The compatibility flags, without the `~` / `$` marker tokens.
    pub fn flags(&self) -> Vec<&str> {
        self.data
            .split_whitespace()
            .filter(|t| !matches!(*t, "~" | "$"))
            .collect()
    }
}

/// True if `path`'s file name is one of `exes` (case-insensitive).
pub fn is_watched_exe(path: &str, exes: &[&str]) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    exes.iter().any(|e| e.eq_ignore_ascii_case(name))
}

/// A Fortnite exe that has compatibility flags set (a red item).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlaggedExe {
    pub value: LayerValue,
    pub flags: Vec<String>,
}

/// Result of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub global: GlobalFso,
    /// Watched exes with flags set, HKCU first.
    pub flagged: Vec<FlaggedExe>,
    /// Watched exes that have a Layers entry but no flags (green items).
    pub clean: Vec<LayerValue>,
}

impl Report {
    pub fn all_ok(&self) -> bool {
        !self.global.disabled() && self.flagged.is_empty()
    }
}

/// Builds the report from what the app read from the registry.
pub fn check(global: GlobalFso, layers: &[LayerValue], exes: &[&str]) -> Report {
    let mut flagged = Vec::new();
    let mut clean = Vec::new();
    for value in layers.iter().filter(|v| is_watched_exe(&v.path, exes)) {
        let flags: Vec<String> = value.flags().into_iter().map(str::to_owned).collect();
        if flags.is_empty() {
            clean.push(value.clone());
        } else {
            flagged.push(FlaggedExe {
                value: value.clone(),
                flags,
            });
        }
    }
    // HKCU items first: they can be fixed without admin rights.
    flagged.sort_by_key(|f| f.value.hive == Hive::Hklm);
    Report {
        global,
        flagged,
        clean,
    }
}

/// One registry change a fix makes, shown in the confirmation dialog and
/// recorded in the backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Set a global DWORD (HKCU) to a value.
    SetGlobal { name: &'static str, value: u32 },
    /// Delete a Layers value (removes all its flags).
    DeleteLayer(LayerValue),
}

/// Changes that turn the global switch back on.
pub fn global_fix(global: &GlobalFso) -> Vec<Change> {
    let mut changes = Vec::new();
    if global.honor_user == Some(1) && global.fse_behavior_mode == Some(2) {
        changes.push(Change::SetGlobal {
            name: HONOR_USER_FSE,
            value: 0,
        });
    }
    if global.dxgi_honor == Some(1) {
        changes.push(Change::SetGlobal {
            name: DXGI_HONOR_FSE,
            value: 0,
        });
    }
    changes
}

/// What Undo must restore. Only the first recorded original of each item is
/// kept, so fixing twice and undoing once still returns to the state before
/// the first fix.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Backup {
    /// Global DWORDs before the fix; `None` = the value did not exist.
    pub global: Vec<GlobalOriginal>,
    /// Layers values deleted by a fix.
    pub layers: Vec<LayerValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalOriginal {
    pub name: String,
    pub value: Option<u32>,
}

impl Backup {
    /// Records the original state touched by `changes`.
    pub fn record(&mut self, global: &GlobalFso, changes: &[Change]) {
        for change in changes {
            match change {
                Change::SetGlobal { name, .. } => {
                    if self.global.iter().any(|g| g.name == *name) {
                        continue;
                    }
                    let value = match *name {
                        FSE_BEHAVIOR_MODE => global.fse_behavior_mode,
                        HONOR_USER_FSE => global.honor_user,
                        DXGI_HONOR_FSE => global.dxgi_honor,
                        _ => None,
                    };
                    self.global.push(GlobalOriginal {
                        name: (*name).to_owned(),
                        value,
                    });
                }
                Change::DeleteLayer(v) => {
                    let known = self
                        .layers
                        .iter()
                        .any(|l| l.hive == v.hive && l.path.eq_ignore_ascii_case(&v.path));
                    if !known {
                        self.layers.push(v.clone());
                    }
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.global.is_empty() && self.layers.is_empty()
    }

    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }

    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(hive: Hive, path: &str, data: &str) -> LayerValue {
        LayerValue {
            hive,
            path: path.into(),
            data: data.into(),
        }
    }

    const FN_EXE: &str = r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe";

    #[test]
    fn default_looking_global_values_are_fine() {
        // This is what an untouched Windows 11 PC reported during Phase 7.
        let g = GlobalFso {
            fse_behavior_mode: Some(2),
            honor_user: Some(0),
            dxgi_honor: Some(0),
        };
        assert!(!g.disabled());
        assert!(!GlobalFso::default().disabled(), "missing values are fine");
    }

    #[test]
    fn tweak_tool_setups_count_as_disabled() {
        let honor = GlobalFso {
            fse_behavior_mode: Some(2),
            honor_user: Some(1),
            dxgi_honor: None,
        };
        assert!(honor.disabled());
        let dxgi = GlobalFso {
            dxgi_honor: Some(1),
            ..GlobalFso::default()
        };
        assert!(dxgi.disabled());
        let honor_without_mode = GlobalFso {
            fse_behavior_mode: Some(0),
            honor_user: Some(1),
            dxgi_honor: Some(0),
        };
        assert!(!honor_without_mode.disabled());
    }

    #[test]
    fn global_fix_resets_only_the_switches_that_are_on() {
        let g = GlobalFso {
            fse_behavior_mode: Some(2),
            honor_user: Some(1),
            dxgi_honor: Some(1),
        };
        assert_eq!(
            global_fix(&g),
            [
                Change::SetGlobal {
                    name: HONOR_USER_FSE,
                    value: 0
                },
                Change::SetGlobal {
                    name: DXGI_HONOR_FSE,
                    value: 0
                },
            ]
        );
        let only_dxgi = GlobalFso {
            dxgi_honor: Some(1),
            ..GlobalFso::default()
        };
        assert_eq!(
            global_fix(&only_dxgi),
            [Change::SetGlobal {
                name: DXGI_HONOR_FSE,
                value: 0
            }]
        );
        assert!(global_fix(&GlobalFso::default()).is_empty());
    }

    #[test]
    fn flags_drop_markers() {
        let v = layer(
            Hive::Hkcu,
            FN_EXE,
            "~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE",
        );
        assert_eq!(v.flags(), [DISABLE_FSO_FLAG, "HIGHDPIAWARE"]);
        assert!(layer(Hive::Hkcu, FN_EXE, "~").flags().is_empty());
        assert_eq!(
            layer(Hive::Hklm, FN_EXE, "$ ~ RUNASADMIN").flags(),
            ["RUNASADMIN"]
        );
    }

    #[test]
    fn exe_match_uses_the_file_name_only() {
        assert!(is_watched_exe(FN_EXE, &FORTNITE_EXES));
        assert!(is_watched_exe(
            r"D:\Games\fortnite\fortnitelauncher.EXE",
            &FORTNITE_EXES
        ));
        assert!(is_watched_exe("D:/x/FortniteLauncher.exe", &FORTNITE_EXES));
        assert!(!is_watched_exe(
            r"C:\x\NotFortniteLauncher.exe",
            &FORTNITE_EXES
        ));
        assert!(!is_watched_exe(
            r"C:\FortniteLauncher.exe\other.exe",
            &FORTNITE_EXES
        ));
    }

    #[test]
    fn check_sorts_items_into_red_and_green() {
        let layers = [
            layer(Hive::Hklm, FN_EXE, "~ RUNASADMIN"),
            layer(
                Hive::Hkcu,
                r"C:\Other\game.exe",
                "~ DISABLEDXMAXIMIZEDWINDOWEDMODE",
            ),
            layer(Hive::Hkcu, FN_EXE, "~ DISABLEDXMAXIMIZEDWINDOWEDMODE"),
            layer(Hive::Hkcu, r"D:\FN\FortniteLauncher.exe", "~"),
        ];
        let r = check(GlobalFso::default(), &layers, &FORTNITE_EXES);
        assert_eq!(r.flagged.len(), 2);
        assert_eq!(r.flagged[0].value.hive, Hive::Hkcu, "HKCU first");
        assert_eq!(r.flagged[0].flags, [DISABLE_FSO_FLAG]);
        assert_eq!(r.flagged[1].value.hive, Hive::Hklm);
        assert_eq!(r.clean.len(), 1);
        assert!(!r.all_ok());
        assert!(check(GlobalFso::default(), &[], &FORTNITE_EXES).all_ok());
    }

    #[test]
    fn backup_keeps_the_first_original_and_round_trips() {
        let g = GlobalFso {
            fse_behavior_mode: Some(2),
            honor_user: Some(1),
            dxgi_honor: None,
        };
        let v = layer(Hive::Hklm, FN_EXE, "~ DISABLEDXMAXIMIZEDWINDOWEDMODE");
        let mut b = Backup::default();
        assert!(b.is_empty());
        b.record(
            &g,
            &[
                Change::SetGlobal {
                    name: HONOR_USER_FSE,
                    value: 0,
                },
                Change::SetGlobal {
                    name: DXGI_HONOR_FSE,
                    value: 0,
                },
                Change::DeleteLayer(v.clone()),
            ],
        );
        // A second fix after the first must not overwrite the originals.
        let after = GlobalFso {
            honor_user: Some(0),
            dxgi_honor: Some(0),
            ..g
        };
        b.record(
            &after,
            &[
                Change::SetGlobal {
                    name: HONOR_USER_FSE,
                    value: 0,
                },
                Change::DeleteLayer(v.clone()),
            ],
        );
        assert_eq!(
            b.global,
            [
                GlobalOriginal {
                    name: HONOR_USER_FSE.into(),
                    value: Some(1)
                },
                GlobalOriginal {
                    name: DXGI_HONOR_FSE.into(),
                    value: None
                },
            ]
        );
        assert_eq!(b.layers, [v]);
        let text = b.to_toml().expect("serialize");
        assert_eq!(Backup::from_toml(&text).expect("parse"), b);
    }
}
