//! Tiny synthesiser: every sound effect is generated at start-up as an
//! in-memory WAV, so there are no audio files to ship.

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use macroquad::rand::gen_range;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Jump,
    Step,
    Score,
    Smash,
    Pickup,
    Death,
    Win,
    Throw,
    Boing,
    Rivet,
    Start,
    Blip,
}

const RATE: u32 = 22050;

#[derive(Clone, Copy)]
enum Wave {
    Square,
    Tri,
    Noise,
}

fn synth(notes: &[(f32, f32, f32)], wave: Wave, vol: f32) -> Vec<u8> {
    // notes: (start freq, end freq, seconds)
    let mut samples: Vec<i16> = Vec::new();
    for &(f0, f1, dur) in notes {
        let n = (dur * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            let k = i as f32 / n.max(1) as f32;
            let f = f0 + (f1 - f0) * k;
            phase += f / RATE as f32;
            let p = phase.fract();
            let v = match wave {
                Wave::Square => {
                    if p < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Wave::Tri => 4.0 * (p - 0.5).abs() - 1.0,
                Wave::Noise => gen_range(-1.0f32, 1.0),
            };
            let env = (1.0 - k).powf(0.6) * (k * 60.0).min(1.0);
            samples.push((v * env * vol * 32767.0 * 0.5) as i16);
        }
    }
    wav(&samples)
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

pub struct Sounds {
    list: Vec<(Sfx, Sound)>,
    pub muted: bool,
}

impl Sounds {
    pub async fn load(muted: bool) -> Sounds {
        let defs: Vec<(Sfx, Vec<u8>)> = vec![
            (Sfx::Jump, synth(&[(300.0, 700.0, 0.12)], Wave::Square, 0.25)),
            (Sfx::Step, synth(&[(120.0, 90.0, 0.03)], Wave::Tri, 0.35)),
            (Sfx::Score, synth(&[(880.0, 880.0, 0.06), (1320.0, 1320.0, 0.09)], Wave::Square, 0.2)),
            (Sfx::Smash, synth(&[(800.0, 100.0, 0.18)], Wave::Noise, 0.45)),
            (
                Sfx::Pickup,
                synth(&[(523.0, 523.0, 0.06), (659.0, 659.0, 0.06), (784.0, 784.0, 0.06), (1046.0, 1046.0, 0.12)], Wave::Square, 0.2),
            ),
            (
                Sfx::Death,
                synth(&[(600.0, 400.0, 0.25), (400.0, 250.0, 0.25), (250.0, 80.0, 0.6)], Wave::Tri, 0.5),
            ),
            (
                Sfx::Win,
                synth(
                    &[
                        (523.0, 523.0, 0.12),
                        (659.0, 659.0, 0.12),
                        (784.0, 784.0, 0.12),
                        (1046.0, 1046.0, 0.12),
                        (784.0, 784.0, 0.12),
                        (1046.0, 1046.0, 0.4),
                    ],
                    Wave::Square,
                    0.2,
                ),
            ),
            (Sfx::Throw, synth(&[(160.0, 60.0, 0.2)], Wave::Tri, 0.55)),
            (Sfx::Boing, synth(&[(200.0, 500.0, 0.08), (500.0, 250.0, 0.06)], Wave::Tri, 0.3)),
            (Sfx::Rivet, synth(&[(1500.0, 1200.0, 0.08)], Wave::Square, 0.18)),
            (
                Sfx::Start,
                synth(&[(392.0, 392.0, 0.1), (523.0, 523.0, 0.1), (659.0, 659.0, 0.1), (784.0, 784.0, 0.25)], Wave::Square, 0.2),
            ),
            (Sfx::Blip, synth(&[(660.0, 660.0, 0.04)], Wave::Square, 0.15)),
        ];
        let mut list = Vec::new();
        for (k, bytes) in defs {
            if let Ok(s) = load_sound_from_bytes(&bytes).await {
                list.push((k, s));
            }
        }
        Sounds { list, muted }
    }

    pub fn play(&self, s: Sfx) {
        if self.muted {
            return;
        }
        if let Some((_, snd)) = self.list.iter().find(|(k, _)| *k == s) {
            play_sound(
                snd,
                PlaySoundParams {
                    looped: false,
                    volume: 0.8,
                },
            );
        }
    }
}
