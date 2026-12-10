mod commands;
mod edition;
pub mod helper;
mod live_tree;
mod official;
mod system_theme;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be the first plugin registered: it needs to intercept and
        // exit a second launch before anything else runs.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            system_theme::get_system_theme,
            commands::environment::get_environment_info,
            commands::environment::get_system_language,
            commands::environment::notify_desktop,
            commands::editions::list_editions,
            commands::editions::load_edition,
            commands::editions::create_edition,
            commands::editions::list_display_managers,
            commands::editions::preview_identity,
            commands::inspect::inspect_system,
            commands::build::start_build,
            commands::build::cancel_current_job,
            commands::build::open_iso_folder,
            commands::build::list_isos,
            commands::fixes::apply_fix,
            commands::build::start_official_build,
            commands::build::list_official_isos,
            commands::build::open_official_folder,
            official::official_config,
            official::save_official_config,
            official::reset_official_config,
            official::official_identity,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Soplos ISO Builder");
}
