//! Looks: a saved snapshot of the visual state (scene, palette, effect, dancer)
//! that one key, pad or remote tap recalls (docs/design/looks-styles-packs.md).
//!
//! A Look names things that already exist; it carries no code, so a user's own
//! Looks are fine to create and share. Fields left out (`None`) leave that part
//! of the live state alone, so a Look can be "palette only".
//!
//! This module is pure state and files. Applying a Look to the running app
//! (switching the scene, recording cues) is `App::apply_look` in main.rs, which
//! calls [`apply`] for the settings half.

use crate::config::{Finish, Settings, Fx};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The file format version this build writes and understands.
pub const VERSION: u32 = 1;
/// Pads/keys bound to a Look: `Action::Look1..=Look8`.
pub const SLOTS: u8 = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookFx {
    pub mode: Fx,
    pub amt: f32,
    pub auto: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookDancer {
    pub enabled: bool,
    /// Index into `dancer::STYLES` (append-only, so indices are stable).
    pub style: Option<usize>,
    /// The dancer's look was on auto (`Settings::dancer_style == None`).
    /// `style: None` alone means "leave it", so this is how a Look puts it back.
    pub style_auto: bool,
    /// Routine id; `None` leaves the running routine.
    pub clip: Option<String>,
    pub size: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedLook {
    pub version: u32,
    /// Lowercase slug, also the file name (`<id>.look.json`).
    pub id: String,
    pub name: String,
    /// Which pad/key (`Action::Look1..`) recalls it, 1-based.
    pub slot: Option<u8>,
    pub scene: Option<String>,
    /// Absent in older Looks. An empty map recalls native defaults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controls: Option<std::collections::BTreeMap<String, f32>>,
    /// Only the native controls can participate in live Auto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variation: Option<crate::variations::Role>,
    pub palette: Option<String>,
    pub fx: Option<LookFx>,
    pub dancer: Option<LookDancer>,
    /// The lens & film finish (None: leave it; older Looks have none).
    pub finish: Option<Finish>,
    /// Pack ids this Look's scene needs (informational: shown when the scene
    /// is missing so the DJ knows why).
    pub requires: Vec<String>,
}

/// Only layers which can be recalled without switching the base scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Palette,
    Fx,
    Dancer,
}

impl Part {
    pub fn label(self) -> &'static str {
        match self {
            Self::Palette => "Palette only",
            Self::Fx => "Effect only",
            Self::Dancer => "Dancer only",
        }
    }
}

impl SavedLook {
    pub fn parts(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        if self.palette.as_deref().is_some_and(crate::palettes::is_valid) {
            parts.push(Part::Palette);
        }
        if self.fx.is_some() { parts.push(Part::Fx); }
        if self.dancer.is_some() { parts.push(Part::Dancer); }
        parts
    }

    pub fn only(&self, part: Part) -> Self {
        let mut selected = Self::default();
        match part {
            Part::Palette => selected.palette = self.palette.clone(),
            Part::Fx => selected.fx = self.fx.clone(),
            Part::Dancer => selected.dancer = self.dancer.clone(),
        }
        selected
    }
}

/// What [`apply`] left for the app to do (the scene and routine are changed
/// through the render thread, not by writing settings).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// The palette the Look set (for the timeline cue).
    pub palette: Option<String>,
    /// The effect the Look set: (mode, auto).
    pub fx: Option<(Fx, bool)>,
    pub scene: Option<String>,
    pub clip: Option<String>,
    /// The Look names a scene that isn't installed/usable here. The rest of the
    /// Look was still applied.
    pub skipped_scene: Option<String>,
    /// Settings changed (the caller marks them dirty).
    pub changed: bool,
}

/// `"Club red!"` -> `"club-red"`. Only `[a-z0-9-]`, never empty, at most 48
/// chars: safe as a file name whatever the user typed.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.chars().flat_map(|c| c.to_lowercase()) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_end_matches('-');
    let out: String = out.chars().take(48).collect();
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "look".into() } else { out }
}

/// Snapshot the current visual state as a Look called `name`. `scene` and
/// `clip` are what is on screen now (they live on the render thread, not in
/// `Settings`), and so is `palette_now`: with the palette on `auto` the
/// Look stores the colours actually showing, so recalling it gives the same
/// picture instead of whatever auto picks next.
pub fn capture(name: &str, s: &Settings, scene: Option<&str>, clip: Option<&str>, palette_now: Option<&str>) -> SavedLook {
    let palette = match palette_now {
        Some(p) if s.palette == crate::palettes::AUTO && crate::palettes::names().any(|n| n == p) => p.to_string(),
        _ => s.palette.clone(),
    };
    SavedLook {
        version: VERSION,
        id: slugify(name),
        name: name.trim().to_string(),
        slot: None,
        scene: scene.map(str::to_string),
        variation: None,
        controls: scene.filter(|id| crate::showparams::has_controls(id))
            .map(|id| s.show_params.get(id).cloned().unwrap_or_default()),
        palette: Some(palette),
        fx: Some(LookFx { mode: s.fx, amt: s.fx_amt, auto: s.fx_auto }),
        // What's on screen: the scene's own finish if it has one.
        finish: Some(scene.map_or(s.finish, |n| s.finish_for(n))),
        dancer: Some(LookDancer {
            enabled: s.dancer_enabled,
            style: s.dancer_style,
            style_auto: s.dancer_style.is_none(),
            clip: clip.map(str::to_string),
            size: Some(s.dancer_size),
        }),
        requires: Vec::new(),
    }
}

/// Recall only the native controls, without changing the source or any layers.
pub fn controls(look: &SavedLook, s: &mut Settings, scene: &str) -> bool {
    let Some(values) = &look.controls else { return false };
    if look.scene.as_deref() != Some(scene) { return false; }
    let defs = crate::showparams::defs(scene);
    if defs.is_empty() { return false; }
    let params = s.show_params.entry(scene.to_string()).or_default();
    let before = params.clone();
    for def in defs {
        match values.get(&def.id) {
            Some(v) if v.is_finite() => { params.insert(def.id, v.clamp(def.min, def.max)); }
            _ => { params.remove(&def.id); }
        }
    }
    before != *params
}

/// Write the settings half of `look` into `s`, and report the scene/routine
/// the app should switch to. `scenes` and `clips` are the ids that exist and are
/// usable now; anything else is skipped rather than guessed, so a Look from
/// another machine, or one using a pack that isn't installed, still applies
/// everything it can.
pub fn apply(look: &SavedLook, s: &mut Settings, scenes: &[String], clips: &[String]) -> Applied {
    let mut out = Applied::default();
    let before = (s.palette.clone(), s.fx, s.fx_amt, s.fx_auto, s.dancer_enabled, s.dancer_style, s.dancer_size, s.finish);
    if let Some(f) = &look.finish {
        // Through set(): a hand-edited file's values are clamped to 0..1.
        s.finish = Finish::lerp(f, f, 0.0);
    }

    if let Some(p) = &look.palette {
        if crate::palettes::is_valid(p) {
            s.palette = p.clone();
            out.palette = Some(p.clone());
        }
    }
    if let Some(fx) = &look.fx {
        s.fx = fx.mode;
        s.fx_amt = fx.amt.clamp(0.0, 1.0);
        s.fx_auto = fx.auto;
        out.fx = Some((fx.mode, fx.auto));
    }
    if let Some(d) = &look.dancer {
        s.dancer_enabled = d.enabled;
        if d.style_auto {
            s.dancer_style = None;
        } else if let Some(i) = d.style {
            if i < crate::dancer::STYLES.len() {
                s.dancer_style = Some(i);
            }
        }
        if let Some(z) = d.size {
            s.dancer_size = z.clamp(0.2, 3.0);
        }
        if let Some(c) = &d.clip {
            if clips.iter().any(|x| x == c) {
                out.clip = Some(c.clone());
            }
        }
    }
    match &look.scene {
        Some(sc) if scenes.iter().any(|x| x == sc) => out.scene = Some(sc.clone()),
        Some(sc) => out.skipped_scene = Some(sc.clone()),
        None => {}
    }
    out.changed = out.scene.as_deref().is_some_and(|id| controls(look, s, id)) || before != (s.palette.clone(), s.fx, s.fx_amt, s.fx_auto, s.dancer_enabled, s.dancer_style, s.dancer_size, s.finish);
    out
}

// ---- glide -------------------------------------------------------------------

/// How a recalled Look arrives (`Settings::look_glide`): at once, or eased
/// over a beat, a bar or two bars with the scene cut on the closing beat.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Glide {
    Beat,
    #[default]
    Bar,
    Bars2,
    #[serde(other)]
    Cut,
}

impl Glide {
    pub const ALL: [Glide; 4] = [Glide::Cut, Glide::Beat, Glide::Bar, Glide::Bars2];
    pub fn label(self) -> &'static str {
        match self {
            Glide::Cut => "Cut",
            Glide::Beat => "1 beat",
            Glide::Bar => "1 bar",
            Glide::Bars2 => "2 bars",
        }
    }
}

/// The look-related settings as they were before a glide's Look applied.
#[derive(Clone, Debug, PartialEq)]
pub struct GlideFrom {
    pub fx: Fx,
    pub fx_amt: f32,
    pub fx_auto: bool,
    pub dancer_enabled: bool,
    pub dancer_style: Option<usize>,
    pub dancer_size: f32,
    pub finish: Finish,
}

impl GlideFrom {
    pub fn of(s: &Settings) -> Self {
        Self {
            fx: s.fx,
            fx_amt: s.fx_amt,
            fx_auto: s.fx_auto,
            dancer_enabled: s.dancer_enabled,
            dancer_style: s.dancer_style,
            dancer_size: s.dancer_size,
            finish: s.finish,
        }
    }
}

/// A Look recall waiting to glide: what was on before, and the scene and
/// routine (indices) to switch to on the way.
#[derive(Clone, Debug)]
pub struct GlideReq {
    pub glide: Glide,
    pub from: GlideFrom,
    pub scene: Option<usize>,
    pub clip: Option<usize>,
}

/// The beat position a glide started at `pos` ends on: a beat line for
/// `Beat`, a downbeat for the bar glides, at least three quarters of the
/// glide's length away (so a recall late in a bar doesn't snap).
/// `beat_in_bar` is the beat `pos` is in (0 = the downbeat).
pub fn glide_end(pos: f64, beat_in_bar: f64, g: Glide) -> f64 {
    let (len, unit) = match g {
        Glide::Cut => return pos,
        Glide::Beat => (1.0, 1.0),
        Glide::Bar => (4.0, 4.0),
        Glide::Bars2 => (8.0, 4.0),
    };
    let target = pos + len * 0.75;
    let base = if unit == 1.0 { 0.0 } else { pos.floor() - beat_in_bar };
    base + ((target - base) / unit).ceil() * unit
}

/// Write the in-between values for progress `p` (0..1) into the frame's
/// settings clone, which already holds the Look's values. Amounts ease; a
/// change of effect fades the old one out over the first half and the new
/// one in over the second; the dancer's on/look switch at the midpoint.
/// The palette blends separately (a LUT fade in the render loop).
pub fn glide_overlay(s: &mut Settings, from: &GlideFrom, p: f32) {
    let p = p.clamp(0.0, 1.0);
    let e = p * p * (3.0 - 2.0 * p);
    let mid = p >= 0.5;
    if from.fx != s.fx || from.fx_auto != s.fx_auto {
        if mid {
            s.fx_amt *= 2.0 * p - 1.0;
        } else {
            s.fx = from.fx;
            s.fx_auto = from.fx_auto;
            s.fx_amt = from.fx_amt * (1.0 - 2.0 * p);
        }
    } else {
        s.fx_amt = from.fx_amt + (s.fx_amt - from.fx_amt) * e;
    }
    if !mid {
        s.dancer_enabled = from.dancer_enabled;
        s.dancer_style = from.dancer_style;
    }
    s.dancer_size = from.dancer_size + (s.dancer_size - from.dancer_size) * e;
    s.finish = Finish::lerp(&from.finish, &s.finish, e);
}

// ---- storage ----------------------------------------------------------------

pub fn looks_dir() -> PathBuf {
    crate::config::data_dir().join("looks")
}

fn file_for(dir: &Path, id: &str) -> PathBuf {
    // Always re-slug: the id may have come from a hand-edited or imported file.
    dir.join(format!("{}.look.json", slugify(id)))
}

/// Every readable Look in `dir`, by name. Unreadable files, files from a newer
/// format and non-Looks are skipped (never an error: a broken file must not
/// stop the app starting).
pub fn load_all(dir: &Path) -> Vec<SavedLook> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<SavedLook> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(".look.json")))
        .filter_map(|p| read_file(&p))
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
    v
}

/// One Look file, normalised: BOM stripped (Notepad), id re-slugged, name filled.
pub fn read_file(path: &Path) -> Option<SavedLook> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut l: SavedLook = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if l.version == 0 || l.version > VERSION {
        return None;
    }
    l.id = slugify(if l.id.is_empty() { &l.name } else { &l.id });
    if l.name.trim().is_empty() {
        l.name = l.id.clone();
    }
    l.slot = l.slot.filter(|n| (1..=SLOTS).contains(n));
    Some(l)
}

/// Save `look` (replacing the file with its id). Written to a temp file and
/// renamed, so a crash mid-write can't leave half a Look.
pub fn save(dir: &Path, look: &SavedLook) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut l = look.clone();
    l.version = VERSION;
    l.id = slugify(&l.id);
    let path = file_for(dir, &l.id);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&l).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, &path)
}

pub fn delete(dir: &Path, id: &str) -> std::io::Result<()> {
    match std::fs::remove_file(file_for(dir, id)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// An id based on `name` that no Look in `existing` uses (`club-red`, then
/// `club-red-2`, ...).
pub fn unique_id(existing: &[SavedLook], name: &str) -> String {
    let base = slugify(name);
    let taken = |id: &str| existing.iter().any(|l| l.id == id);
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !taken(id)).unwrap()
}

/// A display name for a Look whose id came out as `id` for the name `name`:
/// `Club Red` stays `Club Red`; when the id had to take a `-2` suffix the name
/// gets the same ` 2`, so two Looks never show identical buttons.
pub fn unique_name(name: &str, id: &str) -> String {
    let base = slugify(name);
    match id.strip_prefix(&base).and_then(|r| r.strip_prefix('-')).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
        Some(n) => format!("{} {n}", name.trim()),
        None => name.trim().to_string(),
    }
}

/// Put `id` on `slot` (1..=SLOTS) and take the slot off any other Look,
/// like MIDI-learn: one slot, one Look. `slot` of `None` clears it.
pub fn assign_slot(looks: &mut [SavedLook], id: &str, slot: Option<u8>) {
    let slot = slot.filter(|n| (1..=SLOTS).contains(n));
    for l in looks.iter_mut() {
        if l.id == id {
            l.slot = slot;
        } else if slot.is_some() && l.slot == slot {
            l.slot = None;
        }
    }
}

pub fn by_slot(looks: &[SavedLook], slot: u8) -> Option<&SavedLook> {
    looks.iter().find(|l| l.slot == Some(slot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_ends_on_the_grid() {
        // Beat 1.5 of a bar (downbeat at 0): a bar glide ends on the next
        // downbeat at least 3 beats away, so 8; from beat 0.2 it's 4.
        assert_eq!(glide_end(1.5, 1.0, Glide::Bar), 8.0);
        assert_eq!(glide_end(0.2, 0.0, Glide::Bar), 4.0);
        assert_eq!(glide_end(0.2, 0.0, Glide::Bars2), 8.0);
        assert_eq!(glide_end(10.3, 2.0, Glide::Beat), 12.0);
        assert_eq!(glide_end(10.0, 2.0, Glide::Beat), 11.0);
        assert_eq!(glide_end(7.0, 3.0, Glide::Cut), 7.0);
        // Downbeats follow the bar, not multiples of four.
        assert_eq!(glide_end(5.0, 0.0, Glide::Bar), 9.0);
    }

    #[test]
    fn glide_overlay_eases_and_switches_at_the_midpoint() {
        let mut target = Settings::default();
        target.fx = Fx::Quad;
        target.fx_amt = 0.8;
        target.dancer_size = 2.0;
        target.dancer_enabled = true;
        let from = GlideFrom { fx: Fx::Off, fx_amt: 0.6, fx_auto: false, dancer_enabled: false, dancer_style: None, dancer_size: 1.0, finish: Finish::default() };
        let at = |p: f32| {
            let mut s = target.clone();
            glide_overlay(&mut s, &from, p);
            s
        };
        let s = at(0.0);
        assert_eq!((s.fx, s.fx_amt, s.dancer_enabled, s.dancer_size), (Fx::Off, 0.6, false, 1.0));
        let s = at(0.25);
        assert_eq!(s.fx, Fx::Off);
        assert!((s.fx_amt - 0.3).abs() < 1e-6, "the old effect fades out");
        let s = at(0.75);
        assert_eq!((s.fx, s.dancer_enabled), (Fx::Quad, true));
        assert!((s.fx_amt - 0.4).abs() < 1e-6, "the new effect fades in");
        let s = at(1.0);
        assert_eq!((s.fx, s.fx_amt, s.dancer_size), (Fx::Quad, 0.8, 2.0));
        // Same effect: the amount just eases.
        let from2 = GlideFrom { fx: Fx::Quad, ..from.clone() };
        let mut s = target.clone();
        glide_overlay(&mut s, &from2, 0.5);
        assert!((s.fx_amt - 0.7).abs() < 1e-6);
    }

    #[test]
    fn looks_carry_the_lens_and_film_finish() {
        let mut s = Settings::default();
        s.finish.glare = 0.6;
        s.finish.leaks = 0.3;
        let look = capture("Glow", &s, None, None, None);
        assert_eq!(look.finish, Some(s.finish));
        let mut live = Settings::default();
        let out = apply(&look, &mut live, &[], &[]);
        assert!(out.changed);
        assert_eq!(live.finish, s.finish);
        // A Look without one (older files) leaves the finish alone.
        let old: SavedLook = serde_json::from_str(r#"{"version":1,"id":"x","name":"x"}"#).unwrap();
        assert!(old.finish.is_none());
        apply(&old, &mut live, &[], &[]);
        assert_eq!(live.finish, s.finish);
        // A hand-edited value is clamped.
        let wild: SavedLook = serde_json::from_str(r#"{"version":1,"id":"w","finish":{"flare":7.0}}"#).unwrap();
        apply(&wild, &mut live, &[], &[]);
        assert_eq!(live.finish.flare, 1.0);
        assert_eq!(live.finish.glare, 0.0, "fields left out are off");
        // Glides ease it.
        let from = GlideFrom::of(&Settings::default());
        let mut t = Settings::default();
        t.finish.rays = 1.0;
        glide_overlay(&mut t, &from, 0.5);
        assert!((t.finish.rays - 0.5).abs() < 1e-6);
    }

    #[test]
    fn scenes_can_have_their_own_finish() {
        let mut s = Settings::default();
        s.finish.glare = 0.5;
        s.scene_finish.insert("laser_show".into(), Finish { flare: 0.8, ..Default::default() });
        assert_eq!(s.finish_for("aurora").glare, 0.5, "global elsewhere");
        assert_eq!(s.finish_for("laser_show").glare, 0.0, "the scene's own wins");
        s.finish_mut("laser_show").set(2, 0.4);
        s.finish_mut("aurora").set(2, 0.1);
        assert_eq!((s.scene_finish["laser_show"].rays, s.finish.rays), (0.4, 0.1));
        // A Look captures what's on screen.
        let l = capture("x", &s, Some("laser_show"), None, None);
        assert_eq!(l.finish.unwrap().flare, 0.8);
    }

    #[test]
    fn glide_setting_reads_old_and_unknown_values() {
        let g: Glide = serde_json::from_str("\"bars2\"").unwrap();
        assert_eq!(g, Glide::Bars2);
        let g: Glide = serde_json::from_str("\"warp\"").unwrap();
        assert_eq!(g, Glide::Cut);
    }

    fn tmp(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "trippin-looks-{}-{}-{tag}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    /// A real palette that isn't the default.
    fn other_palette() -> String {
        let d = Settings::default().palette;
        crate::palettes::names().find(|n| *n != d).unwrap().to_string()
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn slugs_are_safe_file_names() {
        assert_eq!(slugify("Club red!"), "club-red");
        assert_eq!(slugify("  --Hello   World--  "), "hello-world");
        assert_eq!(slugify("../../etc/passwd"), "etc-passwd");
        assert_eq!(slugify("***"), "look");
        assert_eq!(slugify("Ünïcode Ñame"), "n-code-ame");
        assert!(slugify(&"a".repeat(200)).len() <= 48);
        assert!(!slugify("a/b\\c:d").contains(['/', '\\', ':']));
    }

    #[test]
    fn capture_then_apply_round_trips() {
        let mut s = Settings::default();
        s.palette = other_palette();
        s.fx = Fx::Kaleido6;
        s.fx_amt = 0.4;
        s.dancer_enabled = true;
        s.dancer_style = Some(2);
        s.dancer_size = 1.5;
        let look = capture("Club red", &s, Some("laser_show"), Some("stock_disco"), None);
        assert_eq!(look.id, "club-red");

        let mut t = Settings::default();
        let a = apply(&look, &mut t, &names(&["laser_show", "tunnel"]), &names(&["stock_disco"]));
        assert!(a.changed);
        assert_eq!(a.scene.as_deref(), Some("laser_show"));
        assert_eq!(a.clip.as_deref(), Some("stock_disco"));
        assert_eq!((t.palette.clone(), t.fx, t.dancer_style), (other_palette(), Fx::Kaleido6, Some(2)));
        assert!((t.fx_amt - 0.4).abs() < 1e-6 && (t.dancer_size - 1.5).abs() < 1e-6);
    }

    #[test]
    fn applying_twice_changes_nothing_the_second_time() {
        let look = capture("x", &Settings { palette: other_palette(), ..Settings::default() }, None, None, None);
        let mut s = Settings::default();
        assert!(apply(&look, &mut s, &[], &[]).changed);
        assert!(!apply(&look, &mut s, &[], &[]).changed, "idempotent");
    }

    #[test]
    fn recall_one_layer_never_requests_a_scene_or_changes_another_layer() {
        let source = Settings { palette: "ice".into(), fx: Fx::Twist, dancer_enabled: true, ..Default::default() };
        let look = capture("Blue", &source, Some("aurora"), Some("steps"), None);
        assert_eq!(look.parts(), vec![Part::Palette, Part::Fx, Part::Dancer]);
        for part in look.parts() {
            let mut target = Settings { palette: "gold".into(), fx: Fx::Off, dancer_enabled: false, ..Default::default() };
            let applied = apply(&look.only(part), &mut target, &names(&["aurora"]), &names(&["steps"]));
            assert_eq!(applied.scene, None);
            assert_eq!(applied.clip.is_some(), part == Part::Dancer);
            assert_eq!(target.dancer_enabled, part == Part::Dancer);
            assert_eq!(target.palette == "ice", part == Part::Palette);
            assert_eq!(target.fx == Fx::Twist, part == Part::Fx);
            assert!(target.show_params.is_empty());
        }
        assert!(SavedLook::default().parts().is_empty());
    }

    #[test]
    fn a_partial_look_leaves_everything_else_alone() {
        let mut s = Settings::default();
        s.fx = Fx::Quad;
        s.dancer_enabled = true;
        s.dancer_size = 2.0;
        let palette_only = SavedLook { version: 1, id: "p".into(), palette: Some(other_palette()), ..Default::default() };
        let a = apply(&palette_only, &mut s, &[], &[]);
        assert_eq!(s.palette, other_palette());
        assert_eq!((s.fx, s.dancer_enabled, s.dancer_size), (Fx::Quad, true, 2.0));
        assert_eq!((a.scene, a.clip, a.skipped_scene), (None, None, None));
    }

    #[test]
    fn a_missing_scene_is_skipped_but_the_rest_still_applies() {
        // The Look came from a machine with a pack this one lacks.
        let look = SavedLook {
            version: 1,
            id: "xmas".into(),
            scene: Some("xmas/snowfall".into()),
            palette: Some(other_palette()),
            requires: vec!["xmas".into()],
            ..Default::default()
        };
        let mut s = Settings::default();
        let a = apply(&look, &mut s, &names(&["tunnel"]), &[]);
        assert_eq!(a.scene, None);
        assert_eq!(a.skipped_scene.as_deref(), Some("xmas/snowfall"));
        assert_eq!(s.palette, other_palette(), "palette still applied");
    }

    #[test]
    fn junk_values_are_ignored_not_trusted() {
        let look = SavedLook {
            version: 1,
            id: "j".into(),
            palette: Some("no-such-palette".into()),
            fx: Some(LookFx { mode: Fx::Off, amt: 99.0, auto: false }),
            dancer: Some(LookDancer { enabled: true, style: Some(999), style_auto: false, clip: Some("nope".into()), size: Some(-5.0) }),
            ..Default::default()
        };
        let mut s = Settings::default();
        let pal = s.palette.clone();
        let a = apply(&look, &mut s, &[], &names(&["real"]));
        assert_eq!(s.palette, pal, "unknown palette ignored");
        assert_eq!(s.fx_amt, 1.0, "amount clamped");
        assert_ne!(s.dancer_style, Some(999));
        assert_eq!(s.dancer_size, 0.2, "size clamped");
        assert_eq!(a.clip, None, "unknown routine ignored");
    }

    #[test]
    fn save_load_delete_round_trip_and_survive_junk_files() {
        let dir = tmp("io");
        let mut a = capture("Alpha", &Settings::default(), Some("tunnel"), None, None);
        a.slot = Some(3);
        save(&dir, &a).unwrap();
        save(&dir, &capture("beta", &Settings::default(), None, None, None)).unwrap();
        std::fs::write(dir.join("broken.look.json"), "{not json").unwrap();
        std::fs::write(dir.join("future.look.json"), r#"{"version":99,"id":"f","name":"F"}"#).unwrap();
        std::fs::write(dir.join("notes.txt"), "ignore me").unwrap();
        std::fs::write(dir.join("bom.look.json"), "\u{feff}{\"version\":1,\"id\":\"bom\",\"name\":\"Bom\"}").unwrap();

        let all = load_all(&dir);
        let ids: Vec<&str> = all.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "beta", "bom"], "sorted by name; broken/future/non-look files skipped");
        assert_eq!(by_slot(&all, 3).map(|l| l.id.as_str()), Some("alpha"));
        assert_eq!(all[0].scene.as_deref(), Some("tunnel"));

        delete(&dir, "alpha").unwrap();
        delete(&dir, "alpha").unwrap(); // already gone: fine
        assert_eq!(load_all(&dir).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hostile_id_cannot_escape_the_looks_folder() {
        let dir = tmp("escape");
        let evil = SavedLook { version: 1, id: "../../evil".into(), name: "evil".into(), ..Default::default() };
        save(&dir, &evil).unwrap();
        assert!(dir.join("evil.look.json").exists());
        assert!(!dir.parent().unwrap().join("evil.look.json").exists());
        delete(&dir, "../../evil").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_stay_unique_and_slots_are_exclusive() {
        let mk = |id: &str| SavedLook { version: 1, id: id.into(), name: id.into(), ..Default::default() };
        let mut v = vec![mk("club-red"), mk("club-red-2")];
        assert_eq!(unique_id(&v, "Club red"), "club-red-3");
        assert_eq!(unique_id(&v, "Fresh"), "fresh");

        assign_slot(&mut v, "club-red", Some(2));
        assign_slot(&mut v, "club-red-2", Some(2));
        assert_eq!(by_slot(&v, 2).map(|l| l.id.as_str()), Some("club-red-2"), "learning steals the slot");
        assert_eq!(v[0].slot, None);
        assign_slot(&mut v, "club-red-2", Some(99));
        assert_eq!(v[1].slot, None, "out-of-range slot clears it");
    }

    #[test]
    fn a_look_saved_on_auto_keeps_the_colours_on_screen() {
        // Windows test: a Look saved on "auto" stored "auto", so "Club Red" came back blue.
        let mut s = Settings::default();
        s.palette = crate::palettes::AUTO.into();
        let shown = other_palette();
        let l = capture("x", &s, None, None, Some(&shown));
        assert_eq!(l.palette.as_deref(), Some(shown.as_str()));
        // A fixed palette is kept as chosen whatever is "now" (nothing to resolve).
        s.palette = "fire".into();
        assert_eq!(capture("x", &s, None, None, Some("ocean")).palette.as_deref(), Some("fire"));
        // An unknown "now" name (a stale status) never writes a bogus palette.
        s.palette = crate::palettes::AUTO.into();
        assert_eq!(capture("x", &s, None, None, Some("nope")).palette.as_deref(), Some(crate::palettes::AUTO));
    }

    #[test]
    fn a_look_can_put_the_dancer_look_back_to_auto() {
        let mut s = Settings { dancer_style: Some(2), ..Settings::default() };
        let auto = capture("a", &Settings { dancer_style: None, ..Settings::default() }, None, None, None);
        assert!(auto.dancer.as_ref().unwrap().style_auto);
        apply(&auto, &mut s, &[], &[]);
        assert_eq!(s.dancer_style, None);
        // Old files (no style_auto) and "style: null" still mean "leave it alone".
        let old: SavedLook = serde_json::from_str(r#"{"version":1,"name":"o","dancer":{"enabled":true}}"#).unwrap();
        s.dancer_style = Some(1);
        apply(&old, &mut s, &[], &[]);
        assert_eq!(s.dancer_style, Some(1));
    }

    #[test]
    fn apply_reports_the_palette_and_effect_it_set_for_the_timeline() {
        let mut s = Settings::default();
        let look = capture("x", &Settings { palette: other_palette(), fx: Fx::Quad, fx_auto: false, ..Settings::default() }, None, None, None);
        let a = apply(&look, &mut s, &[], &[]);
        assert_eq!(a.palette, Some(other_palette()));
        assert_eq!(a.fx, Some((Fx::Quad, false)));
        let none = apply(&SavedLook { version: 1, id: "n".into(), ..Default::default() }, &mut s, &[], &[]);
        assert_eq!((none.palette, none.fx), (None, None));
    }

    #[test]
    fn duplicate_looks_get_distinct_display_names() {
        assert_eq!(unique_name("Club Red", "club-red"), "Club Red");
        assert_eq!(unique_name("Club Red", "club-red-2"), "Club Red 2");
        assert_eq!(unique_name("  Club Red ", "club-red-13"), "Club Red 13");
        assert_eq!(unique_name("Mix 2", "mix-2"), "Mix 2", "a name that already ends in a number is not a suffix");
        assert_eq!(unique_name("Mix", "mix-two"), "Mix", "only numeric suffixes");
    }

    #[test]
    fn old_files_missing_new_fields_still_load() {
        // `#[serde(default)]` everywhere: a Look written by an older or hand-edited
        // build with only a name and a palette must still read.
        let dir = tmp("old");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.look.json"), r#"{"version":1,"name":"Only palette","palette":"auto"}"#).unwrap();
        let all = load_all(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "only-palette");
        assert!(all[0].scene.is_none() && all[0].fx.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn native_variations_are_selective_and_backwards_compatible() {
    let scene = "test_look_controls";
    crate::showparams::register_native(scene, vec![]);
    let mut s = Settings::default();
    let original = capture("default", &s, Some(scene), None, None);
    s.show_params.entry(scene.into()).or_default().insert("speed".into(), 2.0);
    let fast = capture("fast", &s, Some(scene), None, None);
    s.palette = "ice".into();
    assert!(controls(&original, &mut s, scene));
    assert!(!s.show_params[scene].contains_key("speed"));
    assert!(controls(&fast, &mut s, scene));
    assert_eq!(s.show_params[scene]["speed"], 2.0);
    assert_eq!(s.palette, "ice");
    let old: SavedLook = serde_json::from_str(r#"{"scene":"test_look_controls"}"#).unwrap();
    assert!(!controls(&old, &mut s, scene));
    assert!(!controls(&original, &mut s, "other"));
}
