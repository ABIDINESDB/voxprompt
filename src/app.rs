use crate::fonts::{FONT_ITALIC, FONT_SEMIBOLD};
use crate::script::{InlineSpan, ParsedScript, ScriptBlock, format_mm_ss};
use crate::storage::{AppStateData, TextAlignMode, save_state, unix_now_secs};
use crate::theme::{Palette, ThemeId};
use crate::ui_kit::{
    Icon, draw_icon, hairline, keycap, primary_button, segmented_control, setting_row, slider_row,
    theme_preview_card, toggle_switch, tool_button,
};
use crate::voice::AudioMonitor;
use crate::win_native::{CaptureProtectionStatus, get_capture_status, set_exclude_from_capture};
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Key, Layout, Margin, Order,
    Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, Vec2,
    ViewportCommand, WindowLevel, epaint::TextShape, text::LayoutJob,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Prompter,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Reading,
    Voice,
    Appearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupMode {
    Normal,
    PrompterPlaying,
    Editor,
    Compact,
    Settings,
    SettingsVoice,
    SettingsTheme,
    Light,
    Mirror,
    ObsCheck,
}

pub struct VoxPromptApp {
    state: AppStateData,
    parsed: ParsedScript,
    mode: ViewMode,
    compact_mode: bool,
    settings_open: bool,
    settings_tab: SettingsTab,
    fullscreen: bool,

    // Playback state
    playing: bool,
    countdown_remaining: f32,
    scroll_y: f32,
    max_scroll_y: f32,
    content_height: f32,
    last_frame_instant: Instant,
    elapsed_recording_secs: f32,
    chapter_y_offsets: Vec<(usize, String, f32)>,
    jump_to_chapter_idx: Option<usize>,

    // Audio / Voice-activity scrolling
    audio: AudioMonitor,
    mic_devices: Vec<String>,
    mic_refresh_done: bool,

    // Native window state tracking
    applied_topmost: Option<bool>,
    applied_capture_exclude: Option<bool>,
    applied_compact_decorations: Option<bool>,
    capture_status: CaptureProtectionStatus,

    // Persistence & feedback
    dirty: bool,
    last_dirty_at: Option<Instant>,
    toast: Option<(String, Instant)>,

    new_script_counter: u32,
    first_frame_applied: bool,
    startup_mode: StartupMode,
}

impl VoxPromptApp {
    pub fn new(
        mut state: AppStateData,
        initial_file: Option<String>,
        startup_mode: StartupMode,
    ) -> Self {
        if let Some(path) = initial_file {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let title = std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Script importé")
                    .to_string();
                state.create_script(title, content);
            }
        }

        let initial_content = state
            .active_script()
            .map(|s| s.content.clone())
            .unwrap_or_default();
        let parsed = ParsedScript::parse(&initial_content);

        let mut mode = ViewMode::Prompter;
        let mut compact_mode = false;
        let mut settings_open = false;
        let mut settings_tab = SettingsTab::Reading;
        let mut playing = false;

        match startup_mode {
            StartupMode::Normal => {}
            StartupMode::PrompterPlaying => {
                playing = true;
            }
            StartupMode::Editor => {
                mode = ViewMode::Editor;
            }
            StartupMode::Compact => {
                compact_mode = true;
                state.settings.always_on_top = true;
            }
            StartupMode::Settings => {
                settings_open = true;
                settings_tab = SettingsTab::Reading;
            }
            StartupMode::SettingsVoice => {
                settings_open = true;
                settings_tab = SettingsTab::Voice;
            }
            StartupMode::SettingsTheme => {
                settings_open = true;
                settings_tab = SettingsTab::Appearance;
            }
            StartupMode::Light => {
                state.settings.theme = ThemeId::PaperLight;
                playing = true;
            }
            StartupMode::Mirror => {
                state.settings.mirror_horizontal = true;
            }
            StartupMode::ObsCheck => {
                state.settings.exclude_from_capture = true;
            }
        }

        Self {
            state,
            parsed,
            mode,
            compact_mode,
            settings_open,
            settings_tab,
            fullscreen: false,
            playing,
            countdown_remaining: 0.0,
            scroll_y: 0.0,
            max_scroll_y: 0.0,
            content_height: 0.0,
            last_frame_instant: Instant::now(),
            elapsed_recording_secs: 0.0,
            chapter_y_offsets: Vec::new(),
            jump_to_chapter_idx: None,
            audio: AudioMonitor::default(),
            mic_devices: Vec::new(),
            mic_refresh_done: false,
            applied_topmost: None,
            applied_capture_exclude: None,
            applied_compact_decorations: None,
            capture_status: CaptureProtectionStatus::Visible,
            dirty: false,
            last_dirty_at: None,
            toast: None,
            new_script_counter: 1,
            first_frame_applied: false,
            startup_mode,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.last_dirty_at = Some(Instant::now());
    }

    fn reparse_active(&mut self) {
        let content = self
            .state
            .active_script()
            .map(|s| s.content.clone())
            .unwrap_or_default();
        self.parsed = ParsedScript::parse(&content);
    }

    fn sync_window_flags(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let want_topmost = self.state.settings.always_on_top || self.compact_mode;
        if self.applied_topmost != Some(want_topmost) {
            let level = if want_topmost {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            self.applied_topmost = Some(want_topmost);
        }

        let want_decorations = !self.compact_mode;
        if self.applied_compact_decorations != Some(want_decorations) {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(want_decorations));
            self.applied_compact_decorations = Some(want_decorations);
        }

        let want_exclude = self.state.settings.exclude_from_capture;
        if self.applied_capture_exclude != Some(want_exclude) {
            self.capture_status = set_exclude_from_capture(frame, want_exclude);
            self.applied_capture_exclude = Some(want_exclude);
            if self.first_frame_applied {
                match self.capture_status {
                    CaptureProtectionStatus::ExcludedFromCapture => {
                        self.show_toast("Masqué à OBS / Zoom / Discord");
                    }
                    CaptureProtectionStatus::MonitorBlackoutFallback => {
                        self.show_toast("Masqué (mode hérité Windows)");
                    }
                    CaptureProtectionStatus::Visible => {
                        self.show_toast("Visible à la capture d'écran");
                    }
                    CaptureProtectionStatus::Unsupported => {
                        self.show_toast("Masquage capture non supporté");
                    }
                }
            }
        } else if !self.first_frame_applied {
            self.capture_status = get_capture_status(frame);
        }

        if matches!(self.startup_mode, StartupMode::ObsCheck) {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open("obs_proof.txt")
            {
                use std::io::Write;
                let res = set_exclude_from_capture(frame, true);
                let _ = writeln!(f, "OBS_EXCLUDE_STATUS={res:?}");
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if !self.first_frame_applied {
            self.first_frame_applied = true;
            if matches!(self.startup_mode, StartupMode::PrompterPlaying | StartupMode::Light) {
                self.scroll_y = 64.0;
            } else if matches!(self.startup_mode, StartupMode::Compact) {
                self.scroll_y = 148.0;
            }
        }
    }

    fn toggle_play(&mut self) {
        if self.countdown_remaining > 0.0 {
            self.countdown_remaining = 0.0;
            self.playing = false;
            return;
        }
        if self.playing {
            self.playing = false;
        } else {
            if self.scroll_y >= self.max_scroll_y - 2.0 && self.max_scroll_y > 10.0 {
                self.scroll_y = 0.0;
                self.elapsed_recording_secs = 0.0;
            }
            if self.state.settings.countdown_secs > 0
                && self.scroll_y < 10.0
                && !self.state.settings.voice_scroll_enabled
            {
                self.countdown_remaining = self.state.settings.countdown_secs as f32;
            } else {
                self.playing = true;
            }
        }
    }

    fn reset_scroll(&mut self) {
        self.playing = false;
        self.countdown_remaining = 0.0;
        self.scroll_y = 0.0;
        self.elapsed_recording_secs = 0.0;
        self.show_toast("Retour au début du script");
    }

    fn toggle_voice_scroll(&mut self) {
        if !self.state.settings.voice_scroll_enabled {
            if !self.mic_refresh_done {
                self.mic_devices = AudioMonitor::list_input_devices();
                self.mic_refresh_done = true;
            }
            let pref = self.state.settings.selected_mic.clone();
            match self.audio.start(pref.as_deref()) {
                Ok(()) => {
                    self.state.settings.voice_scroll_enabled = true;
                    self.playing = true;
                    self.countdown_remaining = 0.0;
                    self.show_toast("Suivi vocal actif — parlez pour défiler");
                }
                Err(err) => {
                    self.state.settings.voice_scroll_enabled = false;
                    self.show_toast(err);
                }
            }
        } else {
            self.audio.stop();
            self.state.settings.voice_scroll_enabled = false;
            self.show_toast("Suivi vocal coupé");
        }
        self.mark_dirty();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let editing_text = ctx.egui_wants_keyboard_input();

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                if self.fullscreen {
                    self.fullscreen = false;
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                } else if self.compact_mode {
                    self.compact_mode = false;
                } else if self.playing || self.countdown_remaining > 0.0 {
                    self.playing = false;
                    self.countdown_remaining = 0.0;
                } else if self.settings_open {
                    self.settings_open = false;
                }
            }

            if editing_text {
                return;
            }

            if i.key_pressed(Key::Space) {
                self.toggle_play();
            }
            if i.key_pressed(Key::R) {
                self.reset_scroll();
            }
            if i.key_pressed(Key::V) {
                self.toggle_voice_scroll();
            }
            if i.key_pressed(Key::E) {
                self.mode = match self.mode {
                    ViewMode::Prompter => {
                        self.playing = false;
                        self.countdown_remaining = 0.0;
                        ViewMode::Editor
                    }
                    ViewMode::Editor => {
                        self.reparse_active();
                        ViewMode::Prompter
                    }
                };
            }
            if i.key_pressed(Key::C) {
                self.compact_mode = !self.compact_mode;
                if self.compact_mode {
                    self.mode = ViewMode::Prompter;
                    self.settings_open = false;
                }
            }
            if i.key_pressed(Key::T) {
                self.state.settings.always_on_top = !self.state.settings.always_on_top;
                self.mark_dirty();
                self.show_toast(if self.state.settings.always_on_top {
                    "Toujours au premier plan"
                } else {
                    "Premier plan désactivé"
                });
            }
            if i.key_pressed(Key::H) {
                self.state.settings.exclude_from_capture =
                    !self.state.settings.exclude_from_capture;
                self.mark_dirty();
            }
            if i.key_pressed(Key::M) {
                self.state.settings.mirror_horizontal = !self.state.settings.mirror_horizontal;
                self.mark_dirty();
            }
            if i.key_pressed(Key::F) {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
            }
            if i.key_pressed(Key::ArrowUp) {
                if i.modifiers.shift {
                    self.state.settings.wpm = (self.state.settings.wpm + 5.0).clamp(60.0, 260.0);
                    self.mark_dirty();
                } else {
                    self.scroll_y = (self.scroll_y - 64.0).max(0.0);
                }
            }
            if i.key_pressed(Key::ArrowDown) {
                if i.modifiers.shift {
                    self.state.settings.wpm = (self.state.settings.wpm - 5.0).clamp(60.0, 260.0);
                    self.mark_dirty();
                } else {
                    self.scroll_y = (self.scroll_y + 64.0).min(self.max_scroll_y.max(0.0));
                }
            }
            if i.key_pressed(Key::ArrowLeft) {
                self.jump_relative_chapter(-1);
            }
            if i.key_pressed(Key::ArrowRight) {
                self.jump_relative_chapter(1);
            }
            if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                self.state.settings.font_size =
                    (self.state.settings.font_size + 2.0).clamp(24.0, 88.0);
                self.mark_dirty();
            }
            if i.key_pressed(Key::Minus) {
                self.state.settings.font_size =
                    (self.state.settings.font_size - 2.0).clamp(24.0, 88.0);
                self.mark_dirty();
            }
        });
    }

    fn jump_relative_chapter(&mut self, delta: i32) {
        if self.chapter_y_offsets.is_empty() {
            return;
        }
        let current_pos = self
            .chapter_y_offsets
            .iter()
            .position(|(_, _, y)| *y > self.scroll_y + 24.0)
            .map(|p| p.saturating_sub(1))
            .unwrap_or(self.chapter_y_offsets.len().saturating_sub(1));

        let next = (current_pos as i32 + delta)
            .clamp(0, (self.chapter_y_offsets.len() - 1) as i32) as usize;
        self.jump_to_chapter_idx = Some(next);
    }

    fn advance_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame_instant)
            .as_secs_f32()
            .clamp(0.0, 0.1);
        self.last_frame_instant = now;

        let mut voice_factor = 0.0f32;
        if self.audio.is_running() {
            voice_factor = self.audio.tick(
                self.state.settings.mic_threshold_db,
                self.state.settings.mic_hold_ms,
                dt,
            );
        }

        if self.countdown_remaining > 0.0 {
            self.countdown_remaining -= dt;
            if self.countdown_remaining <= 0.0 {
                self.countdown_remaining = 0.0;
                self.playing = true;
            }
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }

        if self.playing && self.mode == ViewMode::Prompter {
            let speed_multiplier = if self.state.settings.voice_scroll_enabled {
                voice_factor
            } else {
                1.0
            };

            let px_per_sec = self.pixels_per_second();
            if speed_multiplier > 0.01 {
                self.scroll_y += px_per_sec * speed_multiplier * dt;
                self.elapsed_recording_secs += dt * speed_multiplier.min(1.0);
                if self.max_scroll_y > 0.0 && self.scroll_y >= self.max_scroll_y {
                    self.scroll_y = self.max_scroll_y;
                    self.playing = false;
                    self.show_toast("Fin du script atteinte");
                }
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.audio.is_running() {
            ctx.request_repaint_after(Duration::from_millis(45));
        }

        if self.dirty && self.state.settings.auto_save {
            if let Some(t) = self.last_dirty_at {
                if t.elapsed() >= Duration::from_millis(750) {
                    if save_state(&self.state).is_ok() {
                        self.dirty = false;
                        self.last_dirty_at = None;
                    }
                } else {
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
            }
        }
    }

    fn pixels_per_second(&self) -> f32 {
        let est_secs = self
            .parsed
            .estimated_duration_secs(self.state.settings.wpm)
            .max(1.0);
        let travel = self.content_height.max(self.max_scroll_y).max(200.0);
        (travel / est_secs).clamp(12.0, 420.0)
    }

    fn apply_egui_visuals(&self, ctx: &egui::Context, p: Palette) {
        let mut visuals = if p.is_light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = p.bg_surface;
        visuals.window_stroke = Stroke::new(1.0, p.border_hairline);
        visuals.override_text_color = Some(p.text_primary);
        visuals.selection.bg_fill = p.bg_hover;
        visuals.selection.stroke = Stroke::new(1.0, p.border_strong);
        visuals.widgets.noninteractive.bg_fill = p.bg_surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_hairline);
        visuals.widgets.inactive.bg_fill = p.bg_control;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_hairline);
        visuals.widgets.hovered.bg_fill = p.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border_strong);
        visuals.widgets.active.bg_fill = p.text_primary;
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, p.bg_base);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
        visuals.widgets.active.corner_radius = CornerRadius::same(7);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
        ctx.set_visuals(visuals);
    }

    fn import_script_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Scripts Texte & Markdown", &["md", "txt"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    let title = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Script importé")
                        .to_string();
                    self.state.create_script(title, content);
                    self.reparse_active();
                    self.scroll_y = 0.0;
                    self.mark_dirty();
                    self.show_toast("Script importé");
                }
                Err(e) => self.show_toast(format!("Erreur lecture : {e}")),
            }
        }
    }

    fn export_script_dialog(&mut self) {
        let Some(script) = self.state.active_script().cloned() else {
            return;
        };
        let suggested = format!(
            "{}.md",
            script
                .title
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                })
                .collect::<String>()
        );
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(&suggested)
            .add_filter("Markdown", &["md"])
            .add_filter("Texte", &["txt"])
            .save_file()
        {
            match std::fs::write(&path, &script.content) {
                Ok(()) => self.show_toast("Script exporté"),
                Err(e) => self.show_toast(format!("Erreur export : {e}")),
            }
        }
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        let opacity = self.state.settings.opacity;
        egui::Panel::top("vox_topbar")
            .exact_size(52.0)
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(16, 8))
                    .stroke(Stroke::NONE),
            )
            .show(ui, |ui| {
                // Bottom 1 px hairline border drawn cleanly across full window width
                let bar_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(bar_rect.left() - 16.0, bar_rect.bottom() + 8.0),
                        Pos2::new(bar_rect.right() + 16.0, bar_rect.bottom() + 8.0),
                    ],
                    Stroke::new(1.0, p.border_hairline),
                );

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Minimalist brand mark (single studio dot + clean semibold wordmark)
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    let dot_color = if self.playing {
                        p.accent
                    } else {
                        p.text_muted
                    };
                    ui.painter().circle_filled(dot_rect.center(), 3.8, dot_color);
                    ui.label(
                        RichText::new("VoxPrompt")
                            .font(FontId::new(14.0, FontFamily::Name(FONT_SEMIBOLD.into())))
                            .color(p.text_primary),
                    );

                    ui.add_space(12.0);

                    // Segmented mode switcher (nested radii: 9px track / 6px pill)
                    let mut current_mode = self.mode;
                    if segmented_control(
                        ui,
                        "mode_switch",
                        &[(ViewMode::Prompter, "Prompteur"), (ViewMode::Editor, "Éditeur")],
                        &mut current_mode,
                        p,
                        32.0,
                    ) {
                        if current_mode == ViewMode::Editor {
                            self.playing = false;
                            self.countdown_remaining = 0.0;
                        } else {
                            self.reparse_active();
                        }
                        self.mode = current_mode;
                    }

                    if self.mode == ViewMode::Prompter {
                        ui.add_space(8.0);
                        vertical_divider(ui, p, 20.0);
                        ui.add_space(4.0);

                        // Primary focal action (Fitts' law: generous 32px height, crisp icon)
                        let (p_icon, p_label, p_bg, p_fg) = if self.countdown_remaining > 0.0 {
                            (
                                Icon::Close,
                                format!("Annuler {}", self.countdown_remaining.ceil() as i32),
                                p.warning,
                                p.bg_base,
                            )
                        } else if self.playing {
                            (Icon::Pause, "Pause".to_string(), p.accent, p.accent_fg)
                        } else {
                            (Icon::Play, "Lire".to_string(), p.text_primary, p.bg_base)
                        };
                        if primary_button(ui, p_icon, &p_label, p_bg, p_fg, 32.0)
                            .on_hover_text("Lire / Pause (Espace)")
                            .clicked()
                        {
                            self.toggle_play();
                        }

                        if tool_button(ui, Icon::Reset, None, false, p.text_primary, p, 32.0)
                            .on_hover_text("Retour au début (R)")
                            .clicked()
                        {
                            self.reset_scroll();
                        }

                        ui.add_space(4.0);

                        // Clean tabular WPM stepper pill
                        Frame::new()
                            .fill(p.bg_base)
                            .stroke(Stroke::new(1.0, p.border_hairline))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(6, 0))
                            .show(ui, |ui| {
                                ui.set_height(30.0);
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if stepper_btn(ui, "−", p)
                                        .on_hover_text("Ralentir (−5 MPM)")
                                        .clicked()
                                    {
                                        self.state.settings.wpm =
                                            (self.state.settings.wpm - 5.0).clamp(60.0, 260.0);
                                        self.mark_dirty();
                                    }
                                    ui.label(
                                        RichText::new(format!("{:>3.0} MPM", self.state.settings.wpm))
                                            .font(FontId::monospace(11.5))
                                            .color(p.text_primary),
                                    )
                                    .on_hover_text("Cadence en mots par minute (voix off FR : 130–145)");
                                    if stepper_btn(ui, "+", p)
                                        .on_hover_text("Accélérer (+5 MPM)")
                                        .clicked()
                                    {
                                        self.state.settings.wpm =
                                            (self.state.settings.wpm + 5.0).clamp(60.0, 260.0);
                                        self.mark_dirty();
                                    }
                                });
                            });
                    }

                    // Right-aligned quiet studio controls
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        if tool_button(
                            ui,
                            Icon::Sliders,
                            Some("Réglages"),
                            self.settings_open,
                            p.text_primary,
                            p,
                            32.0,
                        )
                        .clicked()
                        {
                            self.settings_open = !self.settings_open;
                            if self.settings_open && !self.mic_refresh_done {
                                self.mic_devices = AudioMonitor::list_input_devices();
                                self.mic_refresh_done = true;
                            }
                        }

                        if tool_button(ui, Icon::Overlay, None, false, p.text_primary, p, 32.0)
                            .on_hover_text("Overlay compact webcam (C)")
                            .clicked()
                        {
                            self.compact_mode = true;
                            self.mode = ViewMode::Prompter;
                            self.settings_open = false;
                        }

                        if tool_button(
                            ui,
                            Icon::Pin,
                            None,
                            self.state.settings.always_on_top,
                            p.text_primary,
                            p,
                            32.0,
                        )
                        .on_hover_text("Toujours au premier plan (T)")
                        .clicked()
                        {
                            self.state.settings.always_on_top = !self.state.settings.always_on_top;
                            self.mark_dirty();
                        }

                        let obs_hidden = self.capture_status.is_hidden();
                        if tool_button(
                            ui,
                            if obs_hidden { Icon::EyeOff } else { Icon::Eye },
                            Some(if obs_hidden { "Masqué" } else { "OBS" }),
                            obs_hidden,
                            p.success,
                            p,
                            32.0,
                        )
                        .on_hover_text("Masquer à OBS, Zoom, Teams, Discord (H)")
                        .clicked()
                        {
                            self.state.settings.exclude_from_capture =
                                !self.state.settings.exclude_from_capture;
                            self.mark_dirty();
                        }

                        if tool_button(
                            ui,
                            Icon::Mirror,
                            None,
                            self.state.settings.mirror_horizontal,
                            p.text_primary,
                            p,
                            32.0,
                        )
                        .on_hover_text("Miroir horizontal (M)")
                        .clicked()
                        {
                            self.state.settings.mirror_horizontal =
                                !self.state.settings.mirror_horizontal;
                            self.mark_dirty();
                        }

                        let vad_on = self.state.settings.voice_scroll_enabled;
                        let speaking = vad_on && self.audio.vad.speaking;
                        let voice_tint = if speaking {
                            p.success
                        } else {
                            p.text_primary
                        };
                        if tool_button(
                            ui,
                            Icon::Mic,
                            Some("Voix"),
                            vad_on,
                            voice_tint,
                            p,
                            32.0,
                        )
                        .on_hover_text("Défilement vocal local via micro (V)")
                        .clicked()
                        {
                            self.toggle_voice_scroll();
                        }
                    });
                });
            });
    }

    fn render_compact_hud(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Panel::top("vox_compact_hud")
            .exact_size(44.0)
            .frame(
                Frame::new()
                    .fill(p.bg_surface)
                    .inner_margin(Margin::symmetric(12, 6))
                    .stroke(Stroke::new(1.0, p.border_strong)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Crisp 2×3 vector drag grip
                    let (grip_rect, grip_resp) =
                        ui.allocate_exact_size(Vec2::new(18.0, 24.0), Sense::drag());
                    draw_icon(
                        ui.painter(),
                        grip_rect.center(),
                        12.0,
                        Icon::Grip,
                        p.text_muted,
                    );
                    if grip_resp
                        .on_hover_text("Glisser pour placer juste sous votre caméra")
                        .drag_started()
                    {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    ui.label(
                        RichText::new("VoxPrompt")
                            .font(FontId::new(12.5, FontFamily::Name(FONT_SEMIBOLD.into())))
                            .color(p.text_primary),
                    );

                    ui.add_space(6.0);

                    let (p_icon, p_label, p_bg, p_fg) = if self.playing {
                        (Icon::Pause, "Pause", p.accent, p.accent_fg)
                    } else {
                        (Icon::Play, "Lire", p.text_primary, p.bg_base)
                    };
                    if primary_button(ui, p_icon, p_label, p_bg, p_fg, 28.0).clicked() {
                        self.toggle_play();
                    }

                    if tool_button(ui, Icon::Reset, None, false, p.text_primary, p, 28.0)
                        .on_hover_text("Début (R)")
                        .clicked()
                    {
                        self.reset_scroll();
                    }

                    let vad_on = self.state.settings.voice_scroll_enabled;
                    let vad_tint = if vad_on && self.audio.vad.speaking {
                        p.success
                    } else {
                        p.text_primary
                    };
                    if tool_button(ui, Icon::Mic, Some("Voix"), vad_on, vad_tint, p, 28.0).clicked()
                    {
                        self.toggle_voice_scroll();
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{:.0} MPM", self.state.settings.wpm))
                            .font(FontId::monospace(11.0))
                            .color(p.text_secondary),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool_button(
                            ui,
                            Icon::Overlay,
                            Some("Agrandir"),
                            false,
                            p.text_primary,
                            p,
                            28.0,
                        )
                        .on_hover_text("Revenir en mode normal (C)")
                        .clicked()
                        {
                            self.compact_mode = false;
                        }
                        let obs_hidden = self.capture_status.is_hidden();
                        if tool_button(
                            ui,
                            if obs_hidden { Icon::EyeOff } else { Icon::Eye },
                            None,
                            obs_hidden,
                            p.success,
                            p,
                            28.0,
                        )
                        .on_hover_text("Masquer à OBS / Zoom (H)")
                        .clicked()
                        {
                            self.state.settings.exclude_from_capture =
                                !self.state.settings.exclude_from_capture;
                            self.mark_dirty();
                        }
                    });
                });
            });
    }

    fn render_bottom_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        let opacity = self.state.settings.opacity;
        egui::Panel::bottom("vox_bottombar")
            .exact_size(32.0)
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(16, 4))
                    .stroke(Stroke::NONE),
            )
            .show(ui, |ui| {
                let progress = if self.max_scroll_y > 1.0 {
                    (self.scroll_y / self.max_scroll_y).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let total_secs = self
                    .parsed
                    .estimated_duration_secs(self.state.settings.wpm);
                let remaining_secs = total_secs * (1.0 - progress);

                // Ultra-clean 2 px progress hairline along the top edge of status bar
                let bar_rect = ui.max_rect();
                let track = Rect::from_min_max(
                    Pos2::new(bar_rect.left() - 16.0, bar_rect.top() - 4.0),
                    Pos2::new(bar_rect.right() + 16.0, bar_rect.top() - 2.0),
                );
                ui.painter().rect_filled(track, 0.0, p.border_hairline);
                if progress > 0.001 {
                    let fill = Rect::from_min_max(
                        track.min,
                        Pos2::new(track.left() + track.width() * progress, track.bottom()),
                    );
                    ui.painter().rect_filled(
                        fill,
                        0.0,
                        if self.playing { p.accent } else { p.text_secondary },
                    );
                }

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    // Semantic status dot + tabular monospace metrics
                    let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    let status_col = if self.playing {
                        p.success
                    } else if self.countdown_remaining > 0.0 {
                        p.warning
                    } else {
                        p.text_muted
                    };
                    ui.painter().circle_filled(dot_r.center(), 3.2, status_col);

                    ui.label(
                        RichText::new(format!(
                            "{:>3.0}%   {} mots   {} restant   {} prise",
                            progress * 100.0,
                            self.parsed.total_words,
                            format_mm_ss(remaining_secs),
                            format_mm_ss(self.elapsed_recording_secs),
                        ))
                        .font(FontId::monospace(11.0))
                        .color(p.text_secondary),
                    );

                    // Quiet clickable chapter links in prompter view
                    if self.mode == ViewMode::Prompter && !self.chapter_y_offsets.is_empty() {
                        vertical_divider(ui, p, 14.0);
                        let chapters = self.chapter_y_offsets.clone();
                        for (idx, (_, title, _)) in chapters.iter().enumerate().take(4) {
                            let short = truncate_chars(title, 16);
                            let resp = ui.add(
                                egui::Label::new(
                                    RichText::new(short)
                                        .size(11.0)
                                        .color(p.text_muted),
                                )
                                .sense(Sense::click()),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.on_hover_text(title).clicked() {
                                self.jump_to_chapter_idx = Some(idx);
                            }
                        }
                    }

                    // Right side: toast feedback OR tactile keycaps
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((msg, at)) = &self.toast {
                            if at.elapsed() < Duration::from_secs(4) {
                                ui.label(RichText::new(msg).size(11.5).color(p.success));
                                return;
                            } else {
                                self.toast = None;
                            }
                        }

                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (desc, k) in [
                            ("Éditeur", "E"),
                            ("Overlay", "C"),
                            ("OBS", "H"),
                            ("Voix", "V"),
                            ("Lire", "Espace"),
                        ] {
                            ui.label(RichText::new(desc).size(10.5).color(p.text_muted));
                            keycap(ui, k, p);
                            ui.add_space(4.0);
                        }
                    });
                });
            });
    }

    fn render_settings_drawer(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Panel::right("vox_settings")
            .resizable(false)
            .exact_size(348.0)
            .frame(
                Frame::new()
                    .fill(p.bg_surface)
                    .inner_margin(Margin::symmetric(20, 16))
                    .stroke(Stroke::NONE),
            )
            .show(ui, |ui| {
                // Left 1 px hairline divider
                let panel_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(panel_rect.left() - 20.0, panel_rect.top() - 16.0),
                        Pos2::new(panel_rect.left() - 20.0, panel_rect.bottom() + 16.0),
                    ],
                    Stroke::new(1.0, p.border_hairline),
                );

                // Header
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Réglages")
                            .font(FontId::new(16.0, FontFamily::Name(FONT_SEMIBOLD.into())))
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool_button(ui, Icon::Close, None, false, p.text_primary, p, 28.0)
                            .on_hover_text("Fermer")
                            .clicked()
                        {
                            self.settings_open = false;
                        }
                    });
                });

                ui.add_space(12.0);

                // Hick's law: 3 crisp segmented tabs instead of an overwhelming wall
                segmented_control(
                    ui,
                    "settings_tabs",
                    &[
                        (SettingsTab::Reading, "Lecture"),
                        (SettingsTab::Voice, "Voix"),
                        (SettingsTab::Appearance, "Apparence"),
                    ],
                    &mut self.settings_tab,
                    p,
                    32.0,
                );

                ui.add_space(16.0);

                let mut changed = false;
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_w = (ui.available_width() - 8.0).max(220.0);
                        ui.set_max_width(content_w);

                        match self.settings_tab {
                            SettingsTab::Reading => {
                                changed |= slider_row(
                                    ui,
                                    "Vitesse de lecture",
                                    &format!("{:.0} MPM", self.state.settings.wpm),
                                    &mut self.state.settings.wpm,
                                    60.0..=260.0,
                                    p,
                                );
                                ui.add_space(8.0);
                                let mut preset = if (self.state.settings.wpm - 120.0).abs() < 1.0 {
                                    120
                                } else if (self.state.settings.wpm - 135.0).abs() < 1.0 {
                                    135
                                } else if (self.state.settings.wpm - 155.0).abs() < 1.0 {
                                    155
                                } else {
                                    0
                                };
                                if segmented_control(
                                    ui,
                                    "wpm_presets",
                                    &[(120, "Posé 120"), (135, "YouTube 135"), (155, "Rapide 155")],
                                    &mut preset,
                                    p,
                                    30.0,
                                ) {
                                    self.state.settings.wpm = preset as f32;
                                    changed = true;
                                }

                                hairline(ui, p, 12.0);

                                setting_row(ui, "Décompte", "Délai avant le défilement", p, |ui| {
                                    let mut cd = self.state.settings.countdown_secs;
                                    if segmented_control(
                                        ui,
                                        "cd_seg",
                                        &[(0u8, "0 s"), (3u8, "3 s"), (5u8, "5 s")],
                                        &mut cd,
                                        p,
                                        28.0,
                                    ) {
                                        self.state.settings.countdown_secs = cd;
                                        changed = true;
                                    }
                                });

                                hairline(ui, p, 12.0);

                                changed |= slider_row(
                                    ui,
                                    "Taille du texte",
                                    &format!("{:.0} px", self.state.settings.font_size),
                                    &mut self.state.settings.font_size,
                                    24.0..=88.0,
                                    p,
                                );
                                ui.add_space(12.0);
                                changed |= slider_row(
                                    ui,
                                    "Interligne",
                                    &format!("{:.2}×", self.state.settings.line_height),
                                    &mut self.state.settings.line_height,
                                    1.2..=2.2,
                                    p,
                                );
                                ui.add_space(12.0);
                                changed |= slider_row(
                                    ui,
                                    "Largeur de colonne",
                                    &format!("{:.0}%", self.state.settings.column_width_pct),
                                    &mut self.state.settings.column_width_pct,
                                    38.0..=100.0,
                                    p,
                                );
                                ui.add_space(12.0);

                                setting_row(ui, "Alignement", "Colonne de lecture", p, |ui| {
                                    let mut al = self.state.settings.text_align;
                                    if segmented_control(
                                        ui,
                                        "align_seg",
                                        &[(TextAlignMode::Left, "Gauche"), (TextAlignMode::Center, "Centré")],
                                        &mut al,
                                        p,
                                        28.0,
                                    ) {
                                        self.state.settings.text_align = al;
                                        changed = true;
                                    }
                                });

                                hairline(ui, p, 12.0);

                                setting_row(
                                    ui,
                                    "Bande de focus",
                                    "Guide visuel aligné caméra",
                                    p,
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            &mut self.state.settings.show_focus_band,
                                            p,
                                        )
                                        .changed();
                                    },
                                );
                                if self.state.settings.show_focus_band {
                                    ui.add_space(12.0);
                                    changed |= slider_row(
                                        ui,
                                        "Position verticale",
                                        &format!("{:.0}%", self.state.settings.focus_y_ratio * 100.0),
                                        &mut self.state.settings.focus_y_ratio,
                                        0.16..=0.58,
                                        p,
                                    );
                                    ui.add_space(12.0);
                                    changed |= slider_row(
                                        ui,
                                        "Atténuation hors focus",
                                        &format!("{:.0}%", self.state.settings.focus_dim_amount * 100.0),
                                        &mut self.state.settings.focus_dim_amount,
                                        0.0..=0.80,
                                        p,
                                    );
                                }

                                hairline(ui, p, 12.0);

                                setting_row(
                                    ui,
                                    "Flèches de regard",
                                    "Repères latéraux discrets",
                                    p,
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            &mut self.state.settings.show_eyeline_arrows,
                                            p,
                                        )
                                        .changed();
                                    },
                                );
                                ui.add_space(12.0);
                                setting_row(
                                    ui,
                                    "Repères [PAUSE]",
                                    "Badges non comptés en MPM",
                                    p,
                                    |ui| {
                                        changed |=
                                            toggle_switch(ui, &mut self.state.settings.show_cues, p)
                                                .changed();
                                    },
                                );
                                ui.add_space(12.0);
                                setting_row(
                                    ui,
                                    "Notes //",
                                    "Indications de jeu discrètes",
                                    p,
                                    |ui| {
                                        changed |=
                                            toggle_switch(ui, &mut self.state.settings.show_notes, p)
                                                .changed();
                                    },
                                );
                            }

                            SettingsTab::Voice => {
                                setting_row(
                                    ui,
                                    "Défilement vocal",
                                    "100 % local, zéro cloud",
                                    p,
                                    |ui| {
                                        let mut on = self.state.settings.voice_scroll_enabled;
                                        if toggle_switch(ui, &mut on, p).changed() {
                                            self.toggle_voice_scroll();
                                        }
                                    },
                                );

                                hairline(ui, p, 12.0);

                                ui.label(
                                    RichText::new("Microphone d'entrée")
                                        .size(12.5)
                                        .color(p.text_primary),
                                );
                                ui.add_space(4.0);
                                let current_mic = self
                                    .state
                                    .settings
                                    .selected_mic
                                    .clone()
                                    .unwrap_or_else(|| "Microphone par défaut".to_string());
                                egui::ComboBox::from_id_salt("mic_picker")
                                    .width(content_w)
                                    .selected_text(truncate_chars(&current_mic, 32))
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                self.state.settings.selected_mic.is_none(),
                                                "Microphone par défaut",
                                            )
                                            .clicked()
                                        {
                                            self.state.settings.selected_mic = None;
                                            changed = true;
                                            if self.audio.is_running() {
                                                let _ = self.audio.start(None);
                                            }
                                        }
                                        for dev in self.mic_devices.clone() {
                                            let selected = self.state.settings.selected_mic.as_deref()
                                                == Some(dev.as_str());
                                            if ui.selectable_label(selected, &dev).clicked() {
                                                self.state.settings.selected_mic = Some(dev.clone());
                                                changed = true;
                                                if self.audio.is_running() {
                                                    let _ = self.audio.start(Some(&dev));
                                                }
                                            }
                                        }
                                    });

                                ui.add_space(16.0);

                                // Live VU meter with clean hairline threshold tick
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Niveau en direct")
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (label, col) = if self.audio.is_running() {
                                            if self.audio.vad.speaking {
                                                ("Parole détectée", p.success)
                                            } else {
                                                ("En écoute", p.text_secondary)
                                            }
                                        } else {
                                            ("En veille", p.text_muted)
                                        };
                                        ui.label(RichText::new(label).size(11.0).color(col));
                                    });
                                });
                                ui.add_space(6.0);

                                let (vu_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(content_w, 8.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    vu_rect,
                                    CornerRadius::same(4),
                                    p.bg_control,
                                );
                                let db_to_t = |db: f32| ((db + 65.0) / 65.0).clamp(0.0, 1.0);
                                let level_t = db_to_t(self.audio.vad.level_db);
                                let thresh_t = db_to_t(self.state.settings.mic_threshold_db);
                                if level_t > 0.01 {
                                    let fill = Rect::from_min_max(
                                        vu_rect.min,
                                        Pos2::new(
                                            vu_rect.left() + vu_rect.width() * level_t,
                                            vu_rect.bottom(),
                                        ),
                                    );
                                    ui.painter().rect_filled(
                                        fill,
                                        CornerRadius::same(4),
                                        if self.audio.vad.speaking {
                                            p.success
                                        } else {
                                            p.text_primary
                                        },
                                    );
                                }
                                let tx = vu_rect.left() + vu_rect.width() * thresh_t;
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(tx, vu_rect.top() - 3.0),
                                        Pos2::new(tx, vu_rect.bottom() + 3.0),
                                    ],
                                    Stroke::new(2.0, p.accent),
                                );

                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(if self.audio.is_running() {
                                        format!(
                                            "Signal {:.0} dB  ·  Bruit ambiant {:.0} dB",
                                            self.audio.vad.level_db, self.audio.vad.noise_floor_db
                                        )
                                    } else if let Some(err) = &self.audio.last_error {
                                        err.clone()
                                    } else {
                                        "Activez le suivi vocal pour calibrer votre micro.".to_string()
                                    })
                                    .font(FontId::monospace(10.5))
                                    .color(p.text_muted),
                                );

                                hairline(ui, p, 12.0);

                                changed |= slider_row(
                                    ui,
                                    "Seuil de déclenchement",
                                    &format!("{:.0} dB", self.state.settings.mic_threshold_db),
                                    &mut self.state.settings.mic_threshold_db,
                                    -58.0..=-12.0,
                                    p,
                                );
                                ui.add_space(12.0);
                                let mut hold_f = self.state.settings.mic_hold_ms as f32;
                                if slider_row(
                                    ui,
                                    "Maintien entre deux phrases",
                                    &format!("{:.0} ms", hold_f),
                                    &mut hold_f,
                                    100.0..=900.0,
                                    p,
                                ) {
                                    self.state.settings.mic_hold_ms = hold_f.round() as u32;
                                    changed = true;
                                }
                            }

                            SettingsTab::Appearance => {
                                ui.label(
                                    RichText::new("Thème")
                                        .size(12.5)
                                        .color(p.text_primary),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                                    for theme in ThemeId::ALL {
                                        let active = self.state.settings.theme == theme;
                                        if theme_preview_card(ui, theme, active, p).clicked() {
                                            self.state.settings.theme = theme;
                                            changed = true;
                                        }
                                    }
                                });

                                hairline(ui, p, 12.0);

                                changed |= slider_row(
                                    ui,
                                    "Opacité de la fenêtre",
                                    &format!("{:.0}%", self.state.settings.opacity * 100.0),
                                    &mut self.state.settings.opacity,
                                    0.30..=1.0,
                                    p,
                                );

                                hairline(ui, p, 12.0);

                                setting_row(
                                    ui,
                                    "Premier plan",
                                    "Rester au-dessus des apps",
                                    p,
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            &mut self.state.settings.always_on_top,
                                            p,
                                        )
                                        .changed();
                                    },
                                );
                                ui.add_space(12.0);
                                let obs_sub = match self.capture_status {
                                    CaptureProtectionStatus::ExcludedFromCapture => {
                                        "OS : invisible à la capture"
                                    }
                                    CaptureProtectionStatus::MonitorBlackoutFallback => {
                                        "OS : masqué (mode hérité)"
                                    }
                                    CaptureProtectionStatus::Visible => {
                                        "Cacher dans OBS / Zoom / Discord"
                                    }
                                    CaptureProtectionStatus::Unsupported => "Non supporté ici",
                                };
                                setting_row(ui, "Masquer à la capture", obs_sub, p, |ui| {
                                    changed |= toggle_switch(
                                        ui,
                                        &mut self.state.settings.exclude_from_capture,
                                        p,
                                    )
                                    .changed();
                                });
                                ui.add_space(12.0);
                                setting_row(
                                    ui,
                                    "Miroir horizontal",
                                    "Pour vitre prompteur",
                                    p,
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            &mut self.state.settings.mirror_horizontal,
                                            p,
                                        )
                                        .changed();
                                    },
                                );
                                ui.add_space(12.0);
                                setting_row(
                                    ui,
                                    "Miroir vertical",
                                    "Inversion haut / bas",
                                    p,
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            &mut self.state.settings.mirror_vertical,
                                            p,
                                        )
                                        .changed();
                                    },
                                );

                                hairline(ui, p, 12.0);

                                ui.label(
                                    RichText::new("Raccourcis")
                                        .size(12.5)
                                        .color(p.text_primary),
                                );
                                ui.add_space(8.0);
                                for (desc, k) in [
                                    ("Lire / Pause", "Espace"),
                                    ("Suivi vocal micro", "V"),
                                    ("Masquer à OBS / Zoom", "H"),
                                    ("Overlay compact", "C"),
                                    ("Miroir horizontal", "M"),
                                    ("Premier plan", "T"),
                                    ("Prompteur / Éditeur", "E"),
                                    ("Chapitre préc. / suiv.", "← / →"),
                                    ("Vitesse ±5 MPM", "Shift+↑/↓"),
                                    ("Taille du texte", "+ / −"),
                                    ("Plein écran", "F"),
                                    ("Retour au début", "R"),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(desc)
                                                .size(11.5)
                                                .color(p.text_secondary),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            keycap(ui, k, p);
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                            }
                        }
                    });

                if changed {
                    self.mark_dirty();
                }
            });
    }

    fn render_editor(&mut self, ui: &mut egui::Ui, p: Palette) {
        let opacity = self.state.settings.opacity;

        // Clean flat script library sidebar separated by 1 px hairline (zero nested card clutter)
        egui::Panel::left("vox_library")
            .resizable(false)
            .exact_size(264.0)
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(16, 16))
                    .stroke(Stroke::NONE),
            )
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.right() + 16.0, rect.top() - 16.0),
                        Pos2::new(rect.right() + 16.0, rect.bottom() + 16.0),
                    ],
                    Stroke::new(1.0, p.border_hairline),
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Scripts")
                            .font(FontId::new(14.0, FontFamily::Name(FONT_SEMIBOLD.into())))
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool_button(ui, Icon::Plus, None, false, p.text_primary, p, 26.0)
                            .on_hover_text("Nouveau script")
                            .clicked()
                        {
                            let title = format!("Script #{}", self.new_script_counter);
                            self.new_script_counter += 1;
                            self.state.create_script(
                                title,
                                "# HOOK\n\n[PAUSE]\n\nÉcrivez votre introduction ici.\n"
                                    .to_string(),
                            );
                            self.reparse_active();
                            self.scroll_y = 0.0;
                            self.mark_dirty();
                        }
                    });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if quiet_text_btn(ui, "Importer", p)
                        .on_hover_text("Ouvrir un fichier .md ou .txt")
                        .clicked()
                    {
                        self.import_script_dialog();
                    }
                    if quiet_text_btn(ui, "Exporter", p)
                        .on_hover_text("Enregistrer en .md ou .txt")
                        .clicked()
                    {
                        self.export_script_dialog();
                    }
                });

                hairline(ui, p, 12.0);

                let active_id = self.state.active_script_id;
                let items: Vec<(u64, String, usize, f32)> = self
                    .state
                    .scripts
                    .iter()
                    .map(|s| {
                        let parsed = ParsedScript::parse(&s.content);
                        let est = parsed.estimated_duration_secs(self.state.settings.wpm);
                        (s.id, s.title.clone(), parsed.total_words, est)
                    })
                    .collect();

                let mut select_id = None;
                let mut delete_id = None;
                let can_delete = items.len() > 1;

                ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (id, title, words, est) in items {
                        let is_active = id == active_id;
                        let row_w = ui.available_width();
                        let row_h = 52.0;
                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());

                        let bg = if is_active {
                            p.bg_control
                        } else if row_resp.hovered() {
                            p.bg_hover.gamma_multiply(0.55)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter()
                            .rect_filled(row_rect, CornerRadius::same(7), bg);

                        if is_active {
                            let bar = Rect::from_min_max(
                                Pos2::new(row_rect.left() + 2.0, row_rect.top() + 12.0),
                                Pos2::new(row_rect.left() + 4.5, row_rect.bottom() - 12.0),
                            );
                            ui.painter()
                                .rect_filled(bar, CornerRadius::same(2), p.accent);
                        }

                        let text_x = row_rect.left() + 12.0;
                        ui.painter().text(
                            Pos2::new(text_x, row_rect.top() + 18.0),
                            Align2::LEFT_CENTER,
                            truncate_chars(&title, 26),
                            FontId::new(12.5, FontFamily::Name(FONT_SEMIBOLD.into())),
                            if is_active {
                                p.text_primary
                            } else {
                                p.text_secondary
                            },
                        );
                        ui.painter().text(
                            Pos2::new(text_x, row_rect.top() + 36.0),
                            Align2::LEFT_CENTER,
                            format!("{words} mots · {}", format_mm_ss(est)),
                            FontId::monospace(10.5),
                            p.text_muted,
                        );

                        if row_resp.clicked() {
                            select_id = Some(id);
                        }

                        if can_delete && (row_resp.hovered() || is_active) {
                            let del_rect = Rect::from_center_size(
                                Pos2::new(row_rect.right() - 16.0, row_rect.center().y),
                                Vec2::splat(22.0),
                            );
                            let del_resp = ui.interact(
                                del_rect,
                                ui.scope_id().with(("del", id)),
                                Sense::click(),
                            );
                            if del_resp.hovered() {
                                ui.painter().rect_filled(
                                    del_rect,
                                    CornerRadius::same(5),
                                    p.accent_soft,
                                );
                            }
                            draw_icon(
                                ui.painter(),
                                del_rect.center(),
                                11.0,
                                Icon::Trash,
                                if del_resp.hovered() {
                                    p.danger
                                } else {
                                    p.text_muted
                                },
                            );
                            if del_resp.on_hover_text("Supprimer").clicked() {
                                delete_id = Some(id);
                            }
                        }
                    }
                });

                if let Some(id) = select_id {
                    self.state.active_script_id = id;
                    self.reparse_active();
                    self.scroll_y = 0.0;
                    self.mark_dirty();
                }
                if let Some(id) = delete_id {
                    if self.state.delete_script(id) {
                        self.reparse_active();
                        self.scroll_y = 0.0;
                        self.mark_dirty();
                        self.show_toast("Script supprimé");
                    }
                }
            });

        // Centered comfortable editorial writing canvas
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(32, 24)),
            )
            .show(ui, |ui| {
                let mut content_changed = false;
                let mut snippet_to_append: Option<&'static str> = None;

                let panel_total_h = ui.available_height();
                let max_col = ui.available_width().min(780.0).max(320.0);
                let side_pad = ((ui.available_width() - max_col) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    ui.vertical(|ui| {
                        ui.set_width(max_col);

                        // Title + Primary Read action
                        ui.horizontal(|ui| {
                            if let Some(script) = self.state.active_script_mut() {
                                let resp = ui.add(
                                    TextEdit::singleline(&mut script.title)
                                        .desired_width((max_col - 208.0).max(180.0))
                                        .frame(Frame::NONE)
                                        .font(FontId::new(
                                            21.0,
                                            FontFamily::Name(FONT_SEMIBOLD.into()),
                                        )),
                                );
                                if resp.changed() {
                                    script.updated_at_epoch = unix_now_secs();
                                    content_changed = true;
                                }
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if primary_button(
                                    ui,
                                    Icon::Play,
                                    "Lire",
                                    p.text_primary,
                                    p.bg_base,
                                    32.0,
                                )
                                .clicked()
                                {
                                    self.reparse_active();
                                    self.scroll_y = 0.0;
                                    self.mode = ViewMode::Prompter;
                                }
                                if quiet_text_btn(ui, "Dupliquer", p).clicked()
                                    && self.state.duplicate_active().is_some()
                                {
                                    self.reparse_active();
                                    content_changed = true;
                                    self.show_toast("Script dupliqué");
                                }
                            });
                        });

                        ui.add_space(8.0);

                        // Clean tabular metadata line
                        let est = self
                            .parsed
                            .estimated_duration_secs(self.state.settings.wpm);
                        ui.label(
                            RichText::new(format!(
                                "{} mots parlés  ·  {} à {:.0} MPM  ·  {} chapitres  ·  {} repères",
                                self.parsed.total_words,
                                format_mm_ss(est),
                                self.state.settings.wpm,
                                self.parsed.chapters.len(),
                                self.parsed.cue_count,
                            ))
                            .font(FontId::monospace(11.0))
                            .color(p.text_muted),
                        );

                        hairline(ui, p, 12.0);

                        // Minimalist snippet toolbar
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (label, snippet) in [
                                ("Chapitre", "\n\n# NOUVEAU CHAPITRE\n\n"),
                                ("Pause", "\n\n[PAUSE]\n\n"),
                                ("Respiration", "\n\n[RESPIRATION]\n\n"),
                                ("Sourire", "\n\n[SOURIRE]\n\n"),
                                ("Note", "\n\n// Note : "),
                                ("Séparateur", "\n\n---\n\n"),
                                ("Gras", " **mot clé** "),
                                ("Emphase", " *emphase* "),
                            ] {
                                if quiet_text_btn(ui, label, p).clicked() {
                                    snippet_to_append = Some(snippet);
                                }
                            }
                        });

                        ui.add_space(12.0);

                        // Generous writing surface with crisp 1 px hairline frame
                        // Compute height explicitly from outer panel_total_h (avoids egui collapse inside horizontal).
                        let editor_h = (panel_total_h - 148.0).max(320.0);
                        Frame::new()
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_hairline))
                            .corner_radius(CornerRadius::same(10))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new(max_col - 2.0, editor_h));
                                ScrollArea::vertical()
                                    .max_height(editor_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if let Some(script) = self.state.active_script_mut() {
                                            if let Some(snippet) = snippet_to_append {
                                                script.content.push_str(snippet);
                                                script.updated_at_epoch = unix_now_secs();
                                                content_changed = true;
                                            }
                                            let resp = ui.add(
                                                TextEdit::multiline(&mut script.content)
                                                    .desired_width(max_col - 4.0)
                                                    .min_size(Vec2::new(
                                                        max_col - 4.0,
                                                        (editor_h - 8.0).max(280.0),
                                                    ))
                                                    .frame(Frame::NONE)
                                                    .font(FontId::new(
                                                        15.5,
                                                        FontFamily::Proportional,
                                                    ))
                                                    .margin(Margin::symmetric(20, 18))
                                                    .hint_text(
                                                        "Écrivez ou collez votre script YouTube ici…",
                                                    ),
                                            );
                                            if resp.changed() {
                                                script.updated_at_epoch = unix_now_secs();
                                                content_changed = true;
                                            }
                                        }
                                    });
                            });
                    });
                });

                if content_changed {
                    self.reparse_active();
                    self.mark_dirty();
                }
            });
    }

    fn render_prompter(&mut self, ui: &mut egui::Ui, p: Palette) {
        let opacity = self.state.settings.opacity;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg_with_opacity(opacity)))
            .show(ui, |ui| {
                let viewport_rect = ui.max_rect();
                let view_h = viewport_rect.height().max(120.0);
                let view_w = viewport_rect.width().max(200.0);

                let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_delta.abs() > 0.1
                    && viewport_rect.contains(
                        ui.input(|i| i.pointer.hover_pos().unwrap_or(viewport_rect.center())),
                    )
                {
                    self.scroll_y = (self.scroll_y - scroll_delta * 1.6)
                        .clamp(0.0, self.max_scroll_y.max(0.0));
                }

                let bg_resp = ui.interact(
                    viewport_rect,
                    ui.scope_id().with("prompter_bg"),
                    Sense::click(),
                );
                if bg_resp.double_clicked() {
                    self.toggle_play();
                }

                let focus_y = if self.compact_mode {
                    viewport_rect.top() + view_h * 0.50
                } else {
                    viewport_rect.top() + view_h * self.state.settings.focus_y_ratio
                };
                let band_h = self
                    .state
                    .settings
                    .focus_band_height
                    .max(self.state.settings.font_size * 2.2);
                let band_top = focus_y - band_h * 0.5;
                let band_bottom = focus_y + band_h * 0.5;

                // Ultra-refined Focus Band: soft neutral wash + 1 px hairlines
                if self.state.settings.show_focus_band {
                    let band_rect = Rect::from_min_max(
                        Pos2::new(viewport_rect.left(), band_top),
                        Pos2::new(viewport_rect.right(), band_bottom),
                    );
                    ui.painter().rect_filled(band_rect, 0.0, p.focus_band);
                    ui.painter().line_segment(
                        [
                            Pos2::new(viewport_rect.left(), band_top),
                            Pos2::new(viewport_rect.right(), band_top),
                        ],
                        Stroke::new(1.0, p.focus_border),
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(viewport_rect.left(), band_bottom),
                            Pos2::new(viewport_rect.right(), band_bottom),
                        ],
                        Stroke::new(1.0, p.focus_border),
                    );
                }

                let col_w = (view_w * (self.state.settings.column_width_pct / 100.0))
                    .clamp(240.0, (view_w - 64.0).max(240.0));
                let col_left = viewport_rect.center().x - col_w * 0.5;
                let col_right = col_left + col_w;

                let painter = ui.painter().with_clip_rect(viewport_rect);
                let mut prompter_shapes: Vec<Shape> = Vec::new();

                let top_pad = (focus_y - viewport_rect.top()).max(40.0);
                let mut cursor_y = viewport_rect.top() + top_pad - self.scroll_y;
                let start_cursor_y = cursor_y + self.scroll_y;
                let mut new_chapters = Vec::new();

                let font_size = self.state.settings.font_size;
                let line_height_px = font_size * self.state.settings.line_height;
                let center_align = self.state.settings.text_align == TextAlignMode::Center;

                for (idx, block) in self.parsed.blocks.iter().enumerate() {
                    match block {
                        ScriptBlock::Blank => {
                            cursor_y += line_height_px * 0.50;
                        }
                        ScriptBlock::Divider => {
                            let y = cursor_y + 12.0;
                            if y > viewport_rect.top() - 40.0 && y < viewport_rect.bottom() + 40.0 {
                                prompter_shapes.push(Shape::line_segment(
                                    [Pos2::new(col_left, y), Pos2::new(col_right, y)],
                                    Stroke::new(1.0, p.border_hairline),
                                ));
                            }
                            cursor_y += 28.0;
                        }
                        ScriptBlock::Note { text } => {
                            if !self.state.settings.show_notes {
                                continue;
                            }
                            let note_font = FontId::new(
                                (font_size * 0.40).clamp(12.0, 18.0),
                                FontFamily::Name(FONT_ITALIC.into()),
                            );
                            let galley = painter.layout(
                                format!("// {text}"),
                                note_font,
                                p.text_muted,
                                col_w,
                            );
                            let h = galley.size().y;
                            if cursor_y + h > viewport_rect.top() - 60.0
                                && cursor_y < viewport_rect.bottom() + 60.0
                            {
                                let x = if center_align {
                                    viewport_rect.center().x - galley.size().x * 0.5
                                } else {
                                    col_left
                                };
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x, cursor_y),
                                    galley,
                                    p.text_muted,
                                )));
                            }
                            cursor_y += h + 12.0;
                        }
                        ScriptBlock::Cue { label } => {
                            if !self.state.settings.show_cues {
                                continue;
                            }
                            let cue_font = FontId::monospace((font_size * 0.30).clamp(10.5, 13.5));
                            let galley =
                                painter.layout_no_wrap(label.to_uppercase(), cue_font, p.cue_fg);
                            let pill_w = galley.size().x + 18.0;
                            let pill_h = galley.size().y + 8.0;
                            if cursor_y + pill_h > viewport_rect.top() - 60.0
                                && cursor_y < viewport_rect.bottom() + 60.0
                            {
                                let x = if center_align {
                                    viewport_rect.center().x - pill_w * 0.5
                                } else {
                                    col_left
                                };
                                let pill_rect = Rect::from_min_size(
                                    Pos2::new(x, cursor_y),
                                    Vec2::new(pill_w, pill_h),
                                );
                                prompter_shapes.push(Shape::rect_filled(
                                    pill_rect,
                                    CornerRadius::same(5),
                                    p.cue_bg,
                                ));
                                prompter_shapes.push(Shape::rect_stroke(
                                    pill_rect,
                                    CornerRadius::same(5),
                                    Stroke::new(1.0, p.border_strong),
                                    StrokeKind::Inside,
                                ));
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x + 9.0, cursor_y + 4.0),
                                    galley,
                                    p.cue_fg,
                                )));
                            }
                            cursor_y += pill_h + 16.0;
                        }
                        ScriptBlock::Chapter { level, title } => {
                            let y_offset = cursor_y + self.scroll_y - start_cursor_y;
                            new_chapters.push((idx, title.clone(), y_offset.max(0.0)));

                            // Minimal editorial chapter header: thin vertical crimson bar + crisp uppercase title
                            let ch_size = if *level == 1 {
                                (font_size * 0.36).clamp(12.0, 17.0)
                            } else {
                                (font_size * 0.32).clamp(11.0, 15.0)
                            };
                            let ch_font = FontId::new(ch_size, FontFamily::Name(FONT_SEMIBOLD.into()));
                            let galley = painter.layout(
                                title.to_uppercase(),
                                ch_font,
                                p.text_secondary,
                                (col_w - 18.0).max(120.0),
                            );
                            let h = galley.size().y;
                            if cursor_y + h > viewport_rect.top() - 60.0
                                && cursor_y < viewport_rect.bottom() + 60.0
                            {
                                let x = if center_align {
                                    viewport_rect.center().x - (galley.size().x + 14.0) * 0.5
                                } else {
                                    col_left
                                };
                                let rule = Rect::from_min_size(
                                    Pos2::new(x, cursor_y + 2.0),
                                    Vec2::new(3.0, (h - 4.0).max(12.0)),
                                );
                                prompter_shapes.push(Shape::rect_filled(
                                    rule,
                                    CornerRadius::same(1),
                                    p.accent,
                                ));
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x + 12.0, cursor_y),
                                    galley,
                                    p.text_secondary,
                                )));
                            }
                            cursor_y += h + 20.0;
                        }
                        ScriptBlock::Paragraph { spans, .. } => {
                            let mut job = LayoutJob::default();
                            job.wrap.max_width = col_w;
                            job.halign = if center_align {
                                Align::Center
                            } else {
                                Align::LEFT
                            };

                            let regular_font = FontId::new(font_size, FontFamily::Proportional);
                            let bold_font =
                                FontId::new(font_size, FontFamily::Name(FONT_SEMIBOLD.into()));
                            let italic_font =
                                FontId::new(font_size, FontFamily::Name(FONT_ITALIC.into()));
                            let cue_font = FontId::monospace((font_size * 0.44).clamp(12.0, 18.0));
                            let line_spacing_extra =
                                (font_size * (self.state.settings.line_height - 1.18)).max(0.0);

                            for span in spans {
                                match span {
                                    InlineSpan::Normal(t) => {
                                        job.append(
                                            t,
                                            0.0,
                                            egui::TextFormat {
                                                font_id: regular_font.clone(),
                                                color: p.text_primary,
                                                line_height: Some(line_height_px),
                                                ..Default::default()
                                            },
                                        );
                                    }
                                    InlineSpan::Bold(t) => {
                                        job.append(
                                            t,
                                            0.0,
                                            egui::TextFormat {
                                                font_id: bold_font.clone(),
                                                color: p.text_primary,
                                                underline: Stroke::new(
                                                    2.0,
                                                    p.accent.gamma_multiply(0.85),
                                                ),
                                                line_height: Some(line_height_px),
                                                ..Default::default()
                                            },
                                        );
                                    }
                                    InlineSpan::Emphasis(t) => {
                                        job.append(
                                            t,
                                            0.0,
                                            egui::TextFormat {
                                                font_id: italic_font.clone(),
                                                color: p.emphasis_fg,
                                                line_height: Some(line_height_px),
                                                ..Default::default()
                                            },
                                        );
                                    }
                                    InlineSpan::Cue(label) => {
                                        if self.state.settings.show_cues {
                                            job.append(
                                                &format!(" {} ", label.to_uppercase()),
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: cue_font.clone(),
                                                    color: p.cue_fg,
                                                    background: p.cue_bg,
                                                    valign: Align::Center,
                                                    line_height: Some(line_height_px),
                                                    ..Default::default()
                                                },
                                            );
                                        }
                                    }
                                }
                            }

                            let galley = painter.layout_job(job);
                            let h = galley.size().y;
                            if cursor_y + h > viewport_rect.top() - 120.0
                                && cursor_y < viewport_rect.bottom() + 120.0
                            {
                                let x = if center_align {
                                    viewport_rect.center().x - galley.size().x * 0.5
                                } else {
                                    col_left
                                };
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x, cursor_y),
                                    galley,
                                    p.text_primary,
                                )));
                            }
                            cursor_y += h + 16.0 + line_spacing_extra * 0.2;
                        }
                    }
                }

                let total_h = (cursor_y + self.scroll_y - start_cursor_y).max(0.0);
                self.content_height = total_h;
                self.max_scroll_y = (total_h - band_h * 0.35).max(0.0);
                self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll_y);
                self.chapter_y_offsets = new_chapters;

                if let Some(target_idx) = self.jump_to_chapter_idx.take() {
                    if let Some((_, _, target_y)) = self.chapter_y_offsets.get(target_idx) {
                        self.scroll_y = target_y.clamp(0.0, self.max_scroll_y);
                    }
                }

                // Crisp sub-pixel mirroring for glass beam-splitter teleprompters
                if self.state.settings.mirror_horizontal || self.state.settings.mirror_vertical {
                    let mirror_h = self.state.settings.mirror_horizontal;
                    let mirror_v = self.state.settings.mirror_vertical;
                    let cx = viewport_rect.center().x;
                    let cy = viewport_rect.center().y;
                    let font_tex_size = ui
                        .ctx()
                        .tex_manager()
                        .read()
                        .meta(egui::TextureId::default())
                        .map(|m| [m.resolution[0] as f32, m.resolution[1] as f32])
                        .unwrap_or([2048.0, 2048.0]);
                    for s in &mut prompter_shapes {
                        mirror_shape(s, cx, cy, mirror_h, mirror_v, font_tex_size);
                    }
                }
                painter.extend(prompter_shapes);

                // Clean neutral dimming curtains above & below focus band
                if self.state.settings.show_focus_band && self.state.settings.focus_dim_amount > 0.01
                {
                    let dim_alpha = (self.state.settings.focus_dim_amount
                        * self.state.settings.opacity
                        * 255.0)
                        .round()
                        .clamp(0.0, 225.0) as u8;
                    let dim_color = Color32::from_rgba_unmultiplied(
                        p.bg_base.r(),
                        p.bg_base.g(),
                        p.bg_base.b(),
                        dim_alpha,
                    );
                    let top_dim = Rect::from_min_max(
                        viewport_rect.min,
                        Pos2::new(viewport_rect.right(), band_top.max(viewport_rect.top())),
                    );
                    let bot_dim = Rect::from_min_max(
                        Pos2::new(viewport_rect.left(), band_bottom.min(viewport_rect.bottom())),
                        viewport_rect.max,
                    );
                    painter.rect_filled(top_dim, 0.0, dim_color);
                    painter.rect_filled(bot_dim, 0.0, dim_color);
                }

                // Minimalist vector eye-line chevrons
                if self.state.settings.show_eyeline_arrows {
                    let left_x = (col_left - 24.0).max(viewport_rect.left() + 16.0);
                    let right_x = (col_right + 24.0).min(viewport_rect.right() - 16.0);
                    let s = 7.0;
                    let chevron_stroke = Stroke::new(1.8, p.accent);
                    painter.add(Shape::line(
                        vec![
                            Pos2::new(left_x - s * 0.6, focus_y - s),
                            Pos2::new(left_x + s * 0.5, focus_y),
                            Pos2::new(left_x - s * 0.6, focus_y + s),
                        ],
                        chevron_stroke,
                    ));
                    painter.add(Shape::line(
                        vec![
                            Pos2::new(right_x + s * 0.6, focus_y - s),
                            Pos2::new(right_x - s * 0.5, focus_y),
                            Pos2::new(right_x + s * 0.6, focus_y + s),
                        ],
                        chevron_stroke,
                    ));
                }

                // Subtle monospace mirror indicator
                if self.state.settings.mirror_horizontal || self.state.settings.mirror_vertical {
                    let txt = match (
                        self.state.settings.mirror_horizontal,
                        self.state.settings.mirror_vertical,
                    ) {
                        (true, true) => "MIROIR H+V",
                        (true, false) => "MIROIR H",
                        (false, true) => "MIROIR V",
                        _ => "",
                    };
                    painter.text(
                        Pos2::new(viewport_rect.right() - 20.0, viewport_rect.top() + 16.0),
                        Align2::RIGHT_TOP,
                        txt,
                        FontId::monospace(10.5),
                        p.text_muted,
                    );
                }

                // Clean countdown overlay
                if self.countdown_remaining > 0.0 {
                    let num = self.countdown_remaining.ceil() as i32;
                    let overlay = egui::Area::new(ui.scope_id().with("countdown_overlay"))
                        .order(Order::Foreground)
                        .anchor(Align2::CENTER_CENTER, Vec2::ZERO);
                    overlay.show(ui.ctx(), |ui| {
                        Frame::new()
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_strong))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(48, 28))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(format!("{num}"))
                                            .font(FontId::new(
                                                88.0,
                                                FontFamily::Name(FONT_SEMIBOLD.into()),
                                            ))
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new("Préparez votre voix")
                                            .size(13.0)
                                            .color(p.text_muted),
                                    );
                                });
                            });
                    });
                }
            });
    }
}

impl eframe::App for VoxPromptApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_window_flags(&ctx, frame);
        self.handle_shortcuts(&ctx);
        self.advance_playback(&ctx);

        let palette = self.state.settings.theme.palette();
        self.apply_egui_visuals(&ctx, palette);

        if self.compact_mode {
            self.render_compact_hud(ui, palette);
            self.render_prompter(ui, palette);
            return;
        }

        self.render_top_bar(ui, palette);
        self.render_bottom_bar(ui, palette);

        if self.settings_open {
            self.render_settings_drawer(ui, palette);
        }

        match self.mode {
            ViewMode::Prompter => self.render_prompter(ui, palette),
            ViewMode::Editor => self.render_editor(ui, palette),
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.audio.stop();
        let _ = save_state(&self.state);
    }
}

fn vertical_divider(ui: &mut egui::Ui, p: Palette, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, height), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.border_hairline);
}

fn stepper_btn(ui: &mut egui::Ui, label: &str, p: Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), p.bg_hover);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(14.0),
        if resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        },
    );
    resp
}

fn quiet_text_btn(ui: &mut egui::Ui, label: &str, p: Palette) -> egui::Response {
    let font = FontId::new(11.5, FontFamily::Name(FONT_SEMIBOLD.into()));
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, p.text_secondary);
    let size = Vec2::new(galley.size().x + 16.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        if resp.hovered() {
            p.bg_hover
        } else {
            p.bg_control
        },
        Stroke::new(
            1.0,
            if resp.hovered() {
                p.border_strong
            } else {
                p.border_hairline
            },
        ),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        if resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        },
    );
    resp
}

fn mirror_shape(
    shape: &mut Shape,
    cx: f32,
    cy: f32,
    flip_x: bool,
    flip_y: bool,
    font_tex_size: [f32; 2],
) {
    let flip = |pos: &mut Pos2| {
        if flip_x {
            pos.x = 2.0 * cx - pos.x;
        }
        if flip_y {
            pos.y = 2.0 * cy - pos.y;
        }
    };

    match shape {
        Shape::Vec(shapes) => {
            for s in shapes {
                mirror_shape(s, cx, cy, flip_x, flip_y, font_tex_size);
            }
        }
        Shape::Text(TextShape { pos, galley, .. }) => {
            let origin = *pos;
            let inv_w = 1.0 / font_tex_size[0].max(1.0);
            let inv_h = 1.0 / font_tex_size[1].max(1.0);
            let mut mesh = egui::Mesh::default();
            for row in &galley.rows {
                let row_mesh = &row.visuals.mesh;
                if row_mesh.is_empty() {
                    continue;
                }
                let idx_offset = mesh.vertices.len() as u32;
                let row_origin = origin + row.pos.to_vec2();
                mesh.indices
                    .extend(row_mesh.indices.iter().map(|i| i + idx_offset));
                mesh.vertices.extend(row_mesh.vertices.iter().map(|v| {
                    let mut out = *v;
                    out.pos.x += row_origin.x;
                    out.pos.y += row_origin.y;
                    out.uv.x *= inv_w;
                    out.uv.y *= inv_h;
                    flip(&mut out.pos);
                    out
                }));
            }
            *shape = Shape::Mesh(std::sync::Arc::new(mesh));
        }
        Shape::LineSegment { points, .. } => {
            flip(&mut points[0]);
            flip(&mut points[1]);
        }
        Shape::Rect(rect_shape) => {
            let mut min = rect_shape.rect.min;
            let mut max = rect_shape.rect.max;
            flip(&mut min);
            flip(&mut max);
            rect_shape.rect = Rect::from_two_pos(min, max);
        }
        Shape::Mesh(mesh) => {
            let cloned = std::sync::Arc::make_mut(mesh);
            for v in &mut cloned.vertices {
                flip(&mut v.pos);
            }
        }
        Shape::Path(path) => {
            for pt in &mut path.points {
                flip(pt);
            }
        }
        Shape::Circle(c) => {
            flip(&mut c.center);
        }
        _ => {}
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
