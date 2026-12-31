//! One-shot venue clock. Playback never follows BPM or the show transport.
use crate::nye_media::{self, Decoder};
use anyhow::{Result, ensure};
use chrono::{DateTime, Datelike, Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::{fs, sync::Arc, time::Instant};

const FORMAT: &str = "%Y-%m-%d %H:%M:%S %:z";
const COUNT: i64 = 10_000;
const END: i64 = 20_000;

#[derive(Clone, Default)]
pub struct Status {
    pub message: String,
    pub busy: bool,
    pub live: bool,
    pub preview: Option<Arc<egui::ColorImage>>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Arm,
    Rehearse,
    Start,
}

pub enum Command {
    Begin(Mode, String, i64, String, bool),
    Cancel,
}

#[derive(Clone, Serialize, Deserialize)]
struct Event {
    label: String,
    start: i64,
    year: i32,
    folder: String,
    latency: i64,
    started: bool,
    finished: bool,
}

impl Event {
    fn new(label: String, latency: i64, folder: String) -> Result<Self> {
        let t = DateTime::parse_from_str(label.trim(), FORMAT)?;
        ensure!(
            (1000..=9999).contains(&t.year()) && (-2000..=2000).contains(&latency),
            "Check the year and delay"
        );
        Ok(Self {
            label: t.format(FORMAT).to_string(),
            year: t.year(),
            start: t.timestamp_millis() - COUNT - latency,
            folder,
            latency,
            started: false,
            finished: false,
        })
    }

    fn save(&self) -> Result<()> {
        let dir = crate::config::data_dir();
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("nye.json.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, dir.join("nye.json"))?;
        Ok(())
    }

    fn resumable(&self, wall: i64) -> bool {
        !self.finished
            && wall < self.start.saturating_add(END)
            && (!self.started || wall >= self.start)
    }
}

pub(crate) fn next_midnight() -> String {
    let now = Local::now();
    Local
        .with_ymd_and_hms(now.year() + 1, 1, 1, 0, 0, 0)
        .earliest()
        .map(|date| date.format(FORMAT).to_string())
        .unwrap_or_default()
}

#[derive(Default)]
struct Clock {
    origin: Option<(Instant, i64)>,
}

impl Clock {
    fn elapsed(&mut self, wall: i64, now: Instant, start: i64) -> i64 {
        let delta = wall.saturating_sub(start);
        if let Some((time, ms)) = self.origin {
            let running = ms.saturating_add(now.duration_since(time).as_millis() as i64);
            if delta <= running {
                return running;
            }
        }
        if delta >= 0 {
            self.origin = Some((now, delta));
        }
        delta
    }
}

fn frame(ms: i64) -> Option<usize> {
    (0..END).contains(&ms).then(|| (ms * 60 / 1000) as usize)
}

struct Session {
    mode: Mode,
    event: Event,
    clock: Clock,
    decoders: Option<[Decoder; 2]>,
    last: [Option<usize>; 2],
    portrait: bool,
    preview_at: Option<usize>,
}

impl Session {
    fn new(mode: Mode, event: Event, portrait: bool) -> Self {
        Self {
            mode,
            event,
            portrait,
            clock: Clock::default(),
            decoders: None,
            last: [None; 2],
            preview_at: None,
        }
    }

    fn tick(
        &mut self,
        wall: i64,
        now: Instant,
        status: &mut Status,
        mut upload: impl FnMut(u32, &[u8]),
    ) -> Result<bool> {
        let ev = &mut self.event;
        let mut ms = if self.mode == Mode::Arm {
            self.clock.elapsed(wall, now, ev.start)
        } else {
            0
        };
        if ms >= END {
            return Ok(false);
        }
        if ms < -20_000 {
            status.message = format!("Armed · {} · {:+} ms", ev.label, ev.latency);
            return Ok(true);
        }
        let pair = self.decoders.get_or_insert_with(|| {
            [false, true].map(|v| Decoder::start(nye_media::path(&ev.folder, v), ev.year, v))
        });
        if self.mode != Mode::Arm && ev.started {
            ms = self.clock.elapsed(wall, now, ev.start);
            if ms >= END {
                return Ok(false);
            }
        }
        let i = frame(ms).unwrap_or_default();
        for decoder in pair.iter_mut() {
            decoder.poll(i)?;
        }
        if !pair.iter().all(Decoder::ready) {
            status.message = "Preparing both films…".into();
            return Ok(true);
        }
        if self.mode != Mode::Arm && !ev.started {
            ev.start = wall;
            self.clock.elapsed(wall, now, wall);
        }
        if ms >= 0 && !ev.started {
            ev.started = true;
            if self.mode == Mode::Arm {
                ev.save()?;
            }
        }
        if self.mode == Mode::Rehearse {
            if self.preview_at != Some(i / 4) {
                let (_, pixels) = pair[self.portrait as usize].frame(i);
                status.preview = Some(Arc::new(nye_media::thumbnail(pixels, self.portrait)));
                self.preview_at = Some(i / 4);
            }
            status.message = "Rehearsal · panel only".into();
        } else {
            for (slot, d) in pair.iter().enumerate() {
                let (n, pixels) = d.frame(i);
                if self.last[slot] != Some(n) {
                    upload(slot as u32, pixels);
                    self.last[slot] = Some(n);
                }
            }
            status.live = ms >= 0;
            status.message = if ms < 0 {
                format!("Ready · {} · {:+} ms", ev.label, ev.latency)
            } else if ms < COUNT {
                format!("On air · {}", (COUNT - ms + 999) / 1000)
            } else {
                format!("On air · Happy New Year {}", ev.year)
            };
        }
        Ok(true)
    }
}

#[derive(Default)]
pub struct Player {
    pub status: Status,
    session: Option<Session>,
    last_bar: Option<i64>,
}

impl Player {
    pub fn load() -> Self {
        let mut player = Self::default();
        let path = crate::config::data_dir().join("nye.json");
        if !path.exists() {
            return player;
        }
        match fs::read(path)
            .map_err(anyhow::Error::from)
            .and_then(|b| Ok(serde_json::from_slice::<Event>(&b)?))
        {
            Ok(mut event) if !event.finished => {
                if event.resumable(Utc::now().timestamp_millis()) {
                    player.session = Some(Session::new(Mode::Arm, event, false));
                    player.status.busy = true;
                } else {
                    event.finished = true;
                    if let Err(e) = event.save() {
                        player.status.message = e.to_string();
                    }
                }
            }
            Err(e) => player.status.message = format!("Could not restore countdown · {e}"),
            _ => {}
        }
        player
    }

    fn stop(&mut self, mut message: String) {
        if let Some(mut s) = self.session.take() {
            if s.mode == Mode::Arm {
                s.event.finished = true;
                if let Err(e) = s.event.save() {
                    message = format!("Stopped · could not save cancellation · {e}");
                }
            }
        }
        self.status = Status {
            message,
            ..Default::default()
        };
    }

    pub fn command(&mut self, command: Command) {
        let Command::Begin(mode, label, latency, folder, portrait) = command else {
            self.stop("Cancelled".into());
            return;
        };
        if self.session.is_some() {
            return;
        }
        let begin = || -> Result<Session> {
            let event = Event::new(label, latency, folder)?;
            for vertical in [false, true] {
                let path = nye_media::path(&event.folder, vertical);
                ensure!(
                    path.is_file(),
                    "Missing {} · select the folder with both .tvid files",
                    path.display()
                );
            }
            if mode == Mode::Arm {
                ensure!(
                    event.resumable(Utc::now().timestamp_millis()),
                    "This event has ended"
                );
                event.save()?;
            }
            Ok(Session::new(mode, event, portrait))
        };
        match begin() {
            Ok(session) => {
                self.session = Some(session);
                self.status.busy = true;
            }
            Err(e) => self.status.message = e.to_string(),
        }
    }

    pub fn tick(&mut self, now: Instant, bar: Option<i64>, upload: impl FnMut(u32, &[u8])) {
        let Some(session) = &mut self.session else {
            return;
        };
        let wall = Utc::now().timestamp_millis();
        let continuing_bar = bar.is_some() && bar == self.last_bar;
        self.last_bar = bar;
        match session.tick(wall, now, &mut self.status, upload) {
            Ok(true) => {}
            // The film fades to a gold year on black. Hold that card until
            // the next downbeat, with a hard limit even if the beat stalls.
            Ok(false)
                if self.status.live
                    && continuing_bar
                    && session.clock.elapsed(wall, now, session.event.start) < END + 2000 => {}
            Ok(false) => self.stop("Finished".into()),
            Err(e) => self.stop(format!("Countdown stopped · {e}")),
        }
    }
}

#[derive(Clone)]
struct Form {
    expanded: bool,
    target: String,
    folder: String,
    latency: i64,
    portrait: bool,
    texture: Option<egui::TextureHandle>,
    films: Option<(String,Arc<std::sync::OnceLock<String>>)> ,
}

pub fn panel(ui: &mut egui::Ui, status: &Status, commands: &mut Vec<crate::panel::UiCommand>) {
    use crate::panel::UiCommand::Countdown;
    let id = egui::Id::unique("venue-form");
    let mut form = ui
        .data_mut(|d| d.get_temp::<Form>(id))
        .unwrap_or_else(|| Form {
            expanded: false,
            target: next_midnight(),
            folder: String::new(),
            latency: 0,
            portrait: false,
            texture: None,
            films: None,
        });
    let gold = egui::Color32::from_rgb(244, 199, 110);
    ui.horizontal_wrapped(|ui| {
        if status.busy && status.preview.is_none() {
            ui.colored_label(gold, egui::RichText::new("New Year countdown").strong());
        } else {
            let title = match (form.expanded, status.busy) {
                (true, _) => "New Year countdown · Hide",
                (false, true) => "New Year countdown · Show",
                (false, false) => "New Year countdown · Set up",
            };
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(title).color(gold).strong())
                        .fill(egui::Color32::from_rgb(49, 40, 25))
                        .stroke(egui::Stroke::new(1., gold.gamma_multiply(0.6)))
                        .min_size(egui::vec2(0., 26.)),
                )
                .clicked()
            {
                form.expanded = !form.expanded;
            }
        }
        if status.busy {
            if ui.button("Cancel countdown").clicked() {
                commands.push(Countdown(Command::Cancel));
            }
            ui.strong(&status.message);
        } else {
            ui.strong("Not armed");
            if let Ok(date) = DateTime::parse_from_str(form.target.trim(), FORMAT) {
                ui.label(date.format("%-d %b %Y · %H:%M:%S UTC%:z").to_string());
            } else {
                ui.label("Check the venue time");
            }
            if !form.expanded && ui.button("Rehearse off air").clicked() {
                form.expanded = true;
                commands.push(Countdown(Command::Begin(
                    Mode::Rehearse,
                    form.target.clone(),
                    form.latency,
                    form.folder.clone(),
                    form.portrait,
                )));
            }
        }
    });
    if !status.busy && !status.message.is_empty() {
        ui.label(&status.message);
    }
    if form.expanded && (!status.busy || status.preview.is_some()) {
        ui.vertical(|ui| {
            if status.busy {
                if let Some(pixels) = &status.preview {
                    let image = (**pixels).clone();
                    if let Some(tex) = &mut form.texture {
                        tex.set(image, egui::TextureOptions::LINEAR);
                    } else {
                        form.texture = Some(ui.ctx().load_texture(
                            "nye-rehearse",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                    if let Some(tex) = &form.texture {
                        ui.image((tex.id(), tex.resolution_vec2()));
                    }
                }
                return;
            }
            form.texture = None;
            ui.horizontal_wrapped(|ui| {
                ui.label("Reveal at");
                ui.add(egui::TextEdit::singleline(&mut form.target).desired_width(218.0));
                if ui.button("Local midnight").clicked() {
                    form.target = next_midnight();
                }
                ui.label("Output delay");
                ui.add(
                    egui::DragValue::new(&mut form.latency)
                        .range(-2000..=2000)
                        .suffix(" ms"),
                );
            });
            ui.small(
            "Use venue date, 24-hour time and UTC offset. Positive delay starts playback earlier.",
        );
            ui.horizontal_wrapped(|ui| {
                ui.label("Films");
                ui.add(
                    egui::TextEdit::singleline(&mut form.folder)
                        .desired_width(315.)
                        .hint_text("Default · nye folder in Trippin data"),
                );
                ui.checkbox(&mut form.portrait, "Portrait preview");
            });
            // Check the selected folder on demand. A network path must never
            // be probed on every redraw while the panel holds settings.
            ui.horizontal_wrapped(|ui| {
                if ui.button("Check both films").clicked() {
                    let result=Arc::new(std::sync::OnceLock::new());
                    let folder=form.folder.clone();
                    form.films=Some((folder.clone(),result.clone()));
                    std::thread::spawn(move || {
                        let files=[false,true].map(|v| nye_media::path(&folder,v));
                        let _=result.set(match files.iter().find(|p|!p.is_file()){
                            Some(p)=>format!("Missing film · {}",p.display()),
                            None=>"Both films found · Rehearse off air to check playback".into(),
                        });
                    });
                }
                if let Some((dir,result))=&form.films && *dir==form.folder {
                    ui.small(result.get().map_or("Checking…",String::as_str));
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (text, mode) in [
                    ("Rehearse off air", Mode::Rehearse),
                    ("Arm once", Mode::Arm),
                    ("Start live now", Mode::Start),
                ] {
                    if ui.button(text).clicked() {
                        commands.push(Countdown(Command::Begin(
                            mode,
                            form.target.clone(),
                            form.latency,
                            form.folder.clone(),
                            form.portrait,
                        )));
                    }
                }
                ui.small("Live takes over every output, including Manual and shows.");
            });
        });
    }
    ui.data_mut(|d| d.insert_temp(id, form));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn venue_year_latency_and_frame_edges() {
        let event = Event::new("2032-01-01 00:00:00 +05:30".into(), 150, String::new()).unwrap();
        assert_eq!(event.year, 2032);
        let utc = Utc.with_ymd_and_hms(2031, 12, 31, 18, 30, 0).unwrap();
        assert_eq!(utc.timestamp_millis() - event.start, 10150);
        assert_eq!(frame(-1), None);
        assert_eq!(frame(0), Some(0));
        assert_eq!(frame(9999), Some(599));
        assert_eq!(frame(10000), Some(600));
        assert_eq!(frame(19999), Some(1199));
        assert_eq!(frame(20000), None);
    }

    #[test]
    fn restart_cancel_and_clock_correction() {
        let mut event = Event::new("2027-01-01 00:00:00 +00:00".into(), 0, String::new()).unwrap();
        let t = event.start;
        assert!(event.resumable(t - 50_000));
        event.started = true;
        let mut restored: Event =
            serde_json::from_slice(&serde_json::to_vec(&event).unwrap()).unwrap();
        assert!(!restored.resumable(t - 1));
        assert!(restored.resumable(t + 9234));
        assert!(!restored.resumable(t + END));
        restored.finished = true;
        assert!(!restored.resumable(t + 9234));
        let mut c = Clock::default();
        let now = Instant::now();
        assert_eq!(frame(c.elapsed(t + 9234, now, t)), Some(554));
        assert_eq!(
            frame(c.elapsed(t - 2000, now + Duration::from_secs(1), t)),
            Some(614)
        );
        assert_eq!(
            frame(c.elapsed(t + END, now + Duration::from_secs(2), t)),
            None
        );
    }
}

#[test]
#[ignore = "Needs the two untracked Alice masters in the nye folder"]
fn rehearses_off_air_then_takes_both_outputs() {
    let mut player = Player::default();
    for mode in [Mode::Rehearse, Mode::Start] {
        player.command(Command::Begin(
            mode,
            next_midnight(),
            0,
            String::new(),
            false,
        ));
        let now = Instant::now();
        let mut uploads = [0; 2];
        while player.status.preview.is_none() && !player.status.live {
            player.tick(Instant::now(), None, |slot, _| uploads[slot as usize] += 1);
            assert!(
                player.status.busy && now.elapsed().as_secs() < 10,
                "{}",
                player.status.message
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if mode == Mode::Rehearse {
            assert_eq!(uploads, [0, 0]);
            assert!(!player.status.live);
        } else {
            assert_eq!(uploads, [1, 1]);
            let session = player.session.as_mut().unwrap();
            let start = session.event.start;
            let mut status = Status::default();
            for elapsed in [9999, 10000, 19500] {
                assert!(
                    session
                        .tick(start + elapsed, Instant::now(), &mut status, |slot, _| {
                            uploads[slot as usize] += 1
                        })
                        .unwrap()
                );
                assert!(status.live);
                for n in session.last.into_iter().flatten() {
                    assert_eq!(n >= 600, elapsed >= COUNT);
                }
            }
            assert!(
                !session
                    .tick(start + END, Instant::now(), &mut status, |_, _| panic!())
                    .unwrap()
            );
        }
        eprintln!("Prepared both films in {:?}", now.elapsed());
        player.command(Command::Cancel);
        assert!(!player.status.live && !player.status.busy);
    }
}

#[test]
#[ignore = "Twenty-second real-time decoder check with the local Alice masters"]
fn full_length_playback() {
    let mut player = Player::default();
    player.command(Command::Begin(
        Mode::Start,
        next_midnight(),
        0,
        String::new(),
        false,
    ));
    let start = Instant::now();
    let mut seen = [0; 2];
    let mut card = false;
    while player.status.busy && start.elapsed().as_secs() < 25 {
        player.tick(Instant::now(), Some(0), |slot, _| seen[slot as usize] += 1);
        if let Some(s) = player.session.as_ref() {
            if s.last.iter().all(|&n| n.is_some_and(|i| i >= 1190)) {
                card = true;
            }
        }
        if card && start.elapsed().as_millis() > 20500 {
            player.tick(Instant::now(), Some(1), |_, _| {});
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    eprintln!(
        "Unique landscape and portrait uploads {seen:?} in {:?}",
        start.elapsed()
    );
    assert!(
        card && !player.status.live && player.status.message == "Finished",
        "{}",
        player.status.message
    );
}
