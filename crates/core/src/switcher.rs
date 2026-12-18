//! Which crosshair is shown: a pure state machine (PLAN.md §4.3, §4.4, §6).
//!
//! The app feeds it input events and foreground changes; it answers with
//! what to show. No Win32 here, so every rule is unit tested.
//!
//! Resolution order:
//! 1. Aim action, while active (hold: button held; toggle: flipped on) and
//!    allowed (`only_in_games` needs a game rule in the foreground).
//! 2. A manual pick from the "next profile" hotkey (cleared by a slot key).
//! 3. The focused game's last selected slot.
//! 4. The default profile.

use crate::config::{AimActionKind, AimMode, Config, HIDDEN_PROFILE};
use crate::keys::Key;

/// What the overlay should show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Hidden,
    Profile(String),
}

/// One wheel notch.
pub const WHEEL_NOTCH: i32 = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Hidden,
    Profile(String),
}

impl Target {
    fn from_name(name: &str) -> Self {
        if name == HIDDEN_PROFILE {
            Self::Hidden
        } else {
            Self::Profile(name.to_owned())
        }
    }

    fn shown(&self) -> Shown {
        match self {
            Self::Hidden => Shown::Hidden,
            Self::Profile(name) => Shown::Profile(name.clone()),
        }
    }
}

#[derive(Debug, Clone)]
struct Rule {
    exes: Vec<String>,
    bindings: Vec<(Key, Target)>,
    track_wheel: bool,
    /// Index into `bindings` of the last selected slot.
    slot: Option<usize>,
}

#[derive(Debug, Clone)]
struct Aim {
    button: Key,
    target: Target,
    toggle: bool,
    only_in_games: bool,
}

#[derive(Debug, Clone)]
pub struct Switcher {
    rules: Vec<Rule>,
    aim: Option<Aim>,
    default: String,
    profiles: Vec<String>,
    /// Index into `rules` of the game in the foreground.
    foreground: Option<usize>,
    aim_active: bool,
    /// Aim button currently held (so key auto-repeat can't re-toggle).
    aim_held: bool,
    /// Pick from the "next profile" hotkey; cleared by slot keys.
    manual: Option<String>,
    wheel_acc: i32,
}

impl Switcher {
    /// Builds a switcher from a validated config. Disabled rules and
    /// unparseable keys are skipped.
    pub fn new(config: &Config) -> Self {
        let rules = config
            .game_rules
            .iter()
            .filter(|r| r.enabled)
            .map(|r| Rule {
                exes: r.exes.clone(),
                bindings: r
                    .bindings
                    .iter()
                    .filter_map(|b| Some((b.key.parse().ok()?, Target::from_name(&b.profile))))
                    .collect(),
                track_wheel: r.track_mouse_wheel,
                slot: None,
            })
            .collect();

        let a = &config.aim_action;
        let aim = if a.enabled {
            a.button.parse().ok().map(|button| Aim {
                button,
                target: match a.action {
                    AimActionKind::Hide => Target::Hidden,
                    AimActionKind::Switch => Target::Profile(a.switch_to.clone()),
                },
                toggle: a.mode == AimMode::Toggle,
                only_in_games: a.only_in_games,
            })
        } else {
            None
        };

        Self {
            rules,
            aim,
            default: config.default_profile.clone(),
            profiles: config.profiles.iter().map(|p| p.name.clone()).collect(),
            foreground: None,
            aim_active: false,
            aim_held: false,
            manual: None,
            wheel_acc: 0,
        }
    }

    /// What to show right now.
    pub fn shown(&self) -> Shown {
        if let Some(aim) = &self.aim
            && self.aim_active
            && (!aim.only_in_games || self.in_game())
        {
            return aim.target.shown();
        }
        self.base().shown()
    }

    /// What to show ignoring the aim action.
    fn base(&self) -> Target {
        if let Some(name) = &self.manual {
            return Target::Profile(name.clone());
        }
        if let Some(rule) = self.foreground.and_then(|i| self.rules.get(i))
            && let Some((_, target)) = rule.slot.and_then(|s| rule.bindings.get(s))
        {
            return target.clone();
        }
        Target::Profile(self.default.clone())
    }

    /// True while a game rule's exe is in the foreground.
    pub fn in_game(&self) -> bool {
        self.foreground.is_some()
    }

    /// True when the switcher needs mouse events (aim button is a mouse
    /// button, or a rule tracks the wheel).
    pub fn needs_mouse(&self) -> bool {
        self.aim
            .as_ref()
            .is_some_and(|a| matches!(a.button, Key::Mouse(_)))
            || self.rules.iter().any(|r| r.track_wheel)
    }

    /// Runs `change` and reports whether `shown()` differs afterwards.
    fn changed(&mut self, change: impl FnOnce(&mut Self)) -> bool {
        let before = self.shown();
        change(self);
        self.shown() != before
    }

    /// The foreground window's exe file name changed (`None` = unknown).
    /// Returns true if `shown()` changed.
    pub fn on_foreground(&mut self, exe: Option<&str>) -> bool {
        let index = exe.and_then(|exe| {
            self.rules
                .iter()
                .position(|r| r.exes.iter().any(|e| e.eq_ignore_ascii_case(exe)))
        });
        self.changed(|s| {
            if index != s.foreground {
                s.foreground = index;
                s.wheel_acc = 0;
                if s.aim.as_ref().is_some_and(|a| a.toggle) {
                    s.aim_active = false; // don't come back to a stuck toggle
                }
            }
        })
    }

    /// A key or mouse button went down or up. Returns true if `shown()` changed.
    pub fn on_key(&mut self, key: Key, down: bool) -> bool {
        self.changed(|s| {
            s.update_aim(key, down);
            if down
                && let Some(rule) = s.foreground.and_then(|i| s.rules.get_mut(i))
                && let Some(slot) = rule.bindings.iter().position(|(k, _)| *k == key)
            {
                rule.slot = Some(slot);
                s.manual = None;
            }
        })
    }

    fn update_aim(&mut self, key: Key, down: bool) {
        let in_game = self.in_game();
        let Some(aim) = &self.aim else { return };
        if aim.button != key {
            return;
        }
        let allowed = !aim.only_in_games || in_game;
        let fresh_press = down && !self.aim_held;
        self.aim_held = down;
        if aim.toggle {
            if fresh_press && allowed {
                self.aim_active = !self.aim_active;
            }
        } else if !down {
            self.aim_active = false; // always release, even if focus moved
        } else if allowed {
            self.aim_active = true;
        }
    }

    /// Mouse wheel moved (positive = away from the user). Returns true if
    /// `shown()` changed.
    pub fn on_wheel(&mut self, delta: i16) -> bool {
        self.changed(|s| {
            let Some(rule) = s.foreground.and_then(|i| s.rules.get_mut(i)) else {
                return;
            };
            let count = rule.bindings.len();
            if !rule.track_wheel || count == 0 {
                return;
            }
            s.wheel_acc += i32::from(delta);
            while s.wheel_acc.abs() >= WHEEL_NOTCH {
                // Wheel down (toward the user) = next slot, like most games.
                let next = s.wheel_acc < 0;
                s.wheel_acc += if next { WHEEL_NOTCH } else { -WHEEL_NOTCH };
                rule.slot = Some(match (rule.slot, next) {
                    (None, true) => 0,
                    (None, false) => count - 1,
                    (Some(i), true) => (i + 1) % count,
                    (Some(i), false) => (i + count - 1) % count,
                });
                s.manual = None;
            }
        })
    }

    /// "Next profile" hotkey: shows the profile after the current one.
    /// Returns true if `shown()` changed.
    pub fn next_profile(&mut self) -> bool {
        self.changed(|s| {
            let current = match s.base() {
                Target::Profile(name) => name,
                Target::Hidden => s.default.clone(),
            };
            let index = s.profiles.iter().position(|p| *p == current);
            let next = index.map_or(0, |i| (i + 1) % s.profiles.len().max(1));
            s.manual = s.profiles.get(next).cloned();
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AimAction, Binding};
    use crate::keys::MouseButton;
    use crate::presets::FORTNITE_EXE;

    const RMB: Key = Key::Mouse(MouseButton::Right);

    /// The pre-simple-page defaults: Fortnite slots and the aim dot on.
    fn classic() -> Config {
        let mut c = crate::legacy::migrate::old_default_config();
        c.set_slots_enabled(true);
        c.set_aim_dot_enabled(true);
        c
    }

    fn profile(name: &str) -> Shown {
        Shown::Profile(name.into())
    }

    fn fortnite() -> Switcher {
        let mut s = Switcher::new(&classic());
        s.on_foreground(Some(FORTNITE_EXE));
        s
    }

    fn press(s: &mut Switcher, key: Key) -> bool {
        let changed = s.on_key(key, true);
        s.on_key(key, false);
        changed
    }

    #[test]
    fn starts_on_default_profile() {
        let s = Switcher::new(&classic());
        assert_eq!(s.shown(), profile("Classic Dot"));
        assert!(!s.in_game());
    }

    #[test]
    fn slot_keys_switch_in_game() {
        let mut s = fortnite();
        assert!(s.in_game());
        assert_eq!(s.shown(), profile("Classic Dot"), "no slot picked yet");
        assert!(press(&mut s, Key::Char('1')));
        assert_eq!(s.shown(), profile("Shotgun Ring"));
        press(&mut s, Key::Char('2'));
        assert_eq!(s.shown(), profile("Cross + Dot (AR)"));
        press(&mut s, Key::Char('3'));
        assert_eq!(s.shown(), profile("Thin Cross (SMG)"));
    }

    #[test]
    fn unbound_keys_and_key_ups_change_nothing() {
        let mut s = fortnite();
        press(&mut s, Key::Char('1'));
        assert!(!press(&mut s, Key::Char('Q')));
        assert!(!s.on_key(Key::Char('1'), false));
        assert_eq!(s.shown(), profile("Shotgun Ring"));
    }

    #[test]
    fn exe_match_is_case_insensitive() {
        let mut s = Switcher::new(&classic());
        s.on_foreground(Some("fortniteclient-win64-shipping.EXE"));
        assert!(s.in_game());
    }

    #[test]
    fn slot_keys_do_nothing_outside_the_game() {
        let mut s = Switcher::new(&classic());
        s.on_foreground(Some("Discord.exe"));
        assert!(!press(&mut s, Key::Char('1')));
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn leaving_the_game_shows_default_and_returning_restores_the_slot() {
        let mut s = fortnite();
        press(&mut s, Key::Char('1'));
        assert!(s.on_foreground(Some("Discord.exe")));
        assert_eq!(s.shown(), profile("Classic Dot"));
        assert!(s.on_foreground(Some(FORTNITE_EXE)));
        assert_eq!(s.shown(), profile("Shotgun Ring"));
        assert!(
            s.on_foreground(None),
            "unknown foreground counts as not in game"
        );
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn hidden_binding_hides() {
        let mut s = fortnite();
        press(&mut s, Key::Char('F'));
        assert_eq!(s.shown(), Shown::Hidden);
        press(&mut s, Key::Char('4'));
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn disabled_rule_is_ignored() {
        let mut config = classic();
        config.game_rules[0].enabled = false;
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        assert!(!s.in_game());
        assert!(!press(&mut s, Key::Char('1')));
    }

    #[test]
    fn aim_hold_switches_while_held() {
        let mut s = fortnite();
        press(&mut s, Key::Char('2'));
        assert!(s.on_key(RMB, true));
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
        assert!(s.on_key(RMB, false));
        assert_eq!(s.shown(), profile("Cross + Dot (AR)"));
    }

    #[test]
    fn slot_change_while_aiming_applies_after_release() {
        let mut s = fortnite();
        press(&mut s, Key::Char('2'));
        s.on_key(RMB, true);
        assert!(!press(&mut s, Key::Char('1')), "aim still wins");
        s.on_key(RMB, false);
        assert_eq!(s.shown(), profile("Shotgun Ring"));
    }

    #[test]
    fn aim_toggle_flips_on_each_press() {
        let mut config = classic();
        config.aim_action.mode = AimMode::Toggle;
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        press(&mut s, RMB);
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
        press(&mut s, RMB);
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn aim_toggle_ignores_key_auto_repeat() {
        let mut config = classic();
        config.aim_action.mode = AimMode::Toggle;
        config.aim_action.button = "Alt".into();
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        s.on_key(Key::Alt, true);
        s.on_key(Key::Alt, true); // repeat
        s.on_key(Key::Alt, true); // repeat
        s.on_key(Key::Alt, false);
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
    }

    #[test]
    fn aim_toggle_resets_when_the_game_loses_focus() {
        let mut config = classic();
        config.aim_action.mode = AimMode::Toggle;
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        press(&mut s, RMB);
        s.on_foreground(Some("Discord.exe"));
        s.on_foreground(Some(FORTNITE_EXE));
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn aim_hide_hides_while_held() {
        let mut config = classic();
        config.aim_action.action = AimActionKind::Hide;
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        s.on_key(RMB, true);
        assert_eq!(s.shown(), Shown::Hidden);
        s.on_key(RMB, false);
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn aim_only_in_games_ignores_desktop_clicks() {
        let mut s = Switcher::new(&classic());
        s.on_foreground(Some("explorer.exe"));
        assert!(!s.on_key(RMB, true));
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn aim_everywhere_when_not_only_in_games() {
        let mut config = classic();
        config.aim_action.only_in_games = false;
        let mut s = Switcher::new(&config);
        s.on_foreground(Some("explorer.exe"));
        assert!(s.on_key(RMB, true));
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
    }

    #[test]
    fn aim_disabled_does_nothing() {
        let config = Config {
            aim_action: AimAction {
                enabled: false,
                ..AimAction::default()
            },
            ..classic()
        };
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        assert!(!s.on_key(RMB, true));
        assert!(!s.needs_mouse());
    }

    #[test]
    fn aim_button_can_be_a_key() {
        let mut config = classic();
        config.aim_action.button = "Alt".into();
        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        assert!(!s.on_key(RMB, true));
        assert!(s.on_key(Key::Alt, true));
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
        assert!(!s.needs_mouse(), "keyboard aim button needs no mouse hook");
    }

    #[test]
    fn wheel_tracking_is_off_by_default() {
        let mut s = fortnite();
        press(&mut s, Key::Char('1'));
        assert!(!s.on_wheel(-120));
        assert_eq!(s.shown(), profile("Shotgun Ring"));
    }

    fn wheel_config() -> Config {
        let mut config = classic();
        config.game_rules[0].track_mouse_wheel = true;
        config
    }

    #[test]
    fn wheel_moves_through_bindings_in_order() {
        let mut s = Switcher::new(&wheel_config());
        assert!(s.needs_mouse());
        s.on_foreground(Some(FORTNITE_EXE));
        press(&mut s, Key::Char('1'));
        assert!(s.on_wheel(-120), "wheel down = next slot");
        assert_eq!(s.shown(), profile("Cross + Dot (AR)"));
        s.on_wheel(120);
        assert_eq!(s.shown(), profile("Shotgun Ring"));
        s.on_wheel(120); // wraps to the last binding (F = hidden)
        assert_eq!(s.shown(), Shown::Hidden);
        s.on_wheel(-120); // and back around to slot 1
        assert_eq!(s.shown(), profile("Shotgun Ring"));
    }

    #[test]
    fn wheel_accumulates_small_high_resolution_steps() {
        let mut s = Switcher::new(&wheel_config());
        s.on_foreground(Some(FORTNITE_EXE));
        press(&mut s, Key::Char('1'));
        assert!(!s.on_wheel(-60));
        assert!(s.on_wheel(-60));
        assert_eq!(s.shown(), profile("Cross + Dot (AR)"));
    }

    #[test]
    fn wheel_does_nothing_outside_the_game() {
        let mut s = Switcher::new(&wheel_config());
        s.on_foreground(Some("Discord.exe"));
        assert!(!s.on_wheel(-120));
    }

    #[test]
    fn next_profile_cycles_and_slot_key_takes_over_again() {
        let mut s = fortnite();
        assert!(s.next_profile());
        assert_eq!(s.shown(), profile("Big Dot"), "after Classic Dot");
        s.next_profile();
        assert_eq!(s.shown(), profile("Micro Dot (ADS)"));
        press(&mut s, Key::Char('1'));
        assert_eq!(s.shown(), profile("Shotgun Ring"));
    }

    #[test]
    fn next_profile_wraps_around() {
        let mut s = Switcher::new(&classic());
        for _ in 0..12 {
            s.next_profile();
        }
        assert_eq!(s.shown(), profile("Classic Dot"));
    }

    #[test]
    fn first_matching_binding_wins_and_custom_rules_work() {
        let mut config = classic();
        config.game_rules[0].bindings.insert(
            0,
            Binding {
                key: "1".into(),
                profile: HIDDEN_PROFILE.into(),
            },
        );
        let mut rule = config.game_rules[0].clone();
        rule.name = "Valorant".into();
        rule.exes = vec!["VALORANT-Win64-Shipping.exe".into()];
        rule.bindings = vec![Binding {
            key: "Mouse4".into(),
            profile: "Square".into(),
        }];
        config.game_rules.push(rule);

        let mut s = Switcher::new(&config);
        s.on_foreground(Some(FORTNITE_EXE));
        press(&mut s, Key::Char('1'));
        assert_eq!(s.shown(), Shown::Hidden);

        s.on_foreground(Some("VALORANT-Win64-Shipping.exe"));
        press(&mut s, Key::Mouse(MouseButton::X1));
        assert_eq!(s.shown(), profile("Square"));
    }
}
