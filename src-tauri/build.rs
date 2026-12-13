fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "runtime_info",
            "get_workspace",
            "create_project",
            "start_session",
            "finalize_session",
            "minimize_window",
            "capture_evidence",
            "save_finding",
            "discard_draft",
            "cancel_capture",
            "save_draft_text",
            "update_finding",
            "delete_finding",
        ]),
    ))
    .expect("failed to configure FaultQuill build");
}
