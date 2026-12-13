fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "notify", "set_unread", "open_external",
                "settings_get", "settings_set", "update_check_now",
                "notif_status", "notif_request", "notif_test", "notif_open_system_settings", "notif_mute",
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
