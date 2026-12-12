//! Dynamic ambient soundscape: gentle procedural nature beds (breeze, rain, daytime birds,
//! warm cicadas, nighttime crickets & frogs) mixed smoothly from time of day, weather, biome,
//! and Above/Below layer. Works completely out of the box without audio asset files, and any
//! layer can later be swapped to a recorded or AI-generated WAV/OGG loop (plus a dedicated
//! Music slot for Franz's own theme).

use super::{Clock, Layer, Phase, Sim};
use crate::sim::biome::Biome;
use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable,
    PlaybackSettings, Sample, SampleRate, Source, Volume,
};
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

const SAMPLE_RATE: u32 = 22_050;

/// Raw mono f32 PCM audio bed implementing Bevy's `Decodable` directly — never depends on
/// optional WAV/MP3/FLAC codec features, so it can never panic with `UnrecognizedFormat`.
#[derive(Asset, TypePath, Clone)]
pub struct PcmBed {
    samples: Arc<[f32]>,
    sample_rate: u32,
}

pub struct PcmDecoder {
    samples: Arc<[f32]>,
    sample_rate: u32,
    idx: usize,
}

impl Iterator for PcmDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let s = *self.samples.get(self.idx)?;
        self.idx += 1;
        Some(s)
    }
}

impl Source for PcmDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.idx))
    }

    fn channels(&self) -> ChannelCount {
        std::num::NonZero::new(1).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        std::num::NonZero::new(self.sample_rate).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(self.samples.len() as f64 / self.sample_rate as f64))
    }
}

impl Decodable for PcmBed {
    type Decoder = PcmDecoder;

    fn decoder(&self) -> Self::Decoder {
        PcmDecoder { samples: self.samples.clone(), sample_rate: self.sample_rate, idx: 0 }
    }
}

/// Whether audio playback is enabled for this run (false in `--smoke-test` so tests stay silent).
#[derive(Resource, Clone, Copy)]
pub struct SoundEnabled(pub bool);

/// Player audio preferences (persisted in `phloem-settings.txt`).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SoundSettings {
    pub muted: bool,
    /// Master ambience volume, 0..=100 (steps of 25 in Settings).
    pub volume: u8,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self { muted: false, volume: 60 }
    }
}

impl SoundSettings {
    pub fn gain(self) -> f32 {
        if self.muted { 0.0 } else { (self.volume as f32 / 100.0).clamp(0.0, 1.0) }
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum BedKind {
    Wind,
    Rain,
    Birds,
    Cicadas,
    Night,
}

#[derive(Component)]
struct BedVol(f32);

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<PcmBed>()
            .add_systems(Startup, spawn_soundscape)
            .add_systems(Update, (sound_shortcut, update_soundscape));
    }
}

fn spawn_soundscape(
    mut commands: Commands,
    enabled: Option<Res<SoundEnabled>>,
    mut sources: ResMut<Assets<PcmBed>>,
) {
    if !enabled.is_some_and(|e| e.0) {
        return;
    }
    let beds: [(BedKind, Vec<f32>); 5] = [
        (BedKind::Wind, gen_wind(8.0)),
        (BedKind::Rain, gen_rain(6.0)),
        (BedKind::Birds, gen_birds(14.0)),
        (BedKind::Cicadas, gen_cicadas(8.0)),
        (BedKind::Night, gen_night(10.0)),
    ];
    for (kind, pcm) in beds {
        let handle = sources.add(PcmBed { samples: Arc::from(pcm), sample_rate: SAMPLE_RATE });
        commands.spawn((
            AudioPlayer(handle),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
            kind,
            BedVol(0.0),
        ));
    }
}

/// `M` key toggles mute while playing (when not typing in a text box).
fn sound_shortcut(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<Phase>,
    mut sound: ResMut<SoundSettings>,
    mut toast: ResMut<super::Toast>,
) {
    if *phase != Phase::Playing {
        return;
    }
    if keys.just_pressed(KeyCode::KeyM)
        && !keys.pressed(KeyCode::ControlLeft)
        && !keys.pressed(KeyCode::ControlRight)
    {
        sound.muted = !sound.muted;
        toast.text = if sound.muted { "Ambience muted (M to unmute).".into() } else { "Ambience on.".into() };
        toast.timer = 2.5;
    }
}

/// Target per-bed linear mix levels `(wind, rain, birds, cicadas, night)` from current world state.
fn target_mix(
    phase: Phase,
    layer: Layer,
    hour: f32,
    biome: Biome,
    temp: f32,
    rain_mm: f32,
    storm: bool,
) -> [f32; 5] {
    if phase != Phase::Playing {
        // Soft quiet breeze on the seed screen.
        return [0.16, 0.0, 0.08, 0.0, 0.0];
    }
    // Smooth day / dawn / night envelopes from hour (0..24).
    let day = smooth_band(hour, 5.5, 7.5, 17.5, 19.5);
    let dawn = smooth_band(hour, 4.8, 6.2, 8.5, 10.5);
    let afternoon = smooth_band(hour, 10.5, 12.5, 16.5, 18.5);
    let night = 1.0 - day;
    let warm = ((temp - 8.0) / 14.0).clamp(0.0, 1.0);
    let wet_rain = (rain_mm / 10.0).clamp(0.0, 1.0);

    let (mut wind, mut rain, mut birds, mut cicadas, mut night_bed) = match biome {
        Biome::Rainforest => (
            0.22 + if storm { 0.48 } else { 0.0 },
            wet_rain * 0.55,
            (0.28 + 0.35 * dawn) * day * (1.0 - wet_rain * 0.55),
            0.26 * afternoon * warm * (1.0 - wet_rain * 0.6),
            0.42 * night * warm,
        ),
        Biome::Woodland => (
            0.24 + if storm { 0.50 } else { 0.0 },
            wet_rain * 0.52,
            (0.26 + 0.36 * dawn) * day * warm * (1.0 - wet_rain * 0.6),
            0.16 * afternoon * warm * (1.0 - wet_rain * 0.7),
            0.34 * night * warm,
        ),
        Biome::Desert => (
            0.30 + if storm { 0.45 } else { 0.0 },
            wet_rain * 0.45,
            0.14 * dawn * (1.0 - wet_rain * 0.5),
            0.32 * afternoon * warm,
            0.28 * night * warm,
        ),
        Biome::Wetland => (
            0.22 + if storm { 0.45 } else { 0.0 },
            wet_rain * 0.55,
            (0.24 + 0.30 * dawn) * day * warm * (1.0 - wet_rain * 0.5),
            0.12 * afternoon * warm,
            0.46 * night * warm,
        ),
        Biome::Alpine => (
            0.42 + if storm { 0.48 } else { 0.0 },
            wet_rain * 0.42,
            0.14 * dawn * warm * (1.0 - wet_rain * 0.6),
            0.0,
            0.10 * night * warm,
        ),
    };

    // Below ground: muffle surface birds/cicadas/rain into a calm earthen hush.
    if layer == Layer::Below {
        wind *= 0.45;
        rain *= 0.22;
        birds *= 0.12;
        cicadas *= 0.10;
        night_bed *= 0.18;
    }

    [wind, rain, birds, cicadas, night_bed]
}

fn update_soundscape(
    time: Res<Time<Real>>,
    phase: Res<Phase>,
    layer: Res<Layer>,
    clock: Res<Clock>,
    sim: Res<Sim>,
    sound: Res<SoundSettings>,
    mut q: Query<(&BedKind, &mut BedVol, &mut AudioSink)>,
) {
    let w = &sim.0;
    let storm = super::ambience::storm_now(&sim) > 0.0;
    let targets = target_mix(*phase, *layer, clock.hour(), w.biome(), w.climate.temp, w.climate.rain, storm);
    let master = sound.gain();
    let alpha = (time.delta_secs() * 2.2).clamp(0.0, 1.0);

    for (kind, mut cur, mut sink) in &mut q {
        let idx = match kind {
            BedKind::Wind => 0,
            BedKind::Rain => 1,
            BedKind::Birds => 2,
            BedKind::Cicadas => 3,
            BedKind::Night => 4,
        };
        let want = targets[idx] * master;
        cur.0 += (want - cur.0) * alpha;
        sink.set_volume(Volume::Linear(cur.0.clamp(0.0, 1.0)));
    }
}

/// Smooth trapezoidal envelope (0 -> 1 on `a..b`, 1 on `b..c`, 1 -> 0 on `c..d`).
fn smooth_band(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    let up = ((x - a) / (b - a).max(1e-4)).clamp(0.0, 1.0);
    let dn = ((d - x) / (d - c).max(1e-4)).clamp(0.0, 1.0);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    s(up) * s(dn)
}

/// Deterministic fast PRNG in -1..1 for clean procedural noise synthesis.
struct Rng(u64);
impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let bits = (self.0 >> 40) as u32;
        (bits as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
    }
    fn next_01(&mut self) -> f32 {
        self.next_f32() * 0.5 + 0.5
    }
}

/// Cosine-crossfade the tail overlap into the start so any synthesized loop wraps seamlessly.
fn make_seamless(mut raw: Vec<f32>, loop_len: usize) -> Vec<f32> {
    let fade = raw.len().saturating_sub(loop_len).min(loop_len / 4);
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        let w = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
        raw[i] = raw[i] * w + raw[loop_len + i] * (1.0 - w);
    }
    raw.truncate(loop_len);
    raw
}

/// Warm breeze & canopy rustle (pink noise low-passed at ~380 Hz with gentle slow swells).
fn gen_wind(secs: f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let fade = (0.45 * SAMPLE_RATE as f32) as usize;
    let total = n + fade;
    let mut rng = Rng(0x51A0_1001);
    let (mut b0, mut b1, mut b2) = (0.0f32, 0.0, 0.0);
    let (mut lp1, mut lp2) = (0.0f32, 0.0);
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let w = rng.next_f32();
        b0 = 0.997 * b0 + w * 0.029;
        b1 = 0.985 * b1 + w * 0.032;
        b2 = 0.950 * b2 + w * 0.048;
        let pink = b0 + b1 + b2 + w * 0.018;
        lp1 += 0.095 * (pink - lp1);
        lp2 += 0.085 * (lp1 - lp2);
        let swell = 0.65 + 0.25 * (t / secs * TAU).sin() + 0.10 * (t / secs * TAU * 2.0 + 1.1).sin();
        out.push((lp2 * 2.4 * swell).clamp(-0.85, 0.85));
    }
    make_seamless(out, n)
}

/// Soft rain bed + gentle droplet taps.
fn gen_rain(secs: f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let fade = (0.35 * SAMPLE_RATE as f32) as usize;
    let total = n + fade;
    let mut rng = Rng(0x51A0_2002);
    let (mut lp, mut hp_prev) = (0.0f32, 0.0);
    let mut out = vec![0.0f32; total];
    for s in &mut out {
        let w = rng.next_f32();
        lp += 0.28 * (w - lp);
        let hp = lp - hp_prev * 0.86;
        hp_prev = lp;
        *s = hp * 0.24;
    }
    // Scatter soft raindrop pings.
    let drops = (secs * 28.0) as usize;
    for _ in 0..drops {
        let start = (rng.next_01() * (total.saturating_sub(600)) as f32) as usize;
        let freq = 650.0 + rng.next_01() * 1100.0;
        let amp = 0.03 + rng.next_01() * 0.045;
        for k in 0..550 {
            let dt = k as f32 / SAMPLE_RATE as f32;
            let env = (dt * 120.0).min(1.0) * (-dt * 190.0).exp();
            out[start + k] += (dt * freq * TAU).sin() * env * amp;
        }
    }
    for s in &mut out {
        *s = s.clamp(-0.85, 0.85);
    }
    make_seamless(out, n)
}

/// Distant melodic birdsong phrases spaced naturally across a 14-second loop.
fn gen_birds(secs: f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    // 6 gentle distant bird phrases: (start_sec, base_hz, glide_hz, dur_sec, notes)
    let calls: [(f32, f32, f32, f32, usize); 6] = [
        (0.9, 2150.0, 420.0, 0.14, 2),
        (3.1, 2680.0, -360.0, 0.12, 3),
        (5.8, 1920.0, 520.0, 0.16, 2),
        (8.4, 2940.0, -280.0, 0.11, 2),
        (10.6, 2320.0, 340.0, 0.13, 3),
        (12.5, 2500.0, -410.0, 0.15, 2),
    ];
    for &(t0, base_f, glide, dur, notes) in &calls {
        for note in 0..notes {
            let ns = t0 + note as f32 * (dur + 0.09);
            let start = (ns * SAMPLE_RATE as f32) as usize;
            let len = (dur * SAMPLE_RATE as f32) as usize;
            let f_shift = 1.0 + note as f32 * 0.07;
            let mut phase = 0.0f32;
            for k in 0..len {
                if start + k >= n {
                    break;
                }
                let u = k as f32 / len as f32;
                let env = (u * std::f32::consts::PI).sin().powf(1.4);
                let f = (base_f + glide * u + (u * TAU * 2.5).sin() * 45.0) * f_shift;
                phase += f * TAU / SAMPLE_RATE as f32;
                let s = (phase.sin() * 0.85 + (phase * 2.0).sin() * 0.15) * env * 0.11;
                out[start + k] += s;
            }
        }
    }
    out
}

/// Warm afternoon cicada shimmer (gentle FM insect chorus).
fn gen_cicadas(secs: f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x51A0_4004);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let swell = 0.55 + 0.45 * (t / secs * TAU * 2.0).sin();
        let buzz = 0.65 + 0.35 * (t * 19.0 * TAU).sin();
        let fm = (t * 380.0 * TAU).sin() * 1.4;
        let c1 = (t * 4120.0 * TAU + fm).sin();
        let c2 = (t * 4680.0 * TAU - fm * 0.7).sin();
        let grit = rng.next_f32() * 0.12;
        out.push(((c1 * 0.5 + c2 * 0.4 + grit) * swell * buzz * 0.075).clamp(-0.7, 0.7));
    }
    out
}

/// Cozy dusk/night crickets + soft distant tree frogs.
fn gen_night(secs: f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    // Rhythmic cricket chirps every ~1.25 s.
    let chirps = (secs / 1.25) as usize;
    for c in 0..chirps {
        let t0 = c as f32 * 1.25 + 0.15;
        let start = (t0 * SAMPLE_RATE as f32) as usize;
        let len = (0.48 * SAMPLE_RATE as f32) as usize;
        let freq = if c % 2 == 0 { 3450.0 } else { 3620.0 };
        for k in 0..len {
            if start + k >= n {
                break;
            }
            let dt = k as f32 / SAMPLE_RATE as f32;
            let u = k as f32 / len as f32;
            let env = (u * std::f32::consts::PI).sin();
            let pulse = (0.5 + 0.5 * (dt * 24.0 * TAU).sin()).powf(2.0);
            out[start + k] += (dt * freq * TAU).sin() * env * pulse * 0.085;
        }
    }
    // Two soft distant tree-frog chirps across the 10-second loop.
    for &t0 in &[2.7f32, 7.3] {
        let start = (t0 * SAMPLE_RATE as f32) as usize;
        let len = (0.19 * SAMPLE_RATE as f32) as usize;
        let mut phase = 0.0f32;
        for k in 0..len {
            if start + k >= n {
                break;
            }
            let u = k as f32 / len as f32;
            let env = (u * std::f32::consts::PI).sin().powf(1.2);
            let f = 520.0 + 290.0 * u;
            phase += f * TAU / SAMPLE_RATE as f32;
            out[start + k] += (phase.sin() * 0.8 + (phase * 2.0).sin() * 0.2) * env * 0.095;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_beds_decode_cleanly_and_stay_bounded() {
        for (name, pcm) in [
            ("wind", gen_wind(1.0)),
            ("rain", gen_rain(1.0)),
            ("birds", gen_birds(2.0)),
            ("cicadas", gen_cicadas(1.0)),
            ("night", gen_night(2.0)),
        ] {
            assert!(!pcm.is_empty(), "{name} empty");
            let len = pcm.len();
            let bed = PcmBed { samples: Arc::from(pcm), sample_rate: SAMPLE_RATE };
            let mut dec = bed.decoder();
            assert_eq!(dec.channels().get(), 1, "{name} mono");
            assert_eq!(dec.sample_rate().get(), SAMPLE_RATE, "{name} sample rate");
            let mut count = 0usize;
            for s in &mut dec {
                assert!(s.is_finite() && s.abs() <= 1.0, "{name} sample out of bounds: {s}");
                count += 1;
            }
            assert_eq!(count, len, "{name} decoded length");
        }
    }

    #[test]
    fn soundscape_mix_responds_to_day_night_rain_and_below() {
        let day_dry = target_mix(Phase::Playing, Layer::Above, 7.0, Biome::Rainforest, 26.0, 0.0, false);
        let night_dry = target_mix(Phase::Playing, Layer::Above, 22.0, Biome::Rainforest, 24.0, 0.0, false);
        let rainy = target_mix(Phase::Playing, Layer::Above, 12.0, Biome::Rainforest, 25.0, 12.0, true);
        let below = target_mix(Phase::Playing, Layer::Below, 7.0, Biome::Rainforest, 26.0, 0.0, false);
        assert!(day_dry[2] > night_dry[2], "birds louder in morning than night");
        assert!(night_dry[4] > day_dry[4], "crickets/frogs louder at night than morning");
        assert!(rainy[1] > day_dry[1] && rainy[0] > day_dry[0], "rain and wind swell in storms");
        assert!(below[2] < day_dry[2] && below[0] < day_dry[0], "Below muffles surface ambience");
    }
}
