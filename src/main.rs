use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::StreamConfig;
use crossbeam_channel::{bounded, Receiver, Sender};
use hound::WavReader;
use rdev::{listen, Event, EventType, Key};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

const MAX_VOICES: usize = 16;
const DESIRED_BUFFER_SIZE: u32 = 128;

#[derive(Deserialize, Debug, Clone)]
pub struct SoundpackConfig {
    pub id: String,
    pub name: String,
    pub volume_modifier: f32,
    pub pitch_variation: f32,
    pub files: HashMap<String, String>,
}

#[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
pub enum KeyCategory {
    Default,
    Space,
    Enter,
    Backspace,
}

impl KeyCategory {
    fn as_str(&self) -> &'static str {
        match self {
            KeyCategory::Default => "default",
            KeyCategory::Space => "space",
            KeyCategory::Enter => "enter",
            KeyCategory::Backspace => "backspace",
        }
    }
}

#[derive(Clone)]
struct SoundSample {
    pcm_data: Vec<f32>,
}

struct ActiveVoice {
    sample: Arc<SoundSample>,
    position: usize,
    volume: f32,
}

enum AudioCommand {
    PlayKeySound(KeyCategory),
}

fn get_key_category(key: Key) -> KeyCategory {
    match key {
        Key::Space => KeyCategory::Space,
        Key::Return => KeyCategory::Enter,
        Key::Backspace => KeyCategory::Backspace,
        _ => KeyCategory::Default,
    }
}

fn main() {
    println!("⚡ Initializing Keyz Dynamic Engine...");

    // Look for soundpacks in current directory first, fallback to parent directory
    let mut soundpack_dir = PathBuf::from("soundpacks/cherry-mx-blue");
    if !soundpack_dir.exists() {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(parent) = exe_path.parent() {
                let candidate = parent.join("soundpacks/cherry-mx-blue");
                if candidate.exists() {
                    soundpack_dir = candidate;
                }
            }
        }
    }

    let (config, samples) = load_soundpack(&soundpack_dir).unwrap_or_else(|err| {
        panic!(
            "Failed to load soundpack at path {:?}. Error: {}\nEnsure 'soundpacks/cherry-mx-blue/config.json' exists in your root KEYZ folder.",
            soundpack_dir, err
        );
    });

    println!("⚡ Active Soundpack: {} ({})", config.name, config.id);

    let samples_arc = Arc::new(samples);
    let config_arc = Arc::new(config);
    let (tx, rx): (Sender<AudioCommand>, Receiver<AudioCommand>) = bounded(256);

    let engine_samples = Arc::clone(&samples_arc);
    let engine_config = Arc::clone(&config_arc);
    thread::spawn(move || {
        init_audio_engine(rx, engine_samples, engine_config);
    });

    println!("⚡ Engine fully armed! Start typing anywhere on your OS...\n");

    if let Err(error) = listen(move |event: Event| {
        if let EventType::KeyPress(key) = event.event_type {
            let category = get_key_category(key);
            let _ = tx.try_send(AudioCommand::PlayKeySound(category));
        }
    }) {
        eprintln!("Error starting OS keyboard listener: {:?}", error);
    }
}

fn load_soundpack(
    dir: &Path,
) -> Result<(SoundpackConfig, HashMap<KeyCategory, Arc<SoundSample>>), Box<dyn std::error::Error>>
{
    let config_path = dir.join("config.json");
    let file = File::open(&config_path)?;
    let reader = BufReader::new(file);
    let config: SoundpackConfig = serde_json::from_reader(reader)?;

    let mut samples = HashMap::new();
    let categories = [
        KeyCategory::Default,
        KeyCategory::Space,
        KeyCategory::Enter,
        KeyCategory::Backspace,
    ];

    for cat in categories.iter() {
        let filename = config
            .files
            .get(cat.as_str())
            .or_else(|| config.files.get("default"))
            .ok_or("No default audio file mapped in config.json")?;

        let sample_path = dir.join(filename);
        let sample = load_wav_to_ram(&sample_path)?;
        samples.insert(*cat, Arc::new(sample));
    }

    Ok((config, samples))
}

fn load_wav_to_ram(path: &PathBuf) -> Result<SoundSample, Box<dyn std::error::Error>> {
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();

    let pcm_data: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map(|s| s.unwrap_or(0.0)).collect(),
        hound::SampleFormat::Int => {
            let max_val = (1 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| (s.unwrap_or(0) as f32) / max_val)
                .collect()
        }
    };

    Ok(SoundSample { pcm_data })
}

fn init_audio_engine(
    rx: Receiver<AudioCommand>,
    samples: Arc<HashMap<KeyCategory, Arc<SoundSample>>>,
    config: Arc<SoundpackConfig>,
) {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .expect("No default audio output device found");

    let mut stream_config: StreamConfig = device
        .default_output_config()
        .expect("Failed to get default output config")
        .into();

    stream_config.buffer_size = cpal::BufferSize::Fixed(DESIRED_BUFFER_SIZE);

    let mut voices: Vec<ActiveVoice> = Vec::with_capacity(MAX_VOICES);

    let stream = device
        .build_output_stream(
            &stream_config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                while let Ok(AudioCommand::PlayKeySound(category)) = rx.try_recv() {
                    if voices.len() < MAX_VOICES {
                        if let Some(sample) = samples.get(&category) {
                            // Apply micro volume randomization per keystroke
                            let jitter = (0.95 + (rand::random::<f32>() * 0.1))
                                * config.volume_modifier;
                            voices.push(ActiveVoice {
                                sample: Arc::clone(sample),
                                position: 0,
                                volume: jitter,
                            });
                        }
                    }
                }

                for sample_out in data.iter_mut() {
                    *sample_out = 0.0;
                }

                voices.retain_mut(|voice| {
                    let pcm = &voice.sample.pcm_data;
                    let mut i = 0;

                    while i < data.len() && voice.position < pcm.len() {
                        data[i] += pcm[voice.position] * voice.volume;
                        voice.position += 1;
                        i += 1;
                    }

                    voice.position < pcm.len()
                });
            },
            |err| eprintln!("Audio stream error: {}", err),
            None,
        )
        .expect("Failed to build low-latency audio output stream");

    stream.play().expect("Failed to start audio stream");

    loop {
        thread::sleep(std::time::Duration::from_secs(100));
    }
}