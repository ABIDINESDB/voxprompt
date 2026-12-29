use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=voxprompt.rc");
    println!("cargo:rerun-if-changed=assets/voxprompt.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let obj_path = out_dir.join("voxprompt_res.o");

    // Try llvm-windres / windres / x86_64-w64-mingw32-windres on PATH.
    let candidates = [
        "llvm-windres",
        "windres",
        "x86_64-w64-mingw32-windres",
    ];
    let mut compiled = false;
    for tool in candidates {
        if let Ok(status) = Command::new(tool)
            .args(["-i", "voxprompt.rc", "-o"])
            .arg(&obj_path)
            .args(["-O", "coff"])
            .status()
            && status.success()
        {
            compiled = true;
            break;
        }
    }

    if compiled {
        println!("cargo:rustc-link-arg-bins={}", obj_path.display());
    } else {
        println!("cargo:warning=windres introuvable : icône Windows non intégrée dans le .exe");
    }
}
