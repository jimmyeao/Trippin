//! User settings: key bindings, modes, scene and dancer preferences. Saved as
//! `trippin.json` in the working directory and edited from the control panel.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winit::keyboard::Key;

/// Everything a hotkey can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    NextScene,
    PrevScene,
    ModeAuto,
    ModeStatic,
    ModeManual,
    ToggleRandom,
    ToggleDancer,
    NextClip,
    NextStyle,
    CycleCanon,
    Blackout,
    Strobe,
    Fullscreen,
    MarkDownbeat,
    LatencyDown,
    LatencyUp,
    CycleFx,
    ReloadShaders,
    TogglePanel,
    ToggleEditor,
    LeaveFullscreen,
    TimelinePlay,
    TimelineRecord,
    ShowNowPlaying,
    SaveClip,
    RecordSet,
    MarkPhrase,
    ToggleLogo,
    ToggleName,
    ToggleTicker,
    /// Recall the Look on slot 1..=8 (unbound by default; see `looks.rs`).
    Look1,
    Look2,
    Look3,
    Look4,
    Look5,
    Look6,
    Look7,
    Look8,
    /// Step through the Styles: off, then each one in turn (unbound by default).
    NextTheme,
    /// Burst the dancer into particles; she re-forms over two bars.
    Disintegrate,
    /// Echo trails: auto -> on -> off.
    CycleEcho,
    /// Echo on only while the key or pad is held.
    HoldEcho,
    /// The dancer (and logo) burst out while held; re-form on release.
    HoldBurst,
    /// The camera layer off, or back on as it was (`camera_layer_last`).
    ToggleCamera,
    Pad1,
    Pad2,
    Pad3,
    Pad4,
    Pad5,
    Pad6,
    Pad7,
    Pad8,
    TakeNow,
    TakeBar,
    TakePhrase,
    CancelTake,
    FreezeBeat,
    ChopBar,
    SlowBar,
}

impl Action {
    pub const ALL: [Action; 59] = [
        Action::NextScene,
        Action::PrevScene,
        Action::ModeAuto,
        Action::ModeStatic,
        Action::ModeManual,
        Action::ToggleRandom,
        Action::ToggleDancer,
        Action::NextClip,
        Action::NextStyle,
        Action::CycleCanon,
        Action::Blackout,
        Action::Strobe,
        Action::Fullscreen,
        Action::MarkDownbeat,
        Action::LatencyDown,
        Action::LatencyUp,
        Action::CycleFx,
        Action::ReloadShaders,
        Action::TogglePanel,
        Action::ToggleEditor,
        Action::LeaveFullscreen,
        Action::TimelinePlay,
        Action::TimelineRecord,
        Action::ShowNowPlaying,
        Action::SaveClip,
        Action::RecordSet,
        Action::MarkPhrase,
        Action::ToggleLogo,
        Action::ToggleName,
        Action::ToggleTicker,
        Action::Look1,
        Action::Look2,
        Action::Look3,
        Action::Look4,
        Action::Look5,
        Action::Look6,
        Action::Look7,
        Action::Look8,
        Action::NextTheme,
        Action::Disintegrate,
        Action::CycleEcho,
        Action::HoldEcho,
        Action::HoldBurst,
        Action::ToggleCamera,
        Action::Pad1,
        Action::Pad2,
        Action::Pad3,
        Action::Pad4,
        Action::Pad5,
        Action::Pad6,
        Action::Pad7,
        Action::Pad8,
        Action::TakeNow,
        Action::TakeBar,
        Action::TakePhrase,
        Action::CancelTake,
        Action::FreezeBeat,
        Action::ChopBar,
        Action::SlowBar,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::NextScene => "Next scene",
            Action::PrevScene => "Previous scene",
            Action::ModeAuto => "Mode: auto (cuts on phrases and drops)",
            Action::ModeStatic => "Mode: static (hold the current scene)",
            Action::ModeManual => "Mode: manual (nothing changes by itself)",
            Action::ToggleRandom => "Random / sequential scene order",
            Action::ToggleDancer => "Dancer on / off",
            Action::NextClip => "Next dancer routine",
            Action::NextStyle => "Next dancer look",
            Action::CycleCanon => "Canon: auto / on / off",
            Action::Blackout => "Blackout (fade to black)",
            Action::Strobe => "Strobe on / off (flashes on the drum hits)",
            Action::Fullscreen => "Fullscreen on / off",
            Action::MarkDownbeat => "Mark this beat as the downbeat",
            Action::LatencyDown => "Latency -5 ms (visuals later)",
            Action::LatencyUp => "Latency +5 ms (visuals earlier)",
            Action::CycleFx => "Effect: off / mirror / kaleido",
            Action::ReloadShaders => "Reload shaders",
            Action::TogglePanel => "Show / hide this control panel",
            Action::ToggleEditor => "Show the timeline editor",
            Action::LeaveFullscreen => "Leave fullscreen",
            Action::TimelinePlay => "Timeline play / pause",
            Action::TimelineRecord => "Timeline record on / off",
            Action::ShowNowPlaying => "Show the now-playing card again",
            Action::SaveClip => "Save a clip (the last N seconds)",
            Action::RecordSet => "Record the whole set: start / stop",
            Action::MarkPhrase => "Mark phrase start (this beat = bar 1)",
            Action::ToggleLogo => "Logo on / off",
            Action::ToggleName => "DJ name on / off",
            Action::ToggleTicker => "Scrolling ticker on / off",
            Action::Look1 => "Look 1 (the saved Look on slot 1)",
            Action::Look2 => "Look 2 (the saved Look on slot 2)",
            Action::Look3 => "Look 3 (the saved Look on slot 3)",
            Action::Look4 => "Look 4 (the saved Look on slot 4)",
            Action::Look5 => "Look 5 (the saved Look on slot 5)",
            Action::Look6 => "Look 6 (the saved Look on slot 6)",
            Action::Look7 => "Look 7 (the saved Look on slot 7)",
            Action::Look8 => "Look 8 (the saved Look on slot 8)",
            Action::NextTheme => "Next Style (off, Dance, House, Pop...)",
            Action::Disintegrate => "Dancer bursts into particles (and re-forms)",
            Action::CycleEcho => "Echo trails: auto / on / off",
            Action::HoldEcho => "Echo trails while held",
            Action::HoldBurst => "Dancer bursts while held, re-forms on release",
            Action::Pad1 => "Live pad 1 (current bank)",
            Action::Pad2 => "Live pad 2 (current bank)",
            Action::Pad3 => "Live pad 3 (current bank)",
            Action::Pad4 => "Live pad 4 (current bank)",
            Action::Pad5 => "Live pad 5 (current bank)",
            Action::Pad6 => "Live pad 6 (current bank)",
            Action::Pad7 => "Live pad 7 (current bank)",
            Action::Pad8 => "Live pad 8 (current bank)",
            Action::TakeNow => "Take preview now",
            Action::TakeBar => "Take preview on next bar",
            Action::TakePhrase => "Take preview on next phrase",
            Action::CancelTake => "Cancel take or clear preview",
            Action::FreezeBeat => "Freeze one beat",
            Action::ChopBar => "Chop for four beats",
            Action::SlowBar => "Slow motion for four beats",
            Action::ToggleCamera => "Camera layer on / off",
        }
    }

    /// A hold action: on while its key or pad is down, off on release.
    pub fn is_hold(self) -> bool {
        matches!(self, Action::HoldEcho | Action::HoldBurst) || crate::desk::buttons().contains(&self)
    }

    /// The Look slot (1..=8) this action recalls, if it is one of `Look1..8`.
    pub fn look_slot(self) -> Option<u8> {
        Some(match self {
            Action::Look1 => 1,
            Action::Look2 => 2,
            Action::Look3 => 3,
            Action::Look4 => 4,
            Action::Look5 => 5,
            Action::Look6 => 6,
            Action::Look7 => 7,
            Action::Look8 => 8,
            _ => return None,
        })
    }

    pub fn default_key(self) -> &'static str {
        match self {
            Action::NextScene => "ArrowRight",
            Action::PrevScene => "ArrowLeft",
            Action::ModeAuto => "A",
            Action::ModeStatic => "H",
            Action::ModeManual => "M",
            Action::ToggleRandom => "R",
            Action::ToggleDancer => "D",
            Action::NextClip => "C",
            Action::NextStyle => "S",
            Action::CycleCanon => "V",
            Action::Blackout => "B",
            Action::Strobe => "Z",
            Action::Fullscreen => "F",
            Action::MarkDownbeat => "Space",
            Action::LatencyDown => "[",
            Action::LatencyUp => "]",
            Action::CycleFx => "X",
            Action::ReloadShaders => "F5",
            Action::TogglePanel => "F1",
            // No F-keys on Touch Bar Macs — F2 is a brightness key there.
            Action::ToggleEditor => {
                if cfg!(target_os = "macos") {
                    "E"
                } else {
                    "F2"
                }
            }
            Action::LeaveFullscreen => "Escape",
            Action::TimelinePlay => "T",
            Action::TimelineRecord => "G",
            Action::ShowNowPlaying => "N",
            Action::SaveClip => "K",
            Action::RecordSet => "J",
            Action::MarkPhrase => "O",
            Action::ToggleLogo => "L",
            Action::ToggleName => "Y",
            Action::ToggleTicker => "W",
            Action::Disintegrate => "P",
            Action::CycleEcho => "E",
            Action::ToggleCamera => "Q",
            // Unbound: hold effects are for pads; bind a key on the Keys page.
            Action::HoldEcho | Action::HoldBurst => "",
            // Unbound: sixteen default keys would collide with the rest.
            Action::Look1
            | Action::Look2
            | Action::Look3
            | Action::Look4
            | Action::Look5
            | Action::Look6
            | Action::Look7
            | Action::Look8
            | Action::Pad1
            | Action::Pad2
            | Action::Pad3
            | Action::Pad4
            | Action::Pad5
            | Action::Pad6
            | Action::Pad7
            | Action::Pad8
            | Action::TakeNow
            | Action::TakeBar
            | Action::TakePhrase
            | Action::CancelTake
            | Action::FreezeBeat
            | Action::ChopBar
            | Action::SlowBar
            | Action::NextTheme => "",
        }
    }
}

/// How much the auto-pilot is allowed to change on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Cut scenes every phrase and on drops; the dancer follows the track.
    Auto,
    /// Hold the current scene; the dancer still changes with the phrases.
    Static,
    /// Nothing changes unless you do it.
    Manual,
}

/// Whether the seasonal scenes (Halloween, Christmas, fireworks) rotate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seasonal {
    /// Only in season (see `SEASONS`).
    Auto,
    Always,
    Off,
}

/// Seasonal scenes and when they're in season: (month, day) ranges, inclusive.
pub const SEASONS: [(&str, &[((u32, u32), (u32, u32))]); 6] = [
    ("halloween", &[((10, 1), (11, 2))]),
    ("christmas", &[((12, 1), (12, 27))]),
    ("xmas_icons", &[((12, 1), (12, 27))]),
    ("xmas_snowflakes", &[((12, 1), (12, 27))]),
    ("drone_xmas", &[((12, 1), (12, 27))]),
    // Bonfire Night and New Year.
    (
        "fireworks",
        &[((11, 1), (11, 8)), ((12, 28), (12, 31)), ((1, 1), (1, 2))],
    ),
];

/// None if `scene` isn't seasonal, otherwise whether it's in season on (month, day).
pub fn in_season(scene: &str, date: (u32, u32)) -> Option<bool> {
    let (_, ranges) = SEASONS.iter().find(|(name, _)| *name == scene)?;
    Some(ranges.iter().any(|(from, to)| *from <= date && date <= *to))
}

/// Today's (month, day) in UTC, from the system clock.
pub fn today() -> (u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    month_day(secs)
}

/// (month, day) of a Unix timestamp, via Howard Hinnant's days-to-civil algorithm.
fn month_day(secs: i64) -> (u32, u32) {
    let z = secs.div_euclid(86_400) + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (month, day)
}

/// Whole-frame post effect: mirrors and kaleidoscope. Applied in
/// `present.wgsl` from `u.fx`, so it transforms the scene and dancer alike.
/// `#[serde(other)]` keeps a stale value (e.g. a removed mode) from
/// invalidating the whole settings file.
/// The webcam composited into every scene (`Uniforms::cam4.x`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CamLayer {
    /// The camera shows through the scene's dark parts.
    Behind,
    /// The camera over the scene, cut out by `CamKey`.
    Front,
    #[serde(other)]
    #[default]
    Off,
}

impl CamLayer {
    pub fn index(self) -> f32 {
        match self {
            CamLayer::Off => 0.0,
            CamLayer::Behind => 1.0,
            CamLayer::Front => 2.0,
        }
    }
}

/// How the camera layer is cut out (`Uniforms::cam4.z`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CamKey {
    /// No key: the whole frame.
    None,
    /// The person, found by the segmentation model (segment.rs): no screen
    /// needed.
    Person,
    Blue,
    /// Dark background (a luma key).
    Dark,
    /// Green screen.
    #[serde(other)]
    #[default]
    Green,
}

impl CamKey {
    pub const ALL: [CamKey; 5] = [CamKey::Person, CamKey::Green, CamKey::Blue, CamKey::Dark, CamKey::None];
    pub fn index(self) -> f32 {
        match self {
            CamKey::None => 0.0,
            CamKey::Green => 1.0,
            CamKey::Blue => 2.0,
            CamKey::Dark => 3.0,
            CamKey::Person => 4.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            CamKey::None => "No key (whole frame)",
            CamKey::Green => "Green screen",
            CamKey::Blue => "Blue screen",
            CamKey::Dark => "Dark background",
            CamKey::Person => "Person (AI cut-out)",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fx {
    MirrorX,
    MirrorY,
    Quad,
    Kaleido6,
    Kaleido8,
    // Lens effects (present.wgsl `fx_uv`): appended, since the index is
    // what the shader sees and saved Looks/timelines hold the names.
    GlassRibs,
    GlassFan,
    FlyEye,
    Anamorphic,
    Melt,
    Pixels,
    Tiles,
    Twist,
    /// Last so `#[serde(other)]` lands here: a removed mode in a stale
    /// trippin.json (e.g. "Invert") falls back to Off instead of being
    /// rejected with the whole settings file.
    #[serde(other)]
    #[default]
    Off,
}

impl Fx {
    /// Bends or breaks up the picture (everything but Off and the
    /// anamorphic streaks). Never over video footage (`video_*` scenes):
    /// the owner's rule.
    pub fn distorts(self) -> bool {
        !matches!(self, Fx::Off | Fx::Anamorphic)
    }

    pub const ALL: [Fx; 14] = [
        Fx::Off,
        Fx::MirrorX,
        Fx::MirrorY,
        Fx::Quad,
        Fx::Kaleido6,
        Fx::Kaleido8,
        Fx::GlassRibs,
        Fx::GlassFan,
        Fx::FlyEye,
        Fx::Anamorphic,
        Fx::Melt,
        Fx::Pixels,
        Fx::Tiles,
        Fx::Twist,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Fx::Off => "Off",
            Fx::MirrorX => "Mirror X",
            Fx::MirrorY => "Mirror Y",
            Fx::Quad => "Quad mirror",
            Fx::Kaleido6 => "Kaleido x6",
            Fx::Kaleido8 => "Kaleido x8",
            Fx::GlassRibs => "Glass ribs",
            Fx::GlassFan => "Glass fan",
            Fx::FlyEye => "Fly eye",
            Fx::Anamorphic => "Anamorphic",
            Fx::Melt => "Melt",
            Fx::Pixels => "Pixels",
            Fx::Tiles => "Tiles",
            Fx::Twist => "Twist",
        }
    }

    /// The number handed to the shader (`u.fx`).
    pub fn index(self) -> f32 {
        match self {
            Fx::Off => 0.0,
            Fx::MirrorX => 1.0,
            Fx::MirrorY => 2.0,
            Fx::Quad => 3.0,
            Fx::Kaleido6 => 4.0,
            Fx::Kaleido8 => 5.0,
            Fx::GlassRibs => 6.0,
            Fx::GlassFan => 7.0,
            Fx::FlyEye => 8.0,
            Fx::Anamorphic => 9.0,
            Fx::Melt => 10.0,
            Fx::Pixels => 11.0,
            Fx::Tiles => 12.0,
            Fx::Twist => 13.0,
        }
    }

    /// A name as the AI show builder writes it (snake case, with the
    /// aliases models use); None for anything unknown.
    pub fn from_name(name: &str) -> Option<Fx> {
        Some(match name.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "off" | "none" => Fx::Off,
            "mirror_x" | "mirrorx" => Fx::MirrorX,
            "mirror_y" | "mirrory" => Fx::MirrorY,
            "quad" | "quad_mirror" => Fx::Quad,
            "kaleido6" | "kaleido_6" | "kaleidoscope6" => Fx::Kaleido6,
            "kaleido8" | "kaleido_8" | "kaleidoscope8" | "kaleido" | "kaleidoscope" => Fx::Kaleido8,
            "glass_ribs" | "glassribs" | "ribs" | "fluted_glass" => Fx::GlassRibs,
            "glass_fan" | "glassfan" | "fan" => Fx::GlassFan,
            "fly_eye" | "flyeye" | "honeycomb" => Fx::FlyEye,
            "anamorphic" | "flare" | "lens_flare" => Fx::Anamorphic,
            "melt" | "drip" => Fx::Melt,
            "pixels" | "pixelate" | "pixel" => Fx::Pixels,
            "tiles" | "tile" => Fx::Tiles,
            "twist" | "swirl" => Fx::Twist,
            _ => return None,
        })
    }

    pub fn next(self) -> Fx {
        let i = Fx::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Fx::ALL[(i + 1) % Fx::ALL.len()]
    }

    /// Left out of Auto by default (`Settings::fx_auto_skip`): MirrorY (an
    /// upside-down dancer mid-set reads as a glitch), Pixels and Tiles (they
    /// shrink or chop up the dancer and the whole picture: a deliberate
    /// look, not a cut's surprise). All stay selectable by hand.
    pub const AUTO_SKIP: [Fx; 3] = [Fx::MirrorY, Fx::Pixels, Fx::Tiles];

    fn family(self) -> u8 {
        match self {
            Fx::MirrorX | Fx::MirrorY | Fx::Quad | Fx::Kaleido6 | Fx::Kaleido8 => 1,
            Fx::GlassRibs | Fx::GlassFan | Fx::FlyEye => 2,
            Fx::Pixels | Fx::Tiles => 3,
            Fx::Melt | Fx::Twist => 4,
            Fx::Anamorphic => 5,
            Fx::Off => 0,
        }
    }

    pub fn effective(self, clean: bool) -> Fx {
        if clean && self.distorts() { Fx::Off } else { self }
    }

    /// Relax family, then repetition, never compatibility or the skip list.
    pub fn random(r: f32, cur: Fx, skip: &[Fx], clean: bool) -> Fx {
        Self::pick(r, cur, skip, clean, None, false)
    }

    /// Live Auto leaves room for the base shot after two distortions or
    /// for a drop variation. Never re-enable something the DJ skipped.
    pub fn pick(r: f32, cur: Fx, skip: &[Fx], clean: bool, older: Option<Fx>, featured: bool) -> Fx {
        let mut pool: Vec<_> = Fx::ALL.into_iter()
            .filter(|f| !skip.contains(f) && f.effective(clean) == *f).collect();
        let rest = featured || (cur.distorts() && older.is_some_and(Fx::distorts));
        if rest && pool.iter().any(|f| !f.distorts()) {
            pool.retain(|f| !f.distorts());
        }
        if pool.len() > 1 {
            pool.retain(|&f| f != cur);
        }
        if pool.iter().any(|f| f.family() != cur.family()) {
            pool.retain(|f| f.family() != cur.family());
        }
        // Avoid A-B-A sequences even between different named mirrors.
        if let Some(old) = older.filter(|f| f.distorts())
            && pool.iter().any(|f| f.family() != old.family()) {
            pool.retain(|f| f.family() != old.family());
        }
        pool.get((r * pool.len() as f32) as usize).copied()
            .or_else(|| pool.last().copied()).unwrap_or(Fx::Off)
    }
}

/// The lens and film finish (lens.wgsl, present.wgsl): light the frame's own
/// highlights throw (glare, flare, rays), the lens's colour split, and a film
/// look. Each 0..1, 0 = off. Saved in Looks and eased by Look glides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finish {
    /// A star filter and glow off the lights.
    pub glare: f32,
    /// Lens ghosts and a halo mirrored through the centre.
    pub flare: f32,
    /// Light shafts streaming out of the lights.
    pub rays: f32,
    /// The spectrum fanned out toward the frame's edges.
    pub dispersion: f32,
    /// Film print: curve, grain, gate weave, halation.
    pub film: f32,
    /// Warm light leaks drifting in from the edges.
    pub leaks: f32,
    /// Digital glitch: slices torn sideways at the end of each two bars.
    pub glitch: f32,
}

impl Finish {
    /// Names for the remote / OSC (`finish_<name>`), in field order.
    pub const KEYS: [&'static str; 7] = ["glare", "flare", "rays", "dispersion", "film", "leaks", "glitch"];

    pub fn get(&self, k: usize) -> f32 {
        [self.glare, self.flare, self.rays, self.dispersion, self.film, self.leaks, self.glitch]
            .get(k)
            .copied()
            .unwrap_or(0.0)
    }

    pub fn set(&mut self, k: usize, v: f32) {
        let v = v.clamp(0.0, 1.0);
        match k {
            0 => self.glare = v,
            1 => self.flare = v,
            2 => self.rays = v,
            3 => self.dispersion = v,
            4 => self.film = v,
            5 => self.leaks = v,
            6 => self.glitch = v,
            _ => {}
        }
    }

    /// The renderer's uniforms (`Renderer::set_finish`): lens4, post4.
    pub fn uniforms(&self) -> ([f32; 4], [f32; 4]) {
        let c = |v: f32| v.clamp(0.0, 1.0);
        (
            [c(self.glare), c(self.flare), c(self.rays), c(self.dispersion)],
            [c(self.film), c(self.leaks), c(self.glitch), 0.0],
        )
    }

    /// Named finishes for the timeline library and the AI builder.
    pub const PRESETS: [(&'static str, Finish); 7] = [
        ("clean", Finish { glare: 0.0, flare: 0.0, rays: 0.0, dispersion: 0.0, film: 0.0, leaks: 0.0, glitch: 0.0 }),
        ("cinematic", Finish { glare: 0.25, flare: 0.3, rays: 0.0, dispersion: 0.15, film: 0.45, leaks: 0.0, glitch: 0.0 }),
        ("dreamy", Finish { glare: 0.45, flare: 0.2, rays: 0.25, dispersion: 0.2, film: 0.0, leaks: 0.35, glitch: 0.0 }),
        ("club lights", Finish { glare: 0.5, flare: 0.15, rays: 0.55, dispersion: 0.0, film: 0.0, leaks: 0.0, glitch: 0.0 }),
        ("old film", Finish { glare: 0.1, flare: 0.0, rays: 0.0, dispersion: 0.0, film: 0.85, leaks: 0.55, glitch: 0.0 }),
        ("glitch", Finish { glare: 0.0, flare: 0.0, rays: 0.0, dispersion: 0.55, film: 0.0, leaks: 0.0, glitch: 0.7 }),
        ("starburst", Finish { glare: 0.85, flare: 0.5, rays: 0.4, dispersion: 0.1, film: 0.0, leaks: 0.0, glitch: 0.0 }),
    ];

    pub fn preset(name: &str) -> Option<Finish> {
        Self::PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).map(|(_, f)| *f)
    }

    /// The preset this is, else its non-zero values ("glare 0.4, film 0.3").
    pub fn describe(&self) -> String {
        if let Some((n, _)) = Self::PRESETS.iter().find(|(_, f)| f == self) {
            return (*n).to_string();
        }
        let v: Vec<String> = (0..Self::KEYS.len())
            .filter(|&k| self.get(k) > 0.005)
            .map(|k| format!("{} {:.2}", Self::KEYS[k], self.get(k)))
            .collect();
        if v.is_empty() { "clean".into() } else { v.join(", ") }
    }

    /// Each value eased from `a` to `b` by `e` (0..1).
    pub fn lerp(a: &Finish, b: &Finish, e: f32) -> Finish {
        let mut o = Finish::default();
        for k in 0..Self::KEYS.len() {
            o.set(k, a.get(k) + (b.get(k) - a.get(k)) * e);
        }
        o
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tristate {
    Auto,
    On,
    Off,
}

/// One WLED strip the lights drive (lights.rs).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WledLight {
    pub name: String,
    /// IP or host name.
    pub host: String,
    pub leds: u32,
    pub on: bool,
    /// Send this far ahead of the beat, for network + LED latency.
    pub lead_ms: f32,
    /// Run the patterns from the other end.
    pub reverse: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip)]
    pub performance_lock: bool,
    pub desk: crate::desk::Desk,
    pub keys: BTreeMap<Action, String>,
    /// MIDI input port to listen on ("" = off). Note-on presses fire the
    /// action bound in `midi_notes`.
    pub midi_in: String,
    /// Action → MIDI note number, same shape as `keys`. Bound on the Keys
    /// page by learning: click "midi", then hit the pad.
    pub midi_notes: BTreeMap<Action, u8>,
    /// The MIDI page's mappings: notes, CCs and program changes to actions,
    /// scenes, effects, palettes, routines, Looks and sliders (midimap.rs).
    pub midi_map: Vec<crate::midimap::Binding>,
    pub mode: Mode,
    pub random_order: bool,
    pub auto_variations: bool,
    /// Explicit Random Auto timing by stable scene id. Empty follows Style pacing.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_bars: BTreeMap<String, u32>,
    pub auto_colour_moves: bool,
    /// Bars per scene in auto mode.
    pub phrase_bars: u32,
    /// Cut early when a drop lands.
    pub cut_on_drops: bool,
    pub disabled_scenes: Vec<String>,
    /// Starred scenes — the Perform "fav" chip filters to these.
    pub favourite_scenes: Vec<String>,
    /// The selected Style (`styles.json` id); `None` = off. Only the id is saved:
    /// the pool, palettes and pacing are an overlay on the per-frame settings.
    pub style: Option<String>,
    pub seasonal: Seasonal,
    pub dancer_enabled: bool,
    /// None = auto-pilot picks the look; Some(i) = always that look.
    pub dancer_style: Option<usize>,
    pub canon: Tristate,
    pub disabled_clips: Vec<String>,
    /// Dancer height as a fraction of the screen.
    pub dancer_size: f32,
    /// Ghost echoes of earlier frames trail the dancer's movement.
    pub dancer_trails: bool,
    /// On a drop (drums back after a breakdown) the dancer bursts into
    /// particles and re-forms (`dancer::Burst`). Not in Manual mode or
    /// during timeline shows.
    pub dancer_burst_drops: bool,
    /// The branding logo bursts into particles with the dancer.
    pub logo_burst: bool,
    /// Global colour palette — a WLED-style named gradient (see
    /// `palettes::PALETTES`) every scene's `palette()` samples.
    pub palette: String,
    /// Perform tab: false = scene library (1b), true = live pads view (1c).
    pub perform_pads: bool,
    /// Fixed post effect (ignored while `fx_auto` is on).
    pub fx: Fx,
    /// Pick a fresh post effect on every scene cut.
    pub fx_auto: bool,
    /// Live Auto only. Authored and manual effects keep their set strength.
    pub fx_timing: crate::fx_timing::Timing,
    /// Effects Auto never picks (ticked off under the FX card's Auto). A
    /// skip list, so effects added later join Auto by default.
    pub fx_auto_skip: Vec<Fx>,
    /// Post effect strength 0..1 — blends the transform in `present.wgsl`.
    pub fx_amt: f32,
    /// Auto lays a light accent scene (comets, orbiters...) over some
    /// scenes while the track drives (`accent.rs`).
    pub accent_auto: bool,
    /// Overlay file stems excluded from live Auto. Timeline cues are independent.
    pub accent_auto_skip: Vec<String>,
    /// How strongly the accent layer adds in, 0..1.
    pub accent_amt: f32,
    /// Accents in timeline shows too (the editor's "accents" toggle): one is
    /// rolled on each scene change of the show, as Auto rolls on its cuts.
    pub accent_shows: bool,
    /// Echo post effect (light trails of the whole frame, `echo.rs`): Auto
    /// runs it through breakdowns and on some cuts.
    pub echo: Tristate,
    /// Echo strength 0..1.
    pub echo_amt: f32,
    /// The lens and film finish (glare, flare, rays, dispersion, film,
    /// leaks, glitch): the FX page's "lens & film" card.
    pub finish: Finish,
    /// Scenes with their own lens & film finish (by scene id), used instead
    /// of `finish` while that scene is on air (`finish_for`).
    pub scene_finish: std::collections::BTreeMap<String, Finish>,
    /// Raymarched `// @heavy` scenes: Auto follows the detected GPU tier.
    pub heavy_scenes: Tristate,
    /// 2D (non-`@heavy`) scenes in rotation — off leaves only the 3D ones.
    pub flat_scenes: bool,
    /// Detect breakdowns (no drums) and switch the show into its calm mode.
    /// Off = always treat the music as beats.
    pub breakdown_mode: bool,
    /// AI show builder (BYOAI): provider + endpoint/model/key. Blank fields
    /// fall back to the provider's defaults; a blank key falls back to the
    /// provider's usual env var (see `ai::AiProvider::env_keys`).
    pub ai_provider: crate::ai::AiProvider,
    pub ai_endpoint: String,
    pub ai_model: String,
    pub ai_key: String,
    /// Let the model look each track up online (Anthropic web search)
    /// before planning — genre, mood, hook words.
    pub ai_web_search: bool,
    pub ai_choices: crate::ai::choices::Choices,
    /// Look song lyrics up on LRCLIB (lrclib.net) when the file's tags have
    /// none: artist, title, album and length are sent (lyrics.rs).
    pub lyrics_online: bool,
    /// Place lyrics where they're heard sung (whisper.rs): a development
    /// bridge to a Python helper (Demucs + Whisper) on this machine.
    pub lyrics_by_ear: bool,
    /// Look for a newer Trippin release at startup (`update.rs`).
    pub update_check: bool,
    /// The release the user said "not now" to: no banner until a newer one.
    pub update_skip: String,
    /// Lyrics on screen in live shows (no timeline): off, choruses, or
    /// every line (`livelyrics.rs`).
    pub live_lyrics: crate::livelyrics::LiveLyricsMode,
    /// Neural beat/downbeat tracking (Beat This!) for song grids — the
    /// model downloads on first use.
    pub beat_model: bool,
    /// Effects packs switched off (ids; packs.rs). Read at startup.
    pub disabled_packs: Vec<String>,
    /// Where effects packs install ("" = `<data dir>/packs`): they're big,
    /// so users may keep them on another drive. Changed through
    /// `packs::move_packs_bg`, which moves the installed ones.
    pub packs_dir: String,
    /// Native per-show controls (scene → control id → value;
    /// missing = default). See showparams.rs.
    pub show_params: std::collections::BTreeMap<String, std::collections::BTreeMap<String, f32>>,
    /// Lights follow the show (lights.rs): master switch, brightness
    /// 0..1, white flashes allowed (strobe cues and fills), and the strips.
    pub lights_on: bool,
    pub light_level: f32,
    pub light_flashes: bool,
    pub wled: Vec<WledLight>,
    /// Philips Hue: the paired bridge (key and client key included), stream
    /// to its chosen entertainment area, and how far ahead of the beat.
    pub hue: crate::hue::HueBridge,
    pub hue_on: bool,
    pub hue_lead_ms: f32,
    /// Bridge lights that can't stream (non-Hue bulbs): ids, driven a bar
    /// at a time with plain light commands (lights.rs::slow_worker).
    pub hue_slow: Vec<String>,
    pub latency_ms: f32,
    /// Audio capture source: a device-name substring resolved like
    /// `--device`. "" = the platform default tap (ScreenCaptureKit output
    /// mix on macOS, output loopback on Windows).
    pub audio_in: String,
    /// The webcam for the `camera_*` scenes (a device name; camera.rs).
    /// "" = no camera: nothing is opened and no camera scene plays.
    pub camera: String,
    /// The camera layer over every scene (FX page; present.wgsl).
    pub camera_layer: CamLayer,
    /// What the camera toggle (`Action::ToggleCamera`) turns the layer back
    /// on as: the mode it was in when it was last switched off.
    pub camera_layer_last: CamLayer,
    pub camera_key: CamKey,
    /// Camera layer strength 0..1.
    pub camera_amt: f32,
    /// Key tolerance 0..1 (how much of the screen colour/darkness goes).
    pub camera_tol: f32,
    /// The camera layer rotoscoped: cel-shaded bands and ink outlines.
    pub camera_roto: bool,
    /// The dancer layer dances as you: the camera's person cut-out in place
    /// of a routine (Dancer page).
    pub dancer_camera: bool,
    /// The rotoscope look (camera layer and the camera_roto scene): how
    /// much of it over the plain camera, ink weight, detail (low = only big
    /// outlines and flat shapes), colour bands (2..8), palette colour.
    pub roto_amt: f32,
    pub roto_ink: f32,
    pub roto_detail: f32,
    pub roto_bands: u32,
    pub roto_pal: f32,
    pub show_panel: bool,
    /// NDI network output — sends the composited frame (FX + text included)
    /// to OBS/another display. Needs the free NDI runtime installed; a
    /// missing runtime just shows an error in the panel.
    pub ndi_enabled: bool,
    /// The source name receivers see.
    pub ndi_name: String,
    /// Output height: 720 / 1080 / 2160 — width follows at 16:9.
    pub ndi_height: u32,
    /// Output cadence cap.
    pub ndi_fps: u32,
    /// Spout output (Windows): GPU texture sharing with OBS's Spout2 source
    /// on the same PC — no network, no runtime to install.
    pub spout_enabled: bool,
    /// Opt in each session so relaunching cannot unexpectedly broadcast.
    #[serde(skip)]
    pub virtual_camera: bool,
    /// Transparent background: scenes off, the dancer + overlays go out with
    /// alpha (NDI/Spout) to layer over a camera in OBS.
    pub out_transparent: bool,
    /// Clip recorder: keep the last `rec_keep_s` seconds ready to save.
    pub rec_buffer: bool,
    pub rec_keep_s: u32,
    pub rec_layout: crate::rec::Layout,
    /// Auto drop clips: save a clip around every drop (needs the replay
    /// buffer). Off by default; each clip is `before + after` seconds and
    /// at most `auto_clip_max` are saved per run, 45 s apart.
    pub auto_clip: bool,
    pub auto_clip_before_s: u32,
    pub auto_clip_after_s: u32,
    pub auto_clip_max: u32,
    /// Clip folder ("" = Videos/Trippin).
    pub rec_dir: String,
    /// ffmpeg binary ("" = find it).
    pub ffmpeg_path: String,
    /// Now playing: where tracks come from (Auto = whichever changed last).
    pub np_source: crate::nowplaying::NpSource,
    /// Hold a new track back until it has stayed this long (seconds) — skips
    /// cue-previews and tracks only auditioned in the headphones.
    pub np_delay_s: f32,
    /// Text-file source: any file another tool keeps up to date.
    pub np_file: String,
    /// Show the on-screen "now playing" card when the track changes.
    pub np_card: bool,
    /// Put the track's cover art on the card (when one is found).
    pub np_card_art: bool,
    /// Photosensitive-safe: no strobes, cut flashes or text strobe, and the
    /// frame's brightness may rise only so fast (present.wgsl `fs_lum`), so
    /// nothing flashes more than three times a second (WCAG 2.3.1).
    pub photo_safe: bool,
    /// How a recalled Look arrives: cut, or eased over a beat/bar/2 bars
    /// with the scene changing on the closing beat (`looks::Glide`).
    pub look_glide: crate::looks::Glide,
    /// Ask the iTunes Search API for covers no local source has. Sends the
    /// artist and title to Apple, so it's off until the user turns it on.
    pub np_art_online: bool,
    /// Seconds the card stays up (0 = stays until the next track).
    pub np_hold_s: f32,
    pub np_size: f32,
    /// Branding block: logo PNG + DJ name + social handles in a corner.
    pub brand_on: bool,
    pub brand_name: String,
    pub brand_handles: String,
    pub brand_logo: String,
    /// Logo Trip and Harbour Lights share this image (PNG/JPEG). Empty uses `brand_logo`,
    /// and with neither it shows the Trippin logo.
    pub logo_scene_image: String,
    /// 0 top-left · 1 top-right · 2 bottom-left · 3 bottom-right.
    pub brand_corner: u8,
    pub brand_size: f32,
    pub brand_opacity: f32,
    /// Accent colour for the card, handles and ticker ("#rrggbb").
    pub brand_color: String,
    /// Per-piece kills inside the branding block — the perform pads and
    /// hotkeys flip these so the logo or the name can drop out mid-set
    /// without touching the layout.
    pub brand_logo_on: bool,
    pub brand_name_on: bool,
    /// Scrolling ticker along the bottom.
    pub ticker_on: bool,
    pub ticker_text: String,
    pub ticker_speed: f32,
    /// LAN remote for the companion iOS app: a WebSocket JSON server on
    /// `remote_port`, advertised over mDNS as `_trippin._tcp`. Clients must
    /// `hello` with `remote_pin`. Off by default — no silent open ports.
    pub remote_on: bool,
    pub remote_port: u16,
    /// 4-digit pairing PIN shown on the Settings tab. Blank while
    /// `remote_on` is regenerated on load so a blanked field can't silently
    /// disable auth.
    pub remote_pin: String,
    /// OSC input (UDP) for TouchOSC/Lemur-style controllers — see the
    /// address table in `osc.rs`.
    pub osc_on: bool,
    pub osc_port: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            performance_lock: false,
            desk: Default::default(),
            keys: Action::ALL
                .iter()
                .map(|a| (*a, a.default_key().to_string()))
                .collect(),
            midi_in: String::new(),
            midi_notes: BTreeMap::new(),
            midi_map: Vec::new(),
            mode: Mode::Auto,
            random_order: true,
            auto_variations: true,
            scene_bars: BTreeMap::new(),
            auto_colour_moves: true,
            phrase_bars: 16,
            cut_on_drops: true,
            disabled_scenes: Vec::new(),
            style: None,
            favourite_scenes: Vec::new(),
            seasonal: Seasonal::Auto,
            dancer_enabled: true,
            dancer_style: None,
            canon: Tristate::Auto,
            disabled_clips: Vec::new(),
            dancer_size: 0.85,
            dancer_trails: false,
            dancer_burst_drops: true,
            logo_burst: true,
            palette: "rainbow".into(),
            perform_pads: false,
            fx: Fx::Off,
            fx_auto: false,
            fx_timing: Default::default(),
            fx_auto_skip: Fx::AUTO_SKIP.to_vec(),
            fx_amt: 1.0,
            accent_auto: false,
            accent_auto_skip: Vec::new(),
            accent_amt: 0.6,
            accent_shows: false,
            echo: Tristate::Auto,
            echo_amt: 0.8,
            finish: Finish::default(),
            scene_finish: Default::default(),
            heavy_scenes: Tristate::Auto,
            flat_scenes: true,
            breakdown_mode: true,
            ai_provider: Default::default(),
            ai_endpoint: String::new(),
            ai_model: String::new(),
            ai_key: String::new(),
            ai_web_search: true,
            ai_choices: Default::default(),
            lyrics_online: true,
            lyrics_by_ear: false,
            update_check: true,
            update_skip: String::new(),
            live_lyrics: Default::default(),
            beat_model: true,
            disabled_packs: Vec::new(),
            packs_dir: String::new(),
            show_params: Default::default(),
            lights_on: false,
            light_level: 0.8,
            light_flashes: false,
            wled: Vec::new(),
            hue: Default::default(),
            hue_on: false,
            hue_lead_ms: 120.0,
            hue_slow: Vec::new(),
            latency_ms: 30.0,
            audio_in: String::new(),
            camera: String::new(),
            camera_layer: CamLayer::Off,
            camera_layer_last: CamLayer::Front,
            camera_key: CamKey::Green,
            camera_amt: 0.8,
            camera_tol: 0.4,
            camera_roto: false,
            dancer_camera: false,
            roto_amt: 1.0,
            roto_ink: 0.5,
            roto_detail: 0.35,
            roto_bands: 4,
            roto_pal: 0.4,
            show_panel: true,
            ndi_enabled: false,
            ndi_name: "Trippin".into(),
            ndi_height: 1080,
            ndi_fps: 60,
            spout_enabled: false,
            virtual_camera: false,
            out_transparent: false,
            rec_buffer: false,
            rec_keep_s: 60,
            rec_layout: crate::rec::Layout::Wide,
            auto_clip: false,
            auto_clip_before_s: 8,
            auto_clip_after_s: 12,
            auto_clip_max: 12,
            rec_dir: String::new(),
            ffmpeg_path: String::new(),
            np_source: Default::default(),
            np_delay_s: 0.0,
            np_file: String::new(),
            np_card: true,
            np_card_art: true,
            photo_safe: false,
            look_glide: crate::looks::Glide::default(),
            np_art_online: false,
            np_hold_s: 12.0,
            np_size: 1.0,
            brand_on: false,
            brand_name: String::new(),
            brand_handles: String::new(),
            brand_logo: String::new(),
            logo_scene_image: String::new(),
            brand_corner: 0,
            brand_size: 1.0,
            brand_opacity: 0.9,
            brand_color: "#40d9ff".into(),
            brand_logo_on: true,
            brand_name_on: true,
            ticker_on: false,
            ticker_text: String::new(),
            ticker_speed: 1.0,
            remote_on: false,
            remote_port: 9138,
            remote_pin: String::new(),
            osc_on: false,
            osc_port: 9139,
        }
    }
}

/// `trippin.json` in the working directory if one exists (handy when running
/// from the repo), otherwise the platform config dir (`%APPDATA%\Trippin`,
/// `~/Library/Application Support/Trippin`, `~/.config/trippin`) so an
/// installed copy can still save.
///
/// Decided once, as an absolute path: a file dialog (the editor's Open)
/// moves the working directory, and a `./trippin.json` run then lost its
/// packs (clips "missing", reinstalls not seen) and would have saved its
/// settings into the real ones in the app data folder.
fn path() -> PathBuf {
    static P: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let p = path_uncached();
        std::path::absolute(&p).unwrap_or(p)
    })
    .clone()
}

fn path_uncached() -> PathBuf {
    let local = PathBuf::from("trippin.json");
    if local.exists() {
        return local;
    }
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Trippin"));
    #[cfg(target_os = "macos")]
    let dir = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library/Application Support/Trippin"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("trippin"));
    match dir {
        Some(dir) => {
            let _ = std::fs::create_dir_all(&dir);
            dir.join("trippin.json")
        }
        None => local,
    }
}

/// The folder `trippin.json` lives in — `nowplaying.txt` goes here too.
/// TLS for every HTTP client: trust what the OS trusts (macOS keychain,
/// Windows cert store). ureq's default is a bundled Mozilla root list,
/// which fails with `UnknownIssuer` on networks that inspect HTTPS with
/// their own root (antivirus web shields, VPNs, company proxies) even
/// though browsers there work. Downloads stay SHA-pinned regardless.
pub fn tls() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build()
}

/// Lower-case hex of a digest (sha2 0.11's output no longer formats with `{:x}`).
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn data_dir() -> PathBuf {
    match path().parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// A `snake_case` id → a human display title (`laser_show` → "Laser
/// Show"). Scene `// @title` headers and clip.json `title` fields
/// override this; it's the fallback so ids stay stable while the UI
/// reads like English. Acronyms get a fixed spelling rather than
/// naive capitalisation.
/// Scenes that were replaced, with the scene that took over. Saved shows,
/// Looks, favourites and remote commands name scenes by id, so a removed
/// id resolves to its successor (`scene_pos`). The native 3D ports replaced
/// their Unity shows (owner: "as we replace the unity scenes, we should be
/// removing them").
pub const REPLACED_SCENES: &[(&str, &str)] = &[
    ("opal_narrows", "prism_lance"),
    ("koi_current", "aurora_veil"),
    ("pearl_diver_3d", "light_tide_3d"),
    ("nacre_vow_3d", "endless_fold_3d"),
    ("ember_rise", "ember_meridian"),
    ("deep_blue", "caustics"),
    ("clouds", "salt_flats"),
    ("unity_neon_hall", "neon_hall_3d"),
    ("unity_neon_wall", "neon_wall_3d"),
    ("unity_bulb_grid", "bulb_grid_3d"),
    ("unity_chrome_helix", "chrome_helix_3d"),
    ("unity_gimbal_rings", "gyro_core"),
    ("unity_light_forest", "light_forest_3d"),
    ("unity_gallery_cube", "gallery_cube_3d"),
    ("unity_chains", "chains_3d"),
    ("unity_spectrum", "spectrum_3d"),
    ("unity_basscore", "basscore_3d"),
    ("unity_pillars", "pillars_3d"),
    ("unity_chladni", "chladni_3d"),
    ("unity_eclipse", "eclipse_3d"),
    ("unity_radar", "radar_3d"),
    ("unity_tesseract", "tesseract_3d"),
    ("unity_prism", "prism_3d"),
    ("unity_murmuration", "murmuration_3d"),
    ("unity_crystals", "crystals_3d"),
    ("unity_fibres", "fibres_3d"),
    ("unity_kinetic", "kinetic_3d"),
    ("unity_pixelbars", "pixelbars_3d"),
    ("unity_mirrors", "mirrors_3d"),
    ("unity_lightstorm", "lightstorm_3d"),
    ("unity_tunnel", "tunnel_3d"),
    ("unity_lava", "lava_3d"),
    ("unity_chrome", "chrome_3d"),
    ("unity_ocean", "ocean_3d"),
    ("unity_synthwave", "synthwave_3d"),
    ("unity_ink", "ink"),
    ("unity_pendulum", "pendulum_3d"),
    ("unity_jellyfish", "jellyfish_3d"),
    ("unity_tidal_cathedral", "tidal_cathedral_3d"),
    ("unity_groovebox", "groovebox_3d"),
    ("unity_decks", "decks_3d"),
    ("unity_cdj", "cdj_3d"),
    ("unity_fireflies", "fireflies_3d"),
    ("unity_winter", "winter_3d"),
    ("unity_meteors", "meteors_3d"),
    ("unity_bubbles", "bubbles_3d"),
    ("unity_fire", "fire_3d"),
    ("unity_djbot", "djbot_3d"),
    ("unity_robot_rave", "robot_rave_3d"),
    ("unity_assembly", "assembly_3d"),
    ("unity_robot_club", "robot_club_3d"),
    ("unity_robot_band", "robot_band_3d"),
    ("unity_dj_battle", "dj_battle_3d"),
    ("unity_fluid", "fluid_3d"),
    ("unity_marble", "marble_3d"),
    ("unity_kaleido", "kaleido_3d"),
    ("unity_lasers", "lasers_3d"),
    ("unity_colossus", "colossus_3d"),
    ("unity_leviathan", "leviathan_3d"),
    // Retired, not ported (owner-approved, Codex triage): the native
    // scene that already covers each look stands in.
    ("unity_aurora", "aurora"),
    ("unity_bloom", "polar_bloom"),
    ("unity_coaster", "neon_coaster"),
    ("unity_fireworks", "fireworks"),
    ("unity_flow", "particle_morph"),
    ("unity_fountain", "particle_fountain"),
    ("unity_galaxy", "spiral_galaxy"),
    ("unity_gyroscope", "gyro_core"),
    ("unity_halloween", "halloween"),
    ("unity_helix", "helix"),
    ("unity_knot", "particle_knot"),
    ("unity_lattice", "particle_cube"),
    ("unity_ledwall", "led_wall"),
    ("unity_nebula", "nebula"),
    ("unity_neon_portals", "neon_portals"),
    ("unity_orb", "glass_orb_3d"),
    ("unity_rain", "rain_window"),
    ("unity_ribbons", "sonic_loom"),
    ("unity_sculpture", "morph_sculpture"),
    ("unity_warp", "stardrive"),
    ("unity_movingheads", "moving_heads_3d"),
    ("unity_lightrain", "city_rain"),
    ("unity_polyhedra", "particle_polygons"),
    ("unity_stage", "stage_rig"),
    // Removed after the effects review (owner's picks, Dec 2026): saved
    // shows, Looks and favourites go to the scene the review preferred.
    ("data_fall", "city_rain"),
    ("glitch_grid", "grid_flash"),
    ("firefly_forest", "fireflies_3d"),
    ("gimbal_rings_3d", "gyro_core"),
    ("beam_sweep", "laser_fan"),
    ("comets", "meteors_3d"),
    ("dot_wave", "dot_field"),
    ("ink_3d", "ink"),
    ("light_trails", "meteors_3d"),
    ("metaballs", "surface_tension"),
    ("sun_rays", "eclipse_3d"),
    ("synthwave", "synthwave_3d"),
    ("ribbons", "sonic_loom"),
    ("scope", "waveform"),
    ("tide_lines", "sonic_loom"),
    ("breakwater", "ocean_3d"),
    ("type_field", "night_press"),
    ("now_playing", "night_press"),
    ("crystal_cave", "crystals_3d"),
    ("titans_hand_3d", "reactor_3d"),
    // Retired after the 50-scene review. Keep these direct successors.
    ("solar_scarab_3d", "heart_of_fire_3d"),
    ("night_watch_3d", "opal_eye"),
    ("aeolian_harp_3d", "panorama_3d"),
    ("regal_steel_3d", "golden_recursion"),
    ("pearl_chamber_3d", "endless_fold_3d"),
    ("jet_intake_3d", "phase_stack"),
    ("needle_drop_3d", "panorama_3d"),
    ("six_stroke_3d", "phase_stack"),
    ("arc_rails_3d", "summit_array_3d"),
    ("wide_open_3d", "opal_eye"),
    ("grand_fan_3d", "summit_array_3d"),
    ("crystal_ballroom_3d", "panorama_3d"),
    ("scissor_lasers_3d", "summit_array_3d"),
    ("borrowed_time_3d", "prism_lance"),
    ("ice_shepherd", "endless_fold_3d"),
    ("twin_suns", "star_engine"),
    ("first_orbit", "flood_gates"),
    ("dust_nursery", "star_engine"),
    ("pulse_jet", "star_engine"),
    ("vermilion_moon", "opal_eye"),
    ("ridge_runner", "flood_gates"),
    ("polar_sound", "flood_gates"),
    ("kelp_forest", "spine_garden_3d"),
    ("sirocco", "flood_gates"),
    ("molten_seam", "heart_of_fire_3d"),
    ("thin_film", "quicksilver"),
    ("vein_stone", "prism_lance"),
    ("velour", "quicksilver"),
    ("freight_lift", "flood_gates"),
    ("skyway_traffic", "panorama_3d"),
    ("spiral_road", "trefoil_cable_3d"),
    ("rose_glass", "golden_recursion"),
    ("cone_excursion", "panorama_3d"),
];

/// Settings saved before scenes were replaced, moved onto the scenes that
/// took over (`REPLACED_SCENES`).
fn carry_replaced(s: &mut Settings) {
    // Scenes replaced since this file was saved: favourites carry over
    // to the scene that took over. Turned-off ones don't: most Unity
    // shows were off because they were slow (the performance check),
    // so every native port came up hidden (owner: "I didn't see the
    // new scenes"), and a retired show maps onto an existing native
    // scene (unity_aurora -> aurora) that would have gone off with it.
    s.disabled_scenes.retain(|n| scene_successor(n) == n.as_str());
    for n in s.favourite_scenes.iter_mut() {
        *n = scene_successor(n).to_string();
    }
    let mut seen = std::collections::HashSet::new();
    s.favourite_scenes.retain(|n| seen.insert(n.clone()));
    for (old, new) in REPLACED_SCENES {
        if let Some(f) = s.scene_finish.remove(*old) {
            s.scene_finish.entry(new.to_string()).or_insert(f);
        }
        if let Some(p) = s.show_params.remove(*old) {
            s.show_params.entry(new.to_string()).or_insert(p);
        }
    }
}

/// The scene that now stands for `name` (itself unless it was replaced).
pub fn scene_successor(name: &str) -> &str {
    REPLACED_SCENES.iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new)
}

/// The index of scene `name` in `names`, following a replaced id.
pub fn scene_pos<S: AsRef<str>>(names: &[S], name: &str) -> Option<usize> {
    let name = scene_successor(name);
    names.iter().position(|n| n.as_ref() == name)
}

pub fn titleize(id: &str) -> String {
    const FIXED: [(&str, &str); 19] = [
        ("unity", "Unity"), ("vj", "VJ"), ("led", "LED"), ("rgb", "RGB"),
        ("uv", "UV"), ("bpm", "BPM"), ("ndi", "NDI"), ("osc", "OSC"),
        ("gpu", "GPU"), ("fx", "FX"), ("sdf", "SDF"), ("ascii", "ASCII"),
        ("io", "IO"), ("xr", "XR"), ("ai", "AI"), ("eq", "EQ"),
        ("vu", "VU"), ("kifs", "KIFS"), ("dj", "DJ"),
    ];
    id.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            FIXED
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(w))
                .map(|(_, v)| v.to_string())
                .unwrap_or_else(|| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        None => String::new(),
                    }
                })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where timeline `.json` docs live — a `timelines/` dir next to
/// `trippin.json`.
pub fn timelines_dir() -> PathBuf {
    path()
        .parent()
        .map(|p| p.join("timelines"))
        .unwrap_or_else(|| PathBuf::from("timelines"))
}

impl Settings {
    pub fn bars_for(&self, scene: &str) -> Option<u32> {
        self.scene_bars.get(scene).copied().filter(|n| matches!(n, 2 | 4 | 8 | 16 | 32))
    }

    /// The lens & film finish for `scene`: its own, else the global one.
    pub fn finish_for(&self, scene: &str) -> Finish {
        self.scene_finish.get(scene).copied().unwrap_or(self.finish)
    }

    /// The finish the sliders (panel, remote, MIDI) edit while `scene` is on
    /// air: its own if it has one, else the global one.
    pub fn finish_mut(&mut self, scene: &str) -> &mut Finish {
        match self.scene_finish.get_mut(scene) {
            Some(f) => f,
            None => &mut self.finish,
        }
    }

    pub fn load() -> Self {
        let mut s: Settings = std::fs::read_to_string(path())
            .map(|t| Settings::parse_lenient(&t))
            .unwrap_or_default();
        // Actions added in newer versions get their default key.
        for a in Action::ALL {
            s.keys
                .entry(a)
                .or_insert_with(|| a.default_key().to_string());
        }
        // macOS builds briefly defaulted the panel to P (F1 is a brightness
        // key on Touch Bar machines) — reverted; a saved "P" is that old
        // default, not a deliberate pick.
        #[cfg(target_os = "macos")]
        if s.keys.get(&Action::TogglePanel).is_some_and(|k| k == "P") {
            s.keys.insert(
                Action::TogglePanel,
                Action::TogglePanel.default_key().to_string(),
            );
        }
        // Retired model ids saved by older builds → back to the default.
        if s.ai_model == "gemini-2.5-flash" || s.ai_model == "claude-sonnet-4-5" {
            s.ai_model.clear();
        }
        carry_replaced(&mut s);
        // A blanked PIN must not silently open the remote to anyone.
        if s.remote_on && s.remote_pin.is_empty() {
            s.remote_pin = crate::remote::new_pin();
        }
        s
    }

    /// Parse trippin.json, keeping everything this build understands. A
    /// strict parse threw the whole file away on one unknown value (say, a
    /// hotkey for an action a newer build added), so every setting
    /// reset to its default. Now: hotkey and MIDI
    /// entries for unknown actions are dropped, then each top-level field
    /// that still doesn't fit is skipped on its own.
    pub fn parse_lenient(text: &str) -> Settings {
        use serde_json::Value;
        // Notepad (and PowerShell 5) save UTF-8 with a BOM.
        let text = text.trim_start_matches('\u{feff}');
        if let Ok(s) = serde_json::from_str::<Settings>(text) {
            return s;
        }
        let Ok(Value::Object(mut file)) = serde_json::from_str::<Value>(text) else {
            eprintln!("trippin.json isn't valid JSON: using defaults");
            return Settings::default();
        };
        for key in ["keys", "midi_notes"] {
            if let Some(Value::Object(m)) = file.get_mut(key) {
                m.retain(|name, _| serde_json::from_value::<Action>(Value::String(name.clone())).is_ok());
            }
        }
        let mut merged = serde_json::to_value(Settings::default()).unwrap_or(Value::Null);
        for (k, v) in file {
            let Value::Object(cur) = &merged else { break };
            let mut trial = cur.clone();
            trial.insert(k.clone(), v);
            let trial = Value::Object(trial);
            if serde_json::from_value::<Settings>(trial.clone()).is_ok() {
                merged = trial;
            } else {
                eprintln!("trippin.json: skipped \"{k}\" (not understood by this version)");
            }
        }
        serde_json::from_value(merged).unwrap_or_default()
    }

    pub fn save(&self) {
        match serde_json::to_string_pretty(self) {
            Ok(t) => {
                if let Err(e) = std::fs::write(path(), t) {
                    eprintln!("could not save trippin.json: {e}");
                }
            }
            Err(e) => eprintln!("could not serialise settings: {e}"),
        }
    }

    pub fn action_for(&self, key: &str) -> Option<Action> {
        self.keys
            .iter()
            .find(|(_, k)| k.as_str() == key)
            .map(|(a, _)| *a)
    }

    /// The action bound to a MIDI note number (any channel).
    pub fn midi_action_for(&self, note: u8) -> Option<Action> {
        self.midi_notes
            .iter()
            .find(|(_, n)| **n == note)
            .map(|(a, _)| *a)
    }
}

/// Stable, human-readable name for a key ("A", "Space", "ArrowRight", "F5").
pub fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Named(n) => Some(format!("{n:?}")),
        Key::Character(c) => Some(c.to_uppercase()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replaced scene is gone from the scene list, and its successor is
    /// there, so old saved shows and Looks still find a scene.
    #[test]
    fn replaced_scenes_resolve() {
        let names = crate::packs::scene_names(std::path::Path::new("shaders"));
        for (old, new) in REPLACED_SCENES {
            assert!(!names.iter().any(|n| n == old), "{old} is still listed");
            assert!(names.iter().any(|n| n == new), "{new} is missing");
            assert_eq!(scene_pos(&names, old), scene_pos(&names, new));
        }
        assert_eq!(scene_successor("aurora"), "aurora");
    }

    #[test]
    fn replaced_scenes_do_not_inherit_off() {
        let mut s = Settings::default();
        s.disabled_scenes = vec!["unity_basscore".into(), "unity_aurora".into(), "plasma".into()];
        s.favourite_scenes = vec!["unity_spectrum".into(), "spectrum_3d".into()];
        carry_replaced(&mut s);
        // A slow Unity show being off leaves its port, and the native scene
        // a retired show maps onto, on.
        assert_eq!(s.disabled_scenes, vec!["plasma".to_string()]);
        assert_eq!(s.favourite_scenes, vec!["spectrum_3d".to_string()]);
    }

    /// Each effect has its own shader number (present.wgsl `fx_uv`), and
    /// the AI builder's names (snake case of the variant) map back to it.
    #[test]
    fn fx_indices_unique_and_names_round_trip() {
        for (i, a) in Fx::ALL.iter().enumerate() {
            for b in &Fx::ALL[i + 1..] {
                assert_ne!(a.index(), b.index(), "{a:?} and {b:?} share a shader number");
            }
            let snake = a.label().to_ascii_lowercase().replace(' ', "_").replace("_x6", "6").replace("_x8", "8");
            assert_eq!(Fx::from_name(&snake), Some(*a), "{snake}");
        }
        assert_eq!(Fx::from_name("Glass-Ribs"), Some(Fx::GlassRibs));
        assert_eq!(Fx::from_name("nonsense"), None);
    }

    /// Auto picks only from the effects not skipped, never repeats while
    /// there's a choice, and falls back to Off with nothing left.
    #[test]
    fn live_effects_rest_and_respect_the_operators_pool() {
        for i in 0..100 {
            let r = i as f32 / 100.;
            assert!(!Fx::pick(r, Fx::Twist, &[], false, Some(Fx::MirrorX), false).distorts());
            assert!(!Fx::pick(r, Fx::MirrorX, &[], false, None, true).distorts());
            assert_ne!(Fx::pick(r, Fx::Off, &[], false, Some(Fx::Kaleido6), false).family(), 1);
            let only: Vec<_> = Fx::ALL.into_iter().filter(|f| *f != Fx::Melt).collect();
            assert_eq!(Fx::pick(r, Fx::Melt, &only, false, Some(Fx::GlassFan), true), Fx::Melt);
            assert_eq!(Fx::pick(r, Fx::Melt, &only, true, Some(Fx::GlassFan), true), Fx::Off);
        }
    }

    #[test]
    fn fx_random_respects_the_skip_list() {
        let skip = [Fx::MirrorY, Fx::Pixels, Fx::Tiles, Fx::Melt];
        for k in 0..200 {
            let r = k as f32 / 200.0;
            let f = Fx::random(r, Fx::Twist, &skip, false);
            assert!(!skip.contains(&f), "{f:?}");
            assert_ne!(f, Fx::Twist);
        }
        let only: Vec<Fx> = Fx::ALL.iter().copied().filter(|f| *f != Fx::Melt).collect();
        assert_eq!(Fx::random(0.3, Fx::Melt, &only, false), Fx::Melt);
        assert_eq!(Fx::random(0.3, Fx::Melt, &Fx::ALL, false), Fx::Off);
        for i in 0..100 {
            let r = i as f32 / 100.0;
            assert_eq!(Fx::random(r, Fx::Off, &[], true), Fx::Anamorphic);
            assert_eq!(Fx::random(r, Fx::Anamorphic, &[], true), Fx::Off);
            assert_ne!(Fx::random(r, Fx::Kaleido6, &[], false).family(), Fx::Quad.family());
        }
    }

    #[test]
    fn look_actions_are_complete_unique_and_unbound() {
        let all: std::collections::BTreeSet<_> = Action::ALL.iter().collect();
        assert_eq!(all.len(), Action::ALL.len(), "no action listed twice");
        let slots: Vec<u8> = Action::ALL.iter().filter_map(|a| a.look_slot()).collect();
        assert_eq!(slots, (1..=crate::looks::SLOTS).collect::<Vec<_>>(), "Look1..8 map to slots 1..8, in order");
        for a in Action::ALL.iter().filter(|a| a.look_slot().is_some()) {
            assert_eq!(a.default_key(), "", "{a:?} must start unbound");
        }
        // An unbound action must never answer to a real key press.
        let s = Settings::default();
        assert!(s.action_for("A").is_some_and(|a| a.look_slot().is_none()));
    }

    #[test]
    fn settings_from_a_newer_build_keep_what_this_build_knows() {
        // A newer build's hotkey and an unknown enum value used to throw the
        // whole file away. Obsolete external-player options must stay inert.
        let text = r#"{
            "unity_link": true,
            "link_port": 9137,
            "phrase_bars": 8,
            "keys": { "NextScene": "J", "SomeFutureAction": "Q" },
            "mode": "SomeFutureMode",
            "a_field_from_the_future": 3
        }"#;
        let s = Settings::parse_lenient(text);
        let saved = serde_json::to_value(&s).unwrap();
        assert!(saved.get("unity_link").is_none() && saved.get("link_port").is_none());
        assert_eq!(s.phrase_bars, 8);
        assert_eq!(s.keys.get(&Action::NextScene).map(String::as_str), Some("J"));
        assert!(s.mode == Settings::default().mode);
    }

    #[test]
    fn month_day_matches_known_dates() {
        assert_eq!(month_day(1_790_380_800), (9, 26)); // 2026-09-26
        assert_eq!(month_day(1_709_164_800), (2, 29)); // 2024-02-29 (leap day)
        assert_eq!(month_day(1_767_139_200), (12, 31)); // 2025-12-31
        assert_eq!(month_day(1_767_225_600), (1, 1)); // 2026-01-01
        assert_eq!(month_day(951_868_800), (3, 1)); // 2000-03-01
    }

    #[test]
    fn titleize_makes_display_names() {
        assert_eq!(titleize("laser_show"), "Laser Show");
        assert_eq!(titleize("eq_bars"), "EQ Bars");
        assert_eq!(titleize("vu"), "VU");
        assert_eq!(titleize("unity_stage"), "Unity Stage");
        assert_eq!(titleize("kifs_cathedral"), "KIFS Cathedral");
        assert_eq!(titleize("led_wall"), "LED Wall");
        // A single word capitalises; acronyms only match whole components.
        assert_eq!(titleize("void"), "Void");
        assert_eq!(titleize("clouds"), "Clouds");
    }

    #[test]
    fn seasons() {
        assert_eq!(in_season("kaleido", (10, 31)), None);
        assert_eq!(in_season("halloween", (10, 31)), Some(true));
        assert_eq!(in_season("halloween", (9, 26)), Some(false));
        assert_eq!(in_season("christmas", (12, 24)), Some(true));
        assert_eq!(in_season("xmas_icons", (12, 24)), Some(true));
        assert_eq!(in_season("xmas_snowflakes", (11, 28)), Some(false));
        assert_eq!(in_season("drone_xmas", (12, 20)), Some(true));
        assert_eq!(in_season("drone_xmas", (12, 30)), Some(false));
        assert_eq!(in_season("fireworks", (11, 5)), Some(true));
        assert_eq!(in_season("fireworks", (12, 31)), Some(true));
        assert_eq!(in_season("fireworks", (1, 1)), Some(true));
        assert_eq!(in_season("fireworks", (1, 3)), Some(false));
    }
}
