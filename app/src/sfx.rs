//! Game sound effects, played through raylib's audio device.
//!
//! The WAVs are synthesized by scripts/make_sfx.py, committed under
//! app/assets/, and embedded with include_bytes!, so no file paths
//! are involved on the device. Playback runs on a background thread
//! that opens the audio device lazily — the same pattern as rayui's
//! own interface-sound player — and any failure (no audio device,
//! decode error) simply leaves the game silent.

use std::sync::mpsc::{channel, Sender};

use raylib_sys as ffi;

/// One entry per bundled WAV, in WAVS order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Deal = 0,
    Flip = 1,
    Chip = 2,
    Win = 3,
}

const WAVS: [&[u8]; 4] = [
    include_bytes!("../assets/deal.wav"),
    include_bytes!("../assets/flip.wav"),
    include_bytes!("../assets/chip.wav"),
    include_bytes!("../assets/win.wav"),
];

/// Handle for the playback thread; cheap to keep in the app state.
#[derive(Default)]
pub struct SfxPlayer {
    tx: Option<Sender<SfxKind>>,
}

impl SfxPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a sound; the thread (and the audio device) spin up on
    /// the first call. Never blocks the render loop.
    pub fn play(&mut self, kind: SfxKind) {
        if self.tx.is_none() {
            self.tx = spawn();
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(kind);
        }
    }
}

fn spawn() -> Option<Sender<SfxKind>> {
    let (tx, rx) = channel::<SfxKind>();
    std::thread::Builder::new()
        .name("poker-sfx".into())
        .spawn(move || {
            let mut sounds: Option<[ffi::Sound; 4]> = None;
            while let Ok(kind) = rx.recv() {
                // SAFETY: raylib audio calls are confined to this
                // thread. Sound handles are only used while the
                // device that loaded them is open; validity is
                // re-checked before every play because rayui's own
                // sound player may close and reopen the device.
                unsafe {
                    if !ffi::IsAudioDeviceReady() {
                        ffi::InitAudioDevice();
                        sounds = None; // handles belong to the old device
                    }
                    if !ffi::IsAudioDeviceReady() {
                        continue;
                    }
                    if sounds.is_none() {
                        sounds = load_all();
                    }
                    if let Some(set) = &sounds {
                        let sound = set[kind as usize];
                        if ffi::IsSoundValid(sound) {
                            ffi::PlaySound(sound);
                        } else {
                            sounds = load_all();
                            if let Some(set) = &sounds {
                                ffi::PlaySound(set[kind as usize]);
                            }
                        }
                    }
                }
            }
        })
        .ok()?;
    Some(tx)
}

/// Decode all four WAVs into raylib sounds; None if any fails.
fn load_all() -> Option<[ffi::Sound; 4]> {
    let mut set = Vec::with_capacity(4);
    for data in WAVS {
        // SAFETY: data is a complete in-memory WAV produced by
        // scripts/make_sfx.py; the wave is unloaded right after the
        // sound copies what it needs.
        unsafe {
            let wave = ffi::LoadWaveFromMemory(
                b".wav\0".as_ptr() as *const std::ffi::c_char,
                data.as_ptr(),
                data.len() as i32,
            );
            if wave.frameCount == 0 {
                return None;
            }
            let sound = ffi::LoadSoundFromWave(wave);
            ffi::UnloadWave(wave);
            set.push(sound);
        }
    }
    set.try_into().ok()
}
