pub mod commands;
pub mod dahua;
pub mod device;
pub mod go2rtc;
pub mod playback_server;
pub mod stream_server;
pub mod xml_import;

use commands::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("playback", |_ctx, request| {
            playback_server::serve_file(&request)
        })
        .invoke_handler(tauri::generate_handler![
            get_devices,
            cmd_add_device,
            cmd_update_device,
            cmd_delete_device,
            cmd_test_connection,
            cmd_detect_channels,
            cmd_import_xml,
            cmd_get_go2rtc_status,
            cmd_restart_go2rtc,
            cmd_start_go2rtc,
            cmd_ptz_control,
            cmd_ptz_stop,
            cmd_snapshot,
            cmd_search_recordings,
            cmd_start_stream,
            cmd_stop_stream,
            cmd_download_clip,
            cmd_prepare_recording,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
