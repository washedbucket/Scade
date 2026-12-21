//! The standalone `scade-gui` window. The interface folder is `SCADE_APP_UI`, the `ui` folder beside the program, or the source tree in debug builds.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    let builder = lwlaf::Builder::new().background_color("#000000").setup(|app| app.set_title("Scade"));
    let options = lwlaf::Options { source: interface(), ..Default::default() };
    match scade_app::mount(builder).run_with(options) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("scade-gui: {e}");
            std::process::exit(1);
        }
    }
}

fn interface() -> Option<std::path::PathBuf> {
    let beside = std::env::current_exe().ok().map(|e| e.with_file_name("ui"));
    let tree = cfg!(debug_assertions).then(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")));
    std::env::var_os("SCADE_APP_UI")
        .map(std::path::PathBuf::from)
        .into_iter()
        .chain(beside)
        .chain(tree)
        .find(|ui| ui.join("lwlaf.json").is_file())
}
