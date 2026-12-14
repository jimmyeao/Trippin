//! Teaching the AI show builder by example: a timeline show the owner made
//! by hand is written out block by block next to the music (each block's
//! kind, energy and the lines sung in it) and saved in
//! `<data dir>/ai_examples`. `ai::build_show` puts the most recent ones in
//! the system prompt, so the model learns the owner's taste: pacing, which
//! scenes and dancer clips they reach for and when, how lyrics go on screen.

use crate::timeline::{CueKind, Timeline};
use anyhow::{Result, anyhow};
use std::fmt::Write as _;
use std::path::PathBuf;

/// At most this many examples go in a request, newest first.
const MAX_EXAMPLES: usize = 2;
/// And at most this many characters of each.
const MAX_CHARS: usize = 9000;

pub fn examples_dir() -> PathBuf {
    crate::config::data_dir().join("ai_examples")
}

fn file_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' })
        .collect();
    format!("{}.txt", s.trim())
}

/// One cue in a few words.
fn describe(kind: &CueKind, beats: f64) -> Option<String> {
    let low = |s: String| s.to_lowercase();
    Some(match kind {
        CueKind::Scene(s) => format!("scene {s}"),
        CueKind::Dancer(b) => format!("dancer {}", if *b { "on" } else { "off" }),
        CueKind::Clip(c) => format!("dancer {c}"),
        CueKind::Look(Some(i)) => format!(
            "look {}",
            ["shadow", "neon", "strobe", "comic", "wire"].get(*i).copied().unwrap_or("?")
        ),
        CueKind::Look(None) => "look auto".into(),
        CueKind::Trails(b) => format!("trails {}", if *b { "on" } else { "off" }),
        CueKind::Canon(t) => low(format!("canon {t:?}")),
        CueKind::Blackout(true) => format!("blackout {beats:.1} beats"),
        CueKind::Strobe(true) => format!("strobe {beats:.1} beats"),
        CueKind::FadeOut => format!("fade out over {beats:.1} beats"),
        CueKind::Fx(f) => low(format!("fx {f:?}")),
        CueKind::FxAuto(b) => format!("fx auto {}", if *b { "on" } else { "off" }),
        CueKind::Palette(p) => format!("palette {p}"),
        CueKind::Finish(f) => format!("finish {}", f.describe()),
        CueKind::Transition(t) => format!("transition {}", t.name()),
        CueKind::Echo(a) => format!("echo build to {a:.1} over {beats:.1} beats"),
        CueKind::Accent(n) => format!("accent {n} for {beats:.1} beats"),
        CueKind::Drive(x) => format!("drive up to {x:.1}x over {beats:.1} beats"),
        CueKind::Text(t) => format!(
            "text \"{}\" for {beats:.2} beats {}",
            t.text,
            low(format!("({:?}, {:?}, {:?}, fx {:?})", t.style, t.pos, t.anim, t.fx))
        ),
        CueKind::NextScene => "next scene".into(),
        CueKind::NextClip => "next dancer clip".into(),
        CueKind::NextLook => "next look".into(),
        _ => return None,
    })
}

/// A show written out for the model, block by block.
pub fn example_text(tl: &Timeline, online: bool) -> Result<String> {
    if tl.clips.is_empty() {
        return Err(anyhow!("the show has no songs"));
    }
    let mut out = String::new();
    for (ci, clip) in tl.clips.iter().enumerate() {
        let song = crate::song::load(&clip.song)?;
        let a = crate::ai::analyze_song(ci, &song, clip.bpm, clip.first_beat, &clip.beat_times, &clip.phrases);
        let (env, fps) = crate::ai::vocal_curve(&song);
        let ly = crate::lyrics::for_song(&clip.song, &env, fps, online)
            .ok()
            .flatten()
            .map(|l| crate::lyrics::shifted(l, clip.lyrics_shift_s));
        let beat_of = |t: f64| clip.beat_at(t);
        let _ = writeln!(out, "SHOW \"{}\" ({:.0} BPM, {} bars)", clip.name, clip.bpm, a.bars);
        let mut cues: Vec<_> = tl.cues.iter().filter(|c| c.clip == ci).collect();
        cues.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        let mut scene = String::new();
        // Pacing: bars per scene change by kind of block.
        let mut pace: Vec<(String, f64, usize)> = Vec::new();
        for (kind, s, e) in &a.blocks {
            let (b0, b1) = (*s as f64 * 4.0, (*e + 1) as f64 * 4.0);
            let n = cues.iter().filter(|c| c.beat >= b0 && c.beat < b1 && matches!(c.kind, CueKind::Scene(_))).count();
            match pace.iter_mut().find(|p| p.0 == *kind) {
                Some(p) => {
                    p.1 += (b1 - b0) / 4.0;
                    p.2 += n;
                }
                None => pace.push((kind.clone(), (b1 - b0) / 4.0, n)),
            }
        }
        let pace_line: Vec<String> = pace
            .iter()
            .map(|(k, bars, n)| match n {
                0 => format!("{k}: no change in {bars:.0} bars"),
                _ => format!("{k}: a new scene every {:.1} bars", bars / *n as f64),
            })
            .collect();
        let _ = writeln!(out, "PACING (the owner's scene changes): {}", pace_line.join("; "));
        for (bi, (kind, s, e)) in a.blocks.iter().enumerate() {
            let (b0, b1) = (*s as f64 * 4.0, (*e + 1) as f64 * 4.0);
            let first = bi == 0;
            let energy = crate::ai::block_energy(&a, *s, *e);
            let _ = write!(out, "block {bi} {kind} (bars {s}-{e}, energy {energy:.1})");
            if let Some(l) = ly.as_ref().filter(|l| l.placed) {
                let sung: Vec<String> = l
                    .lines
                    .iter()
                    .filter(|ln| {
                        let b = beat_of(ln.t0);
                        b >= b0 && b < b1
                    })
                    .map(|ln| format!("@{:.1} \"{}\"", beat_of(ln.t0) - b0, ln.text))
                    .collect();
                if !sung.is_empty() {
                    let _ = write!(out, " sung: {}", sung.join(" "));
                }
            }
            let mine: Vec<String> = cues
                .iter()
                .filter(|c| (c.beat >= b0 || first) && c.beat < b1)
                .filter_map(|c| {
                    if let CueKind::Scene(s) = &c.kind {
                        scene = s.clone();
                    }
                    describe(&c.kind, c.beats).map(|d| format!("@{:.2} {d}", (c.beat - b0).max(0.0)))
                })
                .collect();
            if mine.is_empty() {
                let _ = writeln!(out, " | owner: (holds {})", if scene.is_empty() { "nothing" } else { &scene });
            } else {
                let _ = writeln!(out, " | owner: {}", mine.join("; "));
            }
        }
        // Cues past the last block (an outro blackout, say).
        let end = a.blocks.last().map_or(0.0, |(_, _, e)| (*e + 1) as f64 * 4.0);
        let tail: Vec<String> = cues
            .iter()
            .filter(|c| c.beat >= end)
            .filter_map(|c| describe(&c.kind, c.beats).map(|d| format!("@beat {:.1} {d}", c.beat)))
            .collect();
        if !tail.is_empty() {
            let _ = writeln!(out, "after the last block | owner: {}", tail.join("; "));
        }
    }
    Ok(out)
}

/// Save a show as an example (replacing an earlier copy of the same show).
pub fn learn(tl: &Timeline, online: bool) -> Result<PathBuf> {
    let text = example_text(tl, online)?;
    std::fs::create_dir_all(examples_dir())?;
    let p = examples_dir().join(file_name(&tl.name));
    std::fs::write(&p, text)?;
    Ok(p)
}

fn files() -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(examples_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v
}

pub fn count() -> usize {
    files().len()
}

pub fn forget_all() {
    for (_, p) in files() {
        let _ = std::fs::remove_file(p);
    }
}

/// The newest examples for the system prompt ("" when there are none).
pub fn prompt_examples() -> String {
    let mut out = String::new();
    for (_, p) in files().into_iter().take(MAX_EXAMPLES) {
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        let t: String = if t.chars().count() > MAX_CHARS {
            t.chars().take(MAX_CHARS).collect::<String>() + "\n…(cut)\n"
        } else {
            t
        };
        out.push_str(&t);
        out.push('\n');
    }
    if out.is_empty() {
        return out;
    }
    format!(
        "\n\nSHOWS THE OWNER MADE BY HAND. Learn their taste from these and design in the same \
spirit: how often they cut, which scenes and dancer clips they reach for in which kind of \
block, when they strobe or black out, and how lyric words go on screen (which words, when, \
how long, which style). Each line is one block of that song: its kind and energy, the lines \
sung in it (@ = beat offset into the block), then what the owner did (@ = beat offset into \
the block). unity_* scenes are 3D shows you can't use: where the owner used one, pick a \
scene of similar energy and feel. Follow the style, don't copy the scene list.\n\n{out}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSpec;

    #[test]
    fn cues_read_as_words() {
        assert_eq!(describe(&CueKind::Scene("cathedral".into()), 4.0).unwrap(), "scene cathedral");
        assert_eq!(describe(&CueKind::Strobe(true), 3.0).unwrap(), "strobe 3.0 beats");
        assert_eq!(describe(&CueKind::Look(Some(3)), 1.0).unwrap(), "look comic");
        let t = TextSpec { text: "T".into(), ..Default::default() };
        let d = describe(&CueKind::Text(t), 1.25).unwrap();
        assert!(d.starts_with("text \"T\" for 1.25 beats ("), "{d}");
        assert!(describe(&CueKind::TextOff(0), 1.0).is_none());
    }
}
