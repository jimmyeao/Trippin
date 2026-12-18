//! Show-state feed for an external render engine (the Unity stage in
//! `unity/`): one small JSON datagram per rendered frame to
//! 127.0.0.1:<port>. It carries the same audio vocabulary the WGSL scenes
//! get (see `shaders/common.wgsl`), the beat/bar position, the palette as 8
//! colours, and a scene-cut flag, so the engine can move with the music the
//! way native scenes do. Fire-and-forget: nothing listening costs nothing.

use std::net::{SocketAddr, UdpSocket};

use serde_json::json;

use crate::render::Uniforms;
use crate::showparams::Tweak;

pub struct Link {
    sock: UdpSocket,
    addr: SocketAddr,
    palette_name: String,
    palette: Vec<[f32; 3]>,
    last_scene: String,
    /// Speed control: the travel clocks the engine gets are integrated
    /// here at `speed` x Trippin's, so moving the slider never jumps them.
    clocks: SpeedClocks,
    /// The words a show may spell (unity_neon_wall): the track playing now
    /// ("Artist - Title"), else the DJ name, else TRIPPIN; set by main.rs.
    pub text: String,
    /// The timeline's words for the engine's neon text layer (engine v24,
    /// `NeonTextLayer`): up to 3 lines split by '\n', empty for none; and
    /// where they sit (-1 top, 0 middle, 1 bottom).
    pub words: String,
    pub words_pos: f32,
}

impl Link {
    pub fn new(port: u16) -> anyhow::Result<Self> {
        let sock = UdpSocket::bind("127.0.0.1:0")?;
        sock.set_nonblocking(true)?;
        Ok(Self {
            sock,
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            palette_name: String::new(),
            palette: Vec::new(),
            last_scene: String::new(),
            clocks: SpeedClocks::default(),
            text: String::new(),
            words: String::new(),
            words_pos: 0.0,
        })
    }

    pub fn send(&mut self, u: &Uniforms, scene: &str, palette: &str, drums: bool, tweak: &Tweak) {
        if palette != self.palette_name {
            self.palette = palette_colours(palette);
            self.palette_name = palette.to_string();
        }
        let cut = scene != self.last_scene;
        if cut {
            self.last_scene = scene.to_string();
        }
        let u = self.clocks.apply(u, tweak.speed);
        let mut msg = frame_json(&u, scene, &self.palette, cut, drums, tweak, &self.text);
        msg["words"] = json!(self.words);
        msg["wordsPos"] = json!(self.words_pos);
        let _ = self.sock.send_to(msg.to_string().as_bytes(), self.addr);
    }

}

/// The per-show Speed control (`showparams.rs`), applied to a copy of the
/// frame: flow and the energy clocks advance at `speed` x (beat and bar
/// stay on the music), re-integrated so a slider move never jumps them.
/// Used by the Unity link and by native 3D shows.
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

/// The palette as the 8 colours the engine gets (evenly spaced along the LUT).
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

/// One frame of the feed as JSON (the datagram body, and one line of a
/// `--dump-feed` file that the engine replays with `-replayFeed`).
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
        // Older engines ignore it.
        "wave": u.waveform.iter().flatten().collect::<Vec<_>>(),
        // Flat r,g,b x 8 — Unity's JsonUtility can't read nested arrays.
        "palette": palette.iter().flatten().collect::<Vec<_>>(),
        "scene": scene, "cut": cut, "drums": drums,
        // The on-air show's own controls ([TrippinParam] fields), in the
        // order of the engine's manifest. Older engines ignore it.
        "knobs": tweak.knobs,
        // Speed and Reactivity for the show on air (showparams.rs); the
        // engine runs its camera at `speed` and shapes its levels by `react`.
        "speed": tweak.speed, "react": tweak.react,
        // Words a show may spell (the now-playing line or the DJ name).
        // Older engines ignore it.
        "text": text,
    })
}
