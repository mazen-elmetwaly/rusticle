//! Settings mode (`rusticle.exe --settings`): the egui window (PLAN.md §2).
//!
//! It is a separate process, so closing it frees all of its memory; the
//! overlay never loads egui. Every valid change is saved atomically a moment
//! after you make it, and the overlay is woken through the named reload event,
//! so edits show up on screen live.

mod checker;
#[cfg(debug_assertions)]
mod debug_shots;
mod designer;
mod games;
mod general;
mod keybind;
mod preview;
mod profiles;
mod simple;
mod theme;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use eframe::egui;
use rusticle_core::config::Config;
use rusticle_core::{presets, render};

use crate::config_file::{self, Loaded};
use crate::overlay::{self, monitor::MonitorEntry};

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
    let fonts = system_fonts()?;
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_fonts(fonts);
            theme::apply(&cc.egui_ctx);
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

/// Uses the fonts every Windows 10/11 install has (Segoe UI, Consolas, and
/// Segoe UI Symbol for ★ → …) instead of bundling ~1.4 MB of fonts in the exe.
fn system_fonts() -> anyhow::Result<egui::FontDefinitions> {
    let windir = std::env::var_os("WINDIR").context("%WINDIR% is not set")?;
    let dir = PathBuf::from(windir).join("Fonts");
    let mut defs = egui::FontDefinitions::empty();
    let mut loaded = |key: &str, file: &str| match std::fs::read(dir.join(file)) {
        Ok(bytes) => {
            defs.font_data.insert(
                key.to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            true
        }
        Err(e) => {
            log::warn!("font {file} not loaded: {e}");
            false
        }
    };
    let ui = loaded("ui", "segoeui.ttf");
    let mono = loaded("mono", "consola.ttf");
    let symbols = loaded("symbols", "seguisym.ttf");
    // Headings: Bahnschrift ships with Windows 10 1709+ and 11.
    let display = loaded("display", "bahnschrift.ttf");
    if !ui {
        anyhow::bail!("could not load the Segoe UI font from {}", dir.display());
    }
    let chain = |first: &str| {
        let mut keys = vec![first.to_owned()];
        if first != "ui" {
            keys.push("ui".to_owned());
        }
        if symbols {
            keys.push("symbols".to_owned());
        }
        keys
    };
    defs.families
        .insert(egui::FontFamily::Proportional, chain("ui"));
    defs.families.insert(
        egui::FontFamily::Monospace,
        chain(if mono { "mono" } else { "ui" }),
    );
    defs.families.insert(
        theme::display(),
        chain(if display { "display" } else { "ui" }),
    );
    Ok(defs)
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
    let profile = presets::by_id("cross_static")?.profile;
    let r = render::render(&profile, 2.0, None).ok()?;
    Some(egui::IconData {
        rgba: r.to_straight_rgba(),
        width: r.width,
        height: r.height,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    /// The one-screen page everyone starts on.
    Simple,
    Designer,
    Profiles,
    Games,
    General,
}

impl Tab {
    /// The tabs behind "More settings".
    const ADVANCED: [Self; 4] = [Self::Designer, Self::Profiles, Self::Games, Self::General];
    /// Every page, in screenshot order.
    #[cfg(debug_assertions)]
    const ALL: [Self; 5] = [
        Self::Simple,
        Self::Designer,
        Self::Profiles,
        Self::Games,
        Self::General,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Simple => "Simple",
            Self::Designer => "Designer",
            Self::Profiles => "Profiles",
            Self::Games => "Games",
            Self::General => "General",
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
    tab: Tab,
    /// Profile shown in the designer and highlighted in the profile list.
    selected: usize,
    /// Game rule shown in the Games tab.
    rule: usize,
    capture: keybind::Capture,
    previews: preview::Previews,
    designer: designer::State,
    profiles: profiles::State,
    checker: checker::State,
    simple: simple::State,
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
            previews: preview::Previews::new(data_dir.clone()),
            data_dir,
            monitors,
            tab: Tab::Simple,
            selected: 0,
            rule: 0,
            capture: keybind::Capture::default(),
            designer: designer::State::default(),
            profiles: profiles::State::default(),
            checker: checker::State::default(),
            simple: simple::State::default(),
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
                    designer::set_image(p, &name);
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
                // Files are for "More settings"; the simple page stays simple.
                if self.tab != Tab::Simple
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

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        if let Some(tab) = self.shots.step(&ctx) {
            self.tab = tab;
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

        if self.tab == Tab::Simple {
            egui::Panel::top("simple_header")
                .frame(simple::header_frame())
                .show_separator_line(false)
                .show(ui, |ui| simple::header(self, ui));
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.add_space(2.0);
                self.status_bar(ui);
            });
            egui::Panel::bottom("simple_footer")
                .frame(simple::footer_frame())
                .show_separator_line(false)
                .show(ui, |ui| simple::footer(self, ui));
            egui::CentralPanel::default()
                .frame(simple::body_frame())
                .show(ui, |ui| simple::show(self, ui));
        } else {
            egui::Panel::top("tabs").show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(egui::RichText::new("Back").heading())
                        .on_hover_text("Back to the simple page")
                        .clicked()
                    {
                        self.tab = Tab::Simple;
                    }
                    ui.separator();
                    for tab in Tab::ADVANCED {
                        ui.selectable_value(
                            &mut self.tab,
                            tab,
                            egui::RichText::new(tab.label()).heading(),
                        );
                    }
                });
                ui.add_space(2.0);
            });
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.add_space(2.0);
                self.status_bar(ui);
            });
            egui::CentralPanel::default().show(ui, |ui| match self.tab {
                Tab::Simple => {}
                Tab::Designer => designer::show(self, ui),
                Tab::Profiles => profiles::show(self, ui),
                Tab::Games => games::show(self, ui),
                Tab::General => general::show(self, ui),
            });
        }

        self.clamp_selection();
        if ctx.input(|i| i.viewport().close_requested()) {
            // Don't lose the last edit to the save delay.
            if self.config != self.saved && self.config.validate().is_ok() {
                self.save_now();
            }
        } else {
            self.autosave(&ctx);
        }
    }
}
