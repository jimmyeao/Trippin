//! Saved panel layouts and local catalogue preferences. No output state.
use super::{Desk, Pad, Settings, pad};
use crate::ai::SceneMeta;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Studio {
    pub touch: bool,
    pub monitor_height: u32,
    pub motion: bool,
    pub layouts: BTreeMap<String, Layout>,
    pub ratings: BTreeMap<String, u8>,
    pub collections: BTreeMap<String, Filter>,
    pub adaptive: bool,
    pub anticipate: bool,
    pub contrast: bool,
    pub blend: bool,
    pub attack: f32,
    pub release: f32,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    bank: usize,
    dock: usize,
    touch: bool,
    monitor_height: u32,
    motion: bool,
    pads: BTreeMap<usize, Pad>,
}
impl Layout {
    pub fn capture(s: &Settings) -> Self {
        let d = &s.desk;
        Self {
            bank: d.bank,
            dock: d.dock,
            touch: d.studio.touch,
            monitor_height: d.studio.monitor_height,
            motion: d.studio.motion,
            pads: (0..48).map(|k| (k, pad(s, k))).collect(),
        }
    }
    pub fn apply(self, d: &mut Desk) {
        d.pads = self.pads;
        d.bank = self.bank.min(5);
        d.dock = self.dock.min(3);
        d.studio.touch = self.touch;
        d.studio.monitor_height = self.monitor_height;
        d.studio.motion = self.motion;
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub energy: usize,
    pub motion: usize,
    pub colour: usize,
    pub kind: usize,
    pub stars: u8,
    pub played: usize,
}
pub const ENERGY: [&str; 4] = ["Any energy", "Calm", "Groove", "Peak"];
pub const MOTION: [&str; 4] = ["Any motion", "Gentle", "Medium", "Fast"];
pub const KIND: [&str; 9] = [
    "Any subject",
    "Flight",
    "Lasers",
    "Stage",
    "Character",
    "Spectrum",
    "Video",
    "Nature",
    "Abstract",
];
pub const COLOUR: [&str; 7] = [
    "Any colour",
    "Warm",
    "Cool",
    "Violet",
    "Green",
    "Neutral",
    "Palette",
];
pub const PLAYED: [&str; 3] = ["Any history", "Recent", "Outside recent"];

pub fn colours(description: &str) -> u8 {
    let text = description.to_lowercase();
    let mut mask = 0;
    for word in text.split(|c: char| !c.is_alphabetic()) {
        mask |= match word {
            "gold" | "golden" | "red" | "yellow" | "orange" | "amber" | "warm" | "fire"
            | "copper" | "coral" => 2,
            "blue" | "cool" | "cyan" | "navy" | "teal" | "ice" | "turquoise" | "aqua"
            | "indigo" => 4,
            "purple" | "pink" | "magenta" | "violet" | "lilac" | "lavender" => 8,
            "green" | "lime" | "emerald" | "mint" => 16,
            "white" | "black" | "grey" | "gray" | "chrome" | "silver" | "monochrome" => 32,
            "palette" => 64,
            _ => 0,
        }
    }
    mask
}
pub fn matches_kind(id: &str, m: &SceneMeta, kind: usize) -> bool {
    match kind {
        1 => m.flight,
        2 => id.contains("laser") || id.contains("beam"),
        3 => m.tags.contains("stage"),
        4 => m.tags.contains("character"),
        5 => m.tags.contains("analyser") || id.contains("spectrum"),
        6 => id.starts_with("video_"),
        7 => {
            m.tags.contains("nature")
                || matches!(
                    crate::rotation::motif(id, m),
                    "sea life" | "ocean" | "aurora" | "planet"
                )
        }
        8 => m.tags.contains("abstract"),
        _ => true,
    }
}
impl Filter {
    pub fn matches(&self, id: &str, rating: u8, recent: bool) -> bool {
        if rating < self.stars || self.played == 1 && !recent || self.played == 2 && recent {
            return false;
        }
        if self.energy == 0 && self.motion == 0 && self.kind == 0 && self.colour == 0 {
            return true;
        }
        let m = crate::ai::scene_meta(id);
        let energy = if m.energy < 0.4 {
            1
        } else if m.energy > 0.6 {
            3
        } else {
            2
        };
        let motion = match m.motion {
            Some(1 | 2) => 1,
            Some(3) => 2,
            Some(4 | 5) => 3,
            _ => 0,
        };
        (self.energy == 0 || self.energy == energy && m.rated)
            && (self.motion == 0 || self.motion == motion)
            && (self.colour == 0
                || (self.colour < COLOUR.len() && colours(&m.colour) & (1u8 << self.colour) != 0))
            && matches_kind(id, &m, self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_restores_all_banks_without_replacing_live_settings() {
        let mut s = Settings::default();
        s.favourite_scenes = vec!["aurora".into()];
        s.desk.bank = 3;
        s.desk.studio.touch = true;
        let layout = Layout::capture(&s);
        s.desk.studio.layouts.insert("Test".into(), layout);
        s.desk = serde_json::from_str(&serde_json::to_string(&s.desk).unwrap()).unwrap();
        s.favourite_scenes.clear();
        s.desk.bank = 0;
        s.desk.pickup = true;
        s.desk.studio.layouts["Test"].clone().apply(&mut s.desk);
        assert_eq!(s.desk.bank, 3);
        assert_eq!(s.desk.pads.len(), 48);
        assert!(s.desk.pickup && s.desk.studio.touch);
        assert_eq!(pad(&s, 0).target, "scene:aurora");
    }
    #[test]
    fn collections_follow_ratings_and_recent_history() {
        let f = Filter {
            stars: 4,
            played: 2,
            colour: 1,
            ..Default::default()
        };
        assert!(f.matches("cassini_drift", 4, false));
        assert!(!f.matches("cassini_drift", 3, false));
        assert!(!f.matches("cassini_drift", 5, true));
        assert_eq!(colours("palette Gold, blue-black"), 64 | 2 | 4 | 32);
    }
}
