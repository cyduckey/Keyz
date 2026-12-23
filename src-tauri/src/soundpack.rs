use rodio::{Decoder, Source};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

/// Represents one entry inside a Mechvibes `defines` map.
/// Can be a filename (multi-file pack), a `[start_ms, duration_ms]` slice
/// into the pack's single `sound` file, or `null` (handled via `Option`).
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum KeyDefine {
    File(String),
    Slice([f64; 2]),
}

#[derive(Deserialize, Debug, Clone)]
pub struct SoundpackConfig {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub key_define_type: Option<String>,
    #[serde(default)]
    pub sound: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_volume")]
    pub volume_modifier: f32,
    #[serde(default)]
    pub defines: HashMap<String, Option<KeyDefine>>,
    #[serde(default)]
    pub files: HashMap<String, Option<String>>,
}

fn default_volume() -> f32 {
    1.0
}

#[derive(Serialize, Debug, Clone)]
pub struct SoundpackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub tags: Vec<String>,
    pub sample_count: usize,
}

#[derive(Clone)]
pub struct DecodedAudio {
    pub samples: Arc<Vec<f32>>,
    pub channels: u16,
    pub sample_rate: u32,
}

/// Zero-copy slice referencing a decoded PCM buffer.
#[derive(Clone)]
pub struct AudioSlice {
    pub samples: Arc<Vec<f32>>,
    pub channels: u16,
    pub sample_rate: u32,
    pub start_sample: usize,
    pub end_sample: usize,
}

impl AudioSlice {
    fn from_full(audio: &DecodedAudio) -> Self {
        Self {
            samples: Arc::clone(&audio.samples),
            channels: audio.channels,
            sample_rate: audio.sample_rate,
            start_sample: 0,
            end_sample: audio.samples.len(),
        }
    }

    fn from_ms_range(audio: &DecodedAudio, start_ms: f64, duration_ms: f64) -> Option<Self> {
        let ch = audio.channels as usize;
        if ch == 0 || audio.sample_rate == 0 || duration_ms <= 0.0 {
            return None;
        }
        let frames_per_ms = audio.sample_rate as f64 / 1000.0;
        let total_frames = audio.samples.len() / ch;
        let start_frame = ((start_ms.max(0.0)) * frames_per_ms)
            .round()
            .min(total_frames as f64) as usize;
        let dur_frames = (duration_ms * frames_per_ms).round() as usize;
        let end_frame = start_frame.saturating_add(dur_frames).min(total_frames);

        if end_frame <= start_frame {
            return None;
        }

        Some(Self {
            samples: Arc::clone(&audio.samples),
            channels: audio.channels,
            sample_rate: audio.sample_rate,
            start_sample: start_frame * ch,
            end_sample: end_frame * ch,
        })
    }
}

pub struct LoadedSoundpack {
    pub info: SoundpackInfo,
    pub volume_modifier: f32,
    pub slices: HashMap<String, AudioSlice>,
    pub fallback: Option<AudioSlice>,
}

fn dir_has_soundpacks(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    fs::read_dir(dir)
        .ok()
        .map(|entries| {
            entries
                .flatten()
                .any(|entry| entry.path().join("config.json").is_file())
        })
        .unwrap_or(false)
}

pub fn locate_soundpacks_root(app_handle: &AppHandle) -> Option<PathBuf> {
    if let Ok(res_dir) = app_handle.path().resource_dir() {
        let bundled_candidates = [
            res_dir.join("soundpacks"),
            res_dir.join("_up_").join("soundpacks"),
            res_dir.join("resources").join("soundpacks"),
            res_dir,
        ];
        for path in &bundled_candidates {
            if dir_has_soundpacks(path) {
                println!("Soundpacks root (bundled): {:?}", path);
                return Some(path.clone());
            }
        }
    }

    let dev_candidates = [
        "resources/soundpacks",
        "../resources/soundpacks",
        "../../resources/soundpacks",
        "soundpacks",
        "../soundpacks",
    ];
    for rel in &dev_candidates {
        let path = PathBuf::from(rel);
        if dir_has_soundpacks(&path) {
            let display = path.canonicalize().unwrap_or_else(|_| path.clone());
            println!("Soundpacks root (dev): {:?}", display);
            return Some(display);
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            for rel in ["soundpacks", "resources/soundpacks"] {
                let path = parent.join(rel);
                if dir_has_soundpacks(&path) {
                    println!("Soundpacks root (exe-relative): {:?}", path);
                    return Some(path);
                }
            }
        }
    }

    None
}

fn decode_audio_file(
    path: &Path,
    cache: &mut HashMap<PathBuf, DecodedAudio>,
) -> Result<DecodedAudio, Box<dyn std::error::Error>> {
    if let Some(cached) = cache.get(path) {
        return Ok(cached.clone());
    }

    let file = File::open(path)?;
    let decoder = Decoder::new(BufReader::new(file))?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples: Vec<f32> = decoder.convert_samples::<f32>().collect();

    if samples.is_empty() || channels == 0 || sample_rate == 0 {
        return Err(format!("Decoded empty or invalid audio from {:?}", path).into());
    }

    let decoded = DecodedAudio {
        samples: Arc::new(samples),
        channels,
        sample_rate,
    };
    cache.insert(path.to_path_buf(), decoded.clone());
    Ok(decoded)
}

pub fn load_all_soundpacks(
    app_handle: &AppHandle,
) -> (HashMap<String, LoadedSoundpack>, Vec<SoundpackInfo>) {
    let Some(root_dir) = locate_soundpacks_root(app_handle) else {
        eprintln!(
            "No soundpacks directory found. Expected 'resources/soundpacks' (dev) or bundled 'soundpacks'."
        );
        return (HashMap::new(), Vec::new());
    };

    let mut packs = HashMap::new();
    let mut info_list = Vec::new();

    let entries = match fs::read_dir(&root_dir) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Failed to read soundpacks dir {:?}: {}", root_dir, err);
            return (packs, info_list);
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("config.json").is_file() {
            continue;
        }

        let folder_id = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        match load_soundpack(&folder_id, &path) {
            Ok(pack) => {
                println!(
                    "Loaded pack '{}' [{}] ({} mappings, type: {})",
                    pack.info.name, pack.info.id, pack.info.sample_count, pack.info.kind
                );
                info_list.push(pack.info.clone());
                packs.insert(folder_id, pack);
            }
            Err(err) => {
                eprintln!(
                    "Failed to load soundpack '{}' at {:?}: {}",
                    folder_id, path, err
                );
            }
        }
    }

    info_list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (packs, info_list)
}

fn load_soundpack(
    folder_id: &str,
    dir: &Path,
) -> Result<LoadedSoundpack, Box<dyn std::error::Error>> {
    let config_path = dir.join("config.json");
    let config: SoundpackConfig = serde_json::from_reader(BufReader::new(File::open(&config_path)?))?;

    let mut decoded_cache: HashMap<PathBuf, DecodedAudio> = HashMap::new();
    let mut slices: HashMap<String, AudioSlice> = HashMap::new();
    let mut detected_kind = config
        .key_define_type
        .clone()
        .unwrap_or_else(|| "multi".to_string());

    let is_single_sprite = config.key_define_type.as_deref() == Some("single");

    if !config.defines.is_empty() {
        let sprite_audio = if is_single_sprite {
            if let Some(ref sound_file) = config.sound {
                let sound_path = dir.join(sound_file);
                if sound_path.is_file() {
                    Some(decode_audio_file(&sound_path, &mut decoded_cache)?)
                } else {
                    return Err(
                        format!("Single-file sound '{}' not found", sound_file).into(),
                    );
                }
            } else {
                return Err("Single-file soundpack missing 'sound' field".into());
            }
        } else {
            None
        };

        for (key_code, maybe_def) in &config.defines {
            let Some(def) = maybe_def else {
                continue;
            };
            match def {
                KeyDefine::File(filename) => {
                    let sample_path = dir.join(filename);
                    if !sample_path.is_file() {
                        eprintln!(
                            "[{}] Missing sample '{}' for key '{}'",
                            folder_id, filename, key_code
                        );
                        continue;
                    }
                    match decode_audio_file(&sample_path, &mut decoded_cache) {
                        Ok(audio) => {
                            slices.insert(key_code.clone(), AudioSlice::from_full(&audio));
                        }
                        Err(err) => {
                            eprintln!(
                                "[{}] Failed to decode '{}' for key '{}': {}",
                                folder_id, filename, key_code, err
                            );
                        }
                    }
                }
                KeyDefine::Slice([start_ms, duration_ms]) => {
                    detected_kind = "single".to_string();
                    let sprite = match sprite_audio {
                        Some(ref a) => a,
                        None => {
                            eprintln!(
                                "[{}] Key '{}' uses slice {:?} but no sprite 'sound' is loaded",
                                folder_id,
                                key_code,
                                [start_ms, duration_ms]
                            );
                            continue;
                        }
                    };
                    if let Some(slice) = AudioSlice::from_ms_range(sprite, *start_ms, *duration_ms) {
                        slices.insert(key_code.clone(), slice);
                    } else {
                        eprintln!(
                            "[{}] Invalid slice {:?} for key '{}'",
                            folder_id,
                            [start_ms, duration_ms],
                            key_code
                        );
                    }
                }
            }
        }
    } else if !config.files.is_empty() {
        detected_kind = "simple".to_string();
        for (key_name, maybe_file) in &config.files {
            let Some(filename) = maybe_file else {
                continue;
            };
            let sample_path = dir.join(filename);
            if !sample_path.is_file() {
                eprintln!(
                    "[{}] Missing sample '{}' for key '{}'",
                    folder_id, filename, key_name
                );
                continue;
            }
            match decode_audio_file(&sample_path, &mut decoded_cache) {
                Ok(audio) => {
                    slices.insert(key_name.clone(), AudioSlice::from_full(&audio));
                }
                Err(err) => {
                    eprintln!(
                        "[{}] Failed to decode '{}' for key '{}': {}",
                        folder_id, filename, key_name, err
                    );
                }
            }
        }
    }

    if slices.is_empty() {
        return Err("No valid audio samples could be loaded".into());
    }

    // Prefer explicit "default", otherwise pick a representative letter key (scancode "30" = A)
    let fallback = slices
        .get("default")
        .or_else(|| slices.get("30"))
        .or_else(|| slices.get("2"))
        .or_else(|| slices.values().next())
        .cloned();

    let description = config
        .description
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| match detected_kind.as_str() {
            "single" => "Single-track sliced soundpack".to_string(),
            "simple" => "Key-category soundpack".to_string(),
            _ => "Per-key soundpack".to_string(),
        });

    let info = SoundpackInfo {
        id: folder_id.to_string(),
        name: config.name,
        description,
        kind: detected_kind,
        tags: config.tags,
        sample_count: slices.len(),
    };

    Ok(LoadedSoundpack {
        info,
        volume_modifier: config.volume_modifier.max(0.0),
        slices,
        fallback,
    })
}
