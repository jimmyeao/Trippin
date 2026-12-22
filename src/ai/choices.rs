//! Limits for newly generated shows. Live rotation and hand-authored shows
//! have their own controls.
use super::{Cue, CueKind, Fx};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub disabled_scenes: BTreeSet<String>,
    pub disabled_fx: Vec<Fx>,
    pub disable_auto_fx: bool,
}

pub fn available(scene: &str, camera: bool) -> bool {
    !scene.starts_with("unity_")
        && (!scene.starts_with("camera_") || camera)
        && crate::video::scene_ready(scene)
}

impl Choices {
    pub fn auto_allowed(&self) -> bool {
        // Auto draws from the live FX pool at playback time, even after
        // saving or moving the show to another machine.
        !self.disable_auto_fx && self.disabled_fx.is_empty()
    }

    pub fn fx_prompt(&self) -> (String, String) {
        let mut names = vec!["off"];
        let mut descriptions = Vec::new();
        for (fx, name, about) in [
            (Fx::MirrorX, "mirror_x", "horizontal mirror"),
            (Fx::MirrorY, "mirror_y", "vertical mirror"),
            (Fx::Quad, "quad", "four-way mirror"),
            (Fx::Kaleido6, "kaleido6", "sixfold kaleidoscope for peaks"),
            (Fx::Kaleido8, "kaleido8", "eightfold kaleidoscope for peaks"),
            (Fx::GlassRibs, "glass_ribs", "fluted glass refraction"),
            (Fx::GlassFan, "glass_fan", "fan refraction for breakdowns"),
            (Fx::FlyEye, "fly_eye", "honeycomb lens"),
            (
                Fx::Anamorphic,
                "anamorphic",
                "cinematic blue streaks, safe on clean scenes",
            ),
            (Fx::Melt, "melt", "dripping image"),
            (Fx::Pixels, "pixels", "retro pixelation"),
            (Fx::Tiles, "tiles", "glitchy tile breakup"),
            (Fx::Twist, "twist", "spiral around the centre"),
        ] {
            if !self.disabled_fx.contains(&fx) {
                names.push(name);
                descriptions.push(format!("{name} ({about})"));
            }
        }
        if self.auto_allowed() {
            names.push("auto");
        }
        let guidance = if descriptions.is_empty() {
            "Keep transform fx off throughout. Text animations are independent.".into()
        } else {
            format!(
                "Use 1-3 short stretches on suitable scenes. Vary families and prefer named effects. Reset fx to \"off\" next block. Check every cut. Keep transforms off under text and on clean scenes (footage, lasers, beams, stage rigs) unless explicitly safe. Choices are {}.",
                descriptions.join(", ")
            )
        };
        (format!("\"{}\"", names.join("\"|\"")), guidance)
    }

    // Apply after the model, raw cue parser and local passes (including
    // automatic drop bursts and FX restorations after lyrics).
    pub fn enforce(&self, cues: &mut Vec<Cue>, scenes: &[String], clips: usize) {
        let restrict_scenes = !self.disabled_scenes.is_empty();
        if !restrict_scenes && self.auto_allowed() {
            return;
        }
        let mut opening = Vec::new();
        for clip in 0..clips {
            let start = |kind| Cue {
                clip,
                beat: 0.0,
                beats: 4.0,
                kind,
            };
            if !self.auto_allowed() {
                // A show can start with the live rig's previous transform.
                opening.push(start(CueKind::Fx(Fx::Off)));
            }
            if restrict_scenes
                && !cues.iter().any(|c| {
                    c.clip == clip
                        && c.beat <= 0.0
                        && matches!(&c.kind, CueKind::Scene(n) if scenes.contains(n))
                })
                && let Some(scene) = scenes.iter().find(|n| *n != "void")
            {
                opening.push(start(CueKind::Scene(scene.clone())));
            }
        }
        cues.retain_mut(|c| {
            match &c.kind {
                CueKind::FxAuto(true) if !self.auto_allowed() => c.kind = CueKind::Fx(Fx::Off),
                CueKind::Fx(f) if self.disabled_fx.contains(f) => c.kind = CueKind::Fx(Fx::Off),
                CueKind::Scene(n) if restrict_scenes => return scenes.contains(n),
                CueKind::NextScene
                | CueKind::PrevScene
                | CueKind::Mode(crate::config::Mode::Auto)
                    if restrict_scenes =>
                {
                    return false;
                }
                _ => {}
            }
            true
        });
        cues.splice(0..0, opening);
        cues.sort_by(|a, b| a.clip.cmp(&b.clip).then_with(|| a.beat.total_cmp(&b.beat)));
        if !self.auto_allowed() {
            // Keep the final transform at each beat and eliminate repeated
            // resets. Otherwise moving one block exposes a second Off below it.
            let mut next = None;
            cues.reverse();
            cues.retain(|c| match c.kind {
                CueKind::FxAuto(false) => false,
                CueKind::Fx(_) => next.replace((c.clip, c.beat)) != Some((c.clip, c.beat)),
                _ => true,
            });
            cues.reverse();
            let mut last = None;
            cues.retain(|c| match c.kind {
                CueKind::Fx(f) => last.replace((c.clip, f)) != Some((c.clip, f)),
                _ => true,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;

    #[test]
    fn choices_round_trip_and_do_not_edit_live_controls() {
        let mut settings = Settings::default();
        let live = settings.disabled_scenes.clone();
        let skip = settings.fx_auto_skip.clone();
        settings.ai_choices.disabled_scenes.insert("aurora".into());
        settings.ai_choices.disabled_fx.push(Fx::MirrorX);
        let json = serde_json::to_string(&settings).unwrap();
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.ai_choices, settings.ai_choices);
        assert_eq!(loaded.disabled_scenes, live);
        assert_eq!(loaded.fx_auto_skip, skip);
        assert_eq!(
            serde_json::from_str::<Settings>("{}").unwrap().ai_choices,
            Choices::default()
        );
    }

    #[test]
    fn prompt_only_offers_enabled_transforms() {
        let mut choices = Choices::default();
        let names = choices.fx_prompt().0;
        let offered: Vec<_> = names
            .split('|')
            .filter_map(|n| Fx::from_name(n.trim_matches('"')))
            .collect();
        assert_eq!(offered, Fx::ALL);
        assert!(names.contains("\"auto\""));
        choices.disabled_fx.push(Fx::MirrorX);
        let prompt = super::super::system_prompt(&choices);
        assert!(!prompt.contains("mirror_x"));
        assert!(prompt.contains("mirror_y"));
        assert!(!choices.fx_prompt().0.contains("\"auto\""));
        choices.disabled_fx = Fx::ALL[1..].to_vec();
        assert_eq!(choices.fx_prompt().0, "\"off\"");
    }

    #[test]
    fn disabled_scene_manual_fx_and_local_auto_bursts_cannot_leak() {
        let mut choices = Choices::default();
        choices.disabled_scenes.insert("aurora".into());
        choices.disabled_fx.push(Fx::MirrorX);
        let mut cues: Vec<Cue> = [
            CueKind::Scene("aurora".into()),
            CueKind::Fx(Fx::MirrorX),
            CueKind::FxAuto(true),
            CueKind::Fx(Fx::Twist),
            CueKind::NextScene,
            CueKind::PrevScene,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, kind)| Cue {
            clip: 0,
            beat: i as f64,
            beats: 1.0,
            kind,
        })
        .collect();
        choices.enforce(&mut cues, &["void".into(), "plasma".into()], 2);
        assert!(
            cues.iter()
                .all(|c| matches!(&c.kind,CueKind::Scene(n) if n=="plasma")
                    || matches!(c.kind, CueKind::Fx(Fx::Off | Fx::Twist)))
        );
        assert!(
            cues.iter()
                .any(|c| matches!(c.kind, CueKind::Fx(Fx::Twist)))
        );
        for clip in 0..2 {
            assert!(cues.iter().any(|c| c.clip == clip
                && c.beat == 0.0
                && matches!(c.kind, CueKind::Fx(Fx::Off))));
            assert!(cues.iter().any(|c| c.clip == clip
                && c.beat == 0.0
                && matches!(&c.kind,CueKind::Scene(n) if n=="plasma")));
        }
    }
}
