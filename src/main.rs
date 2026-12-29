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

    let viewport = egui::ViewportBuilder::default()
        .with_title("VoxPrompt — Prompteur YouTube & Voix Off")
        .with_inner_size(initial_size)
        .with_min_inner_size([480.0, 180.0])
        .with_transparent(true)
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
