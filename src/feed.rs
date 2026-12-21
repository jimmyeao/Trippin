//! Native motion clocks, palette sampling and offline JSONL feed export.

use serde_json::json;

use crate::render::Uniforms;
use crate::showparams::Tweak;

/// The per-show Speed control (`showparams.rs`), applied to a copy of the
/// frame: flow and the energy clocks advance at `speed` x (beat and bar
/// stay on the music), re-integrated so a slider move never jumps them.
#[derive(Default)]
pub struct SpeedClocks {
    clocks_in: Option<[f32; 5]>,
    clocks_out: [f32; 5],
}

impl SpeedClocks {
    pub fn apply(&mut self, u: &Uniforms, speed: f32) -> Uniforms {
        let mut o = *u;
        let now = [u.flow, u.clock4[0], u.clock4[1], u.clock4[2], u.clock4[3]];
        let Some(last) = self.clocks_in.replace(now) else {
            // First frame: start where Trippin's clocks are.
            self.clocks_out = now;
            return o;
        };
        for i in 0..5 {
            // The clocks wrap at 4096 (render loop): unwrap the step.
            let mut d = now[i] - last[i];
            if d < -2048.0 {
                d += 4096.0;
            }
            let d = if (0.0..64.0).contains(&d) { d * speed } else { 0.0 };
            self.clocks_out[i] = (self.clocks_out[i] + d) % 4096.0;
        }
        o.flow = self.clocks_out[0];
        o.clock4.copy_from_slice(&self.clocks_out[1..]);
        o
    }
}

/// Eight palette colours (evenly spaced along the LUT).
pub fn palette_colours(name: &str) -> Vec<[f32; 3]> {
    let lut = crate::palettes::lut(name);
    let n = crate::palettes::LUT_SIZE;
    (0..8)
        .map(|i| {
            let p = &lut[(i * (n - 1) / 7) * 4..];
            [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]
        })
        .collect()
}

/// One frame of a `--dump-feed` file.
pub fn frame_json(
    u: &Uniforms,
    scene: &str,
    palette: &[[f32; 3]],
    cut: bool,
    drums: bool,
    tweak: &Tweak,
    text: &str,
) -> serde_json::Value {
    json!({
        "time": u.time, "dt": u.dt,
        "bpm": u.bpm, "beat": u.beat, "beat_phase": u.beat_phase, "bar_phase": u.bar_phase,
        "bass": u.bass, "mid": u.mid, "high": u.high, "energy": u.energy,
        "onset": u.onset, "kick": u.kick, "build": u.build,
        "intensity": u.intensity, "calm": u.calm, "flow": u.flow,
        "hue": u.hue, "flash": u.flash, "master": u.master,
        "lvl4": u.lvl4, "hits4": u.hits4, "pres4": u.pres4, "clock4": u.clock4,
        "spectrum": u.spectrum.to_vec(),
        // The triggered waveform (64 samples, -1..1; no show draws it yet).
        "wave": u.waveform.iter().flatten().collect::<Vec<_>>(),
        // Flat r,g,b x 8 — keep the file format stable.
        "palette": palette.iter().flatten().collect::<Vec<_>>(),
        "scene": scene, "cut": cut, "drums": drums,
        "knobs": tweak.knobs,
        "speed": tweak.speed, "react": tweak.react,
        // Words a show may spell (the now-playing line or the DJ name).
        "text": text,
    })
}
