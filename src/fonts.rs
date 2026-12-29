use egui::{FontData, FontDefinitions, FontFamily};
use std::fs;
use std::sync::Arc;

pub const FONT_BOLD: &str = "vox_bold";
pub const FONT_ITALIC: &str = "vox_italic";

/// Loads clean OS sans-serif fonts (for crisp French accents and bold emphasis)
/// without bundling proprietary font binaries in the repository.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let regular_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
    ];
    let bold_candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    let italic_candidates = [
        r"C:\Windows\Fonts\segoeuii.ttf",
        r"C:\Windows\Fonts\ariali.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
    ];

    if let Some(data) = read_first_existing(&regular_candidates) {
        fonts
            .font_data
            .insert("vox_regular".to_owned(), Arc::new(FontData::from_owned(data)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "vox_regular".to_owned());
    }

    if let Some(data) = read_first_existing(&bold_candidates) {
        fonts
            .font_data
            .insert(FONT_BOLD.to_owned(), Arc::new(FontData::from_owned(data)));
        let mut family = vec![FONT_BOLD.to_owned()];
        family.extend(
            fonts
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        fonts
            .families
            .insert(FontFamily::Name(FONT_BOLD.into()), family);
    }

    if let Some(data) = read_first_existing(&italic_candidates) {
        fonts
            .font_data
            .insert(FONT_ITALIC.to_owned(), Arc::new(FontData::from_owned(data)));
        let mut family = vec![FONT_ITALIC.to_owned()];
        family.extend(
            fonts
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        fonts
            .families
            .insert(FontFamily::Name(FONT_ITALIC.into()), family);
    }

    ctx.set_fonts(fonts);
}

fn read_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = fs::read(path) {
            return Some(bytes);
        }
    }
    None
}
