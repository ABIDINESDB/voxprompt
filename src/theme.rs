use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    StudioZinc,
    PaperLight,
    PureOled,
    WarmSepia,
    AmberNight,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        ThemeId::StudioZinc,
        ThemeId::PaperLight,
        ThemeId::PureOled,
        ThemeId::WarmSepia,
        ThemeId::AmberNight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::StudioZinc => "Graphite",
            ThemeId::PaperLight => "Papier Clair",
            ThemeId::PureOled => "OLED Mat",
            ThemeId::WarmSepia => "Sépia",
            ThemeId::AmberNight => "Ambre Nuit",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            // Standard Graphite / Zinc — Linear, Raycast, Screen Studio inspired.
            // Zero blue/neon cast. One focal accent (Studio Crimson #E5484D).
            ThemeId::StudioZinc => Palette {
                is_light: false,
                bg_base: Color32::from_rgb(14, 14, 16),        // #0E0E10
                bg_surface: Color32::from_rgb(21, 21, 24),     // #151518
                bg_control: Color32::from_rgb(31, 31, 36),     // #1F1F24
                bg_hover: Color32::from_rgb(41, 41, 48),       // #292930
                border_hairline: Color32::from_rgb(38, 38, 44),// #26262C
                border_strong: Color32::from_rgb(56, 56, 64),  // #383840
                text_primary: Color32::from_rgb(244, 244, 245),// #F4F4F5
                text_secondary: Color32::from_rgb(161, 161, 170), // #A1A1AA
                text_muted: Color32::from_rgb(113, 113, 122),  // #71717A
                accent: Color32::from_rgb(229, 72, 77),        // #E5484D Studio Crimson
                accent_soft: Color32::from_rgb(46, 20, 22),    // #2E1416
                accent_fg: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(31, 31, 36),
                cue_fg: Color32::from_rgb(212, 212, 216),      // #D4D4D8
                emphasis_fg: Color32::from_rgb(228, 228, 231), // #E4E4E7
                focus_band: Color32::from_rgba_unmultiplied(255, 255, 255, 9),
                focus_border: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                success: Color32::from_rgb(48, 164, 108),      // #30A46C
                warning: Color32::from_rgb(234, 179, 8),       // #EAB308
                danger: Color32::from_rgb(229, 72, 77),        // #E5484D
                switch_track_on: Color32::from_rgb(244, 244, 245),
                switch_knob_on: Color32::from_rgb(14, 14, 16),
                switch_track_off: Color32::from_rgb(41, 41, 48),
                switch_knob_off: Color32::from_rgb(161, 161, 170),
            },
            // Clean editorial light mode — Papier / Zinc.
            ThemeId::PaperLight => Palette {
                is_light: true,
                bg_base: Color32::from_rgb(250, 250, 250),     // #FAFAFA
                bg_surface: Color32::from_rgb(255, 255, 255),  // #FFFFFF
                bg_control: Color32::from_rgb(244, 244, 245),  // #F4F4F5
                bg_hover: Color32::from_rgb(228, 228, 231),    // #E4E4E7
                border_hairline: Color32::from_rgb(228, 228, 231), // #E4E4E7
                border_strong: Color32::from_rgb(212, 212, 216),   // #D4D4D8
                text_primary: Color32::from_rgb(9, 9, 11),     // #09090B
                text_secondary: Color32::from_rgb(82, 82, 91), // #52525B
                text_muted: Color32::from_rgb(113, 113, 122),  // #71717A
                accent: Color32::from_rgb(220, 38, 38),        // #DC2626
                accent_soft: Color32::from_rgb(254, 242, 242), // #FEF2F2
                accent_fg: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(244, 244, 245),
                cue_fg: Color32::from_rgb(63, 63, 70),
                emphasis_fg: Color32::from_rgb(39, 39, 42),
                focus_band: Color32::from_rgba_unmultiplied(9, 9, 11, 10),
                focus_border: Color32::from_rgba_unmultiplied(9, 9, 11, 34),
                success: Color32::from_rgb(22, 163, 74),
                warning: Color32::from_rgb(202, 138, 4),
                danger: Color32::from_rgb(220, 38, 38),
                switch_track_on: Color32::from_rgb(9, 9, 11),
                switch_knob_on: Color32::from_rgb(255, 255, 255),
                switch_track_off: Color32::from_rgb(228, 228, 231),
                switch_knob_off: Color32::from_rgb(113, 113, 122),
            },
            // True black OLED for beam-splitter glass teleprompter rigs.
            ThemeId::PureOled => Palette {
                is_light: false,
                bg_base: Color32::from_rgb(0, 0, 0),
                bg_surface: Color32::from_rgb(13, 13, 15),
                bg_control: Color32::from_rgb(24, 24, 27),
                bg_hover: Color32::from_rgb(36, 36, 40),
                border_hairline: Color32::from_rgb(34, 34, 39),
                border_strong: Color32::from_rgb(54, 54, 62),
                text_primary: Color32::from_rgb(248, 248, 250),
                text_secondary: Color32::from_rgb(161, 161, 170),
                text_muted: Color32::from_rgb(113, 113, 122),
                accent: Color32::from_rgb(229, 72, 77),
                accent_soft: Color32::from_rgb(42, 16, 18),
                accent_fg: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(24, 24, 27),
                cue_fg: Color32::from_rgb(212, 212, 216),
                emphasis_fg: Color32::from_rgb(228, 228, 231),
                focus_band: Color32::from_rgba_unmultiplied(255, 255, 255, 8),
                focus_border: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                success: Color32::from_rgb(48, 164, 108),
                warning: Color32::from_rgb(234, 179, 8),
                danger: Color32::from_rgb(229, 72, 77),
                switch_track_on: Color32::from_rgb(248, 248, 250),
                switch_knob_on: Color32::from_rgb(0, 0, 0),
                switch_track_off: Color32::from_rgb(36, 36, 40),
                switch_knob_off: Color32::from_rgb(161, 161, 170),
            },
            // Warm dark sepia for long, low-fatigue voiceover sessions.
            ThemeId::WarmSepia => Palette {
                is_light: false,
                bg_base: Color32::from_rgb(22, 20, 18),
                bg_surface: Color32::from_rgb(30, 27, 24),
                bg_control: Color32::from_rgb(40, 36, 32),
                bg_hover: Color32::from_rgb(52, 47, 42),
                border_hairline: Color32::from_rgb(48, 43, 38),
                border_strong: Color32::from_rgb(68, 61, 54),
                text_primary: Color32::from_rgb(240, 233, 222),
                text_secondary: Color32::from_rgb(174, 161, 146),
                text_muted: Color32::from_rgb(130, 118, 105),
                accent: Color32::from_rgb(217, 119, 6),
                accent_soft: Color32::from_rgb(49, 32, 16),
                accent_fg: Color32::from_rgb(255, 251, 245),
                cue_bg: Color32::from_rgb(40, 36, 32),
                cue_fg: Color32::from_rgb(224, 212, 196),
                emphasis_fg: Color32::from_rgb(248, 238, 224),
                focus_band: Color32::from_rgba_unmultiplied(240, 233, 222, 10),
                focus_border: Color32::from_rgba_unmultiplied(240, 233, 222, 36),
                success: Color32::from_rgb(94, 174, 122),
                warning: Color32::from_rgb(234, 179, 8),
                danger: Color32::from_rgb(220, 86, 82),
                switch_track_on: Color32::from_rgb(240, 233, 222),
                switch_knob_on: Color32::from_rgb(22, 20, 18),
                switch_track_off: Color32::from_rgb(52, 47, 42),
                switch_knob_off: Color32::from_rgb(174, 161, 146),
            },
            // Amber night mode for dark recording booths.
            ThemeId::AmberNight => Palette {
                is_light: false,
                bg_base: Color32::from_rgb(16, 13, 10),
                bg_surface: Color32::from_rgb(24, 19, 14),
                bg_control: Color32::from_rgb(35, 27, 20),
                bg_hover: Color32::from_rgb(48, 37, 27),
                border_hairline: Color32::from_rgb(44, 34, 25),
                border_strong: Color32::from_rgb(66, 51, 36),
                text_primary: Color32::from_rgb(247, 212, 156),
                text_secondary: Color32::from_rgb(184, 145, 92),
                text_muted: Color32::from_rgb(138, 106, 66),
                accent: Color32::from_rgb(245, 158, 11),
                accent_soft: Color32::from_rgb(52, 34, 12),
                accent_fg: Color32::from_rgb(20, 14, 8),
                cue_bg: Color32::from_rgb(35, 27, 20),
                cue_fg: Color32::from_rgb(247, 212, 156),
                emphasis_fg: Color32::from_rgb(255, 230, 186),
                focus_band: Color32::from_rgba_unmultiplied(245, 158, 11, 12),
                focus_border: Color32::from_rgba_unmultiplied(245, 158, 11, 44),
                success: Color32::from_rgb(132, 188, 102),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(229, 92, 74),
                switch_track_on: Color32::from_rgb(247, 212, 156),
                switch_knob_on: Color32::from_rgb(16, 13, 10),
                switch_track_off: Color32::from_rgb(48, 37, 27),
                switch_knob_off: Color32::from_rgb(184, 145, 92),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_light: bool,
    pub bg_base: Color32,
    pub bg_surface: Color32,
    pub bg_control: Color32,
    pub bg_hover: Color32,
    pub border_hairline: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_fg: Color32,
    pub cue_bg: Color32,
    pub cue_fg: Color32,
    pub emphasis_fg: Color32,
    pub focus_band: Color32,
    pub focus_border: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub switch_track_on: Color32,
    pub switch_knob_on: Color32,
    pub switch_track_off: Color32,
    pub switch_knob_off: Color32,
}

impl Palette {
    pub fn bg_with_opacity(&self, opacity: f32) -> Color32 {
        let a = (opacity.clamp(0.28, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(self.bg_base.r(), self.bg_base.g(), self.bg_base.b(), a)
    }

    pub fn surface_with_opacity(&self, opacity: f32) -> Color32 {
        let a = ((opacity * 0.96 + 0.04).clamp(0.45, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(self.bg_surface.r(), self.bg_surface.g(), self.bg_surface.b(), a)
    }
}
