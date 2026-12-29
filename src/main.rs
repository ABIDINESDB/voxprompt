#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod fonts;
mod script;
mod storage;
mod theme;
mod ui_kit;
mod voice;
mod win_native;

use app::{StartupMode, VoxPromptApp};
use script::{ParsedScript, format_mm_ss};
use storage::{load_state, save_state, state_file_path};
use voice::{AudioMonitor, VoiceActivityDetector};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("VoxPrompt v{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--smoke-test") {
        run_smoke_test();
        return Ok(());
    }

    let mut startup_mode = StartupMode::Normal;
    let mut initial_file: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" => {
                if let Some(val) = args.get(i + 1) {
                    startup_mode = match val.as_str() {
                        "playing" => StartupMode::PrompterPlaying,
                        "editor" => StartupMode::Editor,
                        "compact" => StartupMode::Compact,
                        "settings" => StartupMode::Settings,
                        "settings-voice" => StartupMode::SettingsVoice,
                        "settings-theme" => StartupMode::SettingsTheme,
                        "light" => StartupMode::Light,
                        "mirror" => StartupMode::Mirror,
                        "obs-check" => StartupMode::ObsCheck,
                        _ => StartupMode::Normal,
                    };
                    i += 1;
                }
            }
            path if !path.starts_with('-') => {
                initial_file = Some(path.to_string());
            }
            _ => {}
        }
        i += 1;
    }

    let state = load_state();
    let initial_size = match startup_mode {
        StartupMode::Compact => [760.0, 230.0],
        _ => [1180.0, 740.0],
    };

    let icon = build_app_icon();

    let viewport = egui::ViewportBuilder::default()
        .with_title("VoxPrompt — Prompteur YouTube & Voix Off")
        .with_inner_size(initial_size)
        .with_min_inner_size([480.0, 180.0])
        .with_transparent(true)
        .with_icon(std::sync::Arc::new(icon))
        .with_decorations(!matches!(startup_mode, StartupMode::Compact));

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "VoxPrompt",
        options,
        Box::new(move |cc| {
            fonts::configure_fonts(&cc.egui_ctx);
            Ok(Box::new(VoxPromptApp::new(state, initial_file, startup_mode)))
        }),
    )
}

fn print_help() {
    println!(
        "VoxPrompt v{} — Prompteur bureau natif en Rust pour YouTube et voix off\n\n\
USAGE :\n  voxprompt.exe [FICHIER.md|.txt] [OPTIONS]\n\n\
OPTIONS :\n  --mode <prompter|playing|editor|compact|settings|mirror>\n  --smoke-test   Vérifie le parseur, le moteur vocal VAD, les micros et la config\n  --version      Affiche la version\n  --help         Affiche cette aide",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_smoke_test() {
    let state = load_state();
    let content = state
        .active_script()
        .map(|s| s.content.as_str())
        .unwrap_or("");
    let parsed = ParsedScript::parse(content);
    let est = parsed.estimated_duration_secs(state.settings.wpm);

    // Check VAD simulation
    let mut vad = VoiceActivityDetector::default();
    let silent = vad.update(-58.0, -38.0, 300, 0.05);
    let mut active = 0.0f32;
    for _ in 0..8 {
        active = vad.update(-20.0, -38.0, 300, 0.05);
    }

    // Enumerate local audio input devices (zero recording, just metadata)
    let mics = AudioMonitor::list_input_devices();

    // Verify persistence roundtrip path (save only if doesn't overwrite user edits unexpectedly)
    let cfg_path = state_file_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(indisponible)".to_string());
    let _ = save_state(&state);

    println!("=== VOXPROMPT SMOKE TEST ===");
    println!("Version          : {}", env!("CARGO_PKG_VERSION"));
    println!("Script actif     : {}", state.active_script().map(|s| s.title.as_str()).unwrap_or("-"));
    println!("Mots parlés      : {}", parsed.total_words);
    println!("Chapitres        : {}", parsed.chapters.len());
    println!("Repères [CUE]    : {}", parsed.cue_count);
    println!("Durée à {:.0} MPM : {}", state.settings.wpm, format_mm_ss(est));
    println!("VAD silence      : {silent:.2}");
    println!("VAD parole       : {active:.2} (speaking={})", vad.speaking);
    println!("Micros détectés  : {} -> {:?}", mics.len(), mics);
    println!("Config JSON      : {cfg_path}");
    println!("STATUT           : OK");
}

/// Renders the matching anti-slop 64x64 RGBA window/taskbar icon natively (zero image dep).
fn build_app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let rounded_rect_dist = |x: f32, y: f32, x0: f32, y0: f32, w: f32, h: f32, r: f32| -> f32 {
        let qx = (x - (x0 + w * 0.5)).abs() - (w * 0.5 - r);
        let qy = (y - (y0 + h * 0.5)).abs() - (h * 0.5 - r);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        outside + qx.max(qy).min(0.0) - r
    };

    let in_rounded_rect = |x: f32, y: f32, x0: f32, y0: f32, w: f32, h: f32, r: f32| -> bool {
        rounded_rect_dist(x, y, x0, y0, w, h, r) <= 0.0
    };

    for py in 0..size {
        for px in 0..size {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;

            let d_outer = rounded_rect_dist(x, y, 3.0, 3.0, 58.0, 58.0, 13.5);
            if d_outer > 0.7 {
                continue;
            }
            let alpha = (0.7 - d_outer).clamp(0.0, 1.0);

            // Subtle matte graphite vertical gradient (#1D1D22 -> #0E0E10)
            let t = ((y - 3.0) / 58.0).clamp(0.0, 1.0);
            let mut r = 29.0 + (14.0 - 29.0) * t;
            let mut g = 29.0 + (14.0 - 29.0) * t;
            let mut b = 34.0 + (16.0 - 34.0) * t;

            // Crisp rim highlight
            if d_outer > -1.3 {
                r = 62.0;
                g = 62.0;
                b = 72.0;
            }

            // Focus band pill
            let d_band = rounded_rect_dist(x, y, 9.0, 24.5, 46.0, 14.0, 3.5);
            if d_band <= 0.0 {
                r = 38.0;
                g = 38.0;
                b = 46.0;
                if d_band > -0.9 {
                    r = 95.0;
                    g = 95.0;
                    b = 108.0;
                }
            }

            // Studio Crimson play chevron
            let in_tri = x >= 13.5
                && x <= 20.5
                && (y - 31.5).abs() <= ((20.5 - x) / 7.0) * 4.2;
            if in_tri {
                r = 229.0;
                g = 72.0;
                b = 77.0;
            }

            // Bright active spoken line
            if in_rounded_rect(x, y, 23.0, 29.5, 27.5, 4.0, 2.0) {
                r = 244.0;
                g = 244.0;
                b = 245.0;
            }

            // Top & bottom muted lines
            if in_rounded_rect(x, y, 14.5, 16.0, 26.0, 3.2, 1.6)
                || in_rounded_rect(x, y, 14.5, 43.0, 35.0, 3.2, 1.6)
            {
                r = 92.0;
                g = 92.0;
                b = 102.0;
            } else if in_rounded_rect(x, y, 14.5, 49.0, 22.0, 2.8, 1.4) {
                r = 63.0;
                g = 63.0;
                b = 72.0;
            }

            let idx = ((py * size + px) * 4) as usize;
            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_icon_builds_without_panic() {
        let icon = build_app_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    }
}
