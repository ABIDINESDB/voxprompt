use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    ObsidianStudio,
    PureOled,
    WarmPaper,
    AmberNight,
    HighContrast,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        ThemeId::ObsidianStudio,
        ThemeId::PureOled,
        ThemeId::WarmPaper,
        ThemeId::AmberNight,
        ThemeId::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::ObsidianStudio => "Obsidian Studio",
            ThemeId::PureOled => "OLED Noir Pur",
            ThemeId::WarmPaper => "Papier Doux",
            ThemeId::AmberNight => "Ambre Nuit",
            ThemeId::HighContrast => "Contraste Max",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeId::ObsidianStudio => Palette {
                bg: Color32::from_rgb(12, 15, 22),
                surface: Color32::from_rgb(20, 25, 36),
                surface_alt: Color32::from_rgb(29, 36, 51),
                border: Color32::from_rgb(45, 56, 77),
                text: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(138, 153, 178),
                accent: Color32::from_rgb(56, 189, 248),
                accent_soft: Color32::from_rgb(18, 49, 71),
                emphasis: Color32::from_rgb(125, 211, 252),
                bold_text: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(38, 49, 74),
                cue_fg: Color32::from_rgb(147, 197, 253),
                chapter_bg: Color32::from_rgb(22, 41, 61),
                chapter_fg: Color32::from_rgb(56, 189, 248),
                focus_band: Color32::from_rgba_unmultiplied(56, 189, 248, 22),
                focus_border: Color32::from_rgba_unmultiplied(56, 189, 248, 115),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
            },
            ThemeId::PureOled => Palette {
                bg: Color32::from_rgb(0, 0, 0),
                surface: Color32::from_rgb(14, 14, 16),
                surface_alt: Color32::from_rgb(26, 26, 30),
                border: Color32::from_rgb(46, 46, 54),
                text: Color32::from_rgb(248, 248, 250),
                text_muted: Color32::from_rgb(130, 130, 140),
                accent: Color32::from_rgb(94, 234, 212),
                accent_soft: Color32::from_rgb(16, 46, 44),
                emphasis: Color32::from_rgb(153, 246, 228),
                bold_text: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(28, 36, 36),
                cue_fg: Color32::from_rgb(94, 234, 212),
                chapter_bg: Color32::from_rgb(20, 28, 28),
                chapter_fg: Color32::from_rgb(94, 234, 212),
                focus_band: Color32::from_rgba_unmultiplied(94, 234, 212, 18),
                focus_border: Color32::from_rgba_unmultiplied(94, 234, 212, 110),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(250, 204, 21),
                danger: Color32::from_rgb(248, 113, 113),
            },
            ThemeId::WarmPaper => Palette {
                bg: Color32::from_rgb(24, 22, 20),
                surface: Color32::from_rgb(34, 31, 28),
                surface_alt: Color32::from_rgb(46, 42, 37),
                border: Color32::from_rgb(71, 64, 56),
                text: Color32::from_rgb(244, 236, 224),
                text_muted: Color32::from_rgb(166, 152, 136),
                accent: Color32::from_rgb(245, 166, 108),
                accent_soft: Color32::from_rgb(66, 43, 27),
                emphasis: Color32::from_rgb(252, 205, 164),
                bold_text: Color32::from_rgb(255, 248, 238),
                cue_bg: Color32::from_rgb(56, 46, 36),
                cue_fg: Color32::from_rgb(245, 186, 132),
                chapter_bg: Color32::from_rgb(52, 38, 26),
                chapter_fg: Color32::from_rgb(245, 166, 108),
                focus_band: Color32::from_rgba_unmultiplied(245, 166, 108, 22),
                focus_border: Color32::from_rgba_unmultiplied(245, 166, 108, 120),
                success: Color32::from_rgb(134, 211, 154),
                warning: Color32::from_rgb(247, 194, 88),
                danger: Color32::from_rgb(239, 120, 112),
            },
            ThemeId::AmberNight => Palette {
                bg: Color32::from_rgb(14, 11, 8),
                surface: Color32::from_rgb(25, 19, 13),
                surface_alt: Color32::from_rgb(38, 29, 20),
                border: Color32::from_rgb(68, 50, 32),
                text: Color32::from_rgb(255, 213, 148),
                text_muted: Color32::from_rgb(176, 134, 78),
                accent: Color32::from_rgb(255, 179, 71),
                accent_soft: Color32::from_rgb(64, 41, 15),
                emphasis: Color32::from_rgb(255, 222, 166),
                bold_text: Color32::from_rgb(255, 234, 194),
                cue_bg: Color32::from_rgb(54, 36, 18),
                cue_fg: Color32::from_rgb(255, 192, 102),
                chapter_bg: Color32::from_rgb(48, 32, 14),
                chapter_fg: Color32::from_rgb(255, 179, 71),
                focus_band: Color32::from_rgba_unmultiplied(255, 179, 71, 22),
                focus_border: Color32::from_rgba_unmultiplied(255, 179, 71, 115),
                success: Color32::from_rgb(163, 217, 119),
                warning: Color32::from_rgb(255, 204, 77),
                danger: Color32::from_rgb(244, 114, 94),
            },
            ThemeId::HighContrast => Palette {
                bg: Color32::from_rgb(6, 10, 26),
                surface: Color32::from_rgb(14, 21, 48),
                surface_alt: Color32::from_rgb(24, 35, 74),
                border: Color32::from_rgb(64, 86, 150),
                text: Color32::from_rgb(255, 255, 255),
                text_muted: Color32::from_rgb(176, 194, 232),
                accent: Color32::from_rgb(250, 204, 21),
                accent_soft: Color32::from_rgb(56, 48, 12),
                emphasis: Color32::from_rgb(254, 240, 138),
                bold_text: Color32::from_rgb(255, 255, 255),
                cue_bg: Color32::from_rgb(38, 44, 72),
                cue_fg: Color32::from_rgb(253, 224, 71),
                chapter_bg: Color32::from_rgb(42, 38, 18),
                chapter_fg: Color32::from_rgb(250, 204, 21),
                focus_band: Color32::from_rgba_unmultiplied(250, 204, 21, 24),
                focus_border: Color32::from_rgba_unmultiplied(250, 204, 21, 140),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(252, 129, 129),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub emphasis: Color32,
    pub bold_text: Color32,
    pub cue_bg: Color32,
    pub cue_fg: Color32,
    pub chapter_bg: Color32,
    pub chapter_fg: Color32,
    pub focus_band: Color32,
    pub focus_border: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl Palette {
    pub fn bg_with_opacity(&self, opacity: f32) -> Color32 {
        let a = (opacity.clamp(0.20, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(self.bg.r(), self.bg.g(), self.bg.b(), a)
    }

    pub fn surface_with_opacity(&self, opacity: f32) -> Color32 {
        let a = ((opacity * 0.96 + 0.04).clamp(0.30, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(self.surface.r(), self.surface.g(), self.surface.b(), a)
    }
}
