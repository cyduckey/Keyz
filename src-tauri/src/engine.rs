use crate::keymap::key_to_candidate_codes;
use crate::soundpack::{load_all_soundpacks, AudioSlice, LoadedSoundpack, SoundpackInfo};
use crossbeam_channel::{bounded, Receiver, Sender};
use rdev::{listen, Event, EventType};
use rodio::{OutputStream, Sink, Source};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Zero-allocation rodio `Source` that plays directly from a pre-decoded `Arc<Vec<f32>>`.
struct SliceSource {
    samples: Arc<Vec<f32>>,
    pos: usize,
    end: usize,
    channels: u16,
    sample_rate: u32,
}

impl SliceSource {
    fn new(slice: &AudioSlice) -> Self {
        Self {
            samples: Arc::clone(&slice.samples),
            pos: slice.start_sample,
            end: slice.end_sample.min(slice.samples.len()),
            channels: slice.channels,
            sample_rate: slice.sample_rate,
        }
    }
}

impl Iterator for SliceSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos < self.end {
            let sample = self.samples[self.pos];
            self.pos += 1;
            Some(sample)
        } else {
            None
        }
    }
}

impl Source for SliceSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        let ch = self.channels as u64;
        let sr = self.sample_rate as u64;
        if ch == 0 || sr == 0 {
            return None;
        }
        let remaining_frames = self.end.saturating_sub(self.pos) as u64 / ch;
        Some(Duration::from_secs_f64(remaining_frames as f64 / sr as f64))
    }
}

pub fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn start_audio_engine(
    app_handle: AppHandle,
    is_enabled: Arc<AtomicBool>,
    current_pack: Arc<Mutex<String>>,
    soundpacks_state: Arc<Mutex<Vec<SoundpackInfo>>>,
) {
    println!("Initializing Keyz audio engine...");

    let (all_packs, info_list) = load_all_soundpacks(&app_handle);

    if all_packs.is_empty() {
        eprintln!("No valid soundpacks loaded. Audio engine stopped.");
        let _ = app_handle.emit("keyz://packs-loaded", &info_list);
        return;
    }

    {
        let mut active = lock_unpoisoned(&current_pack);
        if !all_packs.contains_key(active.as_str()) {
            let fallback_id = info_list
                .first()
                .map(|p| p.id.clone())
                .unwrap_or_default();
            println!(
                "Default soundpack '{}' unavailable; falling back to '{}'",
                *active, fallback_id
            );
            *active = fallback_id.clone();
            let _ = app_handle.emit("keyz://soundpack-changed", fallback_id);
        }
    }

    {
        let mut list_guard = lock_unpoisoned(&soundpacks_state);
        *list_guard = info_list.clone();
    }
    let _ = app_handle.emit("keyz://packs-loaded", &info_list);

    let (event_tx, event_rx): (Sender<Event>, Receiver<Event>) = bounded(1024);
    let (audio_tx, audio_rx): (Sender<(AudioSlice, f32)>, Receiver<(AudioSlice, f32)>) =
        bounded(256);

    let all_packs_arc = Arc::new(all_packs);
    let audio_enabled = Arc::clone(&is_enabled);

    thread::spawn(move || {
        init_audio_stream(audio_rx, audio_enabled);
    });

    let worker_enabled = Arc::clone(&is_enabled);
    let pack_map: Arc<HashMap<String, LoadedSoundpack>> = Arc::clone(&all_packs_arc);
    let active_pack_id = Arc::clone(&current_pack);

    thread::spawn(move || {
        while let Ok(event) = event_rx.recv() {
            if !worker_enabled.load(Ordering::Relaxed) {
                continue;
            }

            let EventType::KeyPress(key) = event.event_type else {
                continue;
            };

            let target_id = lock_unpoisoned(&active_pack_id).clone();
            let Some(pack) = pack_map.get(&target_id) else {
                continue;
            };

            let mut chosen: Option<&AudioSlice> = None;
            for code in key_to_candidate_codes(key) {
                if let Some(slice) = pack.slices.get(*code) {
                    chosen = Some(slice);
                    break;
                }
            }
            if chosen.is_none() {
                chosen = pack.fallback.as_ref();
            }

            if let Some(slice) = chosen {
                let _ = audio_tx.try_send((slice.clone(), pack.volume_modifier));
            }
        }
    });

    println!("Keyboard hook listening...");

    if let Err(error) = listen(move |event: Event| {
        let _ = event_tx.try_send(event);
    }) {
        #[cfg(target_os = "macos")]
        eprintln!(
            "Global keyboard listener failed: {:?}. Grant Accessibility and Input Monitoring permissions in System Settings -> Privacy & Security.",
            error
        );
        #[cfg(not(target_os = "macos"))]
        eprintln!("Global keyboard listener failed: {:?}", error);
    }
}

fn init_audio_stream(rx: Receiver<(AudioSlice, f32)>, is_enabled: Arc<AtomicBool>) {
    let (_stream, stream_handle) = match OutputStream::try_default() {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Failed to open audio output device: {}", err);
            return;
        }
    };

    while let Ok((slice, volume_mod)) = rx.recv() {
        if !is_enabled.load(Ordering::Relaxed) {
            continue;
        }
        if let Ok(sink) = Sink::try_new(&stream_handle) {
            sink.set_volume(volume_mod);
            sink.append(SliceSource::new(&slice));
            sink.detach();
        }
    }
}
