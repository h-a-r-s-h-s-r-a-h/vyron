//! Lists every command of the app. A command that is not listed here, or not granted to the
//! main window in `capabilities/main.json`, cannot be called by any window.

const COMMANDS: &[&str] = &["app_info"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
