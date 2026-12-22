//! Selection lives in the editor. Saved cues need no new IDs or fields.
use super::{Cue, Timeline};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Selection {
    pub indices: BTreeSet<usize>,
    anchor: Option<usize>,
    pub marquee: Option<(egui::Pos2, BTreeSet<usize>)>,
    pub origins: Vec<(usize, f64)>,
}

impl Selection {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn single(&mut self, i: usize) {
        self.clear();
        self.indices.insert(i);
        self.anchor = Some(i);
    }

    pub fn click(&mut self, doc: &Timeline, i: usize, toggle: bool, range: bool) {
        if range && let Some(anchor) = self.anchor {
            let a = &doc.cues[anchor];
            let b = &doc.cues[i];
            let (Some(start), Some(end)) = (doc.cue_time(a), doc.cue_time(b)) else {
                return;
            };
            if !toggle {
                self.indices.clear();
            }
            for (j, c) in doc.cues.iter().enumerate() {
                if (a.kind.track() != b.kind.track() || c.kind.track() == a.kind.track())
                    && doc
                        .cue_time(c)
                        .is_some_and(|t| (start.min(end)..=start.max(end)).contains(&t))
                {
                    self.indices.insert(j);
                }
            }
        } else if toggle {
            if self.indices.insert(i) {
                self.anchor = Some(i);
            } else {
                self.indices.remove(&i);
                self.anchor = self.indices.last().copied();
            }
        } else {
            self.single(i);
        }
    }

    pub fn delete(&mut self, doc: &mut Timeline) -> bool {
        let n = doc.cues.len();
        let mut i = 0;
        doc.cues.retain(|_| {
            let keep = !self.indices.contains(&i);
            i += 1;
            keep
        });
        self.clear();
        doc.cues.len() != n
    }

    // Carry original indices through the stable time sort. Two cues can be
    // identical after paste, so searching by value would pick the wrong copy.
    pub fn sort(&mut self, doc: &mut Timeline) {
        let mut indexed: Vec<_> = std::mem::take(&mut doc.cues)
            .into_iter()
            .enumerate()
            .collect();
        let time = |c: &Cue| doc.cue_time(c).unwrap_or(f64::MAX);
        indexed.sort_by(|(_, a), (_, b)| time(a).total_cmp(&time(b)));
        let old = std::mem::take(&mut self.indices);
        let anchor = self.anchor.take();
        for (i, (j, c)) in indexed.into_iter().enumerate() {
            if old.contains(&j) {
                self.indices.insert(i);
            }
            if anchor == Some(j) {
                self.anchor = Some(i);
            }
            doc.cues.push(c);
        }
        self.origins.clear();
    }

    pub fn begin_move(&mut self, doc: &Timeline) {
        self.origins = self
            .indices
            .iter()
            .map(|&i| (i, doc.cues[i].beat))
            .collect();
    }

    // Apply one musical offset to the original positions, never a cumulative
    // or per-cue quantisation. Keep each start on its own song, even in a mix.
    pub fn shift(&self, doc: &mut Timeline, delta: f64, snap: bool) -> bool {
        let mut d = delta;
        for &(i, beat) in &self.origins {
            let Some(c) = doc.clips.get(doc.cues[i].clip) else {
                return false;
            };
            let last = c.beat_at((c.duration_s - 0.001).max(0.0));
            d = d.clamp((-beat).min(0.0), (last - beat).max(0.0));
        }
        if snap {
            d = (d * 4.0).trunc() / 4.0;
        }
        let mut changed = false;
        for &(i, beat) in &self.origins {
            changed |= doc.cues[i].beat != beat + d;
            doc.cues[i].beat = beat + d;
        }
        changed
    }

    pub fn copy(&self, doc: &Timeline, ctx: &egui::Context, clipboard: &mut Vec<Cue>) {
        if self.indices.is_empty() {
            return;
        }
        *clipboard = self.indices.iter().map(|&i| doc.cues[i].clone()).collect();
        clipboard.sort_by(|a, b| {
            doc.cue_time(a)
                .partial_cmp(&doc.cue_time(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let json = match clipboard.as_slice() {
            [cue] => serde_json::to_string(cue),
            group => serde_json::to_string(group),
        };
        if let Ok(json) = json {
            ctx.copy_text(format!("trippin-cue\n{json}"));
        }
    }

    pub fn paste(&mut self, doc: &mut Timeline, cues: &[Cue], t: f64, snap: bool) -> bool {
        let Some((ci, c)) = doc.clip_at(t) else {
            return false;
        };
        let Some(first) = cues.first() else {
            return false;
        };
        let mut beat = c.beat_at(t - c.offset_s);
        if snap {
            beat = (beat * 4.0).round() / 4.0;
        }
        let offset = beat.max(0.0) - first.beat;
        let mut added = cues.to_vec();
        for cue in &mut added {
            let Some(target) = ci
                .checked_add(cue.clip)
                .and_then(|n| n.checked_sub(first.clip))
            else {
                return false;
            };
            let Some(clip) = doc.clips.get(target) else {
                return false;
            };
            cue.clip = target;
            cue.beat += offset;
            if cue.beat < 0.0 || !clip.contains_s(clip.cue_time(cue.beat)) {
                return false;
            }
        }
        let start = doc.cues.len();
        doc.cues.extend(added);
        self.clear();
        self.anchor = Some(start);
        self.indices.extend(start..doc.cues.len());
        self.sort(doc);
        true
    }
}

pub(super) fn read_clipboard(s: &str) -> Option<Vec<Cue>> {
    let json = s.strip_prefix("trippin-cue\n")?;
    serde_json::from_str::<Vec<Cue>>(json)
        .ok()
        .or_else(|| serde_json::from_str::<Cue>(json).ok().map(|c| vec![c]))
}

// A short cue-only history. Reset on external edits, song changes and
// re-phrasing so undo cannot apply old cue indices to different music.
#[derive(Default)]
pub(super) struct History {
    songs: Vec<std::path::PathBuf>,
    current: Vec<Cue>,
    undo: Vec<Vec<Cue>>,
    redo: Vec<Vec<Cue>>,
    dragging: bool,
}

impl History {
    pub fn reset(&mut self, doc: &Timeline) {
        *self = Self {
            songs: doc.clips.iter().map(|c| c.song.clone()).collect(),
            current: doc.cues.clone(),
            ..Default::default()
        };
    }

    pub fn sync(&mut self, doc: &Timeline) -> bool {
        if self.current == doc.cues && self.songs.iter().eq(doc.clips.iter().map(|c| &c.song)) {
            return false;
        }
        self.reset(doc);
        true
    }

    pub fn record(&mut self, doc: &Timeline, pointer_down: bool) {
        if doc.cues != self.current {
            if !self.dragging {
                if self.undo.len() == 24 {
                    self.undo.remove(0);
                }
                self.undo.push(std::mem::take(&mut self.current));
            }
            self.redo.clear();
            self.current.clone_from(&doc.cues);
            self.dragging = pointer_down;
        }
        self.dragging &= pointer_down;
    }

    pub fn restore(&mut self, doc: &mut Timeline, redo: bool) -> bool {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(previous) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut self.current, previous));
        doc.cues.clone_from(&self.current);
        self.dragging = false;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::CueKind;

    fn timeline() -> Timeline {
        let mut d = Timeline::default();
        d.clips.push(super::super::tests::test_clip());
        for (beat, kind) in [
            (0.0, CueKind::NextScene),
            (1.125, CueKind::Dancer(true)),
            (4.0, CueKind::NextScene),
            (8.0, CueKind::NextScene),
        ] {
            d.cues.push(Cue {
                clip: 0,
                beat,
                beats: 1.0,
                kind,
            });
        }
        d
    }

    #[test]
    fn range_toggle_and_group_drag_keep_musical_offsets() {
        let mut d = timeline();
        let mut s = Selection::default();
        s.single(0);
        s.click(&d, 2, false, true);
        assert_eq!(s.indices, BTreeSet::from([0, 2]));
        s.click(&d, 0, true, false);
        s.click(&d, 1, true, false);
        s.begin_move(&d);
        s.shift(&mut d, -10.0, false);
        assert_eq!((d.cues[1].beat, d.cues[2].beat), (0.0, 2.875));
        s.shift(&mut d, 12.0, true);
        s.sort(&mut d);
        assert_eq!(s.indices, BTreeSet::from([2, 3]));
        assert_eq!((d.cues[2].beat, d.cues[3].beat), (13.125, 16.0));
        assert_eq!(d.cues[2].kind, CueKind::Dancer(true));
        s.begin_move(&d);
        s.shift(&mut d, 400.0, true);
        assert_eq!(d.cues[3].beat, 119.75);
    }

    #[test]
    fn paste_is_atomic_and_selects_only_new_copies() {
        let mut d = timeline();
        let original = d.cues.clone();
        let mut s = Selection::default();
        let group = &original[..2];
        let encode = |v| format!("trippin-cue\n{v}");
        assert_eq!(
            read_clipboard(&encode(serde_json::to_string(group).unwrap())).unwrap(),
            group
        );
        assert_eq!(
            read_clipboard(&encode(serde_json::to_string(&original[0]).unwrap())).unwrap(),
            original[..1]
        );
        assert!(!s.paste(&mut d, group, 69.8, true));
        assert_eq!(d.cues, original);
        assert!(s.paste(&mut d, group, 10.0, true));
        assert_eq!(s.indices, BTreeSet::from([1, 3]));
        s.delete(&mut d);
        assert_eq!(d.cues, original);
    }

    #[test]
    fn undo_coalesces_drag_and_resets_on_song_change() {
        let mut d = timeline();
        let mut h = History::default();
        h.sync(&d);
        for beat in [1.0, 2.0, 3.0] {
            d.cues[0].beat = beat;
            h.record(&d, true);
        }
        h.record(&d, false);
        assert!(h.restore(&mut d, false));
        assert_eq!(d.cues[0].beat, 0.0);
        assert!(h.restore(&mut d, true));
        assert_eq!(d.cues[0].beat, 3.0);
        d.clips[0].song = "other.wav".into();
        assert!(h.sync(&d));
        assert!(!h.restore(&mut d, false));
    }
}
