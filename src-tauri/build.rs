fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "runtime_info",
            "get_workspace",
            "create_project",
            "start_session",
            "finalize_session",
            "minimize_window",
        ]),
    ))
    .expect("failed to configure FaultQuill build");
}
