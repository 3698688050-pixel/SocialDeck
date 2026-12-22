fn main() {
    // The Windows icon is linked by the resource compiler, outside Rust's dependency graph.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    let manifest = tauri_build::AppManifest::new().commands(&[
        "connect",
        "select_site",
        "retry_site",
        "open_settings",
        "close_settings",
        "get_preferences",
        "save_preferences",
        "workspace_action",
        "deck_action",
        "snippets_action",
        "copy_text",
        "mail_accounts_action",
        "notification_action",
        "open_mail",
        "close_mail",
        "open_external_link",
        "mail_workspace_action",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap();
}
