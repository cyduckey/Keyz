mod engine;
mod keymap;
mod soundpack;

use engine::lock_unpoisoned;
use soundpack::SoundpackInfo;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, State,
};

pub struct AppState {
    pub is_enabled: Arc<AtomicBool>,
    pub current_pack: Arc<Mutex<String>>,
    pub soundpacks: Arc<Mutex<Vec<SoundpackInfo>>>,
}

fn set_enabled(app: &tauri::AppHandle, is_enabled: &AtomicBool, new_state: bool) {
    is_enabled.store(new_state, Ordering::Relaxed);
    let _ = app.emit("keyz://status-changed", new_state);
}

#[tauri::command]
fn toggle_engine(app: tauri::AppHandle, state: State<'_, AppState>) -> bool {
    let new_state = !state.is_enabled.load(Ordering::Relaxed);
    set_enabled(&app, &state.is_enabled, new_state);
    new_state
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> bool {
    state.is_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
fn get_active_soundpack(state: State<'_, AppState>) -> String {
    lock_unpoisoned(&state.current_pack).clone()
}

#[tauri::command]
fn list_soundpacks(state: State<'_, AppState>) -> Vec<SoundpackInfo> {
    lock_unpoisoned(&state.soundpacks).clone()
}

#[tauri::command]
fn change_soundpack(
    app: tauri::AppHandle,
    pack_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let exists = {
        let packs = lock_unpoisoned(&state.soundpacks);
        packs.iter().any(|p| p.id == pack_id)
    };
    if !exists {
        return Err(format!("Soundpack '{}' is not loaded.", pack_id));
    }

    {
        let mut active = lock_unpoisoned(&state.current_pack);
        *active = pack_id.clone();
    }

    let _ = app.emit("keyz://soundpack-changed", &pack_id);
    println!("Switched active soundpack to: {}", pack_id);
    Ok(pack_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let is_enabled = Arc::new(AtomicBool::new(true));
    let current_pack = Arc::new(Mutex::new(String::from("kalih-box-white")));
    let soundpacks = Arc::new(Mutex::new(Vec::<SoundpackInfo>::new()));

    let engine_flag = Arc::clone(&is_enabled);
    let engine_pack = Arc::clone(&current_pack);
    let engine_list = Arc::clone(&soundpacks);

    tauri::Builder::default()
        .manage(AppState {
            is_enabled: Arc::clone(&is_enabled),
            current_pack: Arc::clone(&current_pack),
            soundpacks: Arc::clone(&soundpacks),
        })
        .invoke_handler(tauri::generate_handler![
            toggle_engine,
            get_status,
            get_active_soundpack,
            list_soundpacks,
            change_soundpack
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            std::thread::spawn(move || {
                engine::start_audio_engine(handle, engine_flag, engine_pack, engine_list);
            });

            let show_item = MenuItem::with_id(app, "show", "Show Keyz", true, None::<&str>)?;
            let toggle_item =
                MenuItem::with_id(app, "toggle", "Toggle Keyz (On/Off)", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Keyz", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &toggle_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "toggle" => {
                        let state: State<AppState> = app.state();
                        let new_status = !state.is_enabled.load(Ordering::Relaxed);
                        set_enabled(app, &state.is_enabled, new_status);
                        println!(
                            "Keyz is now {}",
                            if new_status { "enabled" } else { "disabled" }
                        );
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _tray = tray_builder.build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
