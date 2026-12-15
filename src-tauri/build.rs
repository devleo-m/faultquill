fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_report_state",
            "start_report",
            "cancel_report",
            "capture_screenshot",
            "get_capture_preview",
            "finish_capture",
            "discard_capture",
            "add_item",
            "save_report",
            "widget_snapshot",
            "publish_widget",
            "widget_open",
            "show_panel",
            "hide_panel",
            "pointer_in_menu",
            "quit_shell",
        ]),
    ))
    .expect("failed to configure FaultQuill build");
}
