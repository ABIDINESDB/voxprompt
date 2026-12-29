use crate::fonts::{FONT_BOLD, FONT_ITALIC};
use crate::script::{
    InlineSpan, ParsedScript, ScriptBlock, format_mm_ss,
};
use crate::storage::{
    AppStateData, TextAlignMode, save_state, unix_now_secs,
};
use crate::theme::{Palette, ThemeId};
use crate::voice::AudioMonitor;
use crate::win_native::{
    CaptureProtectionStatus, get_capture_status, set_exclude_from_capture,
};
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Key,
    Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Shape,
    Stroke, StrokeKind, TextEdit, Vec2, ViewportCommand, WindowLevel,
    epaint::TextShape, text::LayoutJob,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Prompter,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupMode {
    Normal,
    PrompterPlaying,
    Editor,
    Compact,
    Settings,
    Mirror,
    ObsCheck,
}

pub struct VoxPromptApp {
    state: AppStateData,
    parsed: ParsedScript,
    mode: ViewMode,
    compact_mode: bool,
    settings_open: bool,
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

    // Rename dialog state
    new_script_counter: u32,
    first_frame_applied: bool,
    startup_mode: StartupMode,
}

impl VoxPromptApp {
    pub fn new(mut state: AppStateData, initial_file: Option<String>, startup_mode: StartupMode) -> Self {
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
                        self.show_toast("Masqué (mode écran noir hérité Windows)");
                    }
                    CaptureProtectionStatus::Visible => {
                        self.show_toast("Visible à la capture d'écran");
                    }
                    CaptureProtectionStatus::Unsupported => {
                        self.show_toast("Masquage capture non supporté ici");
                    }
                }
            }
        } else if !self.first_frame_applied {
            self.capture_status = get_capture_status(frame);
        }

    if matches!(self.startup_mode, StartupMode::ObsCheck) {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open("obs_proof.txt") {
                use std::io::Write;
                let res = set_exclude_from_capture(frame, true);
                let _ = writeln!(f, "OBS_EXCLUDE_STATUS={res:?}");
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if !self.first_frame_applied {
            self.first_frame_applied = true;
            if matches!(self.startup_mode, StartupMode::PrompterPlaying) {
                self.scroll_y = 48.0;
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
                    self.show_toast("Mode vocal activé — parlez pour défiler");
                }
                Err(err) => {
                    self.state.settings.voice_scroll_enabled = false;
                    self.show_toast(err);
                }
            }
        } else {
            self.audio.stop();
            self.state.settings.voice_scroll_enabled = false;
            self.show_toast("Mode vocal désactivé");
        }
        self.mark_dirty();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Don't hijack typing keys when editing text in Editor mode.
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
                    ViewMode::Prompter => ViewMode::Editor,
                    ViewMode::Editor => {
                        self.reparse_active();
                        ViewMode::Prompter
                    }
                };
            }
            if i.key_pressed(Key::C) {
                self.compact_mode = !self.compact_mode;
                self.show_toast(if self.compact_mode {
                    "Overlay compact activé (C pour quitter)"
                } else {
                    "Mode fenêtre standard"
                });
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
                self.show_toast(if self.state.settings.mirror_horizontal {
                    "Miroir horizontal activé"
                } else {
                    "Miroir horizontal désactivé"
                });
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
                    self.scroll_y = (self.scroll_y - 60.0).max(0.0);
                }
            }
            if i.key_pressed(Key::ArrowDown) {
                if i.modifiers.shift {
                    self.state.settings.wpm = (self.state.settings.wpm - 5.0).clamp(60.0, 260.0);
                    self.mark_dirty();
                } else {
                    self.scroll_y = (self.scroll_y + 60.0).min(self.max_scroll_y.max(0.0));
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
                    (self.state.settings.font_size + 2.0).clamp(22.0, 92.0);
                self.mark_dirty();
            }
            if i.key_pressed(Key::Minus) {
                self.state.settings.font_size =
                    (self.state.settings.font_size - 2.0).clamp(22.0, 92.0);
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

        // Tick audio monitor if voice scrolling is enabled OR settings drawer is open with running mic.
        let mut voice_factor = 0.0f32;
        if self.audio.is_running() {
            voice_factor = self.audio.tick(
                self.state.settings.mic_threshold_db,
                self.state.settings.mic_hold_ms,
                dt,
            );
        }

        // Countdown before starting manual playback.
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
                    self.show_toast("Fin du script atteinte !");
                }
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.audio.is_running() {
            ctx.request_repaint_after(Duration::from_millis(45));
        }

        // Debounced auto-save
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
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = p.surface;
        visuals.window_stroke = Stroke::new(1.0, p.border);
        visuals.override_text_color = Some(p.text);
        visuals.selection.bg_fill = p.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.noninteractive.bg_fill = p.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.bg_fill = p.surface_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.hovered.bg_fill = p.accent_soft;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.active.bg_fill = p.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, p.bg);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
        visuals.widgets.active.corner_radius = CornerRadius::same(7);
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
                    self.show_toast("Script importé avec succès");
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
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Brand mark
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    let dot_color = if self.playing { p.success } else { p.accent };
                    ui.painter()
                        .circle_filled(dot_rect.center(), 4.5, dot_color);
                    ui.label(
                        RichText::new("VOXPROMPT")
                            .font(FontId::new(13.5, FontFamily::Name(FONT_BOLD.into())))
                            .color(p.text),
                    );

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);

                    // View Switcher
                    let is_prompter = self.mode == ViewMode::Prompter;
                    if pill_button(ui, "Prompteur", is_prompter, p.accent, p.bg, p.surface_alt, p.text).clicked() {
                        if !is_prompter {
                            self.reparse_active();
                            self.mode = ViewMode::Prompter;
                        }
                    }
                    if pill_button(ui, "Éditeur", !is_prompter, p.accent, p.bg, p.surface_alt, p.text).clicked() {
                        self.playing = false;
                        self.countdown_remaining = 0.0;
                        self.mode = ViewMode::Editor;
                    }

                    if self.mode == ViewMode::Prompter {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        // Play / Pause
                        let play_label = if self.countdown_remaining > 0.0 {
                            format!("Annuler ({})", self.countdown_remaining.ceil() as i32)
                        } else if self.playing {
                            "Pause".to_string()
                        } else {
                            "Lire".to_string()
                        };
                        let play_bg = if self.countdown_remaining > 0.0 {
                            p.warning
                        } else if self.playing {
                            p.success
                        } else {
                            p.accent
                        };
                        if pill_button(ui, &play_label, true, play_bg, p.bg, p.surface_alt, p.text).clicked() {
                            self.toggle_play();
                        }

                        if ui
                            .button(RichText::new("Début").size(12.0))
                            .on_hover_text("Retour au début (R)")
                            .clicked()
                        {
                            self.reset_scroll();
                        }

                        // Quick WPM stepper
                        ui.add_space(4.0);
                        if ui.button("−").on_hover_text("Ralentir (-5 MPM)").clicked() {
                            self.state.settings.wpm =
                                (self.state.settings.wpm - 5.0).clamp(60.0, 260.0);
                            self.mark_dirty();
                        }
                        ui.label(
                            RichText::new(format!("{:.0} MPM", self.state.settings.wpm))
                                .font(FontId::new(13.0, FontFamily::Name(FONT_BOLD.into())))
                                .color(p.text),
                        )
                        .on_hover_text("Vitesse en mots par minute (idéal voix off FR : 130–145)");
                        if ui.button("+").on_hover_text("Accélérer (+5 MPM)").clicked() {
                            self.state.settings.wpm =
                                (self.state.settings.wpm + 5.0).clamp(60.0, 260.0);
                            self.mark_dirty();
                        }
                    }

                    // Right-aligned studio controls
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        if pill_button(
                            ui,
                            "Réglages",
                            self.settings_open,
                            p.accent_soft,
                            p.accent,
                            p.surface_alt,
                            p.text,
                        )
                        .clicked()
                        {
                            self.settings_open = !self.settings_open;
                            if self.settings_open && !self.mic_refresh_done {
                                self.mic_devices = AudioMonitor::list_input_devices();
                                self.mic_refresh_done = true;
                            }
                        }

                        if ui
                            .button(RichText::new("Overlay").size(12.5))
                            .on_hover_text("Mode flottant minimal sous la webcam (C)")
                            .clicked()
                        {
                            self.compact_mode = true;
                            self.mode = ViewMode::Prompter;
                            self.show_toast("Overlay compact activé (C pour revenir)");
                        }

                        // Always on top
                        if pill_button(
                            ui,
                            "Épinglé",
                            self.state.settings.always_on_top,
                            p.accent_soft,
                            p.accent,
                            p.surface_alt,
                            p.text_muted,
                        )
                        .on_hover_text("Toujours au premier plan (T)")
                        .clicked()
                        {
                            self.state.settings.always_on_top = !self.state.settings.always_on_top;
                            self.mark_dirty();
                        }

                        // Hide from OBS / screen capture
                        let obs_active = self.capture_status.is_hidden();
                        let obs_label = if obs_active { "OBS: Masqué" } else { "OBS: Visible" };
                        if pill_button(
                            ui,
                            obs_label,
                            obs_active,
                            Color32::from_rgba_unmultiplied(52, 211, 153, 45),
                            p.success,
                            p.surface_alt,
                            p.text_muted,
                        )
                        .on_hover_text("Masquer cette fenêtre dans OBS, Zoom, Teams, Discord (H)")
                        .clicked()
                        {
                            self.state.settings.exclude_from_capture =
                                !self.state.settings.exclude_from_capture;
                            self.mark_dirty();
                        }

                        // Mirror quick toggle
                        if pill_button(
                            ui,
                            "Miroir",
                            self.state.settings.mirror_horizontal,
                            p.accent_soft,
                            p.accent,
                            p.surface_alt,
                            p.text_muted,
                        )
                        .on_hover_text("Miroir horizontal pour vitre prompteur (M)")
                        .clicked()
                        {
                            self.state.settings.mirror_horizontal =
                                !self.state.settings.mirror_horizontal;
                            self.mark_dirty();
                        }

                        // Voice scroll quick toggle + live micro bar
                        let vad_on = self.state.settings.voice_scroll_enabled;
                        let speaking = vad_on && self.audio.vad.speaking;
                        let voice_bg = if speaking {
                            Color32::from_rgba_unmultiplied(52, 211, 153, 55)
                        } else if vad_on {
                            p.accent_soft
                        } else {
                            p.surface_alt
                        };
                        let voice_fg = if speaking {
                            p.success
                        } else if vad_on {
                            p.accent
                        } else {
                            p.text_muted
                        };
                        let voice_label = if speaking {
                            "Voix ON"
                        } else if vad_on {
                            "Voix (écoute)"
                        } else {
                            "Voix"
                        };
                        if pill_button(ui, voice_label, vad_on, voice_bg, voice_fg, p.surface_alt, p.text_muted)
                            .on_hover_text("Défilement activé par votre voix via le micro local (V)")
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
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .inner_margin(Margin::symmetric(12, 7))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Drag handle for frameless window positioning
                    let drag_resp = ui
                        .add(
                            egui::Label::new(
                                RichText::new(":: VOXPROMPT")
                                    .font(FontId::new(12.0, FontFamily::Name(FONT_BOLD.into())))
                                    .color(p.accent),
                            )
                            .sense(Sense::drag()),
                        )
                        .on_hover_text("Glisser pour placer juste sous votre caméra");
                    if drag_resp.drag_started() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    ui.add_space(6.0);
                    let play_txt = if self.playing { "Pause" } else { "Lire" };
                    if pill_button(
                        ui,
                        play_txt,
                        true,
                        if self.playing { p.success } else { p.accent },
                        p.bg,
                        p.surface_alt,
                        p.text,
                    )
                    .on_hover_text("Lire / Pause (Espace)")
                    .clicked()
                    {
                        self.toggle_play();
                    }

                    if ui.button(RichText::new("Début").size(11.5)).on_hover_text("Début (R)").clicked() {
                        self.reset_scroll();
                    }

                    let vad_on = self.state.settings.voice_scroll_enabled;
                    let vad_color = if vad_on && self.audio.vad.speaking {
                        p.success
                    } else if vad_on {
                        p.accent
                    } else {
                        p.text_muted
                    };
                    if ui
                        .button(RichText::new("Voix").size(11.5).color(vad_color))
                        .on_hover_text("Activer / couper le suivi vocal (V)")
                        .clicked()
                    {
                        self.toggle_voice_scroll();
                    }

                    ui.label(
                        RichText::new(format!("{:.0} MPM", self.state.settings.wpm))
                            .size(11.5)
                            .color(p.text_muted),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(RichText::new("Agrandir").size(11.5))
                            .on_hover_text("Revenir en mode normal (C)")
                            .clicked()
                        {
                            self.compact_mode = false;
                        }
                        let obs_on = self.capture_status.is_hidden();
                        if ui
                            .button(
                                RichText::new(if obs_on { "OBS: Masqué" } else { "OBS" })
                                    .size(11.5)
                                    .color(if obs_on { p.success } else { p.text_muted }),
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
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(14, 5))
                    .stroke(Stroke::new(1.0, p.border)),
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

                // Slim progress bar painted at the top border of the footer
                let bar_rect = ui.max_rect();
                let track = Rect::from_min_max(
                    Pos2::new(bar_rect.left() - 14.0, bar_rect.top() - 5.0),
                    Pos2::new(bar_rect.right() + 14.0, bar_rect.top() - 2.0),
                );
                ui.painter().rect_filled(track, 0.0, p.surface_alt);
                let fill = Rect::from_min_max(
                    track.min,
                    Pos2::new(track.left() + track.width() * progress, track.bottom()),
                );
                ui.painter().rect_filled(fill, 0.0, p.accent);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    ui.label(
                        RichText::new(format!("{:>3.0}%", progress * 100.0))
                            .font(FontId::new(12.0, FontFamily::Name(FONT_BOLD.into())))
                            .color(p.accent),
                    );
                    ui.label(
                        RichText::new(format!("{} mots", self.parsed.total_words))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                    ui.label(
                        RichText::new(format!("Restant {}", format_mm_ss(remaining_secs)))
                            .size(12.0)
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!("Prise {}", format_mm_ss(self.elapsed_recording_secs)))
                            .size(12.0)
                            .color(p.text_muted),
                    );

                    // Quick chapter jump pills
                    if self.mode == ViewMode::Prompter && !self.chapter_y_offsets.is_empty() {
                        ui.separator();
                        let chapters = self.chapter_y_offsets.clone();
                        for (idx, (_, title, _)) in chapters.iter().enumerate().take(6) {
                            let short = truncate_chars(title, 18);
                            if ui
                                .small_button(RichText::new(short).size(11.0).color(p.text_muted))
                                .on_hover_text(title)
                                .clicked()
                            {
                                self.jump_to_chapter_idx = Some(idx);
                            }
                        }
                    }

                    // Toast notification on the right
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((msg, at)) = &self.toast {
                            if at.elapsed() < Duration::from_secs(4) {
                                ui.label(
                                    RichText::new(msg)
                                        .size(11.5)
                                        .color(p.success),
                                );
                            } else {
                                self.toast = None;
                            }
                        } else {
                            let hint = if self.mode == ViewMode::Prompter {
                                "Espace : lire · V : voix · H : OBS · M : miroir · C : overlay · E : éditeur"
                            } else {
                                "Syntaxes : # Chapitre · [PAUSE] · **gras** · *emphase* · // note"
                            };
                            ui.label(RichText::new(hint).size(11.0).color(p.text_muted));
                        }
                    });
                });
            });
    }

    fn render_settings_drawer(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Panel::right("vox_settings")
            .resizable(true)
            .default_size(310.0)
            .min_size(275.0)
            .max_size(420.0)
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(0.98))
                    .inner_margin(Margin::symmetric(16, 12))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Réglages Studio")
                            .font(FontId::new(15.0, FontFamily::Name(FONT_BOLD.into())))
                            .color(p.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("×").on_hover_text("Fermer les réglages").clicked() {
                            self.settings_open = false;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();

                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    ui.spacing_mut().item_spacing.y = 8.0;

                    // --- Rythme & Vitesse ---
                    section_title(ui, "RYTHME & VOIX OFF", p);
                    let mut changed = false;

                    ui.horizontal(|ui| {
                        ui.label("Vitesse (MPM)");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}", self.state.settings.wpm))
                                    .color(p.accent),
                            );
                        });
                    });
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.wpm, 60.0..=260.0).show_value(false))
                        .changed();

                    ui.horizontal(|ui| {
                        for (label, val) in [("Posé 120", 120.0), ("YouTube 135", 135.0), ("Rapide 155", 155.0)] {
                            if ui.small_button(label).clicked() {
                                self.state.settings.wpm = val;
                                changed = true;
                            }
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Décompte départ :");
                        for s in [0u8, 3, 5] {
                            let label = if s == 0 { "0 s".to_string() } else { format!("{s} s") };
                            if ui.selectable_label(self.state.settings.countdown_secs == s, label).clicked() {
                                self.state.settings.countdown_secs = s;
                                changed = true;
                            }
                        }
                    });

                    ui.separator();

                    // --- Défilement vocal VAD ---
                    section_title(ui, "DÉFILEMENT VOCAL (MICRO LOCAL)", p);
                    let vad_label = if self.state.settings.voice_scroll_enabled {
                        "Couper le suivi vocal"
                    } else {
                        "Activer le suivi vocal"
                    };
                    if ui.button(RichText::new(vad_label).color(if self.state.settings.voice_scroll_enabled {
                        p.success
                    } else {
                        p.accent
                    })).clicked() {
                        self.toggle_voice_scroll();
                    }

                    // Mic selector
                    let current_mic = self
                        .state
                        .settings
                        .selected_mic
                        .clone()
                        .unwrap_or_else(|| "Microphone par défaut".to_string());
                    egui::ComboBox::from_id_salt("mic_picker")
                        .width(ui.available_width())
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
                                let selected = self.state.settings.selected_mic.as_deref() == Some(dev.as_str());
                                if ui.selectable_label(selected, &dev).clicked() {
                                    self.state.settings.selected_mic = Some(dev.clone());
                                    changed = true;
                                    if self.audio.is_running() {
                                        let _ = self.audio.start(Some(&dev));
                                    }
                                }
                            }
                        });

                    // Live VU meter + threshold line
                    let (vu_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
                    ui.painter().rect_filled(vu_rect, CornerRadius::same(4), p.surface_alt);
                    let db_to_t = |db: f32| ((db + 65.0) / 65.0).clamp(0.0, 1.0);
                    let level_t = db_to_t(self.audio.vad.level_db);
                    let thresh_t = db_to_t(self.state.settings.mic_threshold_db);
                    let fill_rect = Rect::from_min_max(
                        vu_rect.min,
                        Pos2::new(vu_rect.left() + vu_rect.width() * level_t, vu_rect.bottom()),
                    );
                    let meter_color = if self.audio.vad.speaking { p.success } else { p.accent };
                    ui.painter().rect_filled(fill_rect, CornerRadius::same(4), meter_color);
                    let marker_x = vu_rect.left() + vu_rect.width() * thresh_t;
                    ui.painter().line_segment(
                        [Pos2::new(marker_x, vu_rect.top() - 1.0), Pos2::new(marker_x, vu_rect.bottom() + 1.0)],
                        Stroke::new(2.0, p.warning),
                    );
                    ui.label(
                        RichText::new(if self.audio.is_running() {
                            if self.audio.vad.speaking {
                                format!("Parole détectée ({:.0} dB)", self.audio.vad.level_db)
                            } else {
                                format!("En écoute ({:.0} dB · bruit {:.0} dB)", self.audio.vad.level_db, self.audio.vad.noise_floor_db)
                            }
                        } else if let Some(err) = &self.audio.last_error {
                            err.clone()
                        } else {
                            "Micro en veille — 100 % local, zéro cloud".to_string()
                        })
                        .size(11.0)
                        .color(if self.audio.vad.speaking { p.success } else { p.text_muted }),
                    );

                    ui.label(format!("Seuil micro : {:.0} dB", self.state.settings.mic_threshold_db));
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.mic_threshold_db, -58.0..=-12.0).show_value(false))
                        .changed();

                    ui.label(format!("Maintien pause : {} ms", self.state.settings.mic_hold_ms));
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.mic_hold_ms, 100..=900).show_value(false))
                        .changed();

                    ui.separator();

                    // --- Typographie & Lecture ---
                    section_title(ui, "TYPOGRAPHIE & BANDE DE FOCUS", p);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.font_size, 22.0..=92.0).text("Taille"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.line_height, 1.2..=2.2).text("Interligne"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.column_width_pct, 35.0..=100.0).text("Largeur %"))
                        .changed();

                    ui.horizontal(|ui| {
                        ui.label("Alignement :");
                        if ui.selectable_label(self.state.settings.text_align == TextAlignMode::Left, "Gauche").clicked() {
                            self.state.settings.text_align = TextAlignMode::Left;
                            changed = true;
                        }
                        if ui.selectable_label(self.state.settings.text_align == TextAlignMode::Center, "Centré").clicked() {
                            self.state.settings.text_align = TextAlignMode::Center;
                            changed = true;
                        }
                    });

                    changed |= ui.checkbox(&mut self.state.settings.show_focus_band, "Bande de focus").changed();
                    changed |= ui.checkbox(&mut self.state.settings.show_eyeline_arrows, "Flèches de ligne de regard").changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.focus_y_ratio, 0.16..=0.58).text("Hauteur focus"))
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.focus_dim_amount, 0.0..=0.82).text("Atténuation"))
                        .changed();
                    changed |= ui.checkbox(&mut self.state.settings.show_cues, "Afficher repères [PAUSE]").changed();
                    changed |= ui.checkbox(&mut self.state.settings.show_notes, "Afficher notes //").changed();

                    ui.separator();

                    // --- Fenêtre & Studio ---
                    section_title(ui, "FENÊTRE & RIG STUDIO", p);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.state.settings.opacity, 0.28..=1.0).text("Opacité"))
                        .changed();
                    changed |= ui.checkbox(&mut self.state.settings.always_on_top, "Toujours au premier plan (T)").changed();
                    changed |= ui.checkbox(&mut self.state.settings.exclude_from_capture, "Masquer à OBS / Zoom (H)").changed();

                    let status_text = match self.capture_status {
                        CaptureProtectionStatus::ExcludedFromCapture => ("OS : Invisible à la capture (OK)", p.success),
                        CaptureProtectionStatus::MonitorBlackoutFallback => ("OS : Masqué (mode hérité)", p.warning),
                        CaptureProtectionStatus::Visible => ("OS : Visible à la capture", p.text_muted),
                        CaptureProtectionStatus::Unsupported => ("OS : Non supporté", p.danger),
                    };
                    ui.label(RichText::new(status_text.0).size(11.0).color(status_text.1));

                    changed |= ui.checkbox(&mut self.state.settings.mirror_horizontal, "Miroir horizontal (M)").changed();
                    changed |= ui.checkbox(&mut self.state.settings.mirror_vertical, "Miroir vertical").changed();

                    ui.add_space(4.0);
                    ui.label(RichText::new("Thème visuel").size(12.0).color(p.text_muted));
                    ui.horizontal_wrapped(|ui| {
                        for theme in ThemeId::ALL {
                            let active = self.state.settings.theme == theme;
                            let tp = theme.palette();
                            if pill_button(ui, theme.label(), active, tp.accent, tp.bg, tp.surface_alt, tp.text).clicked() {
                                self.state.settings.theme = theme;
                                changed = true;
                            }
                        }
                    });

                    ui.separator();
                    section_title(ui, "RACCOURCIS CLAVIER", p);
                    for (k, d) in [
                        ("Espace", "Lire / Pause"),
                        ("V", "Défilement vocal (micro)"),
                        ("H", "Masquer à OBS / Zoom"),
                        ("C", "Overlay compact webcam"),
                        ("M", "Miroir horizontal"),
                        ("T", "Premier plan"),
                        ("E", "Prompteur ↔ Éditeur"),
                        ("← / →", "Chapitre préc. / suiv."),
                        ("Shift+↑/↓", "Vitesse ±5 MPM"),
                        ("+/−", "Taille de police"),
                        ("F", "Plein écran"),
                        ("R", "Retour au début"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{k:<10}"))
                                    .font(FontId::monospace(11.0))
                                    .color(p.accent),
                            );
                            ui.label(RichText::new(d).size(11.5).color(p.text_muted));
                        });
                    }

                    if changed {
                        self.mark_dirty();
                    }
                });
            });
    }

    fn render_editor(&mut self, ui: &mut egui::Ui, p: Palette) {
        let opacity = self.state.settings.opacity;

        // Left sidebar: Script library
        egui::Panel::left("vox_library")
            .default_size(260.0)
            .min_size(210.0)
            .max_size(360.0)
            .frame(
                Frame::new()
                    .fill(p.surface_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(12, 12))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Bibliothèque de scripts")
                        .font(FontId::new(14.0, FontFamily::Name(FONT_BOLD.into())))
                        .color(p.text),
                );
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ Nouveau").clicked() {
                        let title = format!("Script #{}", self.new_script_counter);
                        self.new_script_counter += 1;
                        self.state.create_script(
                            title,
                            "# HOOK\n\n[PAUSE]\n\nÉcrivez votre introduction ici.\n".to_string(),
                        );
                        self.reparse_active();
                        self.scroll_y = 0.0;
                        self.mark_dirty();
                    }
                    if ui.button("Importer").on_hover_text("Ouvrir un fichier .md ou .txt").clicked() {
                        self.import_script_dialog();
                    }
                    if ui.button("Exporter").on_hover_text("Exporter le script actif").clicked() {
                        self.export_script_dialog();
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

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
                    for (id, title, words, est) in items {
                        let is_active = id == active_id;
                        let card_fill = if is_active { p.accent_soft } else { p.surface_alt };
                        let card_stroke = if is_active { p.accent } else { p.border };
                        Frame::new()
                            .fill(card_fill)
                            .stroke(Stroke::new(1.0, card_stroke))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let resp = ui
                                        .vertical(|ui| {
                                            ui.label(
                                                RichText::new(truncate_chars(&title, 26))
                                                    .font(FontId::new(13.0, FontFamily::Name(FONT_BOLD.into())))
                                                    .color(if is_active { p.accent } else { p.text }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{words} mots · {}",
                                                    format_mm_ss(est)
                                                ))
                                                .size(11.0)
                                                .color(p.text_muted),
                                            );
                                        })
                                        .response
                                        .interact(Sense::click());
                                    if resp.clicked() {
                                        select_id = Some(id);
                                    }

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if can_delete && ui.small_button("×").on_hover_text("Supprimer").clicked() {
                                            delete_id = Some(id);
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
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

        // Main editor workspace
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg_with_opacity(opacity))
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ui, |ui| {
                let mut content_changed = false;
                let mut snippet_to_append: Option<&'static str> = None;

                // Title & main action
                ui.horizontal(|ui| {
                    if let Some(script) = self.state.active_script_mut() {
                        let resp = ui.add(
                            TextEdit::singleline(&mut script.title)
                                .desired_width((ui.available_width() - 250.0).max(200.0))
                                .font(FontId::new(18.0, FontFamily::Name(FONT_BOLD.into()))),
                        );
                        if resp.changed() {
                            script.updated_at_epoch = unix_now_secs();
                            content_changed = true;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_button(ui, "Lire au prompteur", true, p.accent, p.bg, p.surface_alt, p.text).clicked() {
                            self.reparse_active();
                            self.scroll_y = 0.0;
                            self.mode = ViewMode::Prompter;
                        }
                        if ui.button("Dupliquer").clicked() {
                            if self.state.duplicate_active().is_some() {
                                self.reparse_active();
                                content_changed = true;
                                self.show_toast("Script dupliqué");
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                // Quick formatting snippet bar
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (label, snippet) in [
                        ("+ Chapitre", "\n\n# NOUVEAU CHAPITRE\n\n"),
                        ("+ [PAUSE]", "\n\n[PAUSE]\n\n"),
                        ("+ [RESPIRATION]", "\n\n[RESPIRATION]\n\n"),
                        ("+ [SOURIRE]", "\n\n[SOURIRE]\n\n"),
                        ("+ Note //", "\n\n// Note de tournage : "),
                        ("+ Séparateur", "\n\n---\n\n"),
                        ("+ **Gras**", " **mot clé** "),
                        ("+ *Emphase*", " *emphase* "),
                    ] {
                        if ui.small_button(label).clicked() {
                            snippet_to_append = Some(snippet);
                        }
                    }
                });

                ui.add_space(8.0);

                // Script stats strip
                let est = self
                    .parsed
                    .estimated_duration_secs(self.state.settings.wpm);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    ui.label(RichText::new(format!("{} mots parlés", self.parsed.total_words)).size(12.0).color(p.accent));
                    ui.label(RichText::new(format!("Durée estimée : {} (à {:.0} MPM)", format_mm_ss(est), self.state.settings.wpm)).size(12.0).color(p.text));
                    ui.label(RichText::new(format!("{} chapitres", self.parsed.chapters.len())).size(12.0).color(p.text_muted));
                    ui.label(RichText::new(format!("{} repères", self.parsed.cue_count)).size(12.0).color(p.text_muted));
                });

                ui.add_space(8.0);

                // Text editor area
                let avail_h = ui.available_height();
                ScrollArea::vertical().show(ui, |ui| {
                    if let Some(script) = self.state.active_script_mut() {
                        if let Some(snippet) = snippet_to_append {
                            script.content.push_str(snippet);
                            script.updated_at_epoch = unix_now_secs();
                            content_changed = true;
                        }
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), (avail_h - 10.0).max(260.0)),
                            TextEdit::multiline(&mut script.content)
                                .font(FontId::new(16.0, FontFamily::Proportional))
                                .margin(Margin::symmetric(14, 12))
                                .hint_text("Écrivez ou collez votre script YouTube ici…"),
                        );
                        if resp.changed() {
                            script.updated_at_epoch = unix_now_secs();
                            content_changed = true;
                        }
                    }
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

                // Mouse wheel scrolls manually and eases smoothly.
                let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_delta.abs() > 0.1 && viewport_rect.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or(viewport_rect.center()))) {
                    self.scroll_y = (self.scroll_y - scroll_delta * 1.6).clamp(0.0, self.max_scroll_y.max(0.0));
                }

                // Double-click toggles Play/Pause right inside the prompter canvas.
                let bg_resp = ui.interact(viewport_rect, ui.scope_id().with("prompter_bg"), Sense::click());
                if bg_resp.double_clicked() {
                    self.toggle_play();
                }

                let focus_y = if self.compact_mode {
                    viewport_rect.top() + view_h * 0.48
                } else {
                    viewport_rect.top() + view_h * self.state.settings.focus_y_ratio
                };
                let band_h = self.state.settings.focus_band_height.max(self.state.settings.font_size * 2.1);
                let band_top = focus_y - band_h * 0.5;
                let band_bottom = focus_y + band_h * 0.5;

                // Paint Focus Band behind text
                if self.state.settings.show_focus_band {
                    let band_rect = Rect::from_min_max(
                        Pos2::new(viewport_rect.left(), band_top),
                        Pos2::new(viewport_rect.right(), band_bottom),
                    );
                    ui.painter().rect_filled(band_rect, 0.0, p.focus_band);
                    ui.painter().line_segment(
                        [Pos2::new(viewport_rect.left(), band_top), Pos2::new(viewport_rect.right(), band_top)],
                        Stroke::new(1.0, p.focus_border),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(viewport_rect.left(), band_bottom), Pos2::new(viewport_rect.right(), band_bottom)],
                        Stroke::new(1.0, p.focus_border),
                    );
                }

                // Compute reading column geometry
                let col_w = (view_w * (self.state.settings.column_width_pct / 100.0))
                    .clamp(240.0, (view_w - 48.0).max(240.0));
                let col_left = viewport_rect.center().x - col_w * 0.5;
                let col_right = col_left + col_w;

                // Collect shapes so mirroring transforms every element cleanly (including crisp text meshes).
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
                            cursor_y += line_height_px * 0.52;
                        }
                        ScriptBlock::Divider => {
                            let y = cursor_y + 12.0;
                            if y > viewport_rect.top() - 40.0 && y < viewport_rect.bottom() + 40.0 {
                                prompter_shapes.push(Shape::line_segment(
                                    [Pos2::new(col_left + 12.0, y), Pos2::new(col_right - 12.0, y)],
                                    Stroke::new(1.0, p.border),
                                ));
                            }
                            cursor_y += 28.0;
                        }
                        ScriptBlock::Note { text } => {
                            if !self.state.settings.show_notes {
                                continue;
                            }
                            let note_font = FontId::new((font_size * 0.42).clamp(12.0, 20.0), FontFamily::Name(FONT_ITALIC.into()));
                            let galley = painter.layout(format!("// {text}"), note_font, p.text_muted, col_w);
                            let h = galley.size().y;
                            if cursor_y + h > viewport_rect.top() - 60.0 && cursor_y < viewport_rect.bottom() + 60.0 {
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
                            cursor_y += h + 10.0;
                        }
                        ScriptBlock::Cue { label } => {
                            if !self.state.settings.show_cues {
                                continue;
                            }
                            let cue_font = FontId::new((font_size * 0.36).clamp(11.0, 17.0), FontFamily::Name(FONT_BOLD.into()));
                            let galley = painter.layout_no_wrap(label.to_uppercase(), cue_font, p.cue_fg);
                            let pill_w = galley.size().x + 22.0;
                            let pill_h = galley.size().y + 10.0;
                            if cursor_y + pill_h > viewport_rect.top() - 60.0 && cursor_y < viewport_rect.bottom() + 60.0 {
                                let x = if center_align {
                                    viewport_rect.center().x - pill_w * 0.5
                                } else {
                                    col_left
                                };
                                let pill_rect = Rect::from_min_size(Pos2::new(x, cursor_y), Vec2::new(pill_w, pill_h));
                                prompter_shapes.push(Shape::rect_filled(pill_rect, CornerRadius::same(12), p.cue_bg));
                                prompter_shapes.push(Shape::rect_stroke(
                                    pill_rect,
                                    CornerRadius::same(12),
                                    Stroke::new(1.0, p.accent.gamma_multiply(0.45)),
                                    StrokeKind::Inside,
                                ));
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x + 11.0, cursor_y + 5.0),
                                    galley,
                                    p.cue_fg,
                                )));
                            }
                            cursor_y += pill_h + 14.0;
                        }
                        ScriptBlock::Chapter { level, title } => {
                            let y_offset = cursor_y + self.scroll_y - start_cursor_y;
                            new_chapters.push((idx, title.clone(), y_offset.max(0.0)));

                            let ch_size = if *level == 1 {
                                (font_size * 0.44).clamp(13.0, 22.0)
                            } else {
                                (font_size * 0.38).clamp(12.0, 19.0)
                            };
                            let ch_font = FontId::new(ch_size, FontFamily::Name(FONT_BOLD.into()));
                            let galley = painter.layout(title.to_uppercase(), ch_font, p.chapter_fg, (col_w - 28.0).max(120.0));
                            let pill_h = galley.size().y + 14.0;
                            let pill_w = (galley.size().x + 28.0).min(col_w);
                            if cursor_y + pill_h > viewport_rect.top() - 60.0 && cursor_y < viewport_rect.bottom() + 60.0 {
                                let x = if center_align {
                                    viewport_rect.center().x - pill_w * 0.5
                                } else {
                                    col_left
                                };
                                let pill_rect = Rect::from_min_size(Pos2::new(x, cursor_y), Vec2::new(pill_w, pill_h));
                                prompter_shapes.push(Shape::rect_filled(pill_rect, CornerRadius::same(8), p.chapter_bg));
                                prompter_shapes.push(Shape::rect_stroke(
                                    pill_rect,
                                    CornerRadius::same(8),
                                    Stroke::new(1.0, p.accent.gamma_multiply(0.55)),
                                    StrokeKind::Inside,
                                ));
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x + 14.0, cursor_y + 7.0),
                                    galley,
                                    p.chapter_fg,
                                )));
                            }
                            cursor_y += pill_h + 18.0;
                        }
                        ScriptBlock::Paragraph { spans, .. } => {
                            let mut job = LayoutJob::default();
                            job.wrap.max_width = col_w;
                            job.halign = if center_align { Align::Center } else { Align::LEFT };

                            let regular_font = FontId::new(font_size, FontFamily::Proportional);
                            let bold_font = FontId::new(font_size, FontFamily::Name(FONT_BOLD.into()));
                            let italic_font = FontId::new(font_size, FontFamily::Name(FONT_ITALIC.into()));
                            let cue_font = FontId::new((font_size * 0.55).clamp(13.0, 24.0), FontFamily::Name(FONT_BOLD.into()));
                            let line_spacing_extra = (font_size * (self.state.settings.line_height - 1.18)).max(0.0);

                            for span in spans {
                                match span {
                                    InlineSpan::Normal(t) => {
                                        job.append(
                                            t,
                                            0.0,
                                            egui::TextFormat {
                                                font_id: regular_font.clone(),
                                                color: p.text,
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
                                                color: p.bold_text,
                                                underline: Stroke::new(2.0, p.accent.gamma_multiply(0.65)),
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
                                                color: p.emphasis,
                                                line_height: Some(line_height_px),
                                                ..Default::default()
                                            },
                                        );
                                    }
                                    InlineSpan::Cue(label) => {
                                        if self.state.settings.show_cues {
                                            job.append(
                                                &format!(" [{}] ", label.to_uppercase()),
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
                            if cursor_y + h > viewport_rect.top() - 120.0 && cursor_y < viewport_rect.bottom() + 120.0 {
                                let x = if center_align {
                                    viewport_rect.center().x - galley.size().x * 0.5
                                } else {
                                    col_left
                                };
                                prompter_shapes.push(Shape::Text(TextShape::new(
                                    Pos2::new(x, cursor_y),
                                    galley,
                                    p.text,
                                )));
                            }
                            cursor_y += h + 14.0 + line_spacing_extra * 0.2;
                        }
                    }
                }

                // Total rendered content height & max scroll range.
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

                // Apply Horizontal / Vertical Mirroring cleanly on the collected prompter shapes!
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

                // Subtle dim curtains above and below focus band (keeps eye locked on webcam line).
                if self.state.settings.show_focus_band && self.state.settings.focus_dim_amount > 0.01 {
                    let dim_alpha = (self.state.settings.focus_dim_amount * self.state.settings.opacity * 255.0)
                        .round()
                        .clamp(0.0, 220.0) as u8;
                    let dim_color = Color32::from_rgba_unmultiplied(p.bg.r(), p.bg.g(), p.bg.b(), dim_alpha);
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

                // Left / Right eye-line arrows
                if self.state.settings.show_eyeline_arrows {
                    let arrow_margin = (col_left - 24.0).max(viewport_rect.left() + 14.0);
                    let right_arrow_x = (col_right + 24.0).min(viewport_rect.right() - 14.0);
                    let s = 10.0;
                    painter.add(Shape::convex_polygon(
                        vec![
                            Pos2::new(arrow_margin - s, focus_y - s * 0.75),
                            Pos2::new(arrow_margin + s * 0.6, focus_y),
                            Pos2::new(arrow_margin - s, focus_y + s * 0.75),
                        ],
                        p.accent,
                        Stroke::NONE,
                    ));
                    painter.add(Shape::convex_polygon(
                        vec![
                            Pos2::new(right_arrow_x + s, focus_y - s * 0.75),
                            Pos2::new(right_arrow_x - s * 0.6, focus_y),
                            Pos2::new(right_arrow_x + s, focus_y + s * 0.75),
                        ],
                        p.accent,
                        Stroke::NONE,
                    ));
                }

                // Mirror indicator badge
                if self.state.settings.mirror_horizontal || self.state.settings.mirror_vertical {
                    let txt = match (self.state.settings.mirror_horizontal, self.state.settings.mirror_vertical) {
                        (true, true) => "MIROIR H+V",
                        (true, false) => "MIROIR H",
                        (false, true) => "MIROIR V",
                        _ => "",
                    };
                    let badge_pos = Pos2::new(viewport_rect.right() - 18.0, viewport_rect.top() + 18.0);
                    painter.text(
                        badge_pos,
                        Align2::RIGHT_TOP,
                        txt,
                        FontId::new(11.0, FontFamily::Name(FONT_BOLD.into())),
                        p.accent.gamma_multiply(0.85),
                    );
                }

                // Countdown overlay
                if self.countdown_remaining > 0.0 {
                    let num = self.countdown_remaining.ceil() as i32;
                    let overlay = egui::Area::new(ui.scope_id().with("countdown_overlay"))
                        .order(Order::Foreground)
                        .anchor(Align2::CENTER_CENTER, Vec2::ZERO);
                    overlay.show(ui.ctx(), |ui| {
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(p.bg.r(), p.bg.g(), p.bg.b(), 215))
                            .stroke(Stroke::new(2.0, p.accent))
                            .corner_radius(CornerRadius::same(28))
                            .inner_margin(Margin::symmetric(48, 30))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(format!("{num}"))
                                            .font(FontId::new(96.0, FontFamily::Name(FONT_BOLD.into())))
                                            .color(p.accent),
                                    );
                                    ui.label(
                                        RichText::new("Préparez votre voix…")
                                            .size(16.0)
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
                mesh.indices.extend(row_mesh.indices.iter().map(|i| i + idx_offset));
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

fn section_title(ui: &mut egui::Ui, label: &str, p: Palette) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(label)
            .font(FontId::new(11.0, FontFamily::Name(FONT_BOLD.into())))
            .color(p.accent),
    );
}

fn pill_button(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    active_bg: Color32,
    active_fg: Color32,
    inactive_bg: Color32,
    inactive_fg: Color32,
) -> egui::Response {
    let fill = if active { active_bg } else { inactive_bg };
    let fg = if active { active_fg } else { inactive_fg };
    let stroke = if active {
        Stroke::new(1.0, active_fg.gamma_multiply(0.35))
    } else {
        Stroke::new(1.0, Color32::from_white_alpha(20))
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(FontId::new(12.5, FontFamily::Name(FONT_BOLD.into())))
                .color(fg),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(7)),
    )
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
