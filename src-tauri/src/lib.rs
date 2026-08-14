mod engine;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, State,
};

pub struct AppState {
    pub is_enabled: Arc<AtomicBool>,
    pub current_pack: Arc<Mutex<String>>,
}

#[tauri::command]
fn toggle_engine(state: State<'_, AppState>) -> bool {
    let current = state.is_enabled.load(Ordering::Relaxed);
    let new_state = !current;
    state.is_enabled.store(new_state, Ordering::Relaxed);
    new_state
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> bool {
    state.is_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
fn change_soundpack(pack_id: String, state: State<'_, AppState>) -> Result<String, String> {
    let mut pack = state.current_pack.lock().unwrap();
    *pack = pack_id.clone();
    println!("Switched active soundpack to: {}", pack_id);
    Ok(pack_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let is_enabled = Arc::new(AtomicBool::new(true));
    let current_pack = Arc::new(Mutex::new(String::from("kalih-box-white")));

    let engine_flag = Arc::clone(&is_enabled);
    let engine_pack = Arc::clone(&current_pack);

    tauri::Builder::default()
        .manage(AppState {
            is_enabled: Arc::clone(&is_enabled),
            current_pack: Arc::clone(&current_pack),
        })
        .invoke_handler(tauri::generate_handler![
            toggle_engine,
            get_status,
            change_soundpack
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Spawn audio engine with all 3 arguments inside setup
            std::thread::spawn(move || {
                engine::start_audio_engine(handle, engine_flag, engine_pack);
            });

            let toggle_item =
                MenuItem::with_id(app, "toggle", "Toggle Keyz (On/Off)", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Keyz", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .icon(app.default_window_icon().unwrap().clone())
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => {
                        let state: State<AppState> = app.state();
                        let current = state.is_enabled.load(Ordering::Relaxed);
                        let new_status = !current;
                        state.is_enabled.store(new_status, Ordering::Relaxed);
                        println!("Keyz is now {}", if new_status { "enabled" } else { "disabled" });
                    }
                    "quit" => {
                        std::process::exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}