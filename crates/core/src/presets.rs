//! Built-in, read-only crosshair library and the first-run config.
//!
//! Every preset is a recipe of layers. The 12 looks of v0.1.0 keep their
//! ids, names and exact layers (converted from `legacy::presets_v1`). Sizes
//! are pixels at 1080p / 100 % scale; layers have a 1 px black outline
//! unless noted.

use std::sync::OnceLock;

use crate::config::{
    AimAction, Arms, Binding, CONFIG_VERSION, Color, Config, DisplayMode, GameRule, HIDDEN_PROFILE,
    Hotkeys, Outline, Profile,
};
use crate::layers::{CrossShape, Glow, Layer, RingShape, Rotation, Shape, Tip};
use crate::legacy::{migrate, presets_v1};
use crate::slots::AIM_PROFILE;

/// Groups shown as chips in the crosshair library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Dot,
    Cross,
    Circle,
    TShape,
    Arrow,
    Glow,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Dot,
        Self::Cross,
        Self::Circle,
        Self::TShape,
        Self::Arrow,
        Self::Glow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dot => "Dot",
            Self::Cross => "Cross",
            Self::Circle => "Circle",
            Self::TShape => "T-Shape",
            Self::Arrow => "Arrow",
            Self::Glow => "Glow",
        }
    }
}

/// A built-in preset: a stable id, its name and group, and its layers.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub profile: Profile,
}

/// Fortnite's game executable.
pub const FORTNITE_EXE: &str = "FortniteClient-Win64-Shipping.exe";

/// Name of the main crosshair's profile in a new config.
pub const MAIN_PROFILE: &str = "My Crosshair";

/// All built-in presets, in display order (built once).
pub fn all() -> &'static [Preset] {
    static ALL: OnceLock<Vec<Preset>> = OnceLock::new();
    ALL.get_or_init(build_all)
}

/// Finds a preset by id.
pub fn by_id(id: &str) -> Option<&'static Preset> {
    all().iter().find(|p| p.id == id)
}

/// Presets whose name or category label contains `query` (ignoring case),
/// optionally only from one category. An empty query matches everything.
pub fn search(query: &str, category: Option<Category>) -> Vec<&'static Preset> {
    let q = query.trim().to_lowercase();
    all()
        .iter()
        .filter(|p| category.is_none_or(|c| p.category == c))
        .filter(|p| {
            q.is_empty()
                || p.name.to_lowercase().contains(&q)
                || p.category.label().to_lowercase().contains(&q)
        })
        .collect()
}

/// The editable Fortnite rule: slots 1–5 show `profile`, the pickaxe (F)
/// shows nothing.
pub fn fortnite_rule(profile: &str) -> GameRule {
    let bind = |key: &str, profile: &str| Binding {
        key: key.into(),
        profile: profile.into(),
    };
    let mut bindings: Vec<Binding> = ["1", "2", "3", "4", "5"]
        .into_iter()
        .map(|k| bind(k, profile))
        .collect();
    bindings.push(bind("F", HIDDEN_PROFILE));
    GameRule {
        name: "Fortnite".into(),
        enabled: true,
        exes: vec![FORTNITE_EXE.into()],
        track_mouse_wheel: false,
        bindings,
    }
}

/// The config written on first run: the main crosshair ("Cross + Dot" as
/// "My Crosshair") and the aiming dot, with weapon slots and the aiming dot
/// switched off. Presets are not copied in; the library shows them.
pub fn default_config() -> Config {
    let own = |id: &str, name: &str| {
        by_id(id).map(|p| Profile {
            name: name.into(),
            ..p.profile.clone()
        })
    };
    Config {
        version: CONFIG_VERSION,
        default_profile: MAIN_PROFILE.into(),
        display_mode: DisplayMode::Overlay,
        show_crosshair: true,
        hide_from_capture: false,
        start_with_windows: false,
        monitor: "primary".into(),
        scale_with_dpi: true,
        hotkeys: Hotkeys::default(),
        aim_action: AimAction {
            enabled: false,
            switch_to: AIM_PROFILE.into(),
            ..AimAction::default()
        },
        game_rules: vec![GameRule {
            enabled: false,
            ..fortnite_rule(MAIN_PROFILE)
        }],
        profiles: [
            own("cross_dot", MAIN_PROFILE),
            own("dot_micro", AIM_PROFILE),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

/// The v0.1.0 looks: (id, name, category).
const OLD: [(&str, &str, Category); 12] = [
    ("dot_classic", "Classic Dot", Category::Dot),
    ("dot_big", "Big Dot", Category::Dot),
    ("dot_micro", "Micro Dot (ADS)", Category::Dot),
    ("cross_static", "Static Cross", Category::Cross),
    ("cross_thin", "Thin Cross (SMG)", Category::Cross),
    ("cross_dot", "Cross + Dot (AR)", Category::Cross),
    ("t_shape", "T-Shape", Category::TShape),
    ("button", "Button", Category::Circle),
    ("locked_on", "Locked On", Category::Circle),
    ("shotgun_ring", "Shotgun Ring", Category::Circle),
    ("square", "Square", Category::Cross),
    ("zb_bright", "Zero Build Bright", Category::Cross),
];

type Recipe = fn(Color) -> Vec<Layer>;

/// New presets: (id, name, category, recipe, colour).
const NEW: &[(&str, &str, Category, Recipe, Color)] = &[
    (
        "locked_chevron",
        "Locked Chevron",
        Category::Arrow,
        locked_chevron,
        RED,
    ),
    ("pin_dot_lime", "Pin Dot Lime", Category::Dot, pin_dot, LIME),
    ("pin_dot_cyan", "Pin Dot Cyan", Category::Dot, pin_dot, CYAN),
    (
        "pin_dot_white",
        "Pin Dot White",
        Category::Dot,
        pin_dot,
        WHITE,
    ),
    ("pin_dot_red", "Pin Dot Red", Category::Dot, pin_dot, RED),
    (
        "ringed_dot_lime",
        "Ringed Dot Lime",
        Category::Dot,
        ringed_dot,
        LIME,
    ),
    (
        "ringed_dot_pink",
        "Ringed Dot Pink",
        Category::Dot,
        ringed_dot,
        PINK,
    ),
    (
        "ringed_dot_yellow",
        "Ringed Dot Yellow",
        Category::Dot,
        ringed_dot,
        YELLOW,
    ),
    (
        "ringed_dot_cyan",
        "Ringed Dot Cyan",
        Category::Dot,
        ringed_dot,
        CYAN,
    ),
    (
        "hollow_dot_cyan",
        "Hollow Dot Cyan",
        Category::Dot,
        hollow_dot,
        CYAN,
    ),
    (
        "hollow_dot_white",
        "Hollow Dot White",
        Category::Dot,
        hollow_dot,
        WHITE,
    ),
    (
        "diamond_dot_lime",
        "Diamond Dot Lime",
        Category::Dot,
        diamond_dot,
        LIME,
    ),
    (
        "diamond_dot_red",
        "Diamond Dot Red",
        Category::Dot,
        diamond_dot,
        RED,
    ),
    (
        "dot_frame_lime",
        "Dot Frame Lime",
        Category::Dot,
        dot_frame,
        LIME,
    ),
    (
        "dot_frame_white",
        "Dot Frame White",
        Category::Dot,
        dot_frame,
        WHITE,
    ),
    ("plus_green", "Plus Green", Category::Cross, plus, GREEN),
    ("plus_cyan", "Plus Cyan", Category::Cross, plus, CYAN),
    ("plus_yellow", "Plus Yellow", Category::Cross, plus, YELLOW),
    ("plus_lime", "Plus Lime", Category::Cross, plus, LIME),
    (
        "gap_cross_lime",
        "Gap Cross Lime",
        Category::Cross,
        gap_cross,
        LIME,
    ),
    (
        "gap_cross_pink",
        "Gap Cross Pink",
        Category::Cross,
        gap_cross,
        PINK,
    ),
    (
        "gap_cross_white",
        "Gap Cross White",
        Category::Cross,
        gap_cross,
        WHITE,
    ),
    (
        "long_cross_white",
        "Long Cross White",
        Category::Cross,
        long_cross,
        WHITE,
    ),
    (
        "long_cross_cyan",
        "Long Cross Cyan",
        Category::Cross,
        long_cross,
        CYAN,
    ),
    ("x_cross_red", "X Cross Red", Category::Cross, x_cross, RED),
    (
        "x_cross_lime",
        "X Cross Lime",
        Category::Cross,
        x_cross,
        LIME,
    ),
    (
        "x_cross_cyan",
        "X Cross Cyan",
        Category::Cross,
        x_cross,
        CYAN,
    ),
    ("x_dot_cyan", "X Dot Cyan", Category::Cross, x_dot, CYAN),
    (
        "x_dot_yellow",
        "X Dot Yellow",
        Category::Cross,
        x_dot,
        YELLOW,
    ),
    (
        "box_cross_lime",
        "Box Cross Lime",
        Category::Cross,
        box_cross,
        LIME,
    ),
    (
        "box_cross_white",
        "Box Cross White",
        Category::Cross,
        box_cross,
        WHITE,
    ),
    (
        "micro_cross_green",
        "Micro Cross Green",
        Category::Cross,
        micro_cross,
        GREEN,
    ),
    (
        "micro_cross_pink",
        "Micro Cross Pink",
        Category::Cross,
        micro_cross,
        PINK,
    ),
    ("t_bar_green", "T-Bar Green", Category::TShape, t_bar, GREEN),
    ("t_bar_cyan", "T-Bar Cyan", Category::TShape, t_bar, CYAN),
    ("t_bar_pink", "T-Bar Pink", Category::TShape, t_bar, PINK),
    (
        "t_bar_yellow",
        "T-Bar Yellow",
        Category::TShape,
        t_bar,
        YELLOW,
    ),
    (
        "t_thin_white",
        "Thin T White",
        Category::TShape,
        t_thin,
        WHITE,
    ),
    ("t_thin_lime", "Thin T Lime", Category::TShape, t_thin, LIME),
    ("t_thin_red", "Thin T Red", Category::TShape, t_thin, RED),
    ("t_wide_lime", "Wide T Lime", Category::TShape, t_wide, LIME),
    ("t_wide_cyan", "Wide T Cyan", Category::TShape, t_wide, CYAN),
    (
        "inverted_t_lime",
        "Inverted T Lime",
        Category::TShape,
        inverted_t,
        LIME,
    ),
    (
        "inverted_t_orange",
        "Inverted T Orange",
        Category::TShape,
        inverted_t,
        ORANGE,
    ),
    (
        "scope_ring_lime",
        "Scope Ring Lime",
        Category::Circle,
        scope_ring,
        LIME,
    ),
    (
        "scope_ring_cyan",
        "Scope Ring Cyan",
        Category::Circle,
        scope_ring,
        CYAN,
    ),
    (
        "scope_ring_red",
        "Scope Ring Red",
        Category::Circle,
        scope_ring,
        RED,
    ),
    (
        "scope_ring_white",
        "Scope Ring White",
        Category::Circle,
        scope_ring,
        WHITE,
    ),
    ("halo_white", "Halo White", Category::Circle, halo, WHITE),
    ("halo_pink", "Halo Pink", Category::Circle, halo, PINK),
    ("halo_yellow", "Halo Yellow", Category::Circle, halo, YELLOW),
    ("halo_lime", "Halo Lime", Category::Circle, halo, LIME),
    (
        "double_ring_cyan",
        "Double Ring Cyan",
        Category::Circle,
        double_ring,
        CYAN,
    ),
    (
        "double_ring_lime",
        "Double Ring Lime",
        Category::Circle,
        double_ring,
        LIME,
    ),
    (
        "dashed_ring_yellow",
        "Dashed Ring Yellow",
        Category::Circle,
        dashed_ring,
        YELLOW,
    ),
    (
        "dashed_ring_white",
        "Dashed Ring White",
        Category::Circle,
        dashed_ring,
        WHITE,
    ),
    (
        "dashed_ring_cyan",
        "Dashed Ring Cyan",
        Category::Circle,
        dashed_ring,
        CYAN,
    ),
    (
        "ring_cross_green",
        "Ring Cross Green",
        Category::Circle,
        ring_cross,
        GREEN,
    ),
    (
        "ring_cross_red",
        "Ring Cross Red",
        Category::Circle,
        ring_cross,
        RED,
    ),
    (
        "chevron_lock_lime",
        "Chevron Lock Lime",
        Category::Arrow,
        chevron_lock,
        LIME,
    ),
    (
        "chevron_lock_cyan",
        "Chevron Lock Cyan",
        Category::Arrow,
        chevron_lock,
        CYAN,
    ),
    (
        "chevron_lock_white",
        "Chevron Lock White",
        Category::Arrow,
        chevron_lock,
        WHITE,
    ),
    (
        "chevron_lock_red",
        "Chevron Lock Red",
        Category::Arrow,
        chevron_lock,
        RED,
    ),
    (
        "arrowhead_red",
        "Arrowhead Red",
        Category::Arrow,
        arrowhead,
        RED,
    ),
    (
        "arrowhead_lime",
        "Arrowhead Lime",
        Category::Arrow,
        arrowhead,
        LIME,
    ),
    (
        "arrowhead_yellow",
        "Arrowhead Yellow",
        Category::Arrow,
        arrowhead,
        YELLOW,
    ),
    (
        "arrowhead_cyan",
        "Arrowhead Cyan",
        Category::Arrow,
        arrowhead,
        CYAN,
    ),
    (
        "pointer_cross_cyan",
        "Pointer Cross Cyan",
        Category::Arrow,
        pointer_cross,
        CYAN,
    ),
    (
        "pointer_cross_pink",
        "Pointer Cross Pink",
        Category::Arrow,
        pointer_cross,
        PINK,
    ),
    (
        "outward_arrows_lime",
        "Outward Arrows Lime",
        Category::Arrow,
        outward_arrows,
        LIME,
    ),
    (
        "outward_arrows_orange",
        "Outward Arrows Orange",
        Category::Arrow,
        outward_arrows,
        ORANGE,
    ),
    (
        "target_arrows_red",
        "Target Arrows Red",
        Category::Arrow,
        target_arrows,
        RED,
    ),
    (
        "target_arrows_lime",
        "Target Arrows Lime",
        Category::Arrow,
        target_arrows,
        LIME,
    ),
    (
        "neon_dot_lime",
        "Neon Dot Lime",
        Category::Glow,
        neon_dot,
        LIME,
    ),
    (
        "neon_dot_cyan",
        "Neon Dot Cyan",
        Category::Glow,
        neon_dot,
        CYAN,
    ),
    (
        "neon_dot_pink",
        "Neon Dot Pink",
        Category::Glow,
        neon_dot,
        PINK,
    ),
    (
        "neon_dot_red",
        "Neon Dot Red",
        Category::Glow,
        neon_dot,
        RED,
    ),
    (
        "neon_dot_purple",
        "Neon Dot Purple",
        Category::Glow,
        neon_dot,
        PURPLE,
    ),
    (
        "neon_cross_lime",
        "Neon Cross Lime",
        Category::Glow,
        neon_cross,
        LIME,
    ),
    (
        "neon_cross_cyan",
        "Neon Cross Cyan",
        Category::Glow,
        neon_cross,
        CYAN,
    ),
    (
        "neon_cross_pink",
        "Neon Cross Pink",
        Category::Glow,
        neon_cross,
        PINK,
    ),
    (
        "neon_cross_orange",
        "Neon Cross Orange",
        Category::Glow,
        neon_cross,
        ORANGE,
    ),
    (
        "neon_ring_cyan",
        "Neon Ring Cyan",
        Category::Glow,
        neon_ring,
        CYAN,
    ),
    (
        "neon_ring_lime",
        "Neon Ring Lime",
        Category::Glow,
        neon_ring,
        LIME,
    ),
    (
        "neon_ring_purple",
        "Neon Ring Purple",
        Category::Glow,
        neon_ring,
        PURPLE,
    ),
    (
        "neon_ring_pink",
        "Neon Ring Pink",
        Category::Glow,
        neon_ring,
        PINK,
    ),
    (
        "neon_scope_lime",
        "Neon Scope Lime",
        Category::Glow,
        neon_scope,
        LIME,
    ),
    (
        "neon_scope_red",
        "Neon Scope Red",
        Category::Glow,
        neon_scope,
        RED,
    ),
    ("neon_t_cyan", "Neon T Cyan", Category::Glow, neon_t, CYAN),
    (
        "neon_t_yellow",
        "Neon T Yellow",
        Category::Glow,
        neon_t,
        YELLOW,
    ),
    ("neon_lock", "Neon Lock", Category::Glow, neon_lock, RED),
];

const LIME: Color = Color::rgb(0xC8, 0xFF, 0x3D);
const CYAN: Color = Color::rgb(0x00, 0xFF, 0xFF);
const RED: Color = Color::rgb(0xFF, 0x30, 0x30);
const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);
const YELLOW: Color = Color::rgb(0xFF, 0xFF, 0x00);
const WHITE: Color = Color::WHITE;
const ORANGE: Color = Color::rgb(0xFF, 0x80, 0x00);
const GREEN: Color = Color::rgb(0x00, 0xFF, 0x00);
const PURPLE: Color = Color::rgb(0xB0, 0x26, 0xFF);

fn build_all() -> Vec<Preset> {
    let frozen = presets_v1::all();
    let old = OLD.iter().filter_map(|&(id, name, category)| {
        let (_, v1) = frozen.iter().find(|(i, _)| *i == id)?;
        Some(Preset {
            id,
            name,
            category,
            profile: Profile {
                saved: false,
                ..migrate::profile_from_v1(v1)
            },
        })
    });
    let new = NEW
        .iter()
        .map(|&(id, name, category, recipe, color)| Preset {
            id,
            name,
            category,
            profile: Profile {
                name: name.into(),
                layers: recipe(color),
                ..Profile::default()
            },
        });
    old.chain(new).collect()
}

// ---- layer helpers ----

fn lay(shape: Shape, color: Color) -> Layer {
    Layer {
        shape,
        color,
        ..Layer::default()
    }
}

fn dot(r: u32, c: Color) -> Layer {
    lay(Shape::Dot { radius: r }, c)
}

fn cross(length: u32, thickness: u32, gap: u32, c: Color) -> Layer {
    cross_with(length, thickness, gap, Arms::default(), Tip::Flat, c)
}

fn cross_with(length: u32, thickness: u32, gap: u32, arms: Arms, tip: Tip, c: Color) -> Layer {
    lay(
        Shape::Cross(CrossShape {
            length,
            thickness,
            gap,
            arms,
            tip,
        }),
        c,
    )
}

fn t_arms() -> Arms {
    Arms {
        top: false,
        ..Arms::default()
    }
}

fn ring(radius: u32, thickness: u32, segments: u8, segment_gap: u32, c: Color) -> Layer {
    lay(
        Shape::Ring(RingShape {
            radius,
            thickness,
            segments,
            segment_gap,
        }),
        c,
    )
}

fn brackets(size: u32, length: u32, thickness: u32, c: Color) -> Layer {
    lay(
        Shape::Brackets {
            size,
            length,
            thickness,
        },
        c,
    )
}

fn chevrons(distance: u32, size: u32, thickness: u32, c: Color) -> Layer {
    lay(
        Shape::Chevrons {
            distance,
            size,
            thickness,
        },
        c,
    )
}

fn arrows(distance: u32, length: u32, width: u32, c: Color) -> Layer {
    lay(
        Shape::Arrows {
            distance,
            length,
            width,
        },
        c,
    )
}

fn diagonal(mut l: Layer) -> Layer {
    l.rotation = Rotation::Diagonal;
    l
}

/// Neon: a soft glow and no black outline.
fn neon(mut l: Layer) -> Layer {
    l.glow = Glow {
        enabled: true,
        radius: 4,
        strength: 1.0,
    };
    l.outline = Outline {
        enabled: false,
        ..Outline::default()
    };
    l
}

// ---- recipes ----

fn pin_dot(c: Color) -> Vec<Layer> {
    vec![dot(1, c)]
}

fn ringed_dot(c: Color) -> Vec<Layer> {
    vec![ring(5, 1, 0, 0, c), dot(1, c)]
}

fn hollow_dot(c: Color) -> Vec<Layer> {
    vec![ring(3, 1, 0, 0, c)]
}

fn diamond_dot(c: Color) -> Vec<Layer> {
    vec![diagonal(lay(
        Shape::Square {
            size: 5,
            thickness: 3,
        },
        c,
    ))]
}

fn dot_frame(c: Color) -> Vec<Layer> {
    vec![brackets(14, 4, 1, c), dot(1, c)]
}

fn plus(c: Color) -> Vec<Layer> {
    vec![cross(5, 2, 0, c)]
}

fn gap_cross(c: Color) -> Vec<Layer> {
    vec![cross(6, 2, 5, c)]
}

fn long_cross(c: Color) -> Vec<Layer> {
    vec![cross(12, 2, 4, c)]
}

fn x_cross(c: Color) -> Vec<Layer> {
    vec![diagonal(cross(6, 2, 3, c))]
}

fn x_dot(c: Color) -> Vec<Layer> {
    vec![diagonal(cross(5, 2, 3, c)), dot(1, c)]
}

fn box_cross(c: Color) -> Vec<Layer> {
    vec![brackets(22, 5, 1, c), cross(4, 2, 3, c)]
}

fn micro_cross(c: Color) -> Vec<Layer> {
    vec![cross(3, 1, 2, c)]
}

fn t_bar(c: Color) -> Vec<Layer> {
    vec![cross_with(5, 2, 3, t_arms(), Tip::Flat, c), dot(1, c)]
}

fn t_thin(c: Color) -> Vec<Layer> {
    vec![cross_with(6, 1, 2, t_arms(), Tip::Flat, c)]
}

fn t_wide(c: Color) -> Vec<Layer> {
    vec![cross_with(8, 2, 4, t_arms(), Tip::Flat, c)]
}

fn inverted_t(c: Color) -> Vec<Layer> {
    let arms = Arms {
        bottom: false,
        ..Arms::default()
    };
    vec![cross_with(5, 2, 3, arms, Tip::Flat, c)]
}

fn scope_ring(c: Color) -> Vec<Layer> {
    vec![ring(16, 2, 4, 8, c), dot(1, c)]
}

fn halo(c: Color) -> Vec<Layer> {
    vec![ring(10, 2, 0, 0, c), dot(1, c)]
}

fn double_ring(c: Color) -> Vec<Layer> {
    vec![ring(16, 1, 0, 0, c), ring(8, 1, 0, 0, c)]
}

fn dashed_ring(c: Color) -> Vec<Layer> {
    vec![ring(14, 2, 8, 5, c)]
}

fn ring_cross(c: Color) -> Vec<Layer> {
    vec![ring(12, 1, 0, 0, c), cross(4, 2, 4, c)]
}

/// The user's own design: red arrows pointing in, cyan chevrons inside.
fn locked_chevron(arrow: Color) -> Vec<Layer> {
    vec![arrows(14, 8, 8, arrow), chevrons(6, 4, 2, CYAN)]
}

fn chevron_lock(c: Color) -> Vec<Layer> {
    vec![chevrons(6, 4, 2, c)]
}

fn arrowhead(c: Color) -> Vec<Layer> {
    vec![arrows(6, 6, 6, c)]
}

fn pointer_cross(c: Color) -> Vec<Layer> {
    vec![cross_with(8, 4, 4, Arms::default(), Tip::ArrowIn, c)]
}

fn outward_arrows(c: Color) -> Vec<Layer> {
    vec![cross_with(7, 3, 4, Arms::default(), Tip::ArrowOut, c)]
}

fn target_arrows(c: Color) -> Vec<Layer> {
    vec![ring(10, 1, 0, 0, c), arrows(14, 6, 6, c)]
}

fn neon_dot(c: Color) -> Vec<Layer> {
    vec![neon(dot(3, c))]
}

fn neon_cross(c: Color) -> Vec<Layer> {
    vec![neon(cross(5, 2, 3, c))]
}

fn neon_ring(c: Color) -> Vec<Layer> {
    vec![neon(ring(10, 2, 0, 0, c)), neon(dot(1, c))]
}

fn neon_scope(c: Color) -> Vec<Layer> {
    vec![neon(ring(16, 2, 4, 8, c)), neon(dot(1, c))]
}

fn neon_t(c: Color) -> Vec<Layer> {
    vec![neon(cross_with(5, 2, 3, t_arms(), Tip::Flat, c))]
}

fn neon_lock(arrow: Color) -> Vec<Layer> {
    vec![neon(arrows(14, 8, 8, arrow)), neon(chevrons(6, 4, 2, CYAN))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, HIDDEN_PROFILE};
    use crate::layers::Shape;

    const OLD_IDS: [&str; 12] = [
        "dot_classic",
        "dot_big",
        "dot_micro",
        "cross_static",
        "cross_thin",
        "cross_dot",
        "t_shape",
        "button",
        "locked_on",
        "shotgun_ring",
        "square",
        "zb_bright",
    ];

    #[test]
    fn at_least_100() {
        assert!(all().len() >= 100, "{}", all().len());
    }

    #[test]
    fn every_category_has_10() {
        for cat in Category::ALL {
            let n = all().iter().filter(|p| p.category == cat).count();
            assert!(n >= 10, "{} has {n}", cat.label());
        }
    }

    #[test]
    fn ids_and_names_unique() {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for p in all() {
            assert!(
                p.id.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "{} is not snake_case",
                p.id
            );
            assert!(ids.insert(p.id), "duplicate id {}", p.id);
            assert!(names.insert(p.name), "duplicate name {}", p.name);
            assert_eq!(p.profile.name, p.name);
            assert!(!p.profile.saved);
        }
    }

    #[test]
    fn locked_chevron_exists() {
        let p = by_id("locked_chevron").unwrap_or_else(|| panic!("missing"));
        assert_eq!(p.name, "Locked Chevron");
        assert_eq!(p.category, Category::Arrow);
        let red_arrows = p.profile.layers.iter().any(|l| {
            matches!(l.shape, Shape::Arrows { .. }) && l.color.r > 0xC0 && l.color.g < 0x60
        });
        let cyan_chevrons = p.profile.layers.iter().any(|l| {
            matches!(l.shape, Shape::Chevrons { .. }) && l.color.r < 0x40 && l.color.b > 0xC0
        });
        assert!(red_arrows && cyan_chevrons, "{:?}", p.profile.layers);
    }

    #[test]
    fn old_ids_still_exist() {
        let frozen = crate::legacy::presets_v1::all();
        for id in OLD_IDS {
            let p = by_id(id).unwrap_or_else(|| panic!("{id} is gone"));
            let (_, v1) = frozen
                .iter()
                .find(|(i, _)| *i == id)
                .unwrap_or_else(|| panic!("{id}"));
            let old = crate::legacy::migrate::profile_from_v1(v1);
            assert_eq!(p.name, old.name, "{id}");
            assert_eq!(p.profile.layers, old.layers, "{id} looks different");
        }
    }

    #[test]
    fn every_preset_renders_at_1_and_2() {
        for p in all() {
            p.profile
                .validate()
                .unwrap_or_else(|e| panic!("{}: {e}", p.id));
            for scale in [1.0, 2.0] {
                let r = crate::render::render(&p.profile, scale, None)
                    .unwrap_or_else(|e| panic!("{} at {scale}: {e}", p.id));
                assert!(r.bgra.iter().any(|&b| b != 0), "{} is blank", p.id);
            }
        }
    }

    #[test]
    fn every_preset_fits_256px_at_1x() {
        for p in all() {
            let r = crate::render::render(&p.profile, 1.0, None)
                .unwrap_or_else(|e| panic!("{}: {e}", p.id));
            assert!(r.width <= 256, "{} is {} px", p.id, r.width);
        }
    }

    #[test]
    fn search_is_case_insensitive() {
        let hits = search("LOCKED", None);
        assert!(hits.iter().any(|p| p.id == "locked_chevron"));
        assert!(hits.iter().any(|p| p.id == "locked_on"));
        let glow = search("glow", None);
        assert!(glow.len() >= 10, "category label matches too");
        let dots = search("", Some(Category::Dot));
        assert!(dots.iter().all(|p| p.category == Category::Dot));
        assert_eq!(search("", None).len(), all().len());
        assert!(search("zzzz", None).is_empty());
    }

    #[test]
    fn by_id_finds_and_misses() {
        assert_eq!(by_id("t_shape").map(|p| p.name), Some("T-Shape"));
        assert!(by_id("nope").is_none());
    }

    #[test]
    fn default_config_is_small_and_valid() {
        let c = default_config();
        c.validate().unwrap_or_else(|e| panic!("{e}"));
        let names: Vec<_> = c.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["My Crosshair", crate::slots::AIM_PROFILE]);
        assert_eq!(c.default_profile, "My Crosshair");
        let main = &c.profiles[0];
        assert_eq!(
            main.layers,
            by_id("cross_dot")
                .map(|p| p.profile.layers.clone())
                .unwrap_or_default()
        );
        assert!(!c.game_rules[0].enabled, "Fortnite rule starts off");
        assert!(!c.aim_action.enabled);
        assert!(c.show_crosshair);
        assert_eq!(c.aim_action.switch_to, crate::slots::AIM_PROFILE);
    }

    #[test]
    fn fortnite_rule_points_slots_at_the_given_profile() {
        let rule = fortnite_rule("Mine");
        assert_eq!(rule.name, "Fortnite");
        assert_eq!(rule.exes, [FORTNITE_EXE]);
        let pairs: Vec<_> = rule
            .bindings
            .iter()
            .map(|b| (b.key.as_str(), b.profile.as_str()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("1", "Mine"),
                ("2", "Mine"),
                ("3", "Mine"),
                ("4", "Mine"),
                ("5", "Mine"),
                ("F", HIDDEN_PROFILE),
            ]
        );
    }

    #[test]
    fn categories_have_labels() {
        let labels: Vec<_> = Category::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(
            labels,
            ["Dot", "Cross", "Circle", "T-Shape", "Arrow", "Glow"]
        );
        assert_eq!(Color::WHITE, Color::rgb(255, 255, 255));
    }
}
