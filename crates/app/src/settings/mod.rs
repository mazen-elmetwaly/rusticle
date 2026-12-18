//! Settings mode (`rusticle.exe --settings`): the egui window (PLAN.md §2).
//!
//! It is a separate process, so closing it frees all of its memory; the
//! overlay never loads egui. Every valid change is saved atomically a moment
//! after you make it, and the overlay is woken through the named reload event,
//! so edits show up on screen live.

mod checker;
#[cfg(debug_assertions)]
mod debug_shots;
mod keybind;
mod motion;
mod pages;
mod theme;
mod thumbs;
mod widgets;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use eframe::egui;
use rusticle_core::config::Config;
use rusticle_core::{presets, render};

use crate::config_file::{self, Loaded};
use crate::overlay::{self, monitor::MonitorEntry};
use theme::color;

/// Window title; also used to find and focus an already-open settings window.
pub const TITLE: &str = "Rusticle Settings";

/// Wait this long after the last edit before saving, so dragging a slider
/// writes a few times per second instead of every frame.
const SAVE_DELAY: Duration = Duration::from_millis(150);
/// Retry delay after a failed save.
const RETRY_DELAY: Duration = Duration::from_secs(2);

pub fn run() -> anyhow::Result<()> {
    let Some(_guard) = overlay::instance::acquire_settings()? else {
        overlay::instance::focus_window(TITLE);
        return Ok(());
    };
    let data_dir = config_file::data_dir()?;
    let (config, load_warning) = match config_file::load_or_create(&data_dir) {
        Loaded::Existing(c) | Loaded::Created(c) | Loaded::Migrated(c) => (c, None),
        Loaded::Fallback { config, reason } => (config, Some(reason)),
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([940.0, 790.0])
        .with_min_inner_size([760.0, 560.0]);
    // Debug screenshot runs use a tall window so whole tabs fit in one image.
    #[cfg(debug_assertions)]
    if std::env::var_os("RUSTICLE_SHOT_DIR").is_some() {
        viewport = viewport.with_inner_size([940.0, 1150.0]);
    }
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let monitors = overlay::monitor::list();
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(SettingsApp::new(
                config,
                data_dir,
                monitors,
                load_warning,
            )))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
    .context("could not open the settings window")
}

/// Whether this is a debug screenshot run (`RUSTICLE_SHOT_DIR`).
fn shot_run() -> bool {
    cfg!(debug_assertions) && std::env::var_os("RUSTICLE_SHOT_DIR").is_some()
}

fn window_icon() -> Option<egui::IconData> {
    match render::decode_png(crate::logo::PNG) {
        Ok(img) => {
            return Some(egui::IconData {
                rgba: img.rgba,
                width: img.width,
                height: img.height,
            });
        }
        Err(e) => log::warn!("logo not decoded: {e}"),
    }
    let preset = presets::by_id("cross_static")?;
    let r = render::render(&preset.profile, 2.0, None).ok()?;
    Some(egui::IconData {
        rgba: r.to_straight_rgba(),
        width: r.width,
        height: r.height,
    })
}

/// The pages in the sidebar, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Page {
    /// The start page: the crosshair library.
    Crosshairs,
    Designer,
    Position,
    WeaponSlots,
    Keybinds,
    Settings,
}

impl Page {
    /// Every page, in sidebar (and screenshot) order.
    pub(crate) const ALL: [Self; 6] = [
        Self::Crosshairs,
        Self::Designer,
        Self::Position,
        Self::WeaponSlots,
        Self::Keybinds,
        Self::Settings,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Crosshairs => "Crosshairs",
            Self::Designer => "Designer",
            Self::Position => "Position & Size",
            Self::WeaponSlots => "Weapon slots",
            Self::Keybinds => "Keybinds",
            Self::Settings => "Settings",
        }
    }

    /// File-name-safe name, for debug screenshots.
    #[cfg(debug_assertions)]
    pub(crate) fn file_stem(self) -> &'static str {
        match self {
            Self::Crosshairs => "Crosshairs",
            Self::Designer => "Designer",
            Self::Position => "Position",
            Self::WeaponSlots => "WeaponSlots",
            Self::Keybinds => "Keybinds",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> widgets::sidebar::Icon {
        use widgets::icons;
        match self {
            Self::Crosshairs => icons::crosshair,
            Self::Designer => icons::designer,
            Self::Position => icons::move_,
            Self::WeaponSlots => icons::slots,
            Self::Keybinds => icons::keyboard,
            Self::Settings => icons::gear,
        }
    }
}

/// A message for the status bar.
enum Notice {
    Info(String),
    Error(String),
}

/// A pending "Choose PNG..." dialog: which profile it is for, and where the
/// worker thread sends the answer.
struct Picker {
    profile: usize,
    answer: mpsc::Receiver<Option<PathBuf>>,
}

pub struct SettingsApp {
    config: Config,
    /// What is on disk; `config != saved` means there are unsaved edits.
    saved: Config,
    data_dir: PathBuf,
    monitors: Vec<MonitorEntry>,
    page: Page,
    /// When the current page was opened (egui time), for the cross-fade.
    page_opened: f64,
    motion: motion::Motion,
    thumbs: thumbs::Thumbs,
    /// Profile shown in the designer and highlighted in the profile list.
    selected: usize,
    /// Game rule shown in the Games tab.
    rule: usize,
    capture: keybind::Capture,
    previews: thumbs::Previews,
    designer: pages::designer::State,
    checker: checker::State,
    /// The open crosshair pick (Crosshairs page side panel).
    pick: Option<pages::crosshairs::Pick>,
    /// A Saved crosshair waiting for "Remove?" to be confirmed, by name.
    confirm_remove: Option<String>,
    search: String,
    category: Option<rusticle_core::presets::Category>,
    /// The "Saved" chip is selected.
    show_saved: bool,
    picker: Option<Picker>,
    notice: Option<Notice>,
    /// Why the current edits can't be saved (validation error).
    problem: Option<String>,
    save_due: Option<Instant>,
    #[cfg(debug_assertions)]
    shots: debug_shots::Shots,
}

impl SettingsApp {
    fn new(
        config: Config,
        data_dir: PathBuf,
        monitors: Vec<MonitorEntry>,
        load_warning: Option<String>,
    ) -> Self {
        let notice = load_warning.map(|reason| {
            Notice::Error(format!(
                "config.toml could not be loaded ({reason}). Showing defaults; \
                 your first change will replace the file."
            ))
        });
        Self {
            saved: config.clone(),
            config,
            previews: thumbs::Previews::new(data_dir.clone()),
            data_dir,
            monitors,
            page: Page::Crosshairs,
            page_opened: 0.0,
            motion: motion::Motion {
                // Debug screenshot runs skip animations so every shot is final.
                enabled: overlay::sysparams::animations_enabled() && !shot_run(),
            },
            thumbs: thumbs::Thumbs::default(),
            selected: 0,
            rule: 0,
            capture: keybind::Capture::default(),
            designer: pages::designer::State::default(),
            checker: checker::State::default(),
            pick: None,
            confirm_remove: None,
            search: String::new(),
            category: None,
            show_saved: false,
            picker: None,
            notice,
            problem: None,
            save_due: None,
            #[cfg(debug_assertions)]
            shots: debug_shots::Shots::from_env(),
        }
    }

    fn info(&mut self, msg: impl Into<String>) {
        self.notice = Some(Notice::Info(msg.into()));
    }

    fn error(&mut self, msg: impl Into<String>) {
        self.notice = Some(Notice::Error(msg.into()));
    }

    /// Keeps the selected profile / rule indices inside their lists.
    fn clamp_selection(&mut self) {
        self.selected = self
            .selected
            .min(self.config.profiles.len().saturating_sub(1));
        self.rule = self
            .rule
            .min(self.config.game_rules.len().saturating_sub(1));
    }

    /// Opens the PNG picker on a worker thread so the window keeps drawing.
    fn choose_image(&mut self, ctx: &egui::Context) {
        if self.picker.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("png-picker".into())
            .spawn(move || {
                let _ = tx.send(overlay::dialogs::pick_png());
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => {
                self.picker = Some(Picker {
                    profile: self.selected,
                    answer: rx,
                });
            }
            Err(e) => self.error(format!("could not open the file dialog: {e}")),
        }
    }

    /// Applies the picker's answer once the worker thread has sent it.
    fn finish_picker(&mut self) {
        let Some(picker) = &self.picker else { return };
        let answer = match picker.answer.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let index = picker.profile;
        self.picker = None;
        let Some(src) = answer else { return };
        match config_file::import_image(&self.data_dir, &src) {
            Ok(name) => {
                self.previews.forget_image(&name);
                if let Some(p) = self.config.profiles.get_mut(index) {
                    pages::designer::set_image(p, &name);
                }
                self.info(format!("Image copied to images\\{name}"));
            }
            Err(e) => self.error(format!("{e:#}")),
        }
    }

    /// Saves valid edits shortly after they stop changing.
    fn autosave(&mut self, ctx: &egui::Context) {
        if self.config == self.saved {
            self.problem = None;
            self.save_due = None;
            return;
        }
        if let Err(e) = self.config.validate() {
            self.problem = Some(e.to_string());
            self.save_due = None;
            return;
        }
        self.problem = None;
        let now = Instant::now();
        let due = *self.save_due.get_or_insert(now + SAVE_DELAY);
        if now >= due {
            self.save_now();
        }
        // Wake up for the (next) save; after a failure that is the retry.
        if let Some(due) = self.save_due {
            ctx.request_repaint_after(due.saturating_duration_since(now));
        }
    }

    fn save_now(&mut self) {
        let path = self.data_dir.join(config_file::CONFIG_FILE);
        match config_file::save_atomic(&path, &self.config) {
            Ok(()) => {
                self.saved = self.config.clone();
                self.save_due = None;
                overlay::reload::signal_overlay();
                if matches!(self.notice, Some(Notice::Error(_))) {
                    self.notice = None;
                }
            }
            Err(e) => {
                self.save_due = Some(Instant::now() + RETRY_DELAY);
                self.error(format!("could not save: {e:#}"));
            }
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(problem) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, format!("Not saved: {problem}"));
            } else if self.config != self.saved {
                ui.weak("Saving…");
            } else {
                match &self.notice {
                    Some(Notice::Info(msg)) => {
                        ui.label(msg);
                    }
                    Some(Notice::Error(msg)) => {
                        ui.colored_label(ui.visuals().error_fg_color, msg);
                    }
                    None => {
                        ui.weak("All changes saved. The crosshair updates live.");
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The start page stays simple; files are for the other pages.
                if self.page != Page::Crosshairs
                    && ui.button("Open config folder").clicked()
                    && let Err(e) = std::process::Command::new("explorer.exe")
                        .arg(&self.data_dir)
                        .spawn()
                {
                    self.error(format!("could not open the folder: {e}"));
                }
            });
        });
    }
}

impl SettingsApp {
    /// Switches page and starts the cross-fade.
    fn open_page(&mut self, ctx: &egui::Context, page: Page) {
        if self.page != page {
            if page != Page::Crosshairs {
                // A preview never outlives its page.
                pages::crosshairs::cancel(self);
            }
            self.page = page;
            self.page_opened = ctx.input(|i| i.time);
        }
    }

    /// Logo, name and the Crosshair ON/OFF switch.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
            widgets::icons::crosshair(ui.painter(), rect, color::ACCENT);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("RUSTICLE")
                    .font(theme::heading(22.0))
                    .color(color::TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, c) = if self.config.show_crosshair {
                    ("ON", color::ACCENT)
                } else {
                    ("OFF", color::MUTED)
                };
                ui.add_sized(
                    egui::vec2(34.0, 20.0),
                    egui::Label::new(
                        egui::RichText::new(text)
                            .font(theme::heading(16.0))
                            .color(c),
                    ),
                );
                widgets::switch(
                    ui,
                    self.motion,
                    &mut self.config.show_crosshair,
                    egui::Id::unique("crosshair_switch"),
                )
                .on_hover_text("Show or hide the crosshair on your screen.");
                ui.label(egui::RichText::new("Crosshair").color(color::MUTED));
            });
        });
    }

    /// Page links and the status card.
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let games: Vec<&str> = self
            .config
            .game_rules
            .iter()
            .filter(|r| r.enabled)
            .map(|r| r.name.as_str())
            .collect();
        let line = if games.is_empty() {
            "No game rules on".to_owned()
        } else {
            format!("Rules on: {}", games.join(", "))
        };
        let slots_on = self.config.slots_enabled();
        // The card sits at the bottom, sized to its text.
        egui::Panel::bottom("volt_status_card")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| widgets::sidebar::status_card(ui, &line, slots_on));
        ui.spacing_mut().item_spacing.y = 4.0;
        for page in Page::ALL {
            let selected = self.page == page;
            if widgets::sidebar::nav_item(ui, self.motion, page.icon(), page.label(), selected)
                .clicked()
            {
                self.open_page(&ctx, page);
            }
        }
    }

    /// The current page.
    fn page_body(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Crosshairs => pages::crosshairs::show(ui, self),
            Page::Designer => pages::designer::show(ui, self),
            Page::Position => pages::position::show(ui, self),
            Page::WeaponSlots => pages::weapon_slots::show(ui, self),
            Page::Keybinds => pages::keybinds::show(ui, self),
            Page::Settings => pages::settings::show(ui, self),
        }
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        if let Some(page) = self.shots.step(&ctx) {
            self.open_page(&ctx, page);
        }
        #[cfg(debug_assertions)]
        if let Some(id) = self.shots.take_pick()
            && let Some(preset) = presets::by_id(&id)
        {
            pages::crosshairs::debug_preview(self, preset.id);
        }
        #[cfg(debug_assertions)]
        if self.shots.take_check() {
            checker::refresh(self);
        }
        #[cfg(debug_assertions)]
        if let Some(radius) = self.shots.take_edit()
            && let Some(p) = self.config.profiles.get_mut(self.selected)
        {
            for l in &mut p.layers {
                if let rusticle_core::layers::Shape::Dot { radius: r } = &mut l.shape {
                    *r = radius;
                }
            }
        }
        self.finish_picker();
        self.clamp_selection();

        let bar = |margin: egui::Margin| egui::Frame::NONE.fill(color::PANEL).inner_margin(margin);
        egui::Panel::top("volt_top")
            .exact_size(56.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(bar(egui::Margin::symmetric(20, 0)))
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("volt_sidebar")
            .exact_size(220.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(bar(egui::Margin::symmetric(12, 16)))
            .show(ui, |ui| self.sidebar(ui));
        egui::Panel::bottom("volt_status")
            .resizable(false)
            .show_separator_line(false)
            .frame(bar(egui::Margin::symmetric(28, 8)))
            .show(ui, |ui| self.status_bar(ui));
        let fade = self.motion.progress(&ctx, self.page_opened, 0.15);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(color::BG)
                    .inner_margin(egui::Margin::symmetric(28, 20)),
            )
            .show(ui, |ui| {
                ui.set_opacity(fade);
                self.page_body(ui);
            });

        self.clamp_selection();
        if ctx.input(|i| i.viewport().close_requested()) {
            // Closing mid-preview puts back what was there (like Cancel).
            pages::crosshairs::cancel(self);
            // Don't lose the last edit to the save delay.
            if self.config != self.saved && self.config.validate().is_ok() {
                self.save_now();
            }
        } else {
            self.autosave(&ctx);
        }
        // Debug builds: `RUSTICLE_REPAINT_LOG=1` logs why each frame asked for
        // another one, to keep the idle window at ~0 CPU.
        #[cfg(debug_assertions)]
        if std::env::var_os("RUSTICLE_REPAINT_LOG").is_some() {
            let causes = ctx.repaint_causes();
            if !causes.is_empty() {
                log::info!("repaint: {causes:?}");
            }
        }
    }
}
