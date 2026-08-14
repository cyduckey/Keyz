use crossbeam_channel::{bounded, Receiver, Sender};
use rdev::{listen, Event, EventType, Key};
use rodio::{Decoder, OutputStream, Sink};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use tauri::{AppHandle, Manager};

#[derive(Deserialize, Debug, Clone)]
pub struct SoundpackConfig {
    pub id: Option<String>,
    pub name: String,
    #[serde(default = "default_volume")]
    pub volume_modifier: f32,
    #[serde(default)]
    pub defines: HashMap<String, String>,
    #[serde(default)]
    pub files: HashMap<String, String>,
}

fn default_volume() -> f32 {
    1.0
}

/// Returns candidates matching macOS keycodes, char strings, and common config formats
fn key_to_candidate_codes(key: Key) -> Vec<String> {
    match key {
        Key::Space => vec!["49".into(), "32".into(), "space".into(), "Space".into()],
        Key::Return => vec!["36".into(), "13".into(), "enter".into(), "return".into(), "Return".into()],
        Key::Backspace => vec!["51".into(), "8".into(), "backspace".into(), "Backspace".into()],
        Key::Tab => vec!["48".into(), "9".into(), "tab".into(), "Tab".into()],
        Key::Escape => vec!["53".into(), "27".into(), "escape".into(), "Escape".into()],
        
        // Alphabetic keys (macOS Virtual Keycode, ASCII, lowercase char, uppercase char)
        Key::KeyA => vec!["0".into(), "65".into(), "a".into(), "A".into()],
        Key::KeyB => vec!["11".into(), "66".into(), "b".into(), "B".into()],
        Key::KeyC => vec!["8".into(), "67".into(), "c".into(), "C".into()],
        Key::KeyD => vec!["2".into(), "68".into(), "d".into(), "D".into()],
        Key::KeyE => vec!["14".into(), "69".into(), "e".into(), "E".into()],
        Key::KeyF => vec!["3".into(), "70".into(), "f".into(), "F".into()],
        Key::KeyG => vec!["5".into(), "71".into(), "g".into(), "G".into()],
        Key::KeyH => vec!["4".into(), "72".into(), "h".into(), "H".into()],
        Key::KeyI => vec!["34".into(), "73".into(), "i".into(), "I".into()],
        Key::KeyJ => vec!["38".into(), "74".into(), "j".into(), "J".into()],
        Key::KeyK => vec!["40".into(), "75".into(), "k".into(), "K".into()],
        Key::KeyL => vec!["37".into(), "76".into(), "l".into(), "L".into()],
        Key::KeyM => vec!["46".into(), "77".into(), "m".into(), "M".into()],
        Key::KeyN => vec!["45".into(), "78".into(), "n".into(), "N".into()],
        Key::KeyO => vec!["31".into(), "79".into(), "o".into(), "O".into()],
        Key::KeyP => vec!["35".into(), "80".into(), "p".into(), "P".into()],
        Key::KeyQ => vec!["12".into(), "81".into(), "q".into(), "Q".into()],
        Key::KeyR => vec!["15".into(), "82".into(), "r".into(), "R".into()],
        Key::KeyS => vec!["1".into(), "83".into(), "s".into(), "S".into()],
        Key::KeyT => vec!["17".into(), "84".into(), "t".into(), "T".into()],
        Key::KeyU => vec!["32".into(), "85".into(), "u".into(), "U".into()],
        Key::KeyV => vec!["9".into(), "86".into(), "v".into(), "V".into()],
        Key::KeyW => vec!["13".into(), "87".into(), "w".into(), "W".into()],
        Key::KeyX => vec!["7".into(), "88".into(), "x".into(), "X".into()],
        Key::KeyY => vec!["16".into(), "89".into(), "y".into(), "Y".into()],
        Key::KeyZ => vec!["6".into(), "90".into(), "z".into(), "Z".into()],

        _ => vec!["default".into(), "1".into()],
    }
}

fn locate_soundpacks_root(app_handle: &AppHandle) -> PathBuf {
    if let Ok(res_dir) = app_handle.path().resource_dir() {
        let candidates = [
            res_dir.join("soundpacks"),
            res_dir.join("_up_").join("soundpacks"),
            res_dir.join("resources").join("soundpacks"),
            res_dir.clone(),
        ];

        for path in candidates.iter() {
            if path.exists() && path.is_dir() {
                if let Ok(entries) = fs::read_dir(path) {
                    for entry in entries.flatten() {
                        if entry.path().join("config.json").exists() {
                            println!("⚡ Soundpacks root found at: {:?}", path);
                            return path.clone();
                        }
                    }
                }
            }
        }
    }

    let dev_candidates = ["soundpacks", "../soundpacks", "../../soundpacks"];
    for rel in dev_candidates.iter() {
        let p = PathBuf::from(rel);
        if p.exists() && p.is_dir() {
            println!("⚡ Dev soundpacks root found at: {:?}", p.canonicalize().unwrap_or_else(|_| p.clone()));
            return p;
        }
    }

    PathBuf::from("soundpacks")
}

pub struct LoadedSoundpack {
    pub config: SoundpackConfig,
    pub buffers: HashMap<String, Arc<Vec<u8>>>,
}

pub fn start_audio_engine(app_handle: AppHandle, is_enabled: Arc<AtomicBool>, current_pack: Arc<Mutex<String>>) {
    println!("⚡ Initializing Keyz Audio Engine...");

    let root_dir = locate_soundpacks_root(&app_handle);
    let mut all_packs: HashMap<String, LoadedSoundpack> = HashMap::new();

    if let Ok(entries) = fs::read_dir(&root_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("config.json").exists() {
                let folder_name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();

                if let Ok((config, buffers)) = load_soundpack(&path) {
                    println!(
                        "✅ Pre-loaded pack: '{}' ({}) with {} samples",
                        config.name, folder_name, buffers.len()
                    );
                    
                    all_packs.insert(folder_name.clone(), LoadedSoundpack { config, buffers });

                    let mut active = match current_pack.lock() {
                        Ok(guard) => guard,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    if active.is_empty() {
                        *active = folder_name;
                    }
                }
            }
        }
    }

    if all_packs.is_empty() {
        eprintln!("❌ No valid soundpacks found in {:?}", root_dir);
        return;
    }

    // Channel 1: Raw Key Events from C Hook -> Worker Thread
    let (event_tx, event_rx): (Sender<Event>, Receiver<Event>) = bounded(1024);

    // Channel 2: Audio Buffers from Worker Thread -> Audio Stream
    let (audio_tx, audio_rx): (Sender<(Arc<Vec<u8>>, f32)>, Receiver<(Arc<Vec<u8>>, f32)>) = bounded(256);

    let all_packs_arc = Arc::new(all_packs);
    let audio_enabled = Arc::clone(&is_enabled);

    // Thread 1: Audio Playback Engine
    thread::spawn(move || {
        init_audio_stream(audio_rx, audio_enabled);
    });

    // Thread 2: Event Processing Worker (Handles locks, lookups & logic off the event tap)
    let worker_enabled = Arc::clone(&is_enabled);
    let pack_map = Arc::clone(&all_packs_arc);
    let active_pack_id = Arc::clone(&current_pack);

    thread::spawn(move || {
        while let Ok(event) = event_rx.recv() {
            if !worker_enabled.load(Ordering::Relaxed) {
                continue;
            }

            let EventType::KeyPress(key) = event.event_type else { continue; };

            let target_id = match active_pack_id.lock() {
                Ok(guard) => guard.clone(),
                Err(poisoned) => poisoned.into_inner().clone(),
            };

            if let Some(pack) = pack_map.get(&target_id).or_else(|| pack_map.values().next()) {
                let mut target_buffer: Option<Arc<Vec<u8>>> = None;
                for code in key_to_candidate_codes(key) {
                    if let Some(buf) = pack.buffers.get(&code) {
                        target_buffer = Some(Arc::clone(buf));
                        break;
                    }
                }
                if target_buffer.is_none() {
                    target_buffer = pack.buffers.get("1")
                        .or_else(|| pack.buffers.get("default"))
                        .or_else(|| pack.buffers.values().next())
                        .map(Arc::clone);
                }
                if let Some(buffer) = target_buffer {
                    let _ = audio_tx.try_send((buffer, pack.config.volume_modifier));
                }
            }
        }
    });

    println!("⚡ Keyboard hook listening...");

    // C Callback Hook: ONLY forwards raw event instantly, avoiding macOS event tap timeouts
    if let Err(error) = listen(move |event: Event| {
        let _ = event_tx.try_send(event);
    }) {
        eprintln!("❌ macOS Permission/Listener Error: {:?}", error);
    }
}

fn load_soundpack(
    dir: &Path,
) -> Result<(SoundpackConfig, HashMap<String, Arc<Vec<u8>>>), Box<dyn std::error::Error>> {
    let config_path = dir.join("config.json");
    let file = File::open(&config_path)?;
    let reader = BufReader::new(file);
    let config: SoundpackConfig = serde_json::from_reader(reader)?;

    let mut sound_buffers: HashMap<String, Arc<Vec<u8>>> = HashMap::new();
    let file_map = if !config.defines.is_empty() {
        &config.defines
    } else {
        &config.files
    };

    for (key_code, filename) in file_map.iter() {
        let sample_path = dir.join(filename);
        if sample_path.exists() {
            if let Ok(mut audio_file) = File::open(&sample_path) {
                let mut buffer = Vec::new();
                if audio_file.read_to_end(&mut buffer).is_ok() {
                    sound_buffers.insert(key_code.clone(), Arc::new(buffer));
                }
            }
        }
    }

    Ok((config, sound_buffers))
}

fn init_audio_stream(rx: Receiver<(Arc<Vec<u8>>, f32)>, is_enabled: Arc<AtomicBool>) {
    let (_stream, stream_handle) = match OutputStream::try_default() {
        Ok(res) => res,
        Err(err) => {
            eprintln!("❌ Failed to open audio output device: {}", err);
            return;
        }
    };

    // Loop keeps stream and stream_handle alive for the lifetime of the thread
    while let Ok((raw_bytes, volume_mod)) = rx.recv() {
        if is_enabled.load(Ordering::Relaxed) {
            let cursor = Cursor::new(raw_bytes.to_vec());
            match Decoder::new(cursor) {
                Ok(source) => {
                    if let Ok(sink) = Sink::try_new(&stream_handle) {
                        sink.set_volume(volume_mod);
                        sink.append(source);
                        sink.detach();
                    }
                }
                Err(err) => {
                    eprintln!("❌ Failed to decode audio buffer: {}", err);
                }
            }
        }
    }
}