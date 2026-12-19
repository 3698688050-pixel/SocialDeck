fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "connect",
        "select_site",
        "retry_site",
        "open_settings",
        "close_settings",
        "get_preferences",
        "save_preferences",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap();
}
