# AGENTS.md: working on Trippin

This file is for AI coding agents (Claude Code, Devin, and others) and for
the humans working with them. It holds the product knowledge and house rules
that aren't obvious from the code. More than one agent works in this repo, so
read **Working together** before you start. Update this file when you learn
something durable.

---

## 1. The product

Trippin is **live, music-reactive visuals for DJ sets**. It's written in
Rust with wgpu, and the visuals are WGSL fullscreen fragment shaders. It
listens to the system audio (WASAPI loopback on Windows, ScreenCaptureKit on
macOS) or a picked input device, and analyses it:

- band levels, onsets and kicks;
- tempo and the beat/bar phase;
- groove, which drives the beats-versus-breakdown mode.

An auto-pilot cuts between about 130 scenes on phrase boundaries and drops,
and strobes detected drum fills — a burst of onsets well above the section's
per-beat onset-density baseline, capped at a bar. When the fill collapses the
new section lands, so Auto can cut there even mid-bar (`director.rs`'s
`update_fill`; cuts ride `cut_on_drops` and a 2-bar minimum scene length,
fills never strobe on tunnel/flight scenes or in Manual mode). The
drop's cut skips the 4-beat event gap but needs 2 beats since the last
cut (`DROP_MIN_GAP_BEATS`): `bars_in_scene` counts bar lines crossed, so
a breakdown cut at 31.8 and drums back at 32.3 made a quarter-second
scene. A cut's white lift (`dir.flash`) is dropped when a show transition
treats the cut, and on tunnel/flight scenes. Phrases are
an absolute grid (`Director::phrase_at`, boundaries every `phrase_bars`
bars), not a count since the last cut: it coasts through breakdowns with
the beat, event cuts don't move it, and it re-anchors only on a drop after
a breakdown of 6+ bars (to the drop's bar line, allowing the detector's
~1.5-beat lag; once confirmed, a later drop may move it only by whole
4-bar blocks — a one-bar shift was a snare-roll false drop), music after
silence, or a phrase tap. Grid cuts need half a phrase in the scene (a
phrase and a half in breakdowns). The bar grid
is a backstop, not the score: Auto also cuts off-grid on section events —
the breakdown detector committing and holding for a bar
(`BREAKDOWN_CONFIRM_BEATS`: a pre-drop drum gap is 1-2 bars and gets only
the drop's cut; covers vocal breaks too), a sustained
energy surge (chorus/second-drop with no breakdown; fast vs slow energy EMA
in `update_events`), and the vocal-break proxy (bass thin, mids hot, 5
beats). Event cuts share a gap (1 bar in-scene + 4 beats since the last
cut), ride `cut_on_drops`, and stay off in Static and Manual. The queued
next scene is refit to the mood every frame (`repick_for_mood` in main.rs:
calm picks low-energy scenes, hot picks high-energy; in order (Random off,
the R key) it takes the next scene down the list that fits; never an
operator's "play next"). Unrated scenes (`SceneMeta::rated` false:
every `unity_*` show, which `--snap-energy` can't measure) fit any mood,
weighted by the share of rated scenes that fit: at the 0.5 default they
never played, and counted as always fitting they took 43% of cuts.
Follow-live also scores the coasted position (`correlate`'s `expect`,
within `NEAR_S` = 0.15 s: a wider window lets a refinement slip a beat and
ratchet) and seeks only on evidence: a *distinct* peak (`DISTINCT` above
anything 2 s away; repeats and flat breakdowns have none) whose candidates
*advance with the music* (`AGREE_S`), stricter while the near match holds.
Lost with no such peak it coasts (`LOST_HOLD_S`) rather than chase the
luckiest offset. `TRIPPIN_FOLLOW_DEBUG=1` logs every evaluation. Recovery
from a real DJ jump still takes the 20 s live window to refill; switching
it off while locked must run
`end_show` (the `Stopped if was_locked` arm). A seek *while* locked (over
4 s) rebuilds the show state with `state_at` like a fresh lock (the cues
between are skipped, so a skipped blackout/strobe end stuck on), and a
live lock counts as a show (`in_show` in the render loop: `player` or
`was_locked`), or the show's transitions, accents and echo applied only
when the file played in the editor.
Random picks skip the last few scenes (`Director::recent`, half the pool,
max 8), or a small Style pool repeats the same scenes. Timeline follow-live
(`TimelineState::autosync`) is opt-in: on by default, a loaded timeline
took over Auto whenever one of its tracks played.
Over the scenes it draws a beat-locked silhouette dancer, text, and stream
overlays.

- **Audience:** streamers (Twitch/YouTube/TikTok DJs), home DJs and mobile
  DJs. **Not** festival VJs. Features are prioritised for that audience:
  one-click OBS output, branding, now playing, and clips for social media.
- **Visual north star: Synesthesia.** Modern, photoreal-to-abstract GPU
  scenes that *move with the music*. Retro flat demoscene looks are the
  thing we're moving away from.
- **Performance floor: an RTX 3060 or an Apple M2 at 60 fps.** Rule of
  thumb: ≤1.3 ms/frame at 1080p on the dev RTX 5070 Ti means about 60 fps on
  an M2 at full resolution. Raymarched scenes carry `// @heavy`, which gates
  them to stronger GPUs.
- **Platforms:** Windows is the dev machine. The owner tests on an M2 Mac.
  macOS can't be cross-compiled from Windows (ring and bundled SQLite need
  the Apple SDK), so write `cfg(target_os = "macos")` code with extra care
  and say it hasn't been compiled yet.

## 2. The owner's taste (hard-won feedback: follow it)

- **Audio reactivity is motion, not flashing.** The music must change
  **shape** (morphs, displacement, geometry), **direction** (motion that
  reverses or swings with phrases) and **energy** (speed and complexity
  rising with the track). Brightness is the least important channel. Every
  new or reworked scene needs at least one audio→shape and one
  audio→motion mapping.
- **Compose motion through the frame.** The owner wants the subject,
  viewpoint or focus of attention to travel as well as react to sound.
  Check a sequence across several beats in both landscape and portrait.
  For hero subjects, `Scene::tracking` in `native3d/impact/craft.rs` and
  `travel_frame` in `common.wgsl` put the long sweep on the long axis.
- **Architecture never changes shape.** Buildings, walls, towers, bar
  baselines and floors stay put. Shape reactions belong on abstract objects,
  lights, screens and displays. (Past bugs: skyscraper tops bouncing, and
  megastructure walls popping in and out.)
- **Motion must be smooth.**
  - Never feed raw audio into a motion integrator.
  - Never drive a pose with `u.bar_phase`: it snaps back every bar.
  - Never let a count (such as the number of beams) follow raw energy. It
    re-spaces everything and jerks. Keep the count fixed and fade the edges.
  - For travel and rotation use `u.flow` or `u.clock4` (the smooth energy
    clocks), and phrase-length sines for direction swings.
- **Scenes must not race.** `audio::clock_rate` caps the energy clocks (soft knee
  above 1.4x tempo, 4.5 beats/s ceiling). Size a flight scene's travel so the
  cap doesn't pass more than about two repeats of its structure per beat
  (ring_runner, bass_blocks and wire_terrain were 4-5 units/beat on 1.25-3.2
  unit spacing and strobed).
- **No beat-synced flashes in tunnels or flight scenes.** They read as
  "jerky".
- **No distortion effects on video footage, lasers or stage rigs**
  (owner's rule: "distortion effects can ruin the look" of lasers): every
  `Fx` but Off and Anamorphic (`Fx::distorts`) is dropped while a
  `SceneMeta::clean` scene is on (`video_*`, a name with "laser" or
  "beam", or the `stage` tag), at the render loop's uniform, whoever set
  it (Auto, a show, the user); the AI prompt says so too.
- **Video footage** (owner's verdicts on Club Nights 2): no camera zoom
  punch on the beat — it doesn't work on footage; react through the lights
  (glints, streaks) instead. No crowds moving in unison or arms raised
  together under white light (read as a gym class or a rally), no disco
  balls (tacky), no cryo-jet shots. Close-ups (decks, a speaker cone) and
  light-led shots (LED walls, lasers) work. Casual groups dancing (a
  freestyle group, a rooftop party) aren't great; a single dancer in neon
  haze is. Macro fluids (marbled paint, oil on water, ferrofluid, ink
  drops, molten gold, a jellyfish) are liked; the ferrofluid clip
  isn't (too like another, visually does nothing).
- **Add scenes; don't replace them.** Removing or reworking a scene is the
  owner's call.
- **Removed or disliked scenes; don't bring them back:** event_horizon,
  volcano, wave_lines, confetti and bubble_room ("looks cheap"); the Unity shows orbit_foundry, terrain, sparks,
  bokeh, speaker ("does nothing"), stylus ("rubbish"), vortex, controller
  ("too basic", cdj covers it), gold, highlands, paint, pool, scope and
  confetti (its stub is gone from Trippin; the engine still carries the show).
  After the effects review (Dec 2026, `docs/design/effects-review.md`)
  the owner also removed data_fall, glitch_grid, firefly_forest,
  gimbal_rings_3d, beam_sweep, comets (the scene; the accent stays),
  dot_wave, ink_3d, light_trails, metaballs, sun_rays, synthwave
  (synthwave_3d stays), ribbons, scope and tide_lines, then breakwater ("the
  lighthouse"), type_field, crystal_cave, now_playing, roche_choir and
  titans_hand_3d (replaced by reactor_3d);
  saved shows move
  to the review's preferred scene through `config::REPLACED_SCENES`.
- **50-scene review:** Keep Panorama, Summit Array, Endless Fold, Heart of Fire,
  Trefoil Cable, Spine Garden, Opal Eye, Quicksilver, Phase Stack, Prism Lance,
  Golden Recursion, Through Bore, Flood Gates, Split Flap and Star Engine.
  Firebird and Final Approach were selected for revision. The other 33 are
  retired in `config::REPLACED_SCENES`. See the list in docs/design/fifty-scenes.md.
- **Native installations** (`native3d/hall.rs`) use the optional wet slab
  material on `Floor`. Keep concrete, stone, hardware and ambient haze grey.
  The artwork or palette colours belong on emitters (including luminous
  screens), local halos and their reflections in metal and the wet floor.
  Rebuild after changing `shaders/native3d/effects.wgsl`
  as the renderer embeds it even though --check-shaders reads it from disk.
  The individual show shaders such as `hall.wgsl` are read at runtime.
- **Unity shows the owner likes:** unity_spectrum and unity_basscore: one
  big readable figure whose shape *is* the audio (bar heights are the
  spectrum; kicks send rings across a plate), moving on the smooth clocks. cymatics was "meh" and got reworked, and
  chrome_spheres must not fly at the camera.
- **Lasers read as beams cutting through fog-machine smoke:** thin
  saturated cores, and patchy visibility along the beam where the smoke is.
  Laser scenes run *shows*: a new formation every 4 bars, morphing in over a
  beat.
- **Look before you claim it's done.** Render the scene (`--snap`) and look
  at the PNG. Many shader bugs only show up visually: upside-down worlds,
  seams, grey veils. Use `--snap-at 0.01` for the first rendered frame.
  At exactly zero the `while t < at` loop in `snap.rs` skips the draw.

## 3. Working together (several agents in one repo)

- **Branches:** work on a feature branch (`feat/<topic>`). Never commit
  straight to `master`. Before you start, `git fetch` and rebase or merge the
  latest; another agent may have pushed since you last looked.
- **Don't** force-push shared branches, rewrite pushed history, or delete
  someone else's branch.
- **A new Unity show needs a new engine release.** `engine.rs::ASSET` pins a zip; an installed player that predates the show ignores its name (`ShowManager` keeps the current show), so Trippin would cut to `unity_<x>` and display a different show. Add the show in `StageBuilder`, a stub `shaders/scenes/unity_<x>.wgsl`, then publish `unity-engine-vN` (unity/README.md) before it ships.
- **Porting a heavy wgpu scene to Unity** (done for `unity_coaster`): rebuild it as real geometry — raymarched heightfields become a vertex-displaced `Kit.GridMesh`, raytraced cities become instanced boxes (`CoasterCity.shader`, `Graphics.RenderMeshInstanced` chunked at 500), screen-space foregrounds become a `Kit.Fullscreen` pass. Fourier-baked paths copy over as tables verbatim (`CoasterShow.cs` == `neon_coaster.wgsl`).
- **`DropDirector.Impact` steps 0→1 in one frame.** Geometry or brightness driven straight from it pops at the drop (aurora measured a frame change of 33 against a 0.34 median). Give the show its own ~0.25 s attack and instant release (`AuroraShow._impS`, `1-exp(-12 dt)`), and keep the peak flare modest. `Tension` is already an integrator and needs no smoothing. Also check in a recording that a build's contraction is actually visible on screen (prism's was cancelled by the camera creeping in), and that a calm boost isn't cancelled by the tension dim (a breakdown is exactly when Tension is high).
- **Every Unity show, new or reworked: check the camera in a recording before calling it done** (owner: unity_stage's camera "gets too close"; earlier, colossus flew through the giant, fireflies, winter and confetti were out of focus, rain fell upward). For each shot: *angle* (the subject reads from there, nothing passes within a few metres of the lens: crowds, walls, beams, smoke; a push-in on tension or intensity must not carry the camera into the set, clamp it), *focus* (`HqPost.Focus` on what the shot looks at, ~50 mm f/5.6; none on additive or ray-marched shows), and *orientation* (up is up, things fall down, the subject faces the camera). `-stageShot <i>` pins unity_stage's shots; log the camera position for the rest rather than judging distance from a still (a 27 m shot of a 27 m LED wall still fills the frame).
- **The Windows installer wipes `{app}\shaders` and `{app}\dancers` before installing** (`[InstallDelete]` in `installer/trippin.iss`). Without it an upgrade kept the stubs of removed shows (unity_orbit_foundry, unity_terrain), Trippin still listed them, and the engine, which no longer had them, kept drawing the previous show, so each looked like a duplicate of another.
- **Unity show checks that only a recording catches** (found on the M2 for basscore and pillars): a planar object (a disc, a floor plate) needs a camera well above it or it reads as a thin ellipse behind the near props; event pulses launched from kicks must take over the most-faded slot when all slots are busy, or one slow ring fills the slots and nothing reads; a field of beams needs a fade by horizontal distance from the camera (14 m to 5 m), or an orbit that passes close fills the lens with one blurred slab. The synthetic feed's `hits4[0]` is `exp(-7*beat_phase)`, so kick thresholds always look right there and must be checked live.
- **Test Unity shows on a real track without capture:** `trippin --dump-feed track.flac feed.jsonl` writes the analyser's feed (one JSON frame per 1/60 s); `TrippinStage -replayFeed feed.jsonl -replayFrom <s> -show unity_x` replays it. The synthetic groove is a perfect four-on-the-floor with `clock4 == beat`, so it hides beat-lock, build/drop and quiet-passage problems.
- **A Unity show must react on real music, not just the synthetic feed.** The owner judged lightstorm "not very reactive" on a real track: `pres4` and `clock4` move slowly there, so a show that reads only those looks inert. Give every show at least one eased `lvl4` or `hits4` mapping onto *shape* (`Eased.Follow`: attack ~14-20/s, release 3-4/s, in `Scripts/Eased.cs`), never onto brightness and never into a motion integrator.
- **Real-feed lessons (the M2 regression of all Unity shows on `--dump-feed` feeds of real tracks):**
  - The synthetic spectrum sits at 0.4-1.0; real music at p50 0.04-0.09, p90 0.22-0.31. `Rx` auto-gains it (per-bin slow peak, shared across shows); read `rx.Spec()`/`RxSpec`, never raw `s.spectrum`, or a show is a third-height live.
  - Trippin's beat count is not 0 mod 4 on the bar's one once the downbeat check moves the bar (1-3 beats off on two of five tracks), and it wraps at 4096. `Rx.beatS` handles both (bar-aligned, wrap-safe); anything on 2-and-4 or N bars must use it, with periods that divide 4096 beats.
  - A show's camera must be placed on its own path on the first frame after `OnEnable` (cut-in), not eased from where the previous show left it: colossus's camera flew through the giant.
  - Formation changes (lasers every N bars) morph over a beat; a hard `(int)(beat/16) % 3` switch was the biggest frame change in dj_battle.
- **Kit shows** (`Scripts/Kit.cs`: `KitShow`, `Rx`, `BeamPool`, `GlowPool`, `HazeSet`, `CamRig`) are the fast way to add a Unity show: subclass `KitShow`, implement `Build()` and `Frame()`, add one line to the `kitShows` array in `StageBuilder`, add a stub `shaders/scenes/unity_<x>.wgsl` (its first sentence feeds the AI builder's flight detection: say "flying"/"flight" for flight scenes), and map `rx.*Fast`/`rx.kick`/`rx.Spec()` onto shape and `rx.Gain()` onto luminance. They were type-checked against a stub of the Unity API with `mcs` (no Unity in the cloud container) but not compiled or rendered in Unity: expect the M2 to find look and cost problems.
  - **Thin beam polylines read as amateur.** The owner called the first helix/knot/gyroscope ("extremely basic"), the pendulum wave, the wire terrain/ocean/tunnel and the sheet-based nebula "too basic" or "rubbish". Build curves as `TubeRibbon`s (`Tube.shader`: one mesh per curve, white-hot core + halo, spectrum carried along the length), surfaces as lit opaque meshes (`Land.shader`, with `Horizon.shader` behind), and big environments as full-screen passes (`Kit.Fullscreen` + `TrippinFull.hlsl`: nebula `DeepSpace`, tunnel `Corridor`, the radar disc `Scope`). Keep `BeamPool` for light shafts and fine accents only.
  - **Practical-light shows** (`LitKit.cs`: `LitShow`, `LineLights`, `LitMesh`; `HqLit.shader`): the Resolume-footage idiom the owner liked in `unity_neon_hall`: dark lit materials (panel, brushed steel, chrome, black mirror, wet concrete, cable) whose only lights are the show's own fixtures, as up to 32 line lights a frame (Karis' representative point, so polished surfaces show streaks and glints). Draw the fixture too (a neon `mNeon` tube, a bulb), or its reflection on a mirror floor has no source. Many emitters (a 16x9 bulb wall, 55 glyphs) share lights: sum each row or column into one line. `LitShow` gives Glow, Room light, Speed and Palette controls: `colA`/`colB` are the palette's two ends, eased, with Palette 0 back to the show's classic colours, and `travel` is the energy clock re-integrated (never multiplied) by Speed. The emissive tube's `_Emit.w` is the lit share of its length (`uv.y`), the shape channel the neon shows use for the spectrum.
- **Robots** (`RobotKit.cs`: `PartPool`, `RobotMats`, `Android`, `AndroidPose`): a show poses an `Android` by data (pelvis, chest, head, hand and foot targets in world space; two-bone IK does the limbs) and never touches a skeleton. The android faces -z, so its left hand is world +x (crossing the arms was the first bug). Alice (the owner's generation server, key in the untracked `alice.env`, only on the owner's and m2mac's machines) can make textured robot meshes: `tools/crowd_meshes.py --out Robots --loose` preps them as crowd-format `.bytes`.
  - **Beat or energy clock?** `rx.clk` (clock4) speeds up and slows with loudness, so on real music it drifts off the beat (on the synthetic feed it equals the beat, which hid this: the robot rave "didn't move in time"). Use `rx.clk` for continuous travel, spin and drift (flight speed, scrolling, slow rotation). Anything with a visible rhythm — a dance move, a pump, a scratch, a nod, a lap or sweep that should come round on the bar — runs on **`rx.beatS`** (Trippin's beat count, kept continuous across tracker jumps: it eases onto a new grid over ~0.4 s instead of stepping) with whole- or half-beat offsets only. `sim.exe beatjump`-style check: the output's speed must never go negative.
  - `ShowState.wave` is Trippin's triggered waveform (64 samples, -1..1, from app 0.26; `--dump-feed` writes it too). An older app sends none, so a show that draws it needs a fallback (make one from the spectrum). Real music sits around +-0.1-0.3: auto-gain it.
  - `Rx` pushes its eased signals as shader globals every frame (`_RxLvl`, `_RxMisc`, `_RxClk`, `RxSpec(x)` in `TrippinCommon.hlsl`), so shaders get the same smoothed vocabulary without per-material plumbing. Never use the raw `_TLvl`/`_TSpec` for shape.
  - Check shader syntax in the cloud container with `python3 tools/hlslcheck.py Assets/Trippin/Shaders/<x>.shader` (needs `apt install glslang-tools`; it stubs the Unity includes, so it catches typos, not Unity-specific problems). It cannot render: Land/DeepSpace/Corridor/Scope looks were previewed with numpy ports, so the M2 still has to confirm composition and cost.
- **HQ show gotchas** (`HqKit.cs`: `HqPost`, `HqNoise`, `ParticleField`):
  - Procedural draws (`Graphics.RenderPrimitives` quads from `SV_VertexID`)
    need `Cull Off`, or half of them (or all) are back-face culled and the
    show draws nothing.
  - A `Kit.Fullscreen` pass's `i.ndc.y` runs *down*: flip it for anything
    that moves "up" or "down" on screen (rain ran up the glass, light
    shafts came from below).
  - Never redeclare a `KitShow` field (`deepMat`, `glowMat`, `ribbonMat`…)
    in a show: the shadowing compiles to build errors that only the build
    report shows (StageBuilder now logs `[StageBuilder] error:`).
  - Depth of field (`HqPost.Focus`): a long lens wide open (135 mm f/2)
    left whole shows "out of focus". Use about 50 mm at f/5.6 and open up
    only in breakdowns. Additive objects write no depth, so DOF blurs them
    by what's behind; points that should focus must be opaque discs with
    ZWrite.
  - Volumetrics are affordable only with per-object ray bounds, adaptive
    steps and the baked `HqNoise.Volume` (ink went 28.6 ms → 2.8 ms).
  - Real objects (`unity_decks`/`unity_cdj`, `GearKit.cs` + `GearRig.cs` (shared mixer, booth, mix clock) + `HqGear.shader`): model at
    real proportions from reference photos (1 unit = 10 cm) and put the
    printed detail in faceplate textures (`tools/gear_textures.py`: labels,
    scales, AO under knobs), not in geometry or Alice: generated video and
    images invent layouts and text (the old deck clips had a studio console
    with needle meters). `line` and `half` are reserved words in HLSL.
  - Lathe profiles wind by their order: run them so the faces point the way
    you look (a cone from neck to rim, a port tube from its deep end), or the
    part is culled and you see through it. Hollow things (speaker cabinets)
    are panels plus a cut baffle (`GearMesh.Baffle`), never a solid box.
  - Lit smoke (unity_lasers): `LaserLight.compute` bakes the beams' light *and* the smoke density into one 96x32x120 volume each frame (~0.2 ms), and `HqLaserSmoke` marches it with one fetch a step, stopping at the scene depth; sampling the noise per step cost 1.45 ms. The beams read the same density (`LaserSmoke.hlsl`, `_SmokeVol`), so they show brightest in the clouds. Fade the smoke within a few metres of the lens, or a low shot sits inside a glowing bank. The low-res volume alone reads as a soft glow, not smoke (owner: "not as good as the non-unity laser shows"): the march multiplies in one fine-noise fetch a step for wisps and holes (features well above the step length, or it hatches), a faint palette fill shows the clouds' shapes, and the beams fade almost out (`_Smoke` 0.9) where there's no smoke, as `laser_show` does. Scanned surfaces (`HqLaserSheet`, a mesh between each projector's beams, rebuilt each frame) give the fast-scan plane and tunnel; `-laserForm <k>` pins a formation for a recording.
  - **Laser shots face the stage from the audience.** Side-on and behind-the-rig angles send the beams off one side of the frame, which the owner called unnatural, and a shot 2.7 m from a projector head was "too close".
  - **Gear shows are modelled at 1 unit = 10 cm**, so a 50 mm lens sees a giant set and its depth of field is ten times thinner than at real size: f/5.6 left parts of the unity_decks close-ups out of focus. Stop down (f/11-22).
  - Additive beams and full-screen passes write no depth: depth of field
    blurs them by what's behind, so laser and ray-marched shows leave it off.
    Beams also need a near-camera fade or one fills the lens.
- **Unity instanced draws need instancing on the material asset at build
  time** (`StageBuilder`: `mat.enableInstancing = true`). Enabling it only
  on a runtime copy lets the build strip the shader's instancing variant
  ("after built-in stripping: 1" in Editor.log), and
  `Graphics.RenderMeshInstanced` then draws nothing, without any error.
- **One agent per checkout.** Switching branches in a folder another agent
  is using swaps the files under it. A Unity build that was running then
  silently compiles the other branch's code (the v4 Mac engine almost
  shipped without its new shows this way). Give each agent its own
  `git worktree add ../Trippin-<topic> <branch>`, and build releases from a
  worktree. The first Unity build in a new worktree re-imports the project
  (several minutes).
- **Small commits.** Each commit gets a descriptive message that says what
  changed and why. Push when a piece works, so the other agent can see it.
- **Merging to master:** `git merge --no-ff` with a `Merge feat/<x>: …`
  summary, or a PR. Only when the owner asks.
- **CI costs the owner money.** `release.yml` runs only on `v*` tags and
  manual dispatch; don't add push/PR triggers back. One release = one tag
  push = one run.
- **Releases** follow [docs/windows-release.md](docs/windows-release.md).
  Only when approved, run `python tools/release.py X.Y.Z --dry-run` first
  on clean Windows master, then the same command without `--dry-run`.
  It verifies pinned downloads and pushes the version and tag. CI creates
  one Actions draft containing the Mac packages. Windows signing and
  publication require separate approval. Never publish an unsigned fallback,
  bump/tag by hand or use a manual dispatch for release. Changes to
  `.github/workflows/release.yml` or `installer/trippin.iss` require a fresh
  local pin review. Unity player changes block release until its separate
  Windows archive can be signed before the app pins its checksum.
- **The iOS remote archives on every push to master** (Xcode Cloud), even with no iOS change.
  Once a version is on App Store Connect, re-archiving it fails ("Preparing build for App Store
  Connect failed", the check shows action_required) until `MARKETING_VERSION` and
  `CURRENT_PROJECT_VERSION` are bumped in both `project.yml` and the committed `project.pbxproj`
  (master failed from 1.1 build 3 until 1.2 build 4).
- **Never commit:** `trippin.json` (user settings), `snaps/`, `target/`,
  recordings, or API keys.
- **Timeline editor:** cue blocks draw clamped to the next same-track cue's
  start (`vis_end` in `editor.rs`) — AI scene cues all run to the song end
  and would otherwise stack. egui-winit turns Ctrl+X/C/V into
  `Event::Cut`/`Copy`/`Paste`, never `Event::Key`, and `Paste` only fires
  while the OS clipboard holds text — so cue copy also `ctx.copy_text`s a
  `trippin-cue\n` JSON blob (pasteable across instances). Space is
  hard-wired to transport Toggle in the editor window (the default
  MarkDownbeat binding must not win there).
- **Phrase grid** (`Clip::phrases`, beats where a run of 4-bar phrases
  starts; empty = every 4 bars from beat 0): the AI build sets it from
  `ClipAnalysis::phrase_marks` (`ShowBuild::phrases`), the editor draws it
  (P1, P2… on the ruler; bar lines and numbers count from the marks) and
  a drag of a marker on the ruler (snapped to the beat: Silence's edit
  drops a *beat*) or right-click shifts a phrase
  (`Timeline::shift_phrase`: later marks and every cue from that line move
  with it; moving earlier drops the same-track cues the moved ones take
  over from; cues that ran to the song end still do). `analyze_song`
  takes the marks and `find_boundaries` phrases on them instead of voting
  and drop anchors, so a rebuild keeps the owner's fix; a mark off the
  bar by a beat is planned on the nearest bar and `build_show` slides the
  cues from it by the offset. The owner asked
  for this after detection kept missing Silence's dropped bar ("if we
  cant do this in code with detection rules…").
- **If your change is a durable rule or gotcha, add it here** in the same
  commit, so the next agent doesn't relearn it.

## 4. Build, run, verify

```
cargo build --release
cargo test --release                      # unit tests: audio, now-playing parsers, Spout round-trip, overlays
cargo run --release -- --check-shaders    # naga-validates every shader, no GPU/window
cargo run --release -- --snap laser_show,stage_rig --snap-size 1920x1080   # headless PNGs to snaps/ + ms/frame
cargo run --release -- --snap all --snap-bench 120   # perf table in snaps/bench.tsv
cargo run --release -- --snap x --snap-calm 1        # preview breakdown (no drums) mode
cargo run --release -- --snap aurora --snap-dancer comic --snap-clip stock_disco   # a dancer look over a scene (name or index; default clip = first)
cargo run --release -- --nowplaying       # prints what each now-playing source sees
cargo run --release -- --list-devices     # capture devices (names for --device / the Audio in picker)
cargo run --release -- --list-cameras     # webcams (names for Settings > Camera); opens none
cargo run --release -- --probe-camera [name]  # OPENS a camera ~6 s and counts frames (ask the owner first)
cargo run --release -- --probe-audio [name]   # capture ~6 s, print band peaks + BPM; exits nonzero on silence
cargo run --release -- --beats track.flac     # onset grid vs Beat This! grid + timings (TRIPPIN_BEATS_DEBUG=1: per-30 s tempo)
cargo run --release -- --beat-eval track.flac [from-to]   # score the live beat tracker + phrasing on a file (see §7 "Live beat tracking")
cargo run --release -- --record-audio Microphone 900 set.wav   # capture an input to WAV for --beat-eval
cargo run --release -- --beat-eval-live Microphone 600 out.wav # the same, live: async neural windows, real timing
cargo run --release -- --spout-grab <name> out.png   # receive one Spout frame (Windows)
cargo run --release -- --ndi-monitor [name]
cargo run --release -- --list-midi          # MIDI input ports (pad/key controllers)
```

- **Names that collide (do not "fix" them: they are serialized):** the dancer's
  looks are `dancer::STYLES`, `Action::NextStyle` and `CueKind::Look`; the user-facing
  **Style** (a vibe steering Auto) is `styles::Theme`, `Action::NextTheme`,
  `Settings::style` and the `style` remote/OSC command; a saved **Look** is
  `looks::SavedLook` and `Action::Look1..8`. The UI says "Dancer look" for the first.
- **A Style's breakdown pool is not a subset of its main pool:** Dance/House exclude
  `slow` from main while their calm pools require it. `styles::narrow(.., calm)`
  swaps pools; filtering one from the other finds nothing (the bug the Windows test
  caught). The render loop passes `style_calm` (0.7 in / 0.3 out) for the director's list.
- **Disintegrate** (`dancer::Burst`, `vs_particles` in dancer.wgsl): the
  dancer's particle burst is *stateless*: each of 160x320 particles per slot
  is a function of its mask cell, the beat-timed envelope and `u.flow`, drawn
  as instanced quads by a second entry point in dancer.wgsl
  (`render::compile_pipeline_entries`, additive `GLOW_BLEND`), so group(0)
  and the dancer group are `VERTEX_FRAGMENT` (`render::VIS`). The body hides
  per cell with the same `burst_local` hash, so particles and body hand over
  exactly. Push outward *proportional to the distance from her centre*: a
  fixed-length radial push hollowed the cloud. `--snap-burst <level>` /
  `--snap-burst-at <s>` render it; 0.02 ms at 1080p.
- **Accent layer** (`accent.rs`, `Renderer::set_accent`, accent.wgsl): a
  second scene in its own feedback pair (`acc_targets`), added into the main
  target before the dancer. The mix pass binds the accent as `ext_tex`
  (binding 8) and the base's last frame as `prev_tex` in bind groups of its
  own (`make_mix_bind_groups`, `[accent][main]`); the scene pass keeps the
  real Unity frame. It is screen-like (`1 - base luminance`, read wide so the
  accent's own lights can't dim themselves): added flat, it washed plasma out
  and vanished into glacier_cave. Accents are purpose-built overlays in
  `shaders/accents/` (`render::accent_files`, never in the rotation, no tags):
  borrowed scenes read as odd (owner) and centred ones (polar_bloom,
  eq_round) as stickers. Many tiny sparks read as noise and a full-frame grid
  of motes as blue static: give overlays few, soft, big lights, or a shape
  (the swarm's cloud). Off by default.
- **Lens & film finish** (`config::Finish`, `shaders/lens.wgsl`,
  present.wgsl): group(0) **binding 7 is no longer the raw bloom** but the
  lens pass's half-res output (`gfx::Bloom::view()` = its `post` target).
  `lens.wgsl` reads the chain (`Bloom::chain_view()`, bound at 7 in the
  renderer's/snap's own `lens_bgs`) and writes the scene's bloom
  *pre-weighted* plus the Anamorphic streaks, glare, flare, rays and film
  halation; present does `col * (1 - w) + post` only when `u.post4.w` says
  the pass ran (`render::finish_wants_chain`). Dispersion, film print,
  weave, grain, leaks and glitch are present-only (`u.lens4.w`,
  `u.post4.xyz`). Per-scene overrides live in `Settings::scene_finish`;
  always read through `finish_for(scene)` / edit through `finish_mut(scene)`
  (panel, remote and MIDI all edit what's on screen). Every light is keyed to the frame's own average: ghosting
  a big lit LED screen (stage_rig) filled the frame with coloured fog until
  the flare keyed at 2.5x the glare's threshold. Snaps: `--snap-lens` /
  `--snap-film`. With dispersion off, `present.wgsl` still splits RGB
  radially on the kick. This can fringe thin silhouettes at the sides.
  `render::scene_lens` sends negative `lens4.w` to skip the default split
  for Robot Club in live output, thumbnails and snaps.
- **Echo stretches radial strokes into spikes:** its outward drift turned the
  comic look's action lines into long white spikes, so `comic_lines` fades
  out with `u.misc4.w` (the echo amount, readable by any shader).
- **Echo** (`echo.rs`, echo.wgsl, `Renderer::set_echo`): whole-frame
  feedback in its own pair (`echo_targets`), after scene + accent + dancer;
  present (and the output tap, whose `bind_groups` are now
  `[main0, main1, echo0, echo1]`) reads the echo when it ran. Max-blend,
  not additive, so it can't accumulate. Per-frame zoom/turn/decay are
  scaled by `u.dt`. Off on flight scenes and on scenes whose source reads
  `prev(` (`Scene::feedback`): trails of trails smear.
- **Dancer looks** are `dancer::STYLES` (shadow, neon, strobe, comic, wire); the
  index is stored in settings, timeline cues, AI plans and the iOS remote, so
  only ever append. `--snap-dancer <look>` renders one over a scene, which is how
  to check a new look (dancer.wgsl is full-screen, so keep per-pixel mask taps
  behind the `outside_sprite` early-out).
- In the Linux cloud container the app can't be built as-is: `src/midi.rs`
  fails on midir's ALSA types (`?` needs `Sync`). Patch it locally with
  `.map_err(|e| anyhow::anyhow!(e.to_string()))?` after `input.connect(...)` to
  build, run `--check-shaders` and render with `--snap` on llvmpipe (install
  `libasound2-dev pkg-config libudev-dev mesa-vulkan-drivers libvulkan1`; about
  4 minutes a 640x360 frame for the comic look), and **don't commit the patch**.
  `overlay::tests::overlay_images_render` also fails there if `target/` doesn't
  exist (it writes PNGs into it).
- If `trippin.exe` is running, it locks `target/release`. Build into another
  directory: `--target-dir target/verify`.
- `--snap` drives scenes with a synthetic 126 BPM groove at 60 fps, and time
  runs continuously. `--snap-at 5,5.05,5.1,…` gives a frame sequence for
  GIFs and videos.
- When testing the GUI app, run it from a scratch folder with its own
  `trippin.json`. It loads `./trippin.json` first, else
  `%APPDATA%\Trippin\trippin.json`, which is the **owner's real settings,
  so don't clobber them**. A scratch `./trippin.json` also makes that
  folder the data dir, so the run sees no installed packs and every video
  scene logs "video: no clip" (a false repro of black video scenes): set
  `packs_dir` in the scratch file to the installed packs folder.
- **Key injection:** `SendKeys` sometimes misses the winit window.
  `PostMessage` WM_KEYDOWN/UP to the hwnd is reliable.
- The agent Bash tool's heredocs expand `\n` into real newlines, which
  silently breaks Rust string literals edited through `python - <<EOF`.
  Write edit scripts to a file (or use the Edit tool) instead.
- The dev box has no ffmpeg on PATH. imageio-ffmpeg's binary (Python) works
  via the `ffmpeg_path` setting.

## 5. Architecture map

| Path | What |
|---|---|
| `src/main.rs` | The winit app and CLI flags. `render_loop` runs on **its own thread** (Windows' modal move loop would freeze it otherwise). The event thread runs input and the egui panel. They share `Shared` (a `Mutex<Settings>`, a `Mutex<Status>`, and atomics) and talk over `mpsc::Msg`. |
| `src/audio.rs`, `src/sysaudio.rs` | Capture (CPAL devices; the macOS system-output tap lives in `sysaudio.rs`), FFT, onsets and kicks (level-independent: flux > mean×1.8), tempo PLL, groove, `calm` (breakdown), the four-band vocabulary, the triggered waveform, and the neural downbeat check (`nn_*`: a 15 s window every 5 s to a `beat-nn` worker thread). |
| `src/beats.rs` | Beat This! (`beat-this` crate, ONNX via pure-Rust `rten`, as in BeatDis): model download to `<data dir>/models` (SHA-checked, from the public `BeatDis-models` release), detection with sub-frame refine, the constant-tempo grid fit, and the per-song grid cache (`<data dir>/beatcache`). |
| `src/director.rs` | Auto-pilot: phrase cuts (backstop), drop cuts, off-grid section-event cuts (breakdown entry, energy surge, vocal break), drum-fill strobes + sub-bar cuts, intensity, and the beats/breakdown modes. |
| `src/render.rs` | wgpu. Ping-pong Rgba16Float feedback targets, per-scene pipelines, hot reload, and the `Uniforms` struct (**must match `U` in `shaders/common.wgsl`**). |
| `src/gfx.rs`, `shaders/bloom.wgsl` | The baked 64³ noise volume and blue noise, and the bloom chain. |
| `shaders/common.wgsl` | Uniforms and helpers, prepended to every shader. |
| `shaders/present.wgsl` | Post-processing: FX (mirror/kaleido), bloom mix (capped at 12%), ACES/AgX, vignette, grain, and transparent-mode alpha. |
| `shaders/scenes/*.wgsl` | One file per scene, auto-discovered and hot-reloaded. |
| `src/dancer.rs`, `shaders/dancer.wgsl`, `dancers/` | Silhouette clips (PNG mask sequences), beat-locked. There's an energy cap for slow tempos. |
| `src/text.rs`, `shaders/text.wgsl` | Timeline text cues (ab_glyph masks). |
| `src/overlay.rs`, `shaders/overlay.wgsl` | Stream overlays: the now-playing card, branding and the ticker. They're drawn on the CPU into RGBA images when their content changes, and composited in the present pass. |
| `src/nowplaying.rs` | Track detection, with a worker thread polling every 1 s. The `Remote` source reads a track pushed by the LAN agent over the remote protocol (id-tagged `RemoteNp` inbox in `Shared`). |
| `agent/` | `trippin-agent`: standalone tray app (own Cargo.toml — build with `--manifest-path`) that runs `src/nowplaying.rs` and `src/artfind.rs` via `#[path]` on the DJ machine and pushes tracks to a rig over the WS remote, each track's cover following as a second push (`art`: base64 JPEG <= 256 px, or `art_url`), since the rig can't read the DJ machine's files. Keep `artfind.rs` free of app modules. Tray + egui settings window; Bonjour discovery + PIN. |
| `src/output.rs` | The output tap. It re-runs present at the output size, reads it back asynchronously, and feeds the sinks (NDI, Spout, recorder). |
| `src/ndi.rs`, `src/spout.rs` | NDI (runtime loaded dynamically), and a native Spout2 sender (D3D11 shared texture plus the Spout shared-memory registry). |
| `src/rec.rs` | Clip recording: the ffmpeg replay buffer and set recording. |
| `src/timeline.rs`, `src/song.rs`, `src/editor.rs`, `src/ai.rs` | The timeline show editor (F2), song playback, and the AI show builder (local analysis → prompt → plan → `expand_plan` rules → cues). |
| `src/panel.rs` | The egui control panel. Tabs: Perform, Dancer, FX, Stream, Timeline, MIDI, Keys, Settings. App-wide preferences (audio in, latency, director rules, AI provider/key) live on **Settings** (`settings_tab`), not in collapsibles on other pages or in the timeline editor. |
| `src/config.rs` | `Settings` (serde, `#[serde(default)]`), actions and hotkeys, `titleize` (id → display name), and `data_dir()`. |
| `src/looks.rs` | Saved Looks (scene + palette + effect + dancer): pure state, `apply`, and one-file-per-Look storage in `<data dir>/looks`. `App::apply_look` (main.rs) applies the settings half through `looks::apply` and sends the scene/routine through the render thread, recording cues. Recalled by `Action::Look1..8` (slots), `RemoteCmd::Look` (remote `look`, OSC `/trippin/look`) and the Perform page row. Design: `docs/design/looks-styles-packs.md`. |
| `src/tags.rs`, `shaders/scene_tags.json` | The closed scene-tag vocabulary and each scene's tags (tests fail on a scene without tags). Styles pick pools by tag. |
| `src/styles.rs`, `shaders/styles.json` | Styles (code type `Theme`; "style" is taken by the dancer looks): a scene pool by tag, a calm pool, `auto`-palette families per mood and pacing. `usable_scenes` narrows through `styles::narrow` *after* the user's disabled scenes and the GPU gating, never in Manual; `styles::overlay` sets pacing on the per-frame settings clone, so only `Settings::style` (the id) is saved. Tests fail on an unknown tag/palette, a pool under 15 wgpu scenes, or two near-identical pools. |
| `src/perf.rs` | The per-machine GPU baseline (`perf.json`) and the Settings-button check that measures `@heavy`/`unity_*` scenes and deselects sub-30 fps ones. |
| `src/midi.rs` | MIDI input (midir): one port, note-ons become `Action`s. |
| `src/remote.rs` | LAN remote for the iOS companion app: a WebSocket JSON server (TCP 9138, Bonjour `_trippin._tcp`, PIN-gated) — protocol at the top of the file, details in §8. |
| `ios/TrippinRemote/` | The iOS/iPadOS remote app (SwiftUI, iOS 17+): Bonjour discovery, PIN pairing in the Keychain, pads, scene grid with thumbnails, look/FX, dancer and transport pages, plus a built-in `DemoServer` for use without a rig (and for App Review). The `.xcodeproj` and `Sources/Info.plist` are generated from `project.yml` by `xcodegen` but committed, because Xcode Cloud builds the app on pushes to master from a plain checkout: after editing `project.yml`, run `xcodegen` and commit the result (it keeps `xcshareddata/xcodecloud`). Signing on this Mac needs the owner's Apple account in Xcode > Settings > Accounts. Speaks the `remote.rs` protocol; UI tests in `UITests/`. See its README. |
| `src/lights.rs`, `src/hue.rs` | Lights that follow the show: WLED over DDP (50 Hz), Hue Entertainment over DTLS (25 Hz), and non-streaming bridge bulbs a bar at a time. Settings > Lights. |
| `src/osc.rs` | OSC UDP input (9139) for TouchOSC/Lemur — maps addresses onto the same `RemoteCmd`s as the app. |
| `src/snap.rs` | Headless snapshot and benchmark rendering. |
| `src/packs.rs`, `packs/`, `tools/pack_build.py` | Effects packs: scenes shipped apart from the app (`pack.json`, `scenes/`, `videos/`, `scene_tags.json`, `scene_energy.json`), installed to `<data dir>/packs/<id>` (or `Settings::packs_dir`, a "Trippin Packs" folder the user picked, e.g. on another drive: `packs::move_packs` copies every pack there before deleting the old copies; the default folder is always scanned too) from the catalog or a `.trippinpack` file. Dev builds also read the repo's `packs/` (videos git-ignored; `TRIPPIN_NO_DEV_PACKS=1` hides them). Every scene lister goes through `packs::scene_files`/`scene_names`; tags and energy through `packs::merged_json`. |
| `src/video.rs`, `tools/video_pack.py` | Video clip scenes (`video_<clip>.wgsl`, all in packs). Clips are packed offline into `.tvid` (JPEG frames + index; no codec at runtime) and read from each loaded pack's `videos/` or `TRIPPIN_VIDEOS`. A decoder thread feeds two stacked frames into `vid_tex` (binding 9); `vid()` / `vid_cam()` / `vid_streak()` / `vid_grade()` in common.wgsl blend and shape them. |
| `src/showparams.rs` | Per-show controls for the `unity_*` shows (sidebar card): built-in Speed (clocks in `link.rs`, camera in the engine), Reactivity (engine-side, `TrippinLink.ApplyReact`) and Brightness/Saturation/Hue (`ext_look` on the returned frame, `Uniforms::look4`), plus `[TrippinParam]` knobs from the engine's manifest (`-trippinParams`). |
| `src/engine.rs`, `src/link.rs`, `unity/` | Unity engine (shows `unity_stage`, `unity_crystals`, `unity_flow`, `unity_leviathan`, `unity_sculpture`, `unity_colossus`, `unity_tidal_cathedral`, `unity_lightstorm`, `unity_prism`, `unity_aurora`, `unity_basscore`, `unity_pillars`, `unity_helix`, `unity_tesseract`, `unity_polyhedra`, `unity_knot`, `unity_gyroscope`, `unity_lattice`, `unity_pendulum`, `unity_spectrum`, `unity_eclipse`, `unity_lightrain`, `unity_warp`, `unity_ledwall`, `unity_fountain`, `unity_galaxy`, `unity_nebula`, `unity_ocean`, `unity_chladni`, `unity_tunnel`, `unity_orb`, `unity_radar`, `unity_djbot`, `unity_robot_rave`, `unity_assembly`, `unity_robot_club`, `unity_robot_band`, `unity_dj_battle`, `unity_coaster`, `unity_fluid`, `unity_murmuration`, `unity_ribbons`, `unity_bloom`, `unity_marble`, and the HQ shows `unity_fireworks`, `unity_chrome`, `unity_kaleido`, `unity_rain`, `unity_synthwave`, `unity_neon_portals`, `unity_fire`, `unity_ink`, `unity_fireflies`, `unity_winter`, `unity_bubbles`, `unity_halloween`, `unity_meteors`, `unity_lava`, `unity_jellyfish`, `unity_decks`, `unity_cdj`, `unity_movingheads`, `unity_groovebox`, `unity_lasers`, `unity_kinetic`, `unity_mirrors`, `unity_pixelbars`, `unity_fibres`, and the practical-light shows (the engine still carries them, but Trippin now draws them natively as `<x>_3d` and lists no `unity_` stub: `config::REPLACED_SCENES` maps the old ids) `unity_neon_hall`, `unity_neon_wall`, `unity_gimbal_rings`, `unity_bulb_grid`, `unity_chrome_helix`, `unity_light_forest`, `unity_gallery_cube`, `unity_chains` (v23; v22 was the decks/lasers rework) (the last three before marble need engine v17, marble v18, the HQ shows v19, the gear shows from decks to lasers on v20, kinetic to fibres on v21: `engine::scene_supported`); any `unity_*` scene is gated on live frames and hidden from the AI builder). `engine.rs` launches the player headless and supervises it; frames come back through a memory-mapped file (seqlock, top row first) into `gfx::Statics::ext` (binding 8 `ext_tex`); `link.rs` sends the show state over UDP. Cross-platform, nothing to start by hand. See `unity/README.md`. |
| `tools/*.py` | Offline pipelines: mocap and stock video to dancer clips, and so on. |

## 6. Writing a scene

- **The entry point:** `shaders/scenes/<name>.wgsl` with
  `@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32>`. The output is
  HDR, and present tonemaps it.
- **Scene tags:** every scene needs an entry in `shaders/scene_tags.json`
  (2-5 tags from the closed vocabulary in `src/tags.rs`; `void` has none).
  `cargo test` fails until you add it, and on any tag outside the vocabulary.
  Styles (docs/design/looks-styles-packs.md) pick scene pools by these tags, so
  tag by what the scene looks and moves like, not by who made it.
- **Scene catalogue:** every scene (Unity and camera ones too: the builder
  plans `unity_*` while the engine is on and new enough, `camera_*` when a
  camera is set; they carry a hand-set 1-5 `energy` there, since
  `--snap-energy` can't measure them) also needs an entry in `shaders/scene_catalog.json` (a pack's in
  its own `scene_catalog.json`): `see` (what's on screen, the words a lyric
  could point at), `mood`, and `colour` ("palette ..." when the global
  palette colours it, else its fixed colours). `ai::scene_catalogue` sends it
  with the energy and `about` line so the model picks scenes by a song's
  meaning (lyrics via `lyrics.rs`); palettes are described from their
  gradients (`palettes::describe`). Tests fail on a missing entry.
  `TRIPPIN_AI_DUMP=<file> trippin --ai-build <track>` writes the request
  without sending it.
- **Installed pack catalogues** — `TRIPPIN_NO_DEV_PACKS=1` skips the
  repo copies but still loads installed packs. Older video packs can
  lack `scene_catalog.json`. `packs::legacy_catalog` supplies missing
  descriptions from the matching bundled catalogue for installed shaders
  only. Keep new pack descriptions in their own catalogue.
- **Teaching the AI by example** (`teach.rs`): the editor's "Teach the AI
  from this show" (or `--ai-learn <timeline.json>`) writes a hand-made show
  block by block next to the music (kind, energy, the lines sung) into
  `<data dir>/ai_examples`; the newest two go into every build's system
  prompt. Text cues with `"seq":"sung"` place each word where the lyrics
  say it's sung (`ClipAnalysis::words`, `sung_hits`). LRCLIB line times can
  run seconds off in fast choruses (Money for Nothing), so a hand-timed show
  beats them.
- **Finish cues** (`CueKind::Finish`, presets in `config::Finish::PRESETS`):
  a show's lens & film finish latches like a palette but lives in
  `SHOW_FINISH` (main.rs), never in settings, and wins over the global and
  per-scene finishes until `end_show` clears it. The AI plans it by preset
  name (`"finish"` in a plan block, `ai::finish_of`).
- **Lyrics in the editor:** each clip block has a lyric strip
  (`lyrics::for_editor`, looked up once per song on a thread). Dragging the
  strip sets `Clip::lyrics_shift_s` (lines a remix up by hand; any shift
  counts as placed, and the AI builder and teach.rs apply it through
  `lyrics::shifted`); right-click puts a line, its words, or every line on
  screen as text cues (`add_lyric_cues`).
- **No dancer over video scenes:** `Renderer::scene_no_dancer` keeps the
  dancer off every `video_*` scene (footage has its own people), and a
  timeline with `dancers: false` (the editor's "Dancers" box) hides it for
  the whole show while keeping its dancer cues; the AI builder then plans
  none.
- **Header tags** go in the first 8 lines: `// @heavy`, `// @bloom 0.7`,
  `// @tonemap agx`, `// @title Display Name` and `// @no-dancer`. The
  dancer overlay stays off scenes with their own figures: `@no-dancer` for
  a drawn crowd (`stage_rig`, `laser_show`), and every scene tagged
  `character` (robots, androids) automatically (`Renderer::scene_no_dancer`). `@title` is the scene's
  human name in pickers/remotes — the file stem stays the id; without it
  the id is title-cased (`config::titleize`, acronym-aware).
- **Particle scenes** (`// @particles <count>` in the header, max 400k):
  the scene also defines `vs_particles` / `fs_particles`; the renderer draws
  `count` instances of 3 vertices (one triangle round a unit disc) with
  additive `GLOW_BLEND` over its `fs_main` in the same pass, in the app,
  thumbnails and snaps (`render::header_particles`, `compile_particles`).
  Stateless: every position is a function of the instance hash and the
  clocks. `fs_main` paints the background and fades `prev()` for trails.
  120k additive dots need ~0.1 per-dot brightness, and thin shells read as
  solid neon hoops: spread them. Every built-in particle scene is now a
  sim scene (below); `@particles` remains for stateless ones.
- **Native 3D scenes** (`// @native <show>` in a scene header,
  `src/native3d/`, `shaders/native3d/<show>.wgsl`; spike and results in
  `docs/design/native-3d-spike.md`): real meshes and a depth buffer drawn
  by Trippin's own wgpu, no Unity. A show implements `native3d::Show`
  (`build` its meshes once, `frame` fills a `Frame`: camera, 128 vec4
  globals, up to 1024 draws, each with a full `Xf` transform), reading `native3d::Rx`, the Rust port of the Unity
  kit's `Rx`/`DropDirector`/`Eased` (same vocabulary: `beat_s`, `clk`,
  `kick`, `spec_at`, `gain`, `tension`, `impact`). Check the native clock
  names when choosing a band. `Rx::tick` assigns `clk_bass` the whole mix
  (`clock4[0]`), `clk` the bass, `clk_mh` the mids and `clk_high` the
  stronger of the two high bands. Synthetic snaps give all four the same
  value, so use `--snap-track` to check independent motion.
  `pass.rs` renders HDR
  into the scene target before the scene pass (whose `fs_main` stub is
  skipped), so bloom, tone mapping, the finish and the dancer apply as for
  any scene; the app, snaps and panel thumbnails all draw it, and
  `--check-shaders` validates `shaders/native3d/*.wgsl` stand-alone (no
  common.wgsl). Coordinates are Unity's (y up, +z forward, left-handed;
  outward faces clockwise, culled back faces), so a Kit show ports line
  for line. Gotchas from the neon hall port: multiply the shader's output
  by `ACES_MATCH` (0.6): Unity's ACES is the full RRT+ODT, Trippin's the
  Narkowicz fit, and without it midtones came out 1.7x Unity's; a depth
  pre-pass runs before the lit pass (1.35 -> 1.03 ms), so draws must be
  opaque unless `Draw::add` (additive, after the opaque, both faces, e.g.
  `Env` haze); compare with the Unity show on one track's feed
  (`--dump-feed`, `-replayFeed -record` vs `--snap-track
  --palette sunset`: the feed's default palette is sunset, the snap's
  rainbow). The LitKit shows (bulb_grid, chrome_helix, gimbal_rings,
  light_forest, gallery_cube, chains, neon_wall: `<x>_3d`) share
  `lit.rs` (`LitShow`/`LineLights`/`CamRig`/`Env` haze) and `lit.wgsl`
  (`HqLit.shader`, modes 0-9, haze 10). Unity rotations port through
  `xf.rs`: `Euler(x,y,z)` is `Ry*Rx*Rz`, `q1*q2` is `m3_mul(q1, q2)`,
  `LookRotation`/`FromToRotation`/`AngleAxis` have twins; its tests pin
  them. A show whose meshes change (the neon wall's letters) returns them
  from `new_meshes`; a sign show gets its line from `set_text` (main.rs
  spells it for `neon_wall_3d`, the one sign scene (`ai::NEON_SIGN`);
  snaps use `--snap-title`). Unity's depth of field (`HqPost.Focus`) is
  not ported. **A native port replaces its Unity show** (owner): delete
  the `unity_<x>` stub, thumbnail, tag and catalog entries, and add the
  pair to `config::REPLACED_SCENES`, which carries saved shows, Looks,
  favourites, finishes, show controls and remote names over to the port.
  **Unity retirement** (owner, after a Codex triage of the 68 shows left):
  24 Unity shows a native scene already covers were retired, not ported
  (aurora, bloom, coaster, fireworks, flow, fountain, galaxy, gyroscope,
  halloween, helix, knot, lattice, ledwall, nebula, neon_portals, orb,
  rain, ribbons, sculpture, warp, movingheads, lightrain, polyhedra,
  stage). Each maps to its stand-in in `REPLACED_SCENES`. The seven
  port batches (spectrum through prism, murmuration through lightstorm,
  tunnel through tidal_cathedral, groovebox through cdj, fireflies through
  fire, djbot through dj_battle, fluid through leviathan) map to their
  own native `*_3d` scenes there. No built-in Unity stubs remain.
  Native show-local compute and offscreen passes live in `private.rs`.
  Each entry point infers its own bind group, so include exactly the
  resources that entry uses. Laser smoke samples the opaque depth in
  a second pass with a read-only depth attachment (`depth_ops: None`).
  Rebind the depth view on resize. Keep the same scene depth test for
  the additive sheets and cores.
  Laser Tunnel shares only the projector shader with Lasers. Keep the
  tunnel air unlit away from the shell. Its volume stores smoke and flow.
  Rasterize the entry faces of the closed scan cells, clip each ray to
  the exit planes and integrate only that short path through smoke.
  The tunnel WGSL is embedded in `private.rs` and needs a rebuild after edits.
  Native RobotKit (`src/native3d/robot.rs`) takes world-space targets, left
  first (+x at zero yaw). `robot_club.rs` reads Alice TCRW meshes, flipping
  X and swapping triangle indices 1 and 2 together. The UVs carry RG and BA
  byte pairs, unpacked in the vertex shader before interpolation.
  Video scenes with no clip on disk aren't listed at all
  (`packs::scene_files`): Trippin must not depend on packs.
- **Native geometry** defaults to `Geometry::Mesh`. For repeated props,
  `Geometry::Instanced` packs up to 8192 ordinary draws as a second vertex
  stream (model rows at locations 3–5, normal rows 6–8, p and e at 9–10).
  Depth, colour and reflections use the same upload. Sorting keeps the
  mirror prefix intact. For generated strips, use `Geometry::Strips` and
  `Frame::strips` with vertex and instance indices (fibres). `Frame::up`
  resets to world up each frame. The GearKit installation scripts give
  dimensions in metres, so `gear::finish` converts the entire rig and
  camera to 10 cm units together, after the beam fades.
- **Native DJ gear** (`booth.rs`, `gear_mesh.rs`, `booth.wgsl`) already
  uses 10 cm units. Skip `gear::finish`. Place controls in mm from the near
  left corner of the drawing in `tools/gear_textures.py`. Local +z runs
  toward the back. Flip V once when sampling the print. Mesh shaders opt
  into the same group 1 as the sky via `Show::mesh_map_slots`. Reserve
  every slot declared by the shared shader even when a show uses only
  one image. Supply maps in binding order starting at binding 2. The
  printed panels use a clamped anisotropic sampler at binding 0.
- **Native full-screen shows** opt into `Show::screens` and use
  `Geometry::Screen` if there are no meshes. `vs_full` reconstructs a ray
  with clip Y up. Instance 0 is the sky, 1 the foreground. Screen group 1
  binds the repeat sampler, the renderer's noise volume and two optional
  sRGB maps (`Show::images`, cached per device). Use `Show::dynamic_mesh`
  for fixed-topology ribbons. Keep native knob ids distinct from `speed`
  and `react`, which the renderer already exposes on every native scene.
- **Native sprites and bursts** use `Screen::Cutout` after `Sky` for
  depth-writing discs. Discard the corners in `fs_sprite`. A solid quad in
  the depth pre-pass would hide the sky behind the corners. `Screen::Sprites`
  is additive. Both draw six vertices per `Frame::sprites` instance.
  `Show::particle_counts` opts into one or two persistent GPU rings.
  Set `Frame::fields` gravity and style each frame and queue `Burst`s on
  `rx.kick_onset`. `particles.rs` shares the sim binding layouts, tracks
  the oldest potentially live burst including delayed trails, and clears
  the rings on cut-in. Keep the CPU lifetime bound in sync with the shader.
- **Native stage shows** use `Frame::beam`
  for cheap billboard segments (4096) and can use `Frame::glow` for soft
  sprites (8192). For beam fields, set `out.cam` first and use `stage::beam`
  for the 14 m to 5 m horizontal fade at the nearest point on each segment.
  `stage::BeatClock` unwraps `rx.beat_s` for cycles like Prism's six
  formations that don't divide 4096 beats.
  `Frame::mirror_floor(y, fog, gain)` reflects only draws,
  beams and glows submitted **before** the call. Submit haze afterwards.
  `fog` is a distance in scene units. Reflections fade completely at
  that distance (`fs_ground` in effects.wgsl). A density like 0.03
  blacked out Infinity Cathedral's entire floor. It uses 130.
  `BeamStyle::core` controls the falloff across the beam. A low value
  leaves hard edges on the billboard. Try 52 for shafts in haze or 86
  for short lightning segments (`native3d/impact`).
  Stop opaque walls at the floor plane. A wall extending below it can
  overlap its reflected copy and flicker in horizontal bands.
  The reflected camera reuses the geometry and instance buffers. The
  renderer embeds `effects.wgsl`, so rebuild after editing that shader.
  Use `rx.kick_onset` to launch an event and `rx.kick` for eased shape.
- **Native lighting rigs** (moving_heads_3d, mirror_cubes_3d; also
  glass_orb_3d, neon_shapes_3d, and the 2D light_cage and heartbeat; the
  owner asked for these "not using unity", after VDJ Toolkit 5). The
  first cut "lacked the polish of the reference": match the reference's
  *composition* (square-on to the rig, one bold figure filling the frame,
  saturated colour gradients, black elsewhere), not just its idea. A
  gobo-projector room was dropped for light_cage, whose crisp shafts are
  exact in 2D (the bar under each ray, found analytically). lit.wgsl has, besides the LitKit modes,
  11 BEAM (a `mesh::cone` drawn additive with its *back* faces shaded:
  the ray's span inside the cone is marched in the cone's own space,
  taken from the draw matrix, through smoke, with the gobo cut in),
  12 GLASS (additive fresnel shell), 13 GLOW (a soft sprite on a plane,
  e.g. a mirror's sparkle on a wall) and 14 MIRROR (chrome plus `e.rgb`,
  the light the show worked out the tile throws at the eye). `Lit::spot`
  adds up to 3 gobo projectors that light every surface with their
  pattern (`gobo()` ids: 0 open, 1 triangle, 2 starburst, 3 dot ring,
  4 breakup, 5 rings, 6 flower; `gobo_mix` morphs two), and `Lit::beam`
  draws a spot's shaft. Beams fade within a few metres of the lens (the
  converge formation's crossing point filled the frame), thin beams take
  7 march steps (mirror_cubes draws ~100: 1.8 -> 0.6 ms), and a mirror's
  reflected beams and sparkles are worked out on the CPU (`hit_room`).
  `--snap-energy` rates these dark rigs near 0; their blurbs say "club"
  so `scene_meta` lifts them to 0.6. `g[10]` (reset by `Lit::tick`): x is
  how cloudy the beams' smoke is (moving heads want an even haze), y the
  brightness of the studio a MIRROR tile reflects.
- **Sim scenes** (`// @sim <count>`, `src/sim.rs`, `shaders/sim.wgsl`):
  stateful GPU particles, for music that *pushes* things (owner: the
  stateless particle scenes' motion was "extremely basic"). Each particle
  keeps `pos`/`vel` (two vec4s; `.w` free for age or lifetime) in a
  storage buffer; `cs_sim` runs each frame before the scene and calls the
  scene's `sim_spawn(i)` (cut-in, hot reload, a skipped frame) and
  `sim_step(i, p, dt)`; `vs_particles` reads `sim_p[instance_index]`.
  sim.wgsl is added after common.wgsl only for `@sim` scenes
  (`sim::scene_src`, used by every scene compile and `--check-shaders`);
  group 1 is the particles (rw for compute, read-only for the draw), so
  frame-layout bindings are visible to COMPUTE too (`render::VIS`).
  All 13 particle_* scenes, 0.16-0.28 ms each at 1080p. A figure (lattice,
  knot, helix, sphere, rings, rose, sea) uses the **shape-scene pattern**
  (`sim_shape_step`): the figure is each particle's home, evaluated in both
  `sim_step` and `vs_particles`, and the state is only the offset from it,
  so the figure moves exactly as designed while kicks, snares, mids and the
  bass knock it about. Pass the kick `centre` (the helix axis, a ring's own
  centre; the sea passes each point as its own, then adds a kick front that
  rolls out to sea, or the whole sea would jump). Free particles (nebula,
  tornado, flow, fountain sparks, loose dandelion seeds) keep absolute
  positions. A fountain reacts best through its *launch* speed (sparks
  thrown during a kick fly higher, so the surge climbs the jet); punching
  every airborne spark up emptied the jets and left clumps.
  Figures of straight lines take no swirl (`sim_shape_step_k`, `loose`
  0): the curl noise is fine-grained, so even a tenth of it rippled the
  cube's lattice into tangles (owner: "quite distorted").
  Patterns that work:
  - Velocity **relaxes toward a target flow** (`acc = (target - vel) * k`,
    k 2.5-5): the target is built from eased audio (loudness sets speed,
    mids the curl-noise swirl via `sim_curl`/`sim_curl2`), and the
    relaxation is the smoothing, so no raw audio reaches position.
  - **Density comes from your own forces**: curl noise is divergence-free
    and never clumps or thins. Spring each particle to a home or a lane
    and let the bass tighten it (nebula home scale, flow's comb onto
    streamlines); breakdowns loosen it.
  - **Kicks are velocity impulses on `simc.onset`** (per band, how far
    `hits4` jumped this frame), not accelerations from `hits4`: pushing
    with the decaying `hits4` peaked the motion ~0.25 s after the kick
    (kick r 0.0 on Night Tools, visibly late); the impulse put it on the
    beat (r 0.3-0.45). Push every particle alike (radial shock, a twist):
    per-band push strengths scattered the nebula's filaments into fuzz.
  - Respawn at the stream's own speed, not from rest, or particles bunch
    where they come in (a bright band at flow's left edge).
  - Draw streaks along the screen velocity (`length` grows with speed,
    brightness spread over it) so speed reads as shape.
  Pitch: with `rot(a) * w.yz`, a *negative* angle tilts the camera down
  onto a floor (particle_sea first rendered as a sliver). A solid grid of
  points reads as a glowing ball: draw lattice *lines* (particle_cube).
- **Shape-changing particle scenes** (`particle_morph`, `particle_iso`,
  `particle_polygons`, `xmas_icons`, `xmas_snowflakes`). Owner, on the
  first versions: "underwhelming", reactivity "very basic" (a mid-morph
  burst and a small kick swell read as pulsing), and outlines should be
  "a filled in particle cloud". What works:
  - **Change on the bar, grow/shrink on the beat** (owner, after a
    version that changed shape every beat: "my goal was to have it
    grow/shrink with the beat, and change on the bar"). The figure index
    is the bar (`floor((u.beat - u.bar_phase*4)/4 + 0.5)`, a count that
    divides 1024; two bars in breakdowns), eased *out* (`1-(1-x)^3`) over
    half a beat so it lands on the one. Size: a beat envelope
    (`smoothstep(0,0.07,ph)*exp(-3.2*ph)` on `beat_phase`, the bar's one
    biggest) pumps it ~45% and lets it shrink back; `kick_swell()` adds a
    little. particle_polygons and the Christmas scenes still change shape
    every beat or two (the owner hasn't ruled on those).
  - **Filled solids:** 60% of the points on the skin (`fill() == 1`), the
    rest spread through the volume (`cbrt`), the same `f` for every figure
    so skin morphs into skin. Box surfaces: a random point in the cube
    pushed out along its ray (`d / max|d|`, uniform per face). Additive
    solids read as blobs, so light faces faintly and **edges** brightest:
    each figure returns an edge weight, packed into `pos.w` (key + 16 x
    edge level). No curl swirl on straight-edged solids while the beat
    plays: it frays the edges.
  - Particles are *free* on a stiff spring (k ~160, damping 1.6 sqrt k) to
    the moving home, so a jumped beat or bar becomes a short flight. Store
    what the draw needs in `pos.w`/`vel.w` from `sim_step`: recomputing the
    figure in `vs_particles` runs it three times per particle (morph went
    2.8 -> 1.4 ms).
  - Pitch with `rot(-0.6155) * w.yz` to look *down* isometrically; the
    positive angle viewed the block from below (owner: "off putting").
  - Quarter-turn "ticks" wind back on odd phrases so the angle stays
    continuous; in breakdowns the ease melts into a steady turn.
- **Drone shows** (`drone_show`, `drone_title`, `drone_xmas`, generated
  by `tools/drone_scenes.py` so their shared code stays identical (edit
  there, not the .wgsl): formations, text,
  flight, draw, water). 8,000 points fly directly between formations on
  `rx_beat()`. Order departures by source x and arrivals by destination x
  over one beat. A second spring leaves dust in the hold. Colours ride in
  `pos.w` as packed RGB divided by 32, lit in `vel.w` (spares park dark).
  The scale is exact and important. `cs_sim` respawns a particle if **any**
  component reaches 1e6, including packed metadata in the w channels.
  Text drones take the first of 14 fixed random tries that lands in a
  letter, so they need no stored state until the text changes. The water
  is last frame mirrored (`prev`), so the show reflects for free; keep the
  formations above the skyline, which fs_main draws *under* the drones.
- **Two-line title** (`gfx::TWO_LINE_SCENES`, `upload_title_text`): a
  "a\nb" string puts each line in half the title texture, and `u.look4.w`
  packs both widths (first line's share in the fraction, max 0.999; the
  second's thousandths in the whole part, min 1), so `floor(w) > 0` means
  two lines. main.rs sends "title\nartist" for drone_title and "MERRY
  CHRISTMAS\n<DJ name or HAPPY HOLIDAYS>" for drone_xmas; snaps split the
  sample line the same way.
- **`--snap-energy` writes the installed packs' `scene_energy.json` too**
  (Application Support), even with `TRIPPIN_NO_DEV_PACKS=1`. To rate new
  built-in scenes, back up and restore those files (the repo's `packs/`
  copies are what shipped) and keep only the new entries in
  `shaders/scene_energy.json`.
- **Scene controls** (`camera::scene_params`, up to eight controls in
  roto4 + roto5) serve the camera scenes only since `now_playing` was
  removed (owner, with type_field and crystal_cave; saved shows go to
  night_press / crystals_3d).
- **The now-playing line is a texture** (`title_tex`, binding 10,
  `gfx::Statics::title`, 2048x160 R8): main.rs rasterises "Artist - Title"
  (else the DJ name, else TRIPPIN) when it changes; `u.look4.w` is the share
  of the width it covers (look4 is the Unity look's xyz; w was spare).
  Sample with `title_mask(uv)`. A new FrameRes field touches 12 bind-group
  sites (render, snap, output). Layered text needs occlusion (near rows hide
  far ones) or it's an unreadable wall (type_field's first render).
- **Display names vs ids:** settings, timelines, remote commands and
  `disabled_scenes`/`favourite_scenes` all key on the id — never store or
  match a title. Dancer clips carry `"title"` in `clip.json` the same way
  (`dancer::clip_titles`).
- **The audio vocabulary** (see `common.wgsl`):
  - `u.lvl4`, `u.hits4` and `u.pres4` are loudness, transients and slow
    presence, per band: bass, mid, mid-high and high.
  - `u.clock4` are the energy clocks (in beats), for smooth speed that
    surges on drops.
  - `u.flow` is a smooth beat clock. `u.calm` goes from 0 while the beats
    play to 1 in a breakdown.
  - `u.intensity` is the overall drive. There's also `spec(x)` (the
    spectrum), `wave(x)` (the waveform), and the helpers `bpm_sin`,
    `bpm_tri`, `beat_pulse` (calm-aware), `random_on_beat` and
    `toggle_on_beat`.
- **Eased audio for shape** (`u.rx4`/`u.rx5`, filled each frame by
  `native3d::rx::ShaderRx` in the renderer and snaps): `rx_kick()`,
  `rx_snare()`, `rx_hats()` are hit envelopes (0 between hits, ~50 ms
  attack), `rx_tension()` rises through a build, `rx_impact()` is the drop's
  release, `rx_bass()`/`rx_mids()` eased levels, `rx_beat()` the
  bar-aligned continuous beat and `rx_formation(bars, n)` the formation
  index plus its one-beat morph. Prefer them to `u.kick`/`hits4` for shape,
  never in a motion integrator. The hits fire on how far a band *jumped*
  (`Pulse`): following `hits4` itself (as `Rx::kick` still does for the
  native shows) sat at 0.40-0.65 on a real trance track, a pump nobody
  could see; the native shows' `Rx::kick` is the same pulse now.
  `wave_eased(x)` is the waveform eased (~0.15 s) and auto-gained (raw
  `wave()` is a new shape each frame: scope drawn from it was "too
  reactive", owner). `spec_eased(x)` is the spectrum auto-gained per bin (`Rx::spec`): draw
  bars, skylines and meters with it, never raw `spec()` (0.04-0.3 on real
  music). Event shapes that should land *on* the hit grow as the pulse
  decays (`r = r0 + k * (1 - rx_kick())`, brightness the pulse): a ring
  that fades in over its first moments can't carry the kick (shockwaves'
  beat rings measured kick r -0.08 until the kick got its own ring).
  Feedback above ~0.5 under a busy trace or rings washes the frame (scope
  and shockwaves were mint and turquoise sheets at 0.90-0.93).
  `TRIPPIN_RX_DEBUG=1` logs them per frame. For native Fluid, Lasers and
  Leviathan, compare the `native_rx` lines too. They show the show's own
  feed after Reactivity, the onset, eased kick and values bound for the GPU.
  `TRIPPIN_LASERS_DEBUG=1` reports the formation, peak kick, onset count,
  spread range and outer beam's angular step on hits once per second.
- **Flight scenes:** a scene is a flight if its name/blurb says so
  (`ai::is_flight`) *or* it has the `flight` tag. Their architecture never
  changes shape and they never flash on the beat: put the music into light
  travelling over fixed structure (windows filling as meters in
  bass_blocks, rim light climbing arch_run's arches, a contour over
  wire_terrain, lit arcs round neon_portals' frames). A count is fixed or
  changes on a phrase with a morph (hypno's arms via `rx_formation`).
- **Other helpers:**
  - `palette(t)` is the global palette. Square it for saturation.
  - For noise: `hash21` (PCG), `noise`, `fbm`, `tnoise` (the 64³ volume) and
    `bluen`.
  - For shading and cameras: `fresnel`, `ggx` and `cam_ray`.
  - `smoke2d` and `laser_line` build laser and fog scenes.
  - `prev(uv)` reads last frame, for feedback.
- **Colour:** use a dark base and a saturated palette. Keep feedback gain
  around 0.15–0.2; above about 0.75 it blows out. Keep emissive surfaces
  below ~1.0 under AgX, or they go pastel.
- **Perf:** at most 1.3 ms at 1080p on the 5070 Ti. Measure it with
  `--snap <name> --snap-bench 120`.

### WGSL and shader gotchas

- `centred(uv)` has **+y pointing down**. Negate it when building ray
  directions (`rd.y = -p.y…`), or the world renders upside down.
- There's no swizzle assignment (`v.xy = …` fails), no ternary (use
  `select`), and `from` is a reserved word.
- `pow(x, y)` is undefined for negative x, so square by hand. `atan2(0,0)`
  is undefined, so use `angle()`.
- **Polar seams:** `angle(p)/TAU` wraps at ±π. Mirror the lookup domain.
- A per-pixel dynamically indexed `array` spills to local memory (1.4 ms
  became 11 ms). Recompute instead, or use `const` arrays with early-outs.
- Float `fract(sin(dot…))` hashes go blocky at large coordinates. Use the
  PCG `hash21`.
- `tnoise` channel stats are skewed (R p50 ≈ 0.22). Threshold against the
  measured ranges in `common.wgsl`, not 0.5.
- **AgX lifts blacks** about 3× compared with ACES. That's why transparent
  mode forces ACES.
- Uniform struct arrays need a 16-byte stride. Any change to `Uniforms`
  must be mirrored in `common.wgsl`, and in every constructor: main.rs,
  `render.rs::thumbnail` and `snap.rs`.
- One NaN lives forever in feedback. `prev()` and present sanitise with
  `finite()`.
- A roll (`rot` on screen coordinates) tilts the horizon. Use yaw on
  `rd.xz` for level scenes.
- Domain-repeated cities and facades: evaluate the current cell only, and
  clamp the march step.
- **Effects packs** (`packs.rs`): the pack list is read once at startup,
  because the scene list is fixed for the run (status, remote and timeline
  hold scene indices), so install, remove and on/off apply on restart. Never
  list `shaders/scenes` directly: use `packs::scene_files` (a pack scene is
  missing from the AI builder, snaps and `--check-shaders` otherwise). A
  pack scene whose name is taken is skipped. Bump `packs::API` when
  common.wgsl changes a helper packs call. `--snap-energy` writes each pack's
  scenes into that pack's `scene_energy.json`.
- **Webcam** (`camera.rs`, `Settings::camera`, nokhwa: MSMF / AVFoundation):
  a capture thread opens the picked camera only (nothing until one is
  picked), fits each frame to VID_W x VID_H RGBA, and the render loop
  uploads it to its own texture (group(0) **binding 13**,
  `gfx::Statics::cam`, `cam()` in common.wgsl; pack API 3) while a
  `camera_*` scene is on air or the camera layer is on. The **camera
  layer** (`Settings::camera_layer/key/amt/tol`, `Uniforms::cam4`) is
  composited in present.wgsl *after* tone mapping, so the camera looks like
  itself under ACES and AgX: behind (shows through the scene's dark parts)
  or in front, keyed (`cam_key`: green/blue chroma with spill pulled out,
  dark = luma, none); cam4.x + 4 rotoscopes it (`cam_roto` in
  common.wgsl: nine taps smooth and feed a Sobel ink line, the luminance
  stepped into soft cel bands; the key still reads the raw camera, and
  the camera_roto scene uses the same function). Its outlines come from a
  blurred copy: the camera texture carries a 4-level mip chain
  (`gfx::cam_mips`, built on the camera thread) and `cam_lod` blends
  levels. Traced at full size, hair, skin and sensor noise scribbled the
  owner's face. The Rotoscope look controls ride `Uniforms::roto4/roto5`;
  `--snap-roto amt,ink,detail,bands,pal` in snaps.
  On the other camera_* scenes roto4/roto5 carry the scene's own controls
  instead (`camera::scene_params`, values per scene in
  `Settings::show_params`), shown in the Perform page's "scene controls"
  card under the scene name; the camera layer is off on camera scenes, so
  the two never share the slots. Snaps: `--snap-cam-layer 1|2`, `--snap-cam-key
  0..3`, `--snap-camera-image <png>` for a still. `camera::LIVE` gates those scenes into rotation and shows
  the panel's "camera on" pill; the AI builder never plans them. Snaps never
  open a camera: `--snap-camera <clip>` stands a pack clip in (default
  dance_solo). Never open the owner's camera to test without asking. The
  macOS path (permission via `nokhwa_initialize`, `NSCameraUsageDescription`
  in release.yml's Info.plist) compiles on the M2. Two Mac-only traps: the
  hardened-runtime app needs `com.apple.security.device.camera` in
  `installer/macos/Entitlements.plist` (without it access is refused with no
  prompt), and nokhwa's `Closest` matches only its exact frame format, while
  Mac cameras offer YUYV/NV12 and no MJPEG, so `run` tries MJPEG, YUYV, NV12
  and then any format. The capture thread waits for the permission answer
  (`camera::PERM`) before opening: a session started while the prompt is up
  "opens" and never delivers a frame. The Settings picker lists cameras
  whenever it is open with none listed (a click alone never fired on macOS,
  so nothing ever asked). To test permission like a user, launch a copy of
  the bundle with `open` (a terminal launch borrows the terminal's camera
  access): give it its own `CFBundleIdentifier`, sign it ad hoc with
  `--options runtime --entitlements installer/macos/Entitlements.plist`, and
  `open --env HOME=<scratch>` so it reads a scratch trippin.json. A fresh
  identity blocks on a microphone prompt at audio start, before any window,
  and each re-sign invalidates the grant ("Failed to match existing code
  requirement"), so the owner has to click Allow again.
- **Person cut-out** (`segment.rs`): **MODNet** (portrait matting, Apache
  2.0, Xenova/modnet's ONNX at a pinned commit, SHA-checked; 384x224 NCHW
  in -1..1) downloaded on first use to `<data dir>/models`, run on rten
  in a pool of its own (~58 ms a frame on 6 threads; the shared 2-thread
  pool took ~100 ms). MediaPipe's selfie model (landscape 256x144, 0..1,
  bundled in `assets/`, SHA pinned by a test, ~3 ms) is only the stand-in
  until MODNet is there: on the owner's camera it kept the whole shelf and
  chair behind him. Rejected: Robust Video Matting (best and fastest, but
  GPL-3.0) and MediaPipe multiclass (grey haze over the room). Because
  MODNet is slow, the camera thread hands frames to a worker
  (`segment::Cutter`) and applies the newest mask, never waiting; the
  frame is fully cut away until the first mask. It runs only while
  `camera::WANT_CUTOUT` (set each frame by the render loop: the
  Person key, or `Settings::dancer_camera`), smooths the mask over frames
  and writes it into the frame's **alpha**, so `cam_tex.a` is the person
  (`cam_person()`; 1 everywhere when off) and the mips blur it for free.
  Camera scenes that draw only the person (`camera::needs_cutout`:
  camera_particles, camera_flame, camera_wake) also switch it on while on air.
  Wake Print alone bridges gaps in dark shirts before temporal smoothing.
  Its shader only samples level 0, so the worker and upload skip smaller
  mips for this scene. If you change that, update both live and snap paths.
  A camera clip in `--snap-bench` includes synchronous decode, cut-out and
  mip generation in `bench.tsv`. Live playback does that on workers.
  Check the separate camera prep and remaining wall times in stdout before
  attributing a slow snap to the shader. Repeated clip frames reuse raw
  predictions so temporal smoothing still advances on each source frame.
  **Camera Particles** move with the camera's *optical flow*
  (`camflow.rs`: pyramidal Lucas-Kanade on the 160x90 last mip, every camera
  frame, written into that mip's RGB as 0.5 + v/4 sRGB-encoded; the alpha
  stays the mask; `camera::needs_flow`/`WANT_FLOW` gate it). The cut-out
  alone (~17 masks/s, no direction) could only make particles jump to where
  the mask reappeared (owner: "not giving me the effect"). Flow reads ~0 in
  plain areas (a smooth shirt), so it's spread over the person by a
  confidence x mask weighted blur; without that the interior stayed behind.
  Each particle chases a target that rides the flow; quick particles also
  take the flow as velocity (a spring alone lags by speed), slow ones don't
  and form the trail. Off-body targets re-pick near the *target* (near the
  lagging particle kept them behind). Earlier dead ends: fixed screen spots
  lit by the mask ("a mask over some particles"); a pull back along the
  mask's slope (piled on the trailing edge, limbs vanished); targets drifting
  on curl flow (piled on outflow edges); MODNet at 256x160 (lost the owner's
  arms at his desk: check a real room with `TRIPPIN_SEG_DUMP`). Check motion
  with `TRIPPIN_SNAP_CAM_SWAY=250,2` + `--snap-camera-image` (a known sway;
  `TRIPPIN_FLOW_DEBUG=1` prints the measured flow; the stand-in clip's mask
  is too patchy to judge).
  **Camera Flame** is stateless: the blurred mask looked for below each
  pixel along a wavering path (blue-noise-jittered steps, or the steps
  show as stacked silhouettes), carved by rising noise. A feedback fire
  striped (one stamp a frame) and a constant added into the feedback built
  up into an orange wash.
  The dancer as you: slot 0's `SlotUniforms::camera` makes dancer.wgsl's
  `sample_layer`/`mask_size` read the cut-out (mirrored) instead of a
  routine's masks, so every dancer look, trail and burst applies.
  `--seg-test <image> <out.png>` checks MODNet on a still (`--seg-selfie`
  the stand-in; `TRIPPIN_SEG_TIMING=1` prints rten's per-op times);
  `--snap-cam-key 4` and `--snap-dancer-camera` with
  `--snap-camera-image` render it without a camera.
- **A pack found twice** (the repo's dev folder ahead of the installed copy)
  loads its scenes from the first copy but its clips from every copy
  (`Pack::also`, `clip_dirs`): the repo's packs carry no clips (git-ignored),
  so a dev build hid every video scene of the install. Settings > Effects
  packs flags missing clips (`missing_clips`) with a Re-download button.
- **Tempo-matched video** (owner: the best video scenes are the ones whose
  footage moves *to the beat*). **Never vary the footage's speed within a
  beat**: a per-beat surge (tried as `video::pump`) read as unnatural. The
  head runs at a steady tempo-set speed and is nudged at most
  `MAX_NUDGE` (3%) to drift onto the grid; the kick shows in the scene's
  light (soft-attack grid kick: longer glints, an exposure breathe up to
  12%). Clips with a real
  rhythm get `<clip>.beats.json` from `tools/video_beats.py` (run it on new
  clips before `pack_build.py`): their speed is set so their own hits fall
  on the beats. The video
  model leaves a 2/4-frame highlight flicker and 8-frame chunk rhythm in
  every clip — the analyser box-filters and skips those, or every clip
  "has" a beat.
- **Bar-locked video** (`// @video-lock` in a scene header, `video.rs`
  `lock_step`): the loop spans the fewest power-of-two bars that keep it
  at or under `MAX_SPEED` (1.15x; an 11.3 s clip at 128 BPM is 8 bars,
  0.75x — rounding to the nearest gave 4 bars, 1.4x, at 119 BPM, "very
  fast"), and hit clips take hits per beat by the same cap; doubled in
  breakdowns, aligned to the downbeat. The head drifts onto the grid by a
  small speed nudge, and only cuts onto it on a bar line when more than a
  beat off; fills stutter a
  half-beat slice, drops scratch back half a beat. Use it on club footage,
  not flights or drives (no beat tricks there, AGENTS §2).
- **Video scenes** (`video_*`): footage is display-referred, so pass it
  through `untonemap()` (present's inverse) or it comes out washed and
  dark. Never warp footage of buildings or roads (architecture rule):
  reshape its *lights* (`vid_hl`, `vid_streak`) instead; only abstract
  fluid footage may be displaced. Driving/flight clips must say "driving"
  or "flying" in their blurb so `scene_meta` flags them (no strobe fills).
  Playback speed is the CPU play rate (`video.rs`), eased from the drive.

### Adding a dancer/musician clip

- Sources are free stock silhouettes (credited in `dancers/CREDITS.md`).
  `tools/stock_dancer.py` mattes, loop-searches, seam-crossfades and crops;
  `tools/ai_dancer.py` (rembg) handles footage that isn't a silhouette.
  Then `tools/beat_align.py` (accent on the downbeat), a contact sheet to
  eyeball it, and `tools/mirror_clip.py` for the `_mir` variant.
- **`--matte bg`** keys off the frame's median backdrop colour — use it for a
  subject on saturated seamless paper (red/blue/green), where `dark`'s pure
  luma test keys the backdrop itself.
- **`--bpm auto`** measures the footage's own playing tempo from mask motion
  and counts the loop in whole footage beats. Musicians need it: a clip
  looped at 124 BPM while the drummer plays at 106 lands hits between the
  live beats Trippin retimes to.
- The auto `energy` measure undervalues clips with big props or small
  movement (drum kit, seated strumming) — hand-set it in clip.json.
- **Sourcing footage:** Mixkit pages expose `contentUrl` in JSON-LD and
  `assets.mixkit.co/videos/<id>/<id>-720.mp4` serves any ID (probe ranges;
  `<id>-thumb-720-0.jpg` is the preview). Pexels pages are Cloudflare-
  blocked but `pexels.com/download/video/<id>/` 302s to the file, and
  `videos.pexels.com/video-files/<id>/<id>-sd_<w>_<h>_<fps>fps.mp4` guesses
  smaller renditions; `images.pexels.com/videos/<id>/pictures/preview-0.jpg`
  thumbs IDs cheaply. Pixabay is fully blocked.
- **AI-matte props:** `u2net_human_seg` erodes held instruments entirely (a
  guitar becomes part of the body blob); `isnet-general-use` keeps them but
  also mattes person-adjacent *equipment* on cluttered stages — drum kits,
  monitor wedges, cables end up fused to the silhouette and can't be
  separated by component or alpha cuts.
- **Mid-alpha mattes:** a `--matte bg` clip that renders see-through
  (guitar bodies, clothing in the key colour) is fixed by
  `clean_masks.py --bg-weight 0 --static-max 1.0 --solid 1.0 --thresh 0.2`
  — raise every kept pixel to full opacity. Keep `--static-max 1.0` for
  seated/dwelling performers or the body is rejected as static backdrop.
- **Alice API footage** (key in `alice.env`, docs `alice.md`, host
  `https://alice.deviousweb.com/api`): POST /agent/{image,video}, poll
  status_url; video returns MP4 bytes, image returns base64 JSON. urllib's
  default UA is 403'd — use curl. **LTX-2.5 cannot render an upright
  guitarist**: every t2v/i2v/fl2v take bends the figure into the same
  hunched rock crouch regardless of prompt wording or pinned end-frames —
  the motion prior is baked. For an upright musician, generate a still via
  `/agent/image` (Flux obeys pose prompts fine) and animate it with
  `tools/puppet_dancer.py` (soft-elliptical-region warp: head nod, strum
  forearm, sway+bob; periodic so the loop wraps and strums land on beats —
  omit `accent`, don't run beat_align). Flux silhouettes keep interior
  white line detail (strings/f-holes) — `binary_fill_holes` in the tool
  takes care of it.
- **Procedural musicians:** `tools/guitar_choreo.py` + `mocap_dancer.py
  --male --guitar` also exists but the rendered body reads as a cartoon —
  prefer the Alice-still + puppet-warp route for humans-with-instruments.

## 7. Rust and app gotchas

- **Never take the same `Mutex` twice in one statement.** Temporaries live
  to the end of the statement, so
  `Status { a: lock(&m).x, b: lock(&m).y }` deadlocks the render thread.
  Take one guard first.
- **Lock order:** never hold the `timeline` lock while locking `settings`.
- **Unticking a dancer routine lifts a hand pin** (`DancerLayer::uniforms`,
  `seen_disabled`): a clicked/cued/remote routine is pinned and the
  watchdogs skip it, so a drummer unticked while pinned stayed on screen.
  Only a *change* of the list lifts it, so previewing an unticked tile sticks.
- Settings changed on the render thread must set `shared.dirty` to be
  saved. Timeline cue playback must **not** persist (`fire_cue(…, persist:
  false)`); show state must never leak into `trippin.json`.
- New `Settings` fields need a `Default` value. `#[serde(default)]` keeps
  old files loading. Enums that can lose variants use `#[serde(other)]` on
  the last variant.
- **trippin.json must survive newer builds** (`Settings::parse_lenient`): a
  strict parse once dropped the whole file over one unknown hotkey action
  written by a newer dev build, so every setting (the Unity link included)
  reset on each launch of the installed app. Unknown actions in `keys` /
  `midi_notes` are filtered and any other field that doesn't fit is
  skipped on its own. Dev builds run from the repo use the owner's real
  settings: run them from a scratch folder (§4).
- `Settings.palette` can be `"auto"` — a pseudo-palette, not a gradient.
  `render_loop` resolves it per frame through `palettes::Auto` (music mood →
  a named palette, with hysteresis so the LUT can't strobe). Pickers and
  validators must use `palettes::all_names()` / `is_valid()`, never
  `names()` alone, or the option silently disappears.
- `"art"` is the other pseudo-palette: the now-playing cover's colours
  (`albumart.rs`; falls back to auto). Sources put a cheap `ArtHint` (paths,
  URL, bytes) on `Track`, and **`Track` equality ignores it**, so a cover
  that turns up a poll later isn't a track change (`art_serial` carries it).
  The `albumart` thread resolves and builds the LUT off the render thread and
  publishes it with `palettes::set_art`; the render loop keys it
  `art#<serial>` (link and lights cache palettes by that name) and fades
  to it over a bar (`palettes::Fade`, uploaded through `set_palette_lut`).
  Serato's history stores paths without the drive (`serato_path`). The AI
  builder is not offered `art`: a timeline show plays a file, not the
  now-playing track.
- **Audio streams die mid-set and must be rebuilt, not just logged.** A
  WASAPI loopback can strand silently (default-device change, session
  invalidation) — the callback keeps running but delivers nothing, or the
  error callback fires once and the stream is over. `AudioEngine.dead`
  flags fatal `cpal::ErrorKind`s (`Xrun`/`DeviceChanged` are *not* fatal:
  glitches and automatic reroutes); the analyser's `recv_timeout` feeds
  silence on a stall so features decay instead of freezing; and a
  render-loop watchdog rebuilds the engine on `dead`, a stale `phase_at`,
  or ~15 s of silence, with backoff so a genuinely quiet/unavailable source
  isn't re-opened every frame. Never run that watchdog while a timeline
  show is playing — a paused song's silence is legitimate.
- `trippin.json` can carry a UTF-8 BOM (Notepad, PowerShell 5), and loading
  strips it. Do the same for any user-edited text files you read.
- Anything that re-installs global taps (see `rec.rs`) must drop the old
  instance **before** starting the new one.
- **The GPU baseline** (`perf.rs`, Settings → "Run the performance check")
  steps every `@heavy` + `unity_*` scene live on the render thread and
  writes `perf.json`. wgpu scenes are timed by real frame ms; `unity_*`
  shows by the engine's `seq` counter (the scene itself is a blit, and the
  check borrows the link even when `unity_link` is off — via the per-frame
  settings clone, never persisted). Under-30 fps scenes land in
  `disabled_scenes` and get a "slow" tile tag, but stay manually
  re-enableable. Pressing the button again cancels and restores the scene.
- egui 0.36: `TexturesDelta` must be drained, not iterated. The text-field
  key sets live in both `panel.rs` and `editor.rs`.
- **egui 0.38 ships no fonts by default**: its `default` features are
  empty, and the bundled fonts sit behind `default_fonts`. Without it every
  panel label drew as a square (the M2 caught it). Keep
  `features = ["default_fonts"]` on `egui` in Cargo.toml; eframe (the
  agent) still turns it on by itself.
- The Windows GUI build uses the `gui` feature for no console window. Don't
  pass `/SUBSYSTEM:WINDOWS` via `RUSTFLAGS`.
- Worker threads must always reply to their channel, even when they panic
  (use `catch_unwind`). A dropped reply wedged the editor.
- **Windows `accept` inherits non-blocking** (unlike Unix): a stream from
  a `set_nonblocking(true)` `TcpListener` arrives non-blocking, and
  `set_read_timeout` is a dead letter on it — `read` returns `WouldBlock`
  instantly. Call `set_nonblocking(false)` on every accepted stream (see
  `remote.rs::client`). The symptom is random `WouldBlock`/reset reads —
  easy to misread as a firewall.
- **Network tests bind `127.0.0.1`** (`Server::start_on`, `Osc::start_on`):
  binding `0.0.0.0` in a test pops the Windows firewall prompt and stalls
  the socket I/O until it's acknowledged. Same reason mDNS adverts are
  skipped on loopback binds.
- `f32::signum(+0.0)` is **1.0**, not 0.0. An ease like
  `v += rate*dt*(target - v).signum()` never rests: at `v == target` it
  steps up `rate*dt` then eases back — a two-frame judder (this made the
  branding logo wobble horizontally whenever the DJ name was off). Guard
  the at-rest case (see `overlay.rs::ease_vis`).
- **Unity show controls** (`showparams.rs`, `ShowParams.cs`): Speed must
  re-integrate the clocks (`link.rs::apply`), never multiply them, or a
  slider move jumps every show's camera. Knob values are keyed by the C#
  field name, lower-cased. `TRIPPIN_ENGINE=<exe>` runs a dev player build in
  the app, so a new show can be tested without publishing an engine.
- **Lights** (`lights.rs`, `hue.rs`): the render loop only hands a
  `LightFrame` to worker threads; never put network I/O on it. Patterns are
  timed from the *predicted* beat grid plus a per-device lead, not from
  detected hits. LED colours: don't square the palette as the HDR scenes do
  — with the LED gamma it left strips at 2-10 of 255. White flashes are
  capped at 3 Hz and never go to Hue. `--lights-demo <ip>` plus WLED's live
  view (`ws://<ip>/ws`, `{"lv":true}`) shows what a strip really displays.
- **Hue is the one HTTPS exception to the trust-store rule:** bridges use
  Signify's private CA, so `hue::call` pins the bridge certificate's SHA-256
  at pairing (rustls custom verifier) and refuses a change. Don't reuse that
  verifier for anything else. The Entertainment stream is DTLS 1.2 PSK
  (`webrtc-dtls`, a single-threaded tokio runtime inside the lights thread):
  the PSK identity is the *application id* from `GET /auth/v1`'s
  `hue-application-id` header, not the username. Start the area before the
  handshake; stop it when done (also in `exiting`). Non-Hue bulbs can't
  stream: they're plain light commands at <= 8/s total (`slow_worker`), a
  bar at a time, with each light's state saved and restored.
- **Update check** (`update.rs`, `Settings::update_check`/`update_skip`):
  one GET of the repo's release list at startup, generic user agent;
  only `vX.Y.Z` tags count (packs and Unity engines are releases too, so
  "latest" isn't the app), drafts and prereleases skipped. The panel's
  banner opens the release page; "Not now" skips that version.
  `TRIPPIN_UPDATE_AS=0.30.0` pretends to be an older build to see it.
- **HTTP clients use the OS trust store** (`config::tls()`, ureq's
  `platform-verifier` feature). ureq's default bundled roots failed with
  `invalid certificate: UnknownIssuer` on the owner's M2, whose network
  inspects HTTPS. Every new `ureq::Agent` must set
  `.tls_config(crate::config::tls())`. TLS runs on rustls's aws-lc-rs
  provider (post-quantum key exchange; ring is deprecated in rustls), in
  ureq and in hue.rs alike.
- **Dependencies are kept current and audited:** `cargo audit` in the repo
  and in `agent/` must come back clean (`.cargo/audit.toml` lists the
  advisories we can't fix yet, each with why it doesn't reach us). wgpu
  waits for egui-wgpu (egui 0.38 is on wgpu 30), and rten for
  beat-this (0.24): bump those with them.
- The render thread is **not unwound on quit**: its locals' `Drop`s never
  run (macOS Cmd-Q doesn't even return from `run_app`). Process-level
  cleanup (killing the Unity player: `engine::shutdown`) goes in
  `ApplicationHandler::exiting`, with state the event thread can reach.
- **A crash or force-quit skips `exiting`, so the Unity player is orphaned.**
  It quits by itself ~15 s after its feed stops, but a Trippin relaunched
  inside that window feeds the same UDP port, so the orphan lived on
  (writing to the dead instance's frame file) and the new player exited at
  once (`exit status: 0; restarting`, in a loop): no Unity until it was killed
  by hand, and a perf check then scored every show 0 fps. `Engine::new` runs
  `engine::sweep_stale_players` on a thread before the first spawn: a player
  names its owner in `-trippinFrame …/trippin-engine-<pid>.frame`, and it is
  stopped only if that pid is no longer a running Trippin, so another live
  Trippin's player is never touched (only one player can run at a time
  either way). Any change to the frame-file name must keep `frame_name`.
- **wgpu's Metal backend reports vendor 0 for every Mac GPU.** The
  `@heavy` gate checked `vendor == 0x106b` (Apple), so "auto" turned 3D
  scenes off on every Mac, the owner's M2 Pro included. Apple Silicon is
  now known by its adapter name ("Apple M…") on Metal (`render.rs`
  `apple_silicon`). Don't key anything else on the vendor id on macOS.
- **macOS: tag egui window layers sRGB** (`egui_win.rs::tag_srgb`, after
  every `surface.configure`). wgpu leaves an sRGB surface's CAMetalLayer
  untagged, and the window server flips untagged content between
  pass-through and colour-matched every second or two — the control
  window visibly "pulsed" during a set. wgpu resets the colorspace on each
  configure, so re-tag after each one.
- Panel scene thumbnails are rendered once and disk-cached, except
  `unity_*` tiles: they are stills shipped in `shaders/thumbs/<show>.png`
  (`render::engine_thumb`, never cached). Grabbing them from the engine's
  live frame showed whatever show was on air, or nothing (owner: "no image,
  or the wrong image"). **A new or reworked Unity show needs its still:**
  `python tools/unity_thumbs.py --player <build>/TrippinStage.exe --feed
  <dump-feed.jsonl> unity_<x>` (it also deletes stills of removed shows).
- The pointer over the visuals is hidden while fullscreen (synced in
  `about_to_wait`); the panel/editor windows keep theirs.
- **Hold actions** (`Action::is_hold`: HoldEcho, HoldBurst) act on the
  press *and* the release: MIDI now passes note-offs (`MidiNote(note, false)`,
  `App::midi_release`), the visuals and panel windows pass key releases
  (`App::key_release`), both as `Msg::Release`. Every other action still
  ignores releases. A press with no release (remote, OSC) lets go after 16
  beats (`Burst::MAX_HOLD`, `HOLD_ECHO_BEATS`).
- **MIDI** (`midi.rs`, `midimap.rs`): midir's callback thread posts
  `AppEvent::Midi(midimap::Msg)` (note on/off, CC, program change) through
  an `EventLoopProxy` — the event loop type is `EventLoop<AppEvent>`, so
  `ApplicationHandler<AppEvent>::user_event` dispatches. `App::midi_msg`
  is the single entry point: the MIDI page's learn (`Panel::midi_ui`),
  then the Keys page's (`midi_learn`, notes only) and its `midi_notes`
  actions (`midi_note`), then the MIDI page's `Settings::midi_map`
  through `midimap::Router`. **Every mapping target becomes a
  `remote::RemoteCmd`** run by `remote_cmd`, the same path as the LAN
  remote and OSC, so a new thing to map is a new `RemoteCmd`/`SetKey`
  (and the remote and OSC get it too); `SetKey::SceneCtl(k, 0..1)` moves
  the on-air scene's k-th control (camera scene, rotoscope look or Unity
  show). CC buttons fire on crossing up through 64; controls take the CC
  value across their range. `TRIPPIN_MIDI_TEST='b0 15 7f;500;c0 02'`
  injects messages at startup (no controller needed);
  `TRIPPIN_PANEL_TAB=midi` opens the panel on a page. Pad presses record
  as timeline cues too. Only note-on with velocity > 0
  counts (note-off / vel-0 is the pad release — acting on it doubles
  toggles). Bindings are `Settings::midi_notes` (action → note, any
  channel; one note = one action, learning steals it). WinMM has no
  unplug event: `about_to_wait` rescans `midi::ports()` every 3 s and
  drops a connection whose port vanished, so replugging recovers. midir's
  macOS backend is CoreMIDI — the code isn't cfg-gated, but it hasn't been
  compiled for macOS yet.
- **Tempo octave: one reading per tempo, 75-150 BPM.** `HALF_TEMPO_ABOVE`
  (150) halves fast reads and `DOUBLE_TEMPO_BELOW` (exactly half of it)
  doubles slow ones, in every path that sets a tempo: `nn_apply`,
  `estimate_tempo`, the end of `frame`, `song.rs` and `beats::fit_grid`
  (plus cached grids on read). The neural fit accepts 55-290 BPM, and Beat
  This! sometimes finds every other beat on a sparse stretch: unfolded, a
  130 set locked at 65, and the keep-the-live-level rule then turned every
  correct 130 fit back into 65. Any other floor lets the two folds undo
  each other.
- **Beat This! grid fit** (`beats.rs::fit_grid`): the model sometimes emits
  *confident* beats at ~1.5x tempo plus dozens of junk downbeats through a
  breakdown. Counting those as beats skewed tempos by 2-3%, and a slightly
  wrong tempo spreads the downbeat vote over all four phases. So: refine
  beat times sub-frame (raw peaks are on a 20 ms grid), take the period
  from steady runs that agree with the median, number each beat against
  the previous accepted one and skip beats between grid lines, reject
  residual outliers and refit, and let only accepted beats' downbeats vote.
  Check changes with `--beats` on several tracks: real tempos come out as
  round numbers (125.00, 130.01, 140.87).
- **Live beat tracking** (`audio.rs` `nn_apply`, `fit_window`): the onset
  comb locks onto the strongest onsets — off-beat bass and hats in a lot of
  house — and the autocorrelation reads 0.1-0.3 BPM low, so the beat slid
  behind and sat on the off-beat for whole sections. Beat This! now runs on
  a 15 s window every 5 s (8 s for the first) and each window's beats are
  fitted to a straight grid: numbered along the median interval *and* the
  live period, from each of the first four beats, beats off the grid lines
  skipped (double-time hats, a second track in a transition), outliers
  dropped, recent beats weighted (6 s) so pitch ramps are followed. A clean
  fit (rms <= 2.5% of a beat) sets the tempo (blended by beat count); the
  live phase **slews** onto it (`slew`, `SLEW_S`, 40-200% speed, never
  backwards) — never jump the beat count, a jump re-labels bars and
  restarts phrases. That includes a new tempo: it once snapped forward to
  the next beat (a -0.02 beat correction became +0.98; Codex's review
  found it), and on two crossfaded test mixes the slew put 87-94% of bars
  on the downbeat against 78-83%. Guards, each from a failure on a real recording: a fit
  at 2x/0.5x the locked tempo is read at the live level (the model flips
  levels in builds); a different tempo, a >1% step, or (locked) a >1/4-beat
  phase correction needs two windows to agree, a >0.4-beat flip three
  (a transition between two tracks a fraction of a beat apart dragged the
  beat half a beat off for 19 s, and overlapping windows can share one
  confusing stretch); loose fits only go half way. The bar is per-slot
  downbeat evidence (`nn_down_ev`, decaying x0.8 per 5 s *of time*) that
  moves only when another slot has twice the current one's, at most once
  per 30 s (the model's downbeats wobble 1<->3 on Deadmau5 – Not Exactly;
  a transition swung the bar 3>0>3>0 in 45 s); the bass vote can't touch
  a bar the model set unless it has had no usable window for 3 minutes. A
  manual downbeat tap outweighs about a minute of windows. While fits are
  fresh (`NN_FRESH_S`) the comb is off and the autocorrelation can't move
  the tempo. Nothing may publish a tempo over `HALF_TEMPO_ABOVE` (150, the
  owner's rule: a 160 read is 80): every fit over it is read at half tempo,
  locked or not, and `frame` halves the period as a last guard; song
  analysis (`song.rs`, `song_grid`) uses the same constant. Without the model the comb path still runs, and it is poor
  (it was before too): mostly off-beat on house.
  **Measure every change** with `--beat-eval` on several tracks *and* the
  mic recordings: it reports phase error vs Beat This! over the whole file
  (cached `<file>.gt.tsv`; skipping beats where the reference runs at
  another metrical level), slips, bar accuracy, live grid events (bar
  moves / position jumps), the director's cuts and phrase re-anchors, and,
  independently of the model, where the low-band onsets land on the live
  beat (`sharpness`: higher = the beat sits on the kicks). A synthetic
  track with exact truth (kicks, off-beat bass, 30 s pad breakdown, snare
  build, 128->130 ramp) caught what real tracks hid. `TRIPPIN_NN_DEBUG=1`
  logs every window's fit and decision, `TRIPPIN_NO_NN=1` runs the
  fallback, `TRIPPIN_EVAL_DUMP=1` writes the hop log, `TRIPPIN_WIN_TEST=1`
  compares the model on 15 s windows with the whole file (windows put
  beats ~9 ms later on mic audio, 0-25 ms by window: the live beat's
  residual lag, which `latency_ms` covers). The reference is a
  reference, not the truth: it flips to double time on mic audio and picks
  one of two grids in a transition. `main` caps rten at 2 threads
  (`RTEN_NUM_THREADS`); it barely scales past 4 and would otherwise take
  every core.
- **Lost capture audio is put back as silence** (`build_stream`): the
  analyser keeps time by counting samples, so an overrun (~1/min on the
  owner's mic input under load) or a chunk dropped on a full channel left
  the beat late for good, and the model can't see it (it counts samples
  too). A buffer's capture timestamp (QPC on WASAPI, clean to ±0.03 ms)
  later than the last buffer's length predicts, by over 1 ms, is filled
  with that much silence; dropped chunks are owed and sent as silence.
  `TRIPPIN_GAP_DEBUG=1` logs fills. macOS's sysaudio path doesn't do this.
- **Drumless breaks coast** (`audio.rs` `frame`, the flywheel): a break
  with pads/vocals isn't silent, so re-estimating every 0.5 s ran the
  tempo autocorr and the phase comb on an envelope with no rhythm. The BPM
  wandered (124 → 72 → 131 in a test), the beat count slipped (a whole
  phrase in 32 s) and bars/phrases reset. After a confident lock
  (`had_lock`), a beatless stretch (silence or `groove` < 0.22) now
  freezes `estimate_tempo`, `correct_phase` and the downbeat vote, and
  coasts on the locked tempo. Neural windows still run, but only their
  beats from where the beat was present count; through the breakdown
  itself a fit may only nudge the phase (tempo within 0.5%, phase within
  0.12 beat, or a bigger correction seen twice) and never the tempo or the
  bar: the model finds a consistent "grid" in pure pads (129.2 BPM on a
  128 synthetic break, which slipped the count a beat by the drop). Leaving needs `groove` >= 0.6 for 2 s: stray
  kicks in a build-up otherwise resumed tracking on a sparse envelope and
  locked 74.9 BPM on a 130 track. Past `FLYWHEEL_MAX_S` (90 s) the lock is
  forgotten so a kickless track still gets tracked. Test:
  `grid_holds_through_drumless_break`; check with `--groove-test` on
  D.O.D. – Set Me Free (breakdowns at about 38-66 s and 142-178 s).
- **Tempo shadows** (`audio.rs` `estimate_tempo`): autocorrelation peaks at
  the *pattern* period, not the beat — a bassline cycling every 1.5 beats
  ("Injected With a Poison") makes the raw max sit at the 1.5x shadow
  (127 -> 84.5, the reported 127 <-> 85 flap). Two defences: `score_of`
  subtracts `acs[2*lag/3]` so a lag explained by a faster pulse loses the
  pick, and once `confidence > 0.25` a challenger must beat the incumbent
  lag's own score by a margin (1.75x on a simple-harmonic ratio — 1/2, 2/3,
  3/4, 4/3, 3/2, 2x — else 1.1x). A persistent suppressed challenger can
  still escape after ~6 s, but a harmonic shadow only toward the
  higher-prior tempo, so a wrong-side lock self-heals while the true lock
  can't be usurped. `TRIPPIN_TEMPO_DEBUG=1` prints cur/best/inc scores.
  Regression tests: `tempo_inertia_holds_against_triplet_shadow`,
  `tempo_recovers_from_wrong_side_lock`, `tempo_follows_genuine_change`.
- `song::load` uses the Beat This! grid when `beats::ready()` (downloaded and
  `Settings::beat_model` on); downbeat agreement < 50% keeps its tempo but
  picks the bar by bass vote. `ai::build_show` returns re-detected grids
  (`ShowBuild::grids`) and the editor applies them before adding cues.
- **AI show builder** (`ai.rs::anthropic`): the default is
  `claude-sonnet-5-5`. Claude 5-family models reject a forced
  `tool_choice` (`tool`/`any`) with a 400, so `emit_plan` is offered with
  `auto` and the system prompt asks for the call. Thinking is always on
  and counts toward `max_tokens` (keep it ≥16k). Check `stop_reason`
  (`refusal`, `max_tokens`) before reading content. `output_config.effort`
  and `fallbacks: "default"` are sent only for the 5-family ids (the model
  and endpoint are user-editable), and the fallback only to
  api.anthropic.com. When bumping a default model, add the old id to the
  retired-id reset in `Settings::load`.
  - With `Settings::ai_web_search` the request also offers the
    `web_search` server tool (max 4 uses); a `pause_turn` stop is resumed
    by re-sending with the paused content appended as the assistant turn.
  - Show rules live in two places: the system prompt asks for them, and
    `expand_plan` enforces them (routine pace by block kind via
    `routine_energies`/`CALM_MAX`, neon look in sung calm blocks, drop
    impact top-up, title card fallback, mid-song `void` ignored). Change
    both together. Unknown routine names are replaced by pace, not dropped.
  - Analysis runs on the *timeline clip's* grid (`analyze_song(…, c.bpm,
    c.first_beat)`) so an editor-nudged grid still lines bars up with cues.
  - Structure (`find_boundaries`): novelty over 3-bar-median-filtered,
    z-scored features (energy, onsets, vocal, air, mid) + half the
    bar-to-bar jump, isolated fills boost the next bar, phrase grid voted
    with a bar-0 prior; a peak one bar off the grid always snaps onto it
    (and so does a fill-led split): The Reflex's vocals and fills come in a
    bar into the phrase, and the 9-bar and 5-bar sections they made put
    every later block, and so every cut, a bar off (owner: "the phrasing
    is off"). The grid's prior is the bar the *music* starts on
    (`music_start`): a beat grid runs back to t = 0, and Silence's Tiesto
    edit has one near-silent bar before the track, so every block and cut
    sat a bar early. Only near-silent bars (< 30% of the median) followed
    by the full track (>= 80%) count as a lead-in; a fade-in (The Reflex)
    or quiet intro is in the phrase. A lift out of a lead-in isn't a drop,
    and on a settled grid (its phase >= 2x any other's vote) a fill half a
    phrase off leads into the next grid line, and so does a strong change
    (Silence's drums cutting out at 99). The grid can move mid-song
    (`drop_anchors`): edits and radio mixes drop or add a bar (Silence's
    Tiesto edit is a bar short in its breakdown and phrases on 100, 108,
    116 after 93; owner: "everything after it off phrase by a bar";
    Cascada's dance mix moves twice). A drop (the low band jumping 4 dB on
    a downbeat and holding two bars, out of 6 bars 8 dB under full)
    off the grid re-anchors it for the 8 bars before it (the build counts
    down to the drop; the breakdown is heard on the old grid: Silence
    breaks on 101, owner: "now it cuts a bar too soon" at 100, then 104
    and the drop on 108, the short phrase a 3-bar block) and everything
    after, and becomes a section start, but only when the 2-bar band
    changes after it fall on its lines 1.25x more than on the grid's: The
    Reflex's kick comes in on bar 11 and its phrases stay put. Two bars off stands only when strong. Min 4 bars apart, then
    fill-led splits of long flat stretches. The plan's in-block `cuts`
    land on bar lines outside builds, and `clear_for_text` delays a cut to
    the bar line after the words, not the words' own end. Section
    kinds are relative to the track's own median/p75. Check with
    `--analyze` (`TRIPPIN_AI_DEBUG=1` prints the novelty curve) on a flat
    house track (Krush – House Arrest) and an EDM one (D.O.D.).
  - Scene energy comes from `shaders/scene_energy.json`, generated by
    `--snap all --snap-energy` (motion ×2 + brightness + colour, ranked).
    **Re-run it when you add scenes** (unknown scenes default to 0.5).
    It leaves out `unity_*` shows (they can't be snapped, so they render
    black; they must stay unrated). `video_*` scenes rate correctly only
    with their clips in the pack's `videos/`; each pack's scenes go in its
    own `scene_energy.json`.
    `scene_meta` lifts laser/festival rigs to ≥0.6 and flags tunnel/flight
    scenes, which never get strobe/flash fills (they stutter instead).
  - Plan dialect extras: `cuts` (in-block scene changes), `fill`
    (strobe/stutter/flash on fill bars), text `fx`/`size`/`at`/`seq`.
  - **Strobe** is `CueKind::Strobe`, not blackout: blackout eases `master`
    at ~3/s so sub-beat pulses never got dark. The strobe gate in the render
    loop is hard (no easing) and opens only while the live analyser's
    `onset` ≥ 0.45 (~70 ms per hit), so flashes follow the drums actually
    playing, not the bar grid. The AI places it over `fill_span` — the
    dense run of `ClipAnalysis::beat_onsets` around the fill bar, which can
    start mid-bar or reach into the bar before. `STROBE` is a static flag
    (reset in `apply_playhead` and `end_show`). Check with
    `--groove-test` + `TRIPPIN_GATE=from-to` (prints the gate per hop, `|`
    per beat) and `--analyze` (`fill_spans`). `TRIPPIN_CUE_TEST='{"Strobe":true}'`
    fires any cue at startup.
  - Dancer routines re-anchor their loop to the bar they were requested in
    (`Slot::pending_anchor`), so a routine switched in on a phrase starts
    from its first frame there.
- **Check reactivity on real music, not the groove:** `--snap <scenes>
  --snap-track <audio> --snap-track-from 90 --snap-react 12 --snap-size
  320x180` drives scenes with a track run through the real analyser and
  prints, per scene, the picture change just after each beat vs mid-beat
  (`beat x`) and its correlation with loudness and kicks (`react.tsv`).
  Liked scenes score kick r 0.4-0.6; the first particle scenes scored ~0
  because they read only `pres4`/`clock4`. `kick_swell()` and
  `beat_ring(r, width)` in common.wgsl are smooth kick-driven shape
  envelopes (bass-level scaled, still in breakdowns) for stateless scenes.
  Momentum (sim scenes) scores lower on this measure than a stateless shape
  pulse of the same visible size, because the drift back after each kick
  is motion too: check sims with frame strips across a kick
  (`--snap-at 6.2,6.25,6.33,6.45,6.65` with `--snap-track`) as well.
- **Lyrics by ear** (`whisper.rs`, `ear.rs`, `separate.rs`, `lyrics::with_ear`,
  `Settings::lyrics_by_ear`): an in-process listen (Demucs vocals on rten, then whisper.cpp
  large-v3-turbo word times) cached per file in `<data dir>/lyrics/heard`. The
  lyric words are matched to them in order (LCS); each heard line moves by the median of its
  words' shifts (a stray early "we" dragged a line otherwise), unheard lines ride with the
  heard line before. Measured on the owner's tracks (`tools/lyrics_whisper_test.py`): LRCLIB
  word timings for this very cut are tighter than Whisper, so they are only *checked*; line
  timings and other cuts are re-placed (the one-offset slide put Proper Education's club mix
  ~95 s early); under 40% of lines heard keeps only the heard ones; no lyrics at all makes
  lines from confident heard words (Whisper hears "thank you" in silence: dropped). The
  editor draws the listen's progress (separation 0-40%) on the lyric strip, and the AI
  builder's Build waits for it. `TRIPPIN_WHISPER_SCRIPT=tools/lyrics_whisper.py` runs the old
  Python helper instead (to compare). `--ear <audio> [out.json]` listens from the CLI;
  `--ear-vocals` writes the separated vocal; `TRIPPIN_EAR_DEBUG`/`_TOKENS`/`_VOCAL` in `ear.rs`.
  - **Demucs** (`tools/demucs_onnx.py`): the graph leaves the STFT out (no complex numbers in
    ONNX); `separate.rs` does `_spec`/`_ispec` and `apply_model`'s split (overlap 0.25, triangle
    weights, no random shift). It matched demucs at 48.5 dB SNR on a whole song. Run it on a
    rten pool of its own: the app's shared pool is capped at 2 threads and took 231 s, not 88 s,
    for a 7-minute track. The model lives on the `ear-models-v1` release: publish model
    releases with `--latest=false` (the website's download buttons and `update.rs` follow
    GitHub's "latest").
  - **whisper.cpp's `t_dtw` is where a token *ends*.** As word starts they landed 0.33 s after
    the vocal rose (openai-whisper's sit 0.18 s before it); the previous token's `t_dtw` put
    them 0.0 s from openai-whisper's and +0.08 s from the rise.
  - **Only the sung stretches go to Whisper** (`sung_spans`, `pack`/`unpack`): its CPU cost is
    per 30 s window (~35 s each on the 265K), and a club track is mostly instrumental; it also
    stopped the "thank you"s.
  - **whisper.cpp is vendored** (`vendor/whisper-rs-sys`, `[patch.crates-io]`): whisper-rs-sys
    0.15 (the latest) bundles whisper.cpp 1.8.3, whose Vulkan shaders fail on SDK 1.4.370's
    glslc ("RoundingModeRTE execution mode must not be specified multiple times"; it broke
    v0.34.0). The crate is copied as published with `whisper.cpp` as a git **submodule** at a
    release tag (v1.9.6), and its version probe reads 1.9's `set(WHISPER_VERSION_*)`. After
    cloning or a new worktree run `git submodule update --init`; CI checks out submodules. To
    update whisper.cpp, check out a newer tag in the submodule and build. The vendored
    Windows build also passes `-UVulkan_*` on CMake configure so reused build directories
    rediscover the active SDK after a switch. Drop the patch once
    whisper-rs-sys ships a current whisper.cpp.
  - **Build:** whisper-rs-sys's bundled bindings are Linux ones and fail on Windows (`FILE`
    layout asserts), so bindgen needs libclang (CI runners have it; locally set
    `LIBCLANG_PATH`, e.g. to the DLL in the `libclang` PyPI wheel) and CMake (Visual Studio's,
    under `Common7/IDE/CommonExtensions/Microsoft/CMake`). Under MSVC `GGML_NATIVE` detects
    nothing and builds plain SSE2 (~15x slower): `.cargo/config.toml` pins an AVX2/FMA/F16C
    baseline, which also keeps CI from building for its own CPU.
  - **Windows runs Whisper on Vulkan** (whisper-rs `vulkan`, any GPU vendor): 18 s for 3 minutes
    of singing on the 5070 Ti against 318 s on the CPU. Building needs the Vulkan SDK
    (`VULKAN_SDK`, glslc on PATH; release.yml installs it). `vulkan-1.dll` is delay-loaded
    (build.rs) so a PC without a Vulkan driver still starts; `ear::gpu_ready` refuses the
    listen there, because the first call into a missing delay-loaded DLL crashes.
  - **The exe now needs MSVCP140/VCRUNTIME140_1** (whisper.cpp's C++): release.yml copies the
    runtime from the runner's VS redist folder and the installer puts it next to the exe.
  - **MAX_PATH:** the Vulkan shader generator is a nested MSBuild project deep in `target`;
    from `C:\Users\jimmy\source\repos\Trippin-ear` its tracker log hit 260 characters
    (`FTK1011`, reported as "No CMAKE_C_COMPILER could be found"). CI hit 262 too (newer cargo
    and CMake nest deeper; the v0.33.0 run failed on it), so release.yml builds from a `subst T:`
    drive (244). Locally build into a short `--target-dir` (e.g. `C:\Users\jimmy\tv-ear`).
- **Lyrics saved into the song** (`lyrics::save_to_song`, editor lyric menu, `TRIPPIN_LYRICS_SAVE=1`
  with `--lyrics`): enhanced LRC led by `[re:Trippin]` (`SAVED_MARK`), read back as placed with no
  alignment or listening. MP3 is edited by hand (`id3_set_lyrics`: frames copied byte for byte):
  lofty's round trip re-encoded frames and dropped a 2.4-only TSOP from a 2.3 tag, and DJ software
  keeps cue points and beat grids in GEOB frames. FLAC/M4A go through lofty's file save (FLAC
  pictures live in `FlacFile`, so save the file, never the bare tag).
- **Lyrics by the vocal** (`lyrics::place_by_vocal`, `vocal_runs`, `vocal_fit`): the helper also
  writes the separated vocal's loudness every 0.1 s. Found lyrics are kept as timed only if 70% of
  their lines start where the vocal is sung; else lines Whisper heard stay where heard and the rest
  go, in order, into the sung stretches between them. Supermode's 1991 Tell Me Why: a vocoded vocal,
  1-3 of 15 lines heard (large-v3 and a lyric `initial_prompt` were no better: the prompt made turbo
  invent lines over the intro), and the one-slide LRCLIB times started 30 s early. Too little heard
  and no vocal curve: "not lined up", never "checked", and the editor won't save them.
  Saved lyrics are a `USLT` with description "Trippin" (FLAC: one of the `LYRICS` values) beside
  any of the user's own; `remove_from_song` takes only Trippin's out.
- **`config::path()` is resolved once, absolute:** a `./trippin.json` run otherwise followed the
  working directory, which the editor's Open dialog moves, so packs looked missing (Re-download
  "didn't fix" them) and settings would have saved into the real app-data file.
- **Drag a lyric line down onto a text track** to drop it there as a card at the time it's sung
  (Shift: word by word); sideways along the strip still slides the lyrics.
- **Look glide** (`Settings::look_glide`, `looks::Glide`): `apply_look` still
  writes the Look's settings at once, and under the same settings lock puts a
  `GlideReq` (the old values, the scene/routine indices) in `Shared::glide`;
  the render loop takes it with its settings clone, so no frame sees the new
  settings without the glide. `looks::glide_overlay` writes the in-between
  values on the per-frame clone only (never saved); the palette blends
  through `pal_fade` (the art palette's `Fade`); the routine switches at the
  midpoint and the scene on `glide_end`'s beat. Keep new Look fields in
  `GlideFrom` if they should ease.
- **Photosensitive-safe** (`Settings::photo_safe`): the render loop turns
  off strobes, the cut flash and the text strobe; present.wgsl's `fs_lum`
  (a one-pixel pass just before present, `Renderer::set_safe`) measures the
  graded frame on a 16x9 grid and rate-limits rises in its average
  luminance through a gain present applies. Its state is a storage buffer at
  group(0) **binding 11** (`gfx::Statics::lum`, FRAGMENT only), in every
  bind group but declared only by present.wgsl: a new group(0) bind group
  must pass `FrameRes::lum`. Measure with `--snap-flash` (`--snap-safe`).
- **Logo texture** (group(0) **binding 12**, `gfx::Statics::logo`,
  `logo()` in common.wgsl; pack API 2): a fixed 512 square holding the Logo
  Trip image fitted with transparent padding (`gfx::logo_pixels`). The
  render loop loads `Settings::logo_scene_image`, else `brand_logo`, else
  the Trippin logo (`gfx::app_logo`), only when that choice changes.
  `--snap-logo <image>` for snaps. A new group(0) bind group must pass
  `FrameRes::logo`.
- **Text cues are signed distance fields** (`text::rasterize_sdf`, 160 px,
  `SDF_SPREAD` 28 = `SPREAD` in text.wgsl): a 96 px coverage mask
  stretched to a third of the frame was soft and blotchy (owner: "poor
  quality"). The shader antialiases from the quad's on-screen size and
  draws every style's rim, halo and the dark shadow behind from the field.
  The field's wider margin is compensated in the quad (`TextState::grow`,
  `fill_w`), so cue sizes didn't change. `TRIPPIN_TEXT_TEST` takes
  `WORDS|fx|style|size|pos`. Coverage `rasterize` stays for the editor
  thumbnails and the title texture.
- **AI text lands where it's sung, a whole line at a time:** any plan
  text whose words are a run of the lyrics snaps onto it (`sung_hits`: in
  its block, else within 16 bars), whatever `seq` says; the model put "RED
  LIGHTS" 25 s before the singer. It goes up as the *whole lyric line(s)*
  holding those words (`ClipAnalysis::lines`, `SungLine`), from the line's
  first word to a beat after its singing ends (`sung_lines`: the heard end,
  else 2 s past the last word), never into the next line. Word-at-a-time
  cards lost words off the end of a line and held "WHITE" a quarter beat
  (owner). A `seq:"sung"` phrase the lyrics don't place is one card, never
  split per word; one they sing only elsewhere in the song is left out.
  Line cards are never moved by `text_off_other_words` (cut short at the
  next line instead): moving one put "In this white wave" into Silence's
  instrumental. **Placed by ear, only heard lines are kept** (`with_ear`;
  owner: "we should only hit things we have confidence in"): guessed lines
  went to the AI as timed in `by_block`, and this edit of Silence skips a
  verse the LRC has, so the model put it over the instrumental.
- **Native neon text** (`src/native3d/neon_text.rs`) renders the newest
  active Neon cue on its own depth and bloom targets. Composite once in
  each present pass, outside scene feedback. Other styles and unsupported
  glyphs use SDF. `neon_wall_3d` owns its words and clears even the outgoing
  tubes. No Unity link is required. When streaming, fit the narrower of
  the window and stream aspects even on skipped capture frames, or the
  lettering changes size at the capture rate. Check both orientations with
  `--snap-words "IN THIS|WHITE WAVE|OF SILENCE" --snap-words-pos 1`
  (−1 top, 0 middle, 1 bottom). See `docs/design/native-neon-text.md`.
- **Whisper word starts run early after a pause** (`lyrics::refine_starts`,
  applied in `with_ear`): it stamps a word from the end of the one before,
  so "In this white wave" came up ~1 s before Sarah McLachlan sang it.
  Where the separated vocal dips at a word's start, the start moves to
  where it rises again (60% of the level after the dip), only later, never
  past the next word. `print_refined_starts` (ignored test,
  `TRIPPIN_EAR=<heard json>`) lists the moves.
- **`--ai-build` options:** `TRIPPIN_AI_OUT=<dir>` saves the built show as a
  timeline (open with `--song <file>.json`); the CLI turns lyrics-by-ear on
  from settings like the app (it didn't, and placed every card by the
  vocal curve alone, 30 s off). A saved reply only replays onto the same
  lyric placement: after a placement change, build again.
  `TRIPPIN_SILENT_PLAYBACK=1` plays a show on the virtual clock with no
  speakers (unattended renders; the set recording still gets the audio).
  OSC `/trippin/rec/set` + `/trippin/timeline/play` record a show to MP4
  (from Git Bash set `MSYS_NO_PATHCONV=1`, or the addresses become paths).
- **Stutters** (`ai.rs` `stutter_curve`/`stutter_spans`, `--stutters
  <file>`): a re-triggered slice (The Reflex's gated "re-re-re" intro, the
  chops in U Got 2 Know) is found per beat as how much more alike the
  250 Hz-5 kHz bands are one slice apart (1/2, 1/4 or 1/8 beat) than half
  a slice apart: a held note is alike at both, ordinary music changes
  slice to slice. Spans are beats over 1.5x the track's median (min
  1.35), joined across a beat; a lone beat needs 2x (Pure Shores and
  Creep scattered false singles). The AI gets `stutter_beats` per block
  and a `"stutter":"cuts|strobe|flash"` field; every stutter gets a hit
  (cuts and strobes in turn when the plan names none; flips at most every
  half beat). Scene changes under a beat long don't count as visits in
  `spread_scenes`. The hit keys on the scene *on air* at the stutter
  (an in-block cut may have replaced the block's). **A Unity show is
  never flipped**: one engine, one show at a time, so a stutter or fill
  on one strobes instead (a flying one is left be), and `no_unity_flips`
  puts the wgpu scene back on any Unity cue under a beat after
  `spread_scenes` (whose stand-ins can be Unity shows).
- **Flight scenes are matched by whole words** (`ai.rs::is_flight`):
  substrings made "direct-drive turntables" (unity_decks), "spectrum-driven"
  (unity_ocean), "fireflies" and "domain-warped" flying scenes, so they got
  no strobes and their stutters no hit. `print_flight_changes` (an ignored
  test) lists what a keyword change moves.
- **Replay an AI build without a request:** `TRIPPIN_AI_SAVE=<file>` keeps
  the model's reply, `TRIPPIN_AI_REPLAY=<file>` expands a saved one instead
  of asking (in the app or `--ai-build`); with `TRIPPIN_AI_DEBUG=1` each
  stutter's hit is logged. Re-expand saved replies after changing the
  rules, rather than paying for new builds.
- Text cards up 2+ beats before a strobe end where it starts
  (`clear_for_text`), and title or key-word cards over the singer singing
  *other* words move as one run to the nearest clear stretch within two
  bars (`text_off_other_words`).
- **The model ignores the prompt's quotas, so the app enforces them**
  (The Reflex: one text card against the 3-6 asked for, the dancer on 85%
  of the song, whole 4-bar blocks on one scene; owner: "hardly any text",
  "dancers over used", "hangs on to some scenes too long"):
  `dancer_budget` keeps her to half the song and 16 bars at a stretch
  (calm and instrumental blocks go first, a sung breakdown keeps her);
  `text_top_up` puts the title and the most repeated 2-4 word phrase up
  where they're sung until there are 5 text moments; `hold_cap` splits a
  scene held past 3 bars in a groove (2 in a build, 6 calm, x1.5 flights)
  at the middle bar. `canon_budget`: the model set canon "on" once and
  never off, so the three-dancer trio was on all show (owner: "always
  uses the full set of 3"); now only drop/peak blocks the plan asked for
  it in, 8 bars at a stretch, a quarter of the song at most, and an
  explicit Off from beat 0 so Auto's canon roll can't creep in.
- **Text: quotes are never kerned into a neighbour, and get air**
  (`text.rs` `rasterize_pad`): in Bahnschrift an apostrophe sat flush on a
  T's crossbar, so lyric text "DON'T" read as DONT. A text cue fired in
  the same `pos` as a live one clears the old word in 0.15 s
  (`fire_cue`): sung words come a quarter second apart, and the 0.5 s fade
  stacked "DON'T" on "YOU".
- **The neon sign** (`neon_wall_3d`, once `unity_neon_wall`): while it's on air, timeline text
  goes to the sign via `Renderer::set_native_text` and the text overlay is held off
  (main.rs `NEON_SIGN_SCENE`); words outlive their cue by `SIGN_GRACE_S`
  (1.5 s) only, then the sign spells the title line again (held until the
  next text, a hook stayed lit where nothing was sung). During a timeline show the title
  line names the show's song from its file's tags (`show_track`), not the
  live now-playing source, which still reports what played before. The
  AI builder no longer forces sign moments (`sign_moments` is gone): the
  cuts to and from the sign started and ended scenes on a word's bar, off
  the phrase grid (owner, Silence: "the phrasing was way off"); words now
  go to the neon text layer over any scene. Sign blocks the model plans
  itself still end after their words (`trim_sign_blocks`). Text the sign
  spelled is never drawn by the overlay, even fading out after the cut
  (`sign_born`; it flashed up as plain text).
  In a show the sign spells **whole lines**, not the cues live that
  instant (`Timeline::sign_text_at`): the AI puts each word in its own
  cue, a quarter beat for some, so "WHITE" flashed and was gone, and the
  title showed before the first word and after the last. A block's words
  group into lines (gap > 1.5 s starts the next), spelled whole from the
  block's start and held to its end; only a sign block with no words
  spells the title. The sign wraps wider lines (up to 32 characters,
  engine v24) rather than drop words past 4 lines of 13.
  `trim_sign_blocks` ends the model's own sign blocks like the added
  moments (2-bar line 2+ beats after the last word), bringing the next
  scene in early.
- **Beat maps for songs whose tempo moves** (`beats::tempo_map`,
  `Clip::beat_times`, `timeline::grid_time`/`grid_beat`): The Reflex runs
  125.7 BPM for two and a half minutes, then rises to 130, so its
  one-tempo grid (127.2) put cues up to 0.76 s off and the bar a beat
  off (19% of detected beats on it). The map walks the detected beats
  from the first one (period following steady runs only, within 5%),
  votes its own bar, extends back to t = 0, and is kept only when it
  lands on clearly more beats than the one-tempo line (The Reflex 92%
  vs 19%; God Is a DJ, steady, 94% both: no map). Every beat<->seconds
  conversion goes through `Clip::beat_at`/`time_at` (or the grid
  functions); never `first_beat + beat * 60 / bpm` by hand. The grid
  cache (`beatcache`, `map_v`) re-detects older entries once. A show
  built before keeps its cues in beats: rebuild to place them on the map.
  `--beats <file>` prints the map every 64 beats.
- **Synced lyric stamps run early** (`lyrics::refine`): LRCLIB line
  times led the singing by 0.45-1.45 s on four of the owner's tracks
  (words showed "a second early"), even when the file's length matched
  and no alignment ran. Once lyrics are placed, `refine_lines` moves them
  by the shift (-1..+2 s) that puts the most rise of the vocal curve on
  the line starts; live lyrics do the same on the last two minutes heard.
  `--lyrics <file>` prints the offset and what's left (should be None).
  Shows built before keep their old text times: rebuild them.
- **Live lyrics** (`livelyrics.rs`, Settings `live_lyrics`: Off /
  Choruses / Every line, on the Stream page's now-playing card): outside
  timeline shows, the now-playing track's LRCLIB lines go up on text lane
  1 as they're sung. Position: `Track::pos` where the source reports one
  (SMTC `GetTimelineProperties`, run on from `LastUpdatedTime`; macOS
  `player position`), else by ear: a vocal curve from the analyser's 32
  spectrum bins since the track came on (`NowPlayingState::since`) is
  matched with `lyrics::align_live`, where outside the heard stretch is
  *unknown*, not silence. A fit counts once two fits in a row agree
  within 1 s; a strictly repeating song has no clear fit and shows
  nothing, by design. `Track` equality ignores `pos`/`duration`, so the
  now-playing thread copies them onto the shown track every poll. The
  trippin-agent doesn't send a position yet (a remote track places by
  ear). `TRIPPIN_LYRICS_DEBUG=1` logs each lookup/placement status change
  (the panel shows the latest under Live lyrics).
- **Editor File > Open… on audio starts a new set** (`Msg::LoadSong(p,
  true)`): the old show is saved first if it has changes, stopped, and
  the timeline replaced. Open and Add song once shared one pick slot and
  both appended, so a newly opened track played after the old show.
- **Show moves** (`CueKind::Transition/Echo/Accent/Drive`,
  `timeline::ShowFx`): positional like FadeOut, read each frame through
  `Timeline::show_fx_at` (Transition latches; the others span their cue).
  A transition snapshots the outgoing frame (`targets[prev]` copied into
  `TransRes::tex` when it starts) and `shaders/trans.wgsl` draws it
  premultiplied over the new scene before the accent and dancer: dissolve
  2 beats, zoom 1, whip 0.75, and the shape wipes iris, hex and chevron
  a beat each (the new scene grows out of the shape, its edge a neon rim
  in the palette; `wipe_sd` in trans.wgsl, a signed distance, negative
  inside); flash is `dir.flash`. Drive multiplies
  flow speed and the clocks, still capped at the race limit (4.5
  beats/s). `TRIPPIN_TRANS_TEST=<kind>` moves every scene change that
  way outside shows (drive it with OSC `/trippin/scene/next` to look).
- **AI pacing is enforced, not only asked for** (`ai.rs` `pace_show`,
  `clear_for_text`, `pacing_note`): the first plans cut every 4 bars all
  song (owner: "not very dynamic"). Drops/peaks get a cut at least every
  8 beats (16 on flight scenes), moving on through the plan's own picks
  that share its tags, least used in the song first (`alt_scene`, never
  the scene that follows, never back to the drop's home scene: returning
  to it on every drop, and always taking the best-fit alternate, made a
  song with 30-50 scenes feel like 3 — sunburst came on 20 times in one);
  a build with under 3 changes gets cuts 8/4/2/1 beats
  before the drop plus Drive 1.4. Then text gets the screen: scene
  cuts, fx, echo, accent and strobes under a text window move to its end
  or go (owner: text over effects was "hard to read and jarring"), and
  text.wgsl dims a soft band behind live words (`veil`). The owner's
  own show (Money for Nothing) changes scene every 2-4 bars, 4-5 in
  calm sections; teach.rs prints that as its PACING line.
  `spread_scenes` then caps every scene at `MAX_VISITS` (4) comings-on
  per song, later visits going to a stand-in (shared tags, nearest
  energy, same flight kind, unused in the song). `SceneHistory`
  (`<data dir>/ai_scene_history.json`, seeded from the newest saved
  shows) remembers the five longest-on-screen scenes of the last 12
  songs: the prompt marks them `lately`/`resting`, and a resting scene
  keeps only 2 visits. The prompt's scene list is shuffled per build.
- **Text effects** (`TextFx`, `text.wgsl`): punch/shake/strobe/bounce/
  shatter use the slot's former padding float (`TextSlotU::fx`), so the
  uniform layout didn't change. `TRIPPIN_TEXT_TEST="WORDS|fx"` fires one
  text cue at startup — screenshot the visuals window to look at an effect
  without playing audio.
- **macOS audio:** ScreenCaptureKit hears only the *system output mix*.
  DJ software routed straight to a controller's own interface (Serato → a
  Rane's USB card) never enters it — capture shows "no signal" while music
  plays, and the tap is flaky even when the audio does enter the mix.
  The fix is the controller's input device: `Settings::audio_in`
  (panel picker on the Settings tab, live-restarts the engine
  via the settings diff in `render_loop`), or `--device`/`--mic` per run.
  `audio_in` is a device-name substring resolved by `AudioEngine::start`,
  and a stale value falls back to the default tap rather than blocking
  startup. `Settings::load` runs before `AudioEngine::start` in `main` so
  the saved source applies at launch — keep that order. Debug capture
  with `--probe-audio [name]` (no window needed).
- egui layout rules the UI relies on (learned the hard way, review A1):
  - `ui.horizontal` children see the parent's `max_rect`, not the shrunk
    `cursor` — a `right_to_left` or `available_width()` inside one can
    overflow and re-widen `cursor.max.x`, pushing later rows under a
    `Panel::right`. Capture the needed width at parent scope first, or
    paint inside a bounded `allocate_exact_size` rect.
  - `ComboBox::show_ui` is a `ui.horizontal` inside, so in a
    `horizontal_wrapped` row it never wraps and spills past the column when
    it lands near the edge (the Perform page Looks row with 12 Looks).
    Put a label + combo, or a field + its button, in one
    `allocate_ui(vec2(w, h), …)` so the pair wraps as one item.
  - The panel hands a focused text field only "text-like" keys (`main.rs`
    `text_like`, and a second set for the editor window); anything else goes
    to the hotkeys. Enter is in the panel's set so a field can submit on it.
  - `ui.columns` inside a `ScrollArea` lets card content bleed under the
    neighbour column; use `ui.new_child(UiBuilder::max_rect(...))` columns
    and `ui.add_space(col_height)` to claim the row (see `stream_tab` /
    `dancer_fx_tab`).
  - In `egui::Grid`, every `ui.add` is a new cell — multi-widget form rows
    must be wrapped in one `scope_builder` horizontal cell (see `grow`),
    or the extra widgets become columns and stretch the grid.
  - Cards only bound their own frame, not content: an over-long label or
    path widens `min_rect` and the card escapes its column. Elide text
    (`ellipsize` / `elide_left` / `elide_mid`) rather than trusting clip.
  - No font glyphs for icons — the bundled fonts lack them (tofu). Paint
    checkboxes/ticks (`paint_check`), transport buttons (`t::tr_btn`), and
    the record dot (`t::rec_btn`) instead. `key_short` maps key names to
    words (`Space`, `Right`) for the same reason.
  - `wants_keyboard_input()` is true for ANY focused widget — a clicked
    pad/button counts, so "is the user typing?" gates must use
    `text_edit_focused()` (`EguiWin::wants_keyboard`). Otherwise egui
    swallows Space and re-triggers the focused widget instead of firing
    the bound hotkey.
  - A click that comes back to the exact pixel the pointer left from
    used to do nothing: winit (Windows) skips a `CursorMoved` whose
    position equals its cached last one, and egui-winit forgets the
    pointer on `CursorLeft`, so the press had no position.
    `EguiWin::on_event` replays the last position on `CursorEntered`.
    Test harnesses that jump the cursor with `SetCursorPos` hit this
    every time, so keep that replay. Also: `PrintWindow` captures of an
    idle egui window can be stale. Check panel state with a real screen
    grab or over the remote, not `PrintWindow`.

## 8. Streaming features: how they work

- **Now playing** (`nowplaying.rs`):
  - **Sources:** the OS media session (Windows SMTC; on macOS, AppleScript
    for Spotify and Music, and only for apps that are running), Serato
    (4+: `Library/master.sqlite` `history_entry` where `played`=1, in
    `Application Support/Serato` / `%APPDATA%\Serato`, WAL-mode — watch the
    `-wal` mtime; ≤3.x: `_Serato_/History/Sessions/*.session` binary),
    VirtualDJ `tracklist.txt`, rekordbox `master.db`
    (decrypted SQLCipher), the Mixxx set log, and a text-file watcher.
  - **Auto** picks the source whose track changed most recently. History
    files don't count as a change at startup; live sources do. A history
    source's startup entry is never *shown* either, in any mode, until it
    changes (`Latest::current`): with every source stale, Auto showed
    Mixxx's last track from days before (owner: blank if it can't read).
  - **VLC** rides the media-session source: VLC 3 publishes no SMTC, so
    on Windows its window title ("Artist - Title - VLC media player",
    `vlc_track`) stands in when the session is idle; on macOS it's asked
    over AppleScript (`name of current item`, no tags). No cover, and a
    paused VLC still shows its track.
  - `np_delay_s` is the debounce that skips headphone cue-ups.
  - It writes `nowplaying.txt` next to `trippin.json`.
  - **Not built yet:** mixer and on-air detection (needs MIDI or Pro DJ
    Link), Serato's Remote protocol, and a Traktor Icecast listener.
- **Output tap** (`output.rs`): renders at 720p, 1080p or 2160p at 30 or 60
  fps, and never blocks rendering (frames drop instead).
  - **Transparent mode** (`Uniforms::misc4.x`): scenes are skipped, and
    present writes premultiplied alpha. The worker un-premultiplies, because
    NDI and Spout expect straight alpha.
- **Camera scenes** use `camera::scene_visible` on the original indices.
  Hide them with Settings > Camera off. Auto also requires live frames,
  including when the playlist is empty. Keep saved cues and remote indices
  stable. The camera layer and virtual output are independent of input.
- **Virtual camera** (Windows, `virtualcam.rs`). Stream sends the output tap
  to the registered OBS Virtual Camera driver for this session. Convert
  before straight-alpha correction so transparent areas appear black.
  The normal tests use a private queue. Only run the ignored
  `obs_virtual_camera_bars` test with approval because it sends synthetic
  bars to the actual virtual device for six seconds.
- **Spout** (`spout.rs`): the `SpoutSenderNames` registry (256-byte slots,
  sorted), a 280-byte `SharedTextureInfo` per sender, and the mutexes
  `<name>_mutex` and `<name>_SpoutAccessMutex`. There's no Syphon on macOS
  yet, so Mac users use NDI.
- **Recording** (`rec.rs`):
  - One ffmpeg encodes 2 s MPEG-TS segments, keyframe-aligned, with a
    constant frame rate locked to the wall clock.
  - Audio is tapped at every capture source (`rec::audio_in`), resampled to
    48 kHz stereo, and chunked on the same 2 s grid.
  - **Auto drop clips** (`Settings::auto_clip`): `director::Events::drop`
    (breakdown left after >= 2 bars we watched start) is raised whatever the
    cut settings are; `render_loop` schedules the save `auto_clip_after_s`
    later so the payoff is in the clip, 45 s apart *counted from the drop*
    (from the save, a drop 33-45 s after the last was skipped), capped per
    run, off during timeline shows. The director boots "in a breakdown":
    never flag a drop on that (the test `drop_flag_fires_once_...` pins it).
    The loudness jump only *cuts* (with `cut_on_drops`), never clips: on a
    live Windows run it flagged ordinary section changes mid-groove (4 of 5
    clips), and its "after silence" guard never engaged because a loopback
    silence isn't digital zero (`f.silent` is RMS < 1e-4).
    `TRIPPIN_DROP_DEBUG=1` logs breakdown enter/leave, flagged drops and
    cut-only jumps.
  - A save concatenates the segments (`-c copy` for 16:9, re-encoded for
    9:16 crop and fit). The concat lists need **absolute** paths.

## 8.5 LAN remote (iOS app + OSC)

- **WebSocket server** (`remote.rs`, `Settings::remote_*`, default off):
  TCP **9138** on all interfaces, Bonjour `_trippin._tcp` as "Trippin on
  <host>"; the Settings card shows `IP:port` as the manual fallback and
  the pairing PIN. `remote_on` with a blank PIN gets a fresh one on load —
  auth can't silently disable.
- **Protocol** (documented at the top of `remote.rs`): JSON text frames;
  the first must be `{"cmd":"hello","pin":…}` — a wrong PIN earns an `err`
  frame, a 500 ms penalty, and a close. `hello` replies with scene/clip/
  palette/action lists. Commands (`action`, `goto_scene`, `queue_next`,
  `show_clip`, `set`, `transport`, `now_playing`, `thumb`) become
  `RemoteCmd`s posted to
  `AppEvent::Remote` → `App::remote_cmd`, which runs `Action`s through
  `apply()` so remote presses record into an armed timeline like hotkeys.
- **`now_playing`** is the companion agent's channel: it writes a
  client-id-tagged track into `Shared.np_remote`, which the now-playing
  worker's `Remote` source polls like any other source (so Auto mode, the
  update delay and the status line all apply). When a client's socket
  drops, `client()` posts a retract — the tag check means it can only
  clear its own track. Clients must keep reading inbound frames (state
  pushes at 10 Hz) or the bounded queue drops them.
- **State pushes** run ~10 Hz from a pusher thread that serialises once
  and hands each client a copy over a bounded channel — a client whose
  queue stays full is dropped. `thumb` requests queue until
  `shared.thumbs` has `"scene:<name>"` (requested via `Msg::Thumb`), then
  ship as base64 PNG. No lock is held across socket I/O.
- **OSC** (`osc.rs`, `Settings::osc_*`, default off): UDP **9139**, the
  `/trippin/…` address table at the top of `osc.rs`, mapped onto the same
  `RemoteCmd`s. Buttons fire on press only — a falsy first arg is the
  release (the MIDI note-off lesson); `/set/*` and `/scene/goto|queue`
  read their arg verbatim.
- **Unity show controls over the remote:** `set` with
  `key:"show_param:<id>"` (clamped to the control's range) or
  `"show_params_reset"`; the state push carries `show_controls`
  (`{id,label,min,max,value}`) for the Unity show on air. The browser
  harness renders them; the iOS app doesn't yet.
- **Scene controls and layers over the remote** (from 0.29.2): the state
  push carries `scene_controls` (`remote_scene_controls` in main.rs), built
  in exactly the order `SetKey::SceneCtl` indexes them (camera scene, else
  rotoscope, else Unity show): keep the two in step, or a slider moves the
  wrong control. The iOS Look page draws them (and the accent, echo and
  camera-layer amounts) and sends `scene_ctl:<k>` as 0..1 of each range.
  Without Xcode's first launch done (`sudo xcodebuild -runFirstLaunch`)
  xcodebuild can't load its simulator plug-in; `xcrun --sdk iphonesimulator
  swiftc -typecheck -target arm64-apple-ios17.0-simulator` on `Sources/`
  still type-checks the app.
- First enable pops the Windows firewall prompt once — expected.
- After changing `src/nowplaying.rs` or `src/artfind.rs`, also run
  `cargo build --release --locked --manifest-path agent/Cargo.toml` on
  the affected platform. The agent compiles these files independently.
  Its own Windows features must cover VLC's window APIs even when the
  main app already enables them (the v0.37.0 Windows build failed here).
- **trippin-agent:** never `match` on a `MutexGuard`'s contents
  (`match link.lock()…rigs.first()` kept the guard alive through the
  `None` arm, whose `set_status` re-locked it — self-deadlock; the first
  `App::logic` pass then blocked on the same mutex, so on macOS the app
  sat in `didFinishLaunching` with a Dock icon but no window and no tray
  icon, no panic, nothing on stderr). Bind the locked value to a `let`
  first, then `match`.
- **The advertised address** (`remote::local_ip`, used for Bonjour and the
  Settings card) comes from the interface list, preferring 192.168/16,
  then 10/8 and 172.16/12, and skipping link-local 169.254 and Tailscale's
  100.64/10. Routing towards the mDNS multicast group picked Tailscale's
  self-assigned 169.254 adapter on the owner's PC, so phones were sent an
  unreachable IP.
- `tools/remote_test.html` is a browser harness for the same protocol —
  pads, scene grid, thumbs — for testing without the iOS app. The server
  serves it on a plain HTTP GET (no WS upgrade headers), so browsing to
  `http://<ip>:9138` is the no-install remote. `serve_page` peeks at the
  request without consuming it; when it answers, it must **drain the
  request bytes first** — closing a socket with unread inbound data RSTs
  it and the response can be lost.

## 9. Docs

- The user-facing docs are in `README.md`. Keep them current when you add
  features, hotkeys or flags. Media lives in `docs/media/`.
- When a hotkey is added, update `config.rs` (`Action::ALL`, `label`,
  `default_key`) and the README key table.
