<p align="center"><img src="logo.png" width="200" alt="Trippin logo"></p>

# Trippin

Live, music-reactive visuals for DJ sets. Trippin listens
to whatever your DJ software is playing and drives GPU shader scenes from it. It
tracks band energy, onsets, tempo and beat phase, and an auto-pilot cuts between
scenes on phrase boundaries and drops.

![A stage_rig scene with a silhouette dancer, the now-playing card, branding and the ticker](docs/media/hero.jpg)

<p align="center"><img src="docs/media/laser_show.gif" width="640" alt="laser_show: beams through fog-machine smoke, changing formation every four bars"><br>
<em>laser_show: the rig changes formation every four bars, and the beams cut through drifting smoke</em></p>

| | | | |
|---|---|---|---|
| ![chrome_bloom](docs/media/chrome_bloom.jpg) | ![glass_monoliths](docs/media/glass_monoliths.jpg) | ![gyro_core](docs/media/gyro_core.jpg) | ![kifs_cathedral](docs/media/kifs_cathedral.jpg) |
| chrome_bloom | glass_monoliths | gyro_core | kifs_cathedral |
| ![neon_coaster](docs/media/neon_coaster.jpg) | ![rooftop_city](docs/media/rooftop_city.jpg) | ![stage_rig](docs/media/stage_rig.jpg) | ![morph_sculpture](docs/media/morph_sculpture.jpg) |
| neon_coaster | rooftop_city | stage_rig | morph_sculpture |

<p align="center"><img src="docs/media/panel.png" width="360" alt="The control panel"><br>
<em>The control panel runs in its own window beside the visuals.</em></p>

## Install

Download `Trippin-Setup-<version>.exe` from the GitHub **Releases** page and
run it.
Settings are saved to `%APPDATA%\Trippin\trippin.json`.

Maintainers use the [release checklist](docs/windows-release.md). A version
tag stages a draft for Windows signing and review. **Run workflow** builds
test artifacts only. Branch pushes and pull requests do not run release CI.

Build the installer locally (needs Inno Setup 6):

```
cargo build --release --features gui
"C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=0.1.0 installer\trippin.iss
```

### macOS

CI also builds `Trippin.app` as a universal binary (Intel + Apple Silicon).
Install it with **`Trippin-macOS-<version>.pkg`** from releases or workflow
artifacts: it installs to `/Applications`, and running a newer package
upgrades in place. It quits a running Trippin, then replaces the old app.
Trippin checks GitHub for a newer release when it starts (Settings >
"Check for updates at startup", on by default) and shows a **Download**
link at the top of the control panel when there is one; it never installs
anything by itself.
Settings and timelines in `~/Library/Application
Support/Trippin` are kept. `Trippin-macOS-<version>.zip` (the bare app, drag
to Applications) is still published.

The app is signed and notarized when the signing secrets below are
configured. The package is signed and notarized when the installer
certificate secrets are also set. An unsigned package or app hits Gatekeeper:
try to open it, then **System Settings → Privacy & Security → Open
Anyway**.

#### Signing secrets (repo → Settings → Secrets and variables → Actions)

- `APPLE_CERTIFICATE` — base64 of a **Developer ID Application** cert +
  private key exported as `.p12` (Keychain Access → export, or Xcode →
  Manage Certificates → Developer ID Application first). Encode with
  `base64 -i cert.p12 | pbcopy`.
- `APPLE_CERTIFICATE_PASSWORD` — the `.p12` export password.
- `APPLE_SIGNING_IDENTITY` — e.g. `Developer ID Application: Name (TEAMID)`;
  `security find-identity -v -p codesigning` prints the exact string.
- `APPLE_ID` — the Apple ID email for notarization.
- `APPLE_PASSWORD` — an **app-specific password** for that account
  (appleid.apple.com → Sign-In and Security → App-Specific Passwords).
- `APPLE_TEAM_ID` — the 10-char team ID (developer.apple.com → Membership).
- `APPLE_INSTALLER_CERTIFICATE` — base64 of a **Developer ID Installer**
  cert + private key `.p12`. It's a separate certificate from the
  Application one: developer.apple.com → Certificates → + → Developer ID
  Installer. Signs the `.pkg`.
- `APPLE_INSTALLER_CERTIFICATE_PASSWORD` — that `.p12`'s export password.
- `APPLE_INSTALLER_SIGNING_IDENTITY` — e.g.
  `Developer ID Installer: Name (TEAMID)`; `security find-identity -v`
  prints it.

Settings live in `~/Library/Application Support/Trippin/trippin.json`. Shaders
and dancers resolve from the bundle's `Contents/Resources/`; running from a
checkout uses the repo directories as before.

**Audio:** macOS captures the system output mix directly via ScreenCaptureKit
— the same API OBS uses — so no mic or BlackHole loopback is needed. macOS
prompts once for screen/system-audio recording permission on first launch
(macOS 13+; on older systems it falls back to the default input). If the DJ
software sends audio straight to a controller's own interface (e.g. Serato
→ a Rane/Pioneer USB card) it never enters that mix — pick the controller's
input under Settings → **Audio in** (saved; restarts live),
or pass `--device "<name>"`. `--mic` forces the microphone, and
`--list-devices` shows what's available.
On macOS, presents are ungated from vsync and
the render
loop self-paces at the display's refresh — vsync-gated presents stall ~2
frames whenever the compositor is loaded (e.g. another app fullscreen on a
second display); `--vsync` restores them if that ever causes trouble.

## Run

```
cargo run --release                         # capture what you hear (loopback / system audio)
cargo run --release -- --list-devices       # list capture devices
cargo run --release -- --probe-audio "Rane" # capture ~6 s from a device, print signal + BPM
cargo run --release -- --probe-camera        # open a camera (default: the first) ~6 s, count frames
cargo run --release -- --beats track.flac   # old onset grid vs the Beat This! grid, with timings
cargo run --release -- --beat-eval track.flac          # score live beat tracking + phrasing on a file
cargo run --release -- --record-audio Mic 900 set.wav  # record an input for --beat-eval
cargo run --release -- --list-midi          # list MIDI inputs (pad/key controllers)
cargo run --release -- --device "Serato"    # a specific input (or output-as-loopback)
cargo run --release -- --mic                # force the default input instead of system audio
cargo run --release -- --scene tunnel       # start on a scene, auto-pilot off
cargo run --release -- --dancer neon --canon  # force a dancer look: shadow|neon|strobe|comic|wire (auto-pilot changes it on cuts)
cargo run --release -- --snap aurora --snap-dancer comic --snap-clip stock_disco   # PNG of a dancer look over a scene
cargo run --release -- --no-dancer          # start with the dancer layer off
cargo run --release -- --no-panel           # no control panel window
cargo run --release -- --gpu low            # use the integrated GPU (renders at 75% by default)
cargo run --release -- --scale 0.6          # scene render resolution, upscaled to the window
cargo run --release -- --vsync              # macOS: vsync-gated presents instead of the default
cargo run --release -- --fullscreen
cargo run --release -- --song track.wav   # open a track on the Timeline tab
cargo run --release -- --analyze track.mp3   # print the per-bar feature summary sent to the AI
cargo run --release -- --ai-build track.mp3  # run the AI show build end-to-end, print the cues
cargo run --release -- --snap storm_front,caustics --snap-size 1920x1080  # headless PNG + ms/frame
```

`--snap <scenes|all>` renders scenes offscreen through the real scene → bloom
→ present chain with a synthetic 126 BPM groove, writes PNGs to `snaps/`
(`--snap-out`), and times each scene (`--snap-bench N` frames, results also in
`snaps/bench.tsv`). `--snap-at 2,6` picks the capture times in seconds and
`--palette` picks the palette. There's no window and no audio device, so it
works for GPU budgeting on any machine.

Drag the visuals window to the projector / LED wall and press **F**. A
**control panel** window opens alongside it (F1 shows/hides it), organised
into tabs — **Perform** (the scene library: tick to include, search filter,
click to play, plus the inspector with mode, phrase length, dancer, look,
effect and palette. Choose **Pads** for big buttons or **Live** for the two-monitor desk),
**Dancer** (dancer on/off, look, canon, size, which routines), **FX** (the
post effect + strength, which effects Auto picks, the lens & film finish,
the accent and echo layers and the camera layer — picks apply live to the output, so the panel
doubles as a preview), **Stream** (OBS output, now playing, branding,
ticker, clips — see below), **Timeline** (saved shows), **MIDI** (map
pads, knobs and faders to anything), **Keys** (rebindable hotkeys: click
Rebind, then press a key) and
**Settings** (audio input, latency, mark-downbeat, neural beat tracking,
what the auto-pilot may do — breakdowns, drop cuts, random order — and the
AI show builder's provider, model and API key).

**Perform → Live** shows the programme on the left and a private scene on the
right. Click a scene pad, then use **Take now**, **Next bar** or **Next phrase**.
The display counts down to the cut. **Cancel** disarms it. After a take the
previous scene is ready to bring back. **Clear** returns to Auto's suggestion.
For a larger selection, **Library → Preview first** uses the same queue.
**Animate hover** is optional in the direct Library view.

- **Rehearse** routes scene and effect pads to the private monitor. The
  preview shows the scene with today's music and palette. It omits the final
  lighting pass and stream overlays. Auto keeps playing. Blackout, the New
  Year controls, other tabs and separate live inputs still work.
- **Surprise me** previews a less played scene from the current pool.
  **+4 bars** and **+8 bars** extend a shot beyond its planned grid cut.
  **Clean** temporarily strips live effects, dancer, camera layer and overlays.
  **Undo** recalls the previous visual state. Use **Clear** to release it.
- Right-click a scene pad and choose **Take now**, **Next bar** or **Next
  phrase** to play that scene once. **On pad press** sets what future clicks,
  hotkeys and MIDI presses do. Also use this menu to edit a pad’s label,
  colour or assignment. Effects can latch or last while
  held. **Lock layout** protects pad edits and keeps the Live view open.
- **Browse +** opens a scene finder. Click to preview or drag a result to a
  pad. Drag one pad onto another to swap them. **Filters** combines energy,
  measured movement, subject, catalogue colour, recent plays and your ratings.
  Right-click a result to rate it. Save a named filter as a smart collection.
  It updates with your history and ratings. **Clear filters** restores the list.
- **Layout** sets the monitor height and mixer position, enables moving
  thumbnails for the two monitored scenes, and offers larger touch controls
  and fullscreen. Esc exits fullscreen. Save a named layout to remember all
  six banks of eight pads, the current bank and desk presentation.
  Loading a layout leaves the playing scene alone.
- **Relaxed**, **Club**, **Festival** and **Cinematic** set the four mixer
  sliders for the current Style. Energy controls motion, Variety biases Auto's shortlist, Complexity
  adjusts layer strength and Pace changes the phrase length. Each Style
  remembers its own values. Reset centres all four. Lock palette, effect or
  dancer to keep Auto from changing that layer.
- **Auto behaviour** can anticipate a sustained build, favour a different
  colour or framing on the next pick, and blend live palette changes.
  Anticipation prepares the next scene without forcing an early cut.
- **Freeze** holds a frame for a beat and fades back. **Chop** samples
  once per beat for four beats. **Slow** eases the motion clocks down for
  four beats. Tap again to cancel. These live buttons sit out protected
  scenes, shows and countdowns. **FX ramp** sets the fade-in and release
  in beats for effect pads set to **While held**.
- **Check** shows audio signal and recovery, video output, countdown status,
  preloading and render scale. With GPU timings available, **Adaptive GPU
  quality** adjusts internal resolution at cuts under sustained load. The
  output dimensions stay fixed.
- **Record decisions** saves scene and look changes in the data folder under
  `visual-sets`. **Replay last** plays those choices against the current
  audio at the recorded times. For an exact video use the Stream recorder.

**Neural beat tracking** (Settings, on by default) finds song tempos and
the bar's "one" with the Beat This! model — the same one BeatDis uses —
instead of guessing the bar from the bass. It fixes bars landing a beat or
three off after drum-roll intros, and tempos that drifted most of a beat by
the end of a long track. The ~80 MB model downloads once in the
background; a song's first analysis takes a few seconds, then it's cached.
**Build cues** in the AI show builder re-detects the grid of clips added
before the model arrived. Live, it re-checks the last 15 s of audio every
5 s on a background thread (two cores, ~0.5 s per check) and fits the beat
grid to it: that sets the tempo (no slow drift behind the beat) and eases
the beat onto the real one — never jumping, so bars and phrases don't
restart — and settles the bar's "one" over a few checks, so a single odd
reading can't move it. The hand-tap downbeat key stays as an override.
Through a breakdown the beat coasts on the tempo it had. Everything is saved to `trippin.json`, and
the visuals keep animating while the panel is being moved — rendering runs
on its own thread.

**Modes:** *Auto* cuts on musical phrases and drops, and the dancer
follows the track. Phrases are counted on the music, not from the last cut:
the grid carries on through breakdowns, early cuts (a drop, a fill, a
breakdown starting) don't shift it, and a drop after a breakdown marks the
start of a new phrase. The panel's "bar N of M" is the bar in the phrase. *Static* holds the current scene while the dancer still
changes with the phrases. *Manual* changes nothing by itself.

Default keys (all rebindable in the panel):

| Key | Action |
|---|---|
| → / ← | next / previous scene (next is random in random order) |
| A / H / M | mode: auto / static (hold) / manual |
| R | random ↔ sequential scene order |
| D | dancer on / off |
| C / S / V | next routine / next look / canon auto→on→off |
| P | the dancer bursts into glowing dust and re-forms over two bars |
| B | blackout (fade to black and back) |
| Z | strobe on / off (flashes on the live drum hits) |
| F | fullscreen on / off |
| Space | mark this beat as the downbeat |
| [ / ] | latency −/+ 5 ms |
| X | cycle the post effect (off → mirrors → kaleido → lens effects) |
| E | echo trails: auto → on → off |
| Q | camera layer on / off (back on as behind or in front, as it was) |
| F5 | reload shaders |
| T | timeline play / pause |
| G | timeline record on / off |
| N | show the now-playing card again |
| K | save a clip (the replay buffer) |
| J | record the whole set: start / stop |
| F1 | bring controls forward, or hide them if already focused |
| Esc | leave fullscreen (it never quits; close the window to quit) |
| (unbound) | **hold** effects, best on a MIDI pad: echo trails while held; the dancer (and logo) burst out while held and re-form when you let go |
| (unbound) | Look 1 to 8: recall the saved Look on that slot (bind keys or pads on the Keys page) |
| (unbound) | Live pad 1 to 8 in the selected bank |
| (unbound) | Freeze one beat, Chop one bar, Slow one bar |
| (unbound) | Take preview now, next bar, next phrase, or cancel and clear |

**MIDI controllers** (the **MIDI** page): map anything to a pad, key,
knob, fader, button or program change. Pick the controller at the top
(`--list-midi` shows the names; the page shows the last message it heard,
to check it's talking). Under **Add a mapping**, choose what it should do:

- an **Action** (anything in the key table above: next scene, blackout,
  strobe, Look slots...),
- a **Scene** to cut to, or one to **queue** next,
- an **Effect**, a **Palette**, a dancer **Routine** or a saved **Look**,
- a **Control**: effect strength, accent and echo amounts, the lens &
  film sliders, dancer size,
  the camera layer and rotoscope sliders, branding opacity, the
  now-playing card size, or **Scene control 1-5**, which move the sliders
  of whatever scene is on air.

The four Auto controls are also available under **Control**. Enable **Soft
pickup** to wait until an absolute fader reaches the software value. Tick
**Relative** on a CC mapping for a two’s complement encoder (1 up, 127 down).

Press **Learn**, then move the knob or press the pad. Knobs and faders move
controls across their range; pads, keys, buttons (including CC buttons) and
program changes fire everything else. Mappings are listed below with
**relearn** and **remove**; one MIDI control drives one thing, so learning
it again replaces what it had. Everything fires exactly as from the panel,
including while the timeline is recording. The Keys tab's per-action
**midi** buttons still work too (any channel). Unplugging and replugging
the controller is picked up automatically.

## Styles

A **Style** steers what Auto picks for you, so a rock night doesn't get synth grids
and a lounge set doesn't get strobes. Choose one from the **Style** menu in the
Looks row on the Perform page (or `Next Style` on a key, OSC `/trippin/style`, the
remote). **Off** is the default and leaves Auto exactly as it was. Choosing a Style puts
the palette on **Auto** (its colour families only steer Auto); pick a fixed palette
afterwards to override the colours and keep the rest. Tick **Follow artwork** next to
the menu to take the colours from the playing track's cover instead (the **art**
palette); a Style keeps it, and uses its own colours while there's no cover.

| Style | What you get |
|---|---|
| Dance / EDM | Fast, bright, electric: lasers, tunnels, light walls. Cuts every 4 bars and on drops. |
| House & Techno | Dark and hypnotic: tunnels, grids, city, geometry. Cool colours, 8-bar scenes. |
| Pop | Colourful and friendly: bright, warm, organic. Never dark or cold. |
| Rock | Fire, storms and stage lights. Warm colours, no synth-grid looks. |
| Hip-hop & R&B | Night city, neon and chrome. Gold and magenta, 8-bar scenes. |
| Chill / Lounge | Slow, soft scenes: aurora, water, galaxies. 16-bar scenes, no flashes, no drop cuts. |
| Party / Wedding | Bright, warm and festive, with the seasonal scenes in. Safe for a mixed crowd. |

A Style narrows the scenes Auto may choose from (by what each scene looks like; see
`shaders/scene_tags.json`), swaps to its own calmer scenes for the length of a breakdown, keeps the **auto**
palette to its own colour family (a fixed palette you pick stays as you set it),
and sets the cut length. It never overrides you: scenes you switched off stay off,
and **Manual** mode and anything you pick by hand are untouched. While a Style is
on, it owns the phrase length, cut-on-drops and automatic effects (the controls say
what the Style is setting), so changing those by hand has no effect until you turn
the Style off. The Perform page shows how many scenes Auto picks from. Only the
Style's name is saved.

### Live rotation

With Random on, Auto keeps separate play counts for each Style's main and
breakdown scenes. It prefers the least played scenes that suit the music and
compares up to three for a change of subject, framing and motion. On return
visits it gives less screen time to scenes that have already had long holds. The next-scene
preview can change as the music changes. **Play Next** pins a choice.
With Random off, Auto follows playlist order within the current mood.

On a four-bar grid some cameras, lasers and stage rigs get eight bars to
finish their move. A drop or queued change can still cut early. A breakdown
can arrive with a two-beat dissolve. A single enabled scene holds its shot.
An empty playlist clears the base scene and leaves independent layers alone.

### Timing and colour

In **Perform → Library**, use **Timing** under the current scene to give it
2, 4, 8, 16 or 32 bars in Random Auto. **Follow normal pacing** removes the
override. This setting follows the scene across Styles. A short duration
subdivides a long phrase. For a longer hold Auto waits for the first grid
line at or after the chosen duration. An off-grid start can add a partial
phrase. Drops, section changes and Play Next can cut earlier.

With the Auto palette, a longer shot can blend to another colour from
the same Style and mood over one bar. The scene, dancer and effect stay
in place. Toggle **Settings → Blend Auto colours during longer shots**.
Fixed palettes and Follow artwork keep their own colours.

Auto effects rest after two distortions when Off or Anamorphic is enabled
in the FX pool. A drop with a dedicated variation also favours an undistorted
view. Custom pools still use only the enabled effects, subject to scene safety.

Right-click a saved Look and choose **Recall one layer** for its palette,
effect or dancer. Only layers in the saved Look appear. Use **Recall scene
controls only** for the matching native scene.

### Scene variations

**Settings → Vary native scenes in Random Auto** is on by default. On
automatic cuts CDJ and Decks can switch to a four-bar sequence of close
shots. Spectrum, Basscore, Chladni, Fluid and Tunnel can change shape,
camera or material on a return visit and have separate versions for drops.
Built-in variations leave customised scenes alone. The inspector shows
the active variation. **Keep controls** makes it the scene setting and
**Use my settings** ends it for this visit.

To make your own, save one or more Looks on a native scene. Right-click
a Look and choose **Use controls in Auto → Regular cuts** or **Confirmed
drops only**. Use **Never** to remove it from Auto. A single regular Look
alternates with your scene settings. Several cycle in turn. A drop Look
gets priority among equally used, musically suitable scenes that have
had a rest. It can only play on a confirmed drop. No Look is included
unless you assign it.

Only the chosen scene's controls change. Your palette, dancer, source,
finish and FX follow their usual settings. Manual picks, Play Next,
ordered playback and authored shows skip the automatic variations.

## New Year countdown

Open **Perform → New Year countdown**. Check the reveal date and UTC
offset, try **Rehearse off air**, then choose **Arm once** for the venue
clock or **Start live now** for an MC. **Cancel countdown** clears the
takeover. This works over Manual and timeline shows too. The ten-second
countdown and ten seconds of fireworks use Alice's two year-free films.
Trippin draws the year from the selected date. See the
[media setup and timing guide](tools/nye/README.md).

## Looks

A **Look** is the visual state saved under a name: the scene, palette, effect and
dancer, as they are on screen right now. One tap recalls it.

- **Save one:** on the Perform page (Library and Pads views), type a name under the
  Looks row and press **Save look**. With the palette on Auto it stores the colours
  on screen at that moment, so the Look comes back looking the same. It never overwrites; a name already in use becomes `name-2`.
- **Recall:** click it. Right-click a Look to put it on **slot 1 to 8** (then a
  hotkey, a MIDI pad, OSC `/trippin/look 3` or the remote can recall it) or to
  delete it.
- **Native scene controls** are saved with the Look. Save several versions
  of one scene, then right-click one while that scene is playing and choose
  **Recall scene controls only**. The palette, FX and dancer stay as they are.
  Earlier Looks leave these controls alone.
- **Glide** (next to Save look): how a recalled Look arrives. **Cut** changes
  everything at once. **1 beat**, **1 bar** (the default) or **2 bars** blend the
  palette and the effect amount over that time on the live beat (a new effect fades
  the old one out and itself in), switch the dancer halfway, and change the scene on
  the beat or downbeat that ends the glide.
- **Partial Looks:** anything a Look leaves out stays as it is, so a Look can be
  "just this palette". Edit the file if you want that; the button saves everything.
- **A scene you don't have:** a Look made on another machine, or one that uses a
  pack you haven't installed, still applies everything it can and says in the log
  which scene it skipped.
- **Files:** one `<name>.look.json` per Look in the `looks` folder next to
  `trippin.json`. Copy a file to another machine to share it. Broken or newer-format
  files are ignored, never an error.
- Recalling a Look records into an armed timeline as ordinary scene, routine, palette
  and effect cues. A scene this machine doesn't have is named on the row for a few
  seconds, and the rest still applies.
- The dancer's look (shadow, neon, ...) is called the **Dancer look** in the panel.

## Scenes

- **Tunnels / flights:** `neon_portals` (neon triangle, square and hexagon
  portals over a wet reflective floor; the shape and twist change per cut),
  `block_tunnel` (a curving tunnel of jutting boxes, either red monochrome or
  dark metal with neon edges), `fractal_flight`, `portal_zoom` (endless Droste
  portal zoom), `ring_runner` (a warp tunnel of glowing gate rings that pulse
  per band), `tunnel` and `synthwave`. These move on `u.flow`, a smooth
  tempo clock that never jumps, and they have no beat flashes, so the flight
  stays fluid.
- **Scenery:** `ocean` (sunset sea),
  `city_rain` (neon street in the rain, wet-asphalt reflections),
  `highlands` (misty mountain valley at dawn), `dunes` (desert at dusk),
  `beach` (palm silhouettes and surf), `aurora` (northern lights whose
  curtains fold and shimmer to the spectrum over a mountain lake) and
  `laser_show` (festival beam fans over a crowd). Flight
  scenes ride `u.flow`; nothing flashes.
- **Mandalas / abstract:** `fire_mandala` (a fire-and-ice kaleidoscope),
  `julia_portal`, `kaleido`, `fluid` and `spectrum_rings`. These still pulse
  with the beat.
- **Analysers** — scenes that draw the music itself: `eq_bars` (mirrored
  spectrum bars), `eq_round` (radial analyser), `eq_skyline` (a night skyline
  of glowing spectrum towers), `scope` (phosphor oscilloscope), `spectrogram`
  (scrolling waterfall), `lissajous`, `vu` (giant bass/mid/high meters),
  `led_wall`, `waveshaper`, `polar_bloom` and `levels`.
- **Particle systems** (tens of thousands of GPU motes, ~0.2 ms each), all
  simulated: every mote keeps its own speed from frame to frame, so kicks
  blast them out and they swing back, the loudness sets how fast they flow,
  the mids swirl them loose, and the bass draws them tight while breakdowns
  let them drift into haze. `particle_nebula`, `particle_tornado`,
  `particle_flow` (combed streaks), `particle_orbits`,
  `particle_dna` (a double helix whose girth is the spectrum),
  `particle_sphere` (a sphere morphing with the spectrum),
  `particle_sea` (a sea of light to the horizon),
  `particle_fountain` (five jets of sparks), `particle_knot` (a torus knot
  re-tying itself every 8 bars), `particle_cube` (a twisting wireframe
  lattice), `particle_rose` (a polar-rose flower that changes its petal
  count), `particle_smoke_rings` (rising vortex rings) and
  `particle_dandelion` (seeds blowing away on the wind).
- **Shape-changing particles** change shape on the bar (Particle Morph)
  or the beat, landing on the hit, growing and shrinking with the beat, as solid
  clouds of light with glowing edges: `particle_morph` (an isometric cube,
  six-point cross, octahedron, star of David, torus, stella octangula,
  spiked star and hexagonal prism, ticking a quarter turn every two
  beats), `particle_iso` (an isometric block of 49 solid columns, seen from
  above, whose heights are the spectrum, in a new formation every bar) and
  `particle_polygons` (six concentric bands folding through triangles,
  squares, hexagons and stars).
- **Drone shows:** 8,000 drones flying formations in the night sky, each
  change a flight with every drone on its own arc, mirrored in the water
  below: `drone_show` (a globe, helix, galaxy, spectrum sheet, beating
  heart, knot, starburst and nested cubes over a mountain lake),
  `drone_title` (spells the playing track's title, flies about, spells the
  artist, over a city harbour; the DJ name when nothing is playing) and
  `drone_xmas` (seasonal: tree, star, MERRY CHRISTMAS, snowman, snowflake,
  bell, your DJ name, a present, and Santa's sleigh pulled by galloping
  reindeer with Rudolph in front, over a snowy village).
- **Pulse / particle:** `shockwaves`, `pulse_grid`, `rings`,
  `bounce` (orbs hopping on a lit floor), `ripple` (beat-spawned water
  rings), `stardrive`, `orbiters`, `ribbons`, `ink`, `flare_ring`
  (chromatic ring bursts on the beat), `beam_sweep` (festival searchlights),
  `metaballs`, `sparks` (pyro fountains), `sun_rays` (a blazing sun with a
  spectrum corona), `helix` (a spiralling strand that breathes wide on the
  beat), `comets` (arc-tailed comets on the beat),
  `voronoi_pulse`, `chevrons`, `pixel_fall` (slow glyph rain),
  `glitch_grid` (a tearing LED
  tile wall), `light_trails` (long-exposure light streaks) and
  `bokeh_lights` (soft out-of-focus orbs — a mellow breakdown look).
  Ring bursts ride the beat, onset splats and fountains fire on drops,
  trails live in the feedback buffer.
- **Raymarched 3D** (marked `// @heavy`, automatically gated to GPUs that can
  afford them — override on the Scenes tab): `rave_hall` (a corridor of
  banded pillars), `gyroid_drift`, `bass_blocks`, `chrome_bloom` (a chrome
  lotus that unfolds and folds over 8 bars), `prism_field` (a 3D equaliser landscape),
  `gyro_core` (nested neon rings around a molten core), `wire_terrain`
  (a neon wireframe terrain flyover), `crystal_cave` (a jewelled cavern
  flythrough), `canyon_run` (sprinting through a winding lit canyon),
  `lattice`
  (an infinite
  glowing cube lattice), `arch_run` (a cathedral vault of arches) and
  `torus_dance` (a band-lit torus knot spinning centre-screen).
- **2026 tier** (photoreal, all `@heavy`; they use the bloom pass, AgX tone
  mapping and the baked noise volumes). `salt_flats`: a mirror-still salt
  flat ringed by mountains, with an avenue of spectrum-display monoliths,
  low mist and an aurora driven by the mids. `orbit_night`:
  low orbit before dawn, with city lights, storms flashing on the kicks and a
  scattering atmosphere limb. `chrome_ferro`: a liquid-chrome ferrofluid blob
  whose spike rings follow the spectrum, in a photo studio. `warehouse_haze`:
  moving-head beams in haze inside a concrete warehouse, using analytic
  volumetric beams. `stage_rig`: a festival main stage from the crowd, with
  an LED wall, a beam rig, flame jets on the drops and backlit hands.
  `glass_monoliths`:
  refracting glass slabs with RGB dispersion in front of a spectrum light
  wall. `storm_front`: a volumetric supercell over the sea, with lightning
  inside the cloud on the big hits. `neon_alley`: a rain-soaked brick alley
  with blade neon signs and puddle reflections. `glacier_cave`:
  a scalloped ice tunnel lit through the ice. `megastructure`: a dusk canyon
  through an endless brutalist structure with spectrum windows.
  `infinity_room`: a Kusama mirror room traced as a mirrored lattice,
  with band-lit LED points and a ripple of light every bar. `rain_window`:
  a bokeh city seen through rain-streaked glass, with drops as little
  lenses (not `@heavy`). `glow_surf`: bioluminescent surf that flares on
  the kick. `cathedral`: stained-glass light shafts in incense haze, an
  LED organ and a spectrum rose window.
  `desert_highway`: a night drive with one road dash per beat and a
  horizon storm. `firefly_forest`: moonbeams through the canopy and
  fireflies blinking in time. `rooftop_city`: a megacity from a rooftop,
  with spectrum windows, billboards and helicopter searchlights.
  `laser_cavern`: laser formations that change each bar over a mirror
  pool. `subway_rush`: a cab ride with LED guide strips and a station
  every 16 beats. `neon_coaster`: a first-person roller coaster on a closed
  figure-eight circuit through a cyberpunk megacity. It has a chain lift,
  physical speed (slow on crests, fast in dips), banking and an over/under
  crossing, with rail lights chasing on the beat. The track is generated by
  `tools/coaster_track.py`, and the lap is 96 beats. `stage_rig`'s screens rotate audio-reactive
  programmes: a kick-punch tunnel, an analyser and a live scope. Each is
  ≤1 ms/frame at 1080p on an RTX 5070 Ti. Scaling by FP32 throughput, that
  estimates ~3 ms on an RTX 3060 and ~12 ms on an M2, so they should hold
  60 fps on the floor hardware at full res.
- **2D vs 3D:** on the Scenes tab, **3D scenes** (Auto/On/Off) gates the
  `@heavy` raymarched scenes, and **2D scenes** (On/Off) gates everything
  else. Turning 2D off gives an all-3D show. Explicit cues and "show" still
  play any scene.
- **Graphic / LED-wall:** `dot_field` (a spectrum-driven LED wall),
  `grid_flash` (an LED dancefloor), `warp_grid` (a tron horizon rush),
  `strobe_bars` (a wall of light towers that grow with their band),
  `stripes_flow`,
  `moire` (interference rings), `sunburst` (a rotating ray fan), `pinwheel`,
  `hypno` (a spinning hypnosis disc), `arc_sweep` (radar rings), `barcode`
  (a living spectrum barcode), `led_chase` (chase lights around the frame
  edge), `vortex` (a polar whirlpool) and `plasma`.
- **Organic / atmospheric:** `nebula` (billowing deep-space gas),
  `caustics` (pool-light shimmer), `sunset_waves` (a retro sea under a
  striped sun, sea on the bottom third), `lightning`
  (forked strikes that re-fire on onsets),
  `fire_wall` (a rising wall of flame), `aurora_wave` (northern-light curtains overhead),
  `spiral_galaxy`, `tide_lines` (rolling light swells)
  and `data_fall` (cyber-rain columns).
- **Pseudo-3D** (projected, no marching — cheap on iGPUs): `cube_spin`
  (tumbling wireframe cubes) and `dot_wave` (a stadium-crowd wave of dots).
- **Seasonal:** `halloween`, `christmas`, `xmas_icons`, `xmas_snowflakes`, `drone_xmas`
  and `fireworks` only enter the playlist in season (October, December,
  Bonfire Night and New Year; see `Seasonal` in the panel). They're the
  most audio-reactive scenes: beat-flickering lanterns, onset lightning,
  bursts that barrage on drops, Christmas figures of light (a tree, star,
  bauble, candy cane, bell, snowflake, present and wreath) that change on
  every bar, and giant snowflakes that grow a new crystal each bar.

Heaviest on integrated graphics (at the automatic 75% scale): `block_tunnel`
~57 fps and `fire_mandala` ~84 fps at 2560×1440. Every scene holds 144 fps on
an RTX 5070 Ti.

When writing a scene, use `u.flow` for camera travel. `u.beat` gets phase
corrections from the beat tracker, so motion driven by it stutters.

### Native 3D shows

Trippin renders its 3D shows directly in Rust with wgpu. Pick a show such
as `spectrum_3d` or `neon_hall_3d` in the scene library. The sidebar's
**Show controls** adjust travel speed, reactivity and the show's own
parameters. Trippin remembers these settings per show. Beat-locked motion
stays in time when you change speed.

As of v0.38.1, Trippin ignores the old Unity link setting. It no longer
downloads or launches a separate player. Saved cues that used built-in
`unity_*` shows use their native replacements.

### Video scenes

Video scenes come in **effects packs**, which install separately from the
app (Settings → **Effects packs**). Three packs hold sixteen scenes built
from short video loops: night drives through a neon city and a road tunnel, a flight over the
city, a neon alley, highway light trails, club lasers and a club light rig,
ink in water, coloured smoke and liquid chrome, plus six flights seen from
the camera: down a neon avenue, low over the rooftops, diving between
skyscrapers, over a club crowd to the DJ booth, through a warehouse rave's
roof beams, and over a river under a lit bridge. The footage plays faster as the
track builds and slows in breakdowns, and the music reshapes its lights
(streaks, glints and light trails) or, on the fluid clips, the fluid
itself. Buildings and roads never warp.

| Pack | Scenes | Download |
|---|---|---|
| Night City | drives, flights, the alley and highway trails (9) | about 307 MB |
| Club Nights | club lasers and rig, crowd and warehouse flights (4) | about 105 MB |
| Liquid | ink, smoke and liquid chrome (3) | about 90 MB |
| Club Nights 2 | the decks, a speaker cone, an LED wall, a laser tunnel (4), locked to the bar | about 100 MB |
| Liquid 2 | marbled paint, oil on water, ferrofluid, a pulsing ferrofluid crown, paint leaping off a speaker, a jellyfish, a powder burst, molten gold, ink drops (9) | about 227 MB |
| Dance Floor | a b-boy, a popper, LED poi, a solo dancer, a drummer, feet on a light-up floor, the mixer, the vinyl, moving heads (9), locked to the bar | about 207 MB |

The Club Nights 2 and Dance Floor scenes play locked to the bar: each loop
spans whole bars from the downbeat, the lights flare on every kick, drum
fills stutter the footage and drops scratch it back. The footage plays at
a steady speed matched to the tempo, and where a clip has a rhythm of its
own (dancers' steps, a jellyfish's pulse) its speed is set so its moves
land on the beats.

On the Effects packs card, **Install** downloads a pack, **Add pack from
file…** installs a `.trippinpack` you were given, the tick box switches a
pack off without removing it, and **Remove** deletes it. Packs are big, so
**Folder → Change…** lets you keep them somewhere else, such as a second
drive: Trippin makes a `Trippin Packs` folder there, moves the packs you've
installed into it, and downloads new ones there (**Default** moves them
back). Changes apply the next time Trippin starts. From the command line:
`trippin --install-pack file.trippinpack` (or a pack id such as `night-city`, which downloads it) and `trippin --list-packs`.

To make a pack, put `pack.json`, `scenes/*.wgsl`, `videos/*.tvid` (packed
by `tools/video_pack.py`), `scene_tags.json` and `scene_energy.json` in a
folder, then run `python tools/pack_build.py <folder>`. See `src/packs.rs`
and the packs in `packs/`. The clips here were generated with an
image-to-video model.

## Beats vs breakdowns

The audio analyser counts kick hits over the last 2.5 s against the beats
expected at the current BPM. That's the `groove` (0–1, shown as a meter
next to the BPM on the Show tab). When the groove stays low for about
1.5 s, the show goes into **breakdown mode** (`calm` → 1). That covers
pads, vocals, pure instrumental and no drums. When the kicks return,
**beat mode** comes back within about half a second, and the drums
slamming back in count as a drop.

| | Beat mode | Breakdown mode |
|---|---|---|
| Intensity | loudness + groove + build | capped (~0.2–0.5), follows pad energy gently |
| Beat flashes (`beat_pulse`) | full | melt into a steady glow |
| Onsets (`u.onset`) | full | damped 60% (melodic notes don't fire flashes) |
| Camera clock (`u.flow`) | tempo speed | eases to ~0.55× (floaty) |
| Scene cuts | phrase boundaries, and on drops | every other phrase boundary, soft flash |
| Dancer | driving routines allowed | re-picked to a graceful routine |

**Synesthesia-style audio vocabulary**, for motion that feels alive:
- `u.lvl4`, `u.hits4` and `u.pres4` give level, transient hits and slow
  presence for the bass, mid, mid-high and high bands.
- `u.clock4` holds energy clocks for the whole mix, bass, mid and high.
  They advance at tempo × (0.3 + 2.4·level^1.6), measured at about 0.4×
  in breakdowns and up to about 1.5× on drops. They're built from
  smoothed levels, so they're safe for camera travel.
- Helpers: `bpm_sin(n)`, `bpm_tri(n)`, `random_on_beat()` and
  `toggle_on_beat()`.

`fractal_flight`, `gyroid_drift`, `julia_portal`, `portal_zoom`,
`lattice`, `fluid`, `kaleido` and `ring_runner` run on the clocks. New
abstract scenes built on this vocabulary:
- `kifs_cathedral`: a crystal fractal lattice with crevices lit on the
  kick.
- `silk_flow`: iridescent liquid silk (2D, so not `@heavy`).
- `cosmic_nest`: a Kali "Star Nest" volumetric fractal nebula.
- `morph_sculpture`: a chrome and iridescent sculpture morphing through
  four forms every 8 beats on the mid clock.
- `echo_tunnel`: a psychedelic feedback tunnel whose dive speed follows
  the energy.
- `flow_field`: sparks streaking along a curl-noise flow, seeded per band,
  with a burst ring on the kick.
- `chrome_spheres`: an infinite mirror-sphere lattice with band-lit lamp
  spheres.
- `cymatics`: Chladni sand figures whose mode follows the dominant band,
  shaken by the kick (2D).
- `tentacle_bloom`: a bioluminescent anemone with light waves running up
  its tentacles on bass hits.
- `aurora_veil`: volumetric aurora curtains, each height layer driven by
  its own band.

Scenes can read `u.calm` directly for their own breakdown looks. Preview
one with `--snap <scene> --snap-calm 1`.

**Dancer tempo cap:** routines with high `energy` in `clip.json` are held
back on slow tracks, where they look frantic. The cap is 0.45 up to
100 BPM and rises to 1.0 by 118 BPM. A clip over the cap is swapped out
even mid-phrase if the tempo drops.

## Palettes

The **Show** tab's *Look* section picks a global colour palette —
WLED-style named gradients (`rainbow`, `party`, `ocean`, `forest`,
`sunset`, `lava`, `fire`, `ice`, `breeze`, `cyber`, `magenta`, `coral`,
`autumn`, `pastel`, `smoke`, `halloween`, `rift`, `gold`). Every scene's
`palette()` call samples a 256-entry gradient LUT uploaded once to the GPU,
so the whole show — scenes, dancer glow, and text — restyles instantly;
the per-cut hue still rotates through whichever palette is active.
Palettes are defined as colour stops in `src/palettes.rs` — add a line
there and it appears in the dropdown.

Two palettes aren't gradients. **auto** picks one to fit the music's mood.
**art** takes its colours from the cover of the track now playing, and
blends into each new track's colours over a bar; with no cover found it
behaves like auto. See *Cover art* under Now playing for where covers come
from. `--snap <scene> --snap-art <audio or image file>` renders a scene with
a file's cover palette and writes the cover beside its gradient.

## Visual effects

A post effect transforms the whole frame — scene and dancer — chosen in the
panel or with `X`: **Mirror X**, **Mirror Y**, **Quad mirror** or **Kaleido
×6 / ×8**, or one of the lens effects:

- **Glass ribs**: fluted glass, each rib shifting its slice of the frame;
  the ribs lean with the phrase and refract harder with the bass.
- **Glass fan**: the same glass bent round the centre in wedges, slowly
  turning.
- **Fly eye**: a honeycomb of lenses, each showing its own patch turned
  over; the lenses grow with the bass and the comb drifts.
- **Anamorphic**: long, thin, cool horizontal flares off the bright parts,
  their length breathing with the bass.
- **Melt**: the frame drips down in runs that crawl with the track.
- **Pixels**: big pixels whose size breathes with the bass.
- **Tiles**: the frame repeated in mirrored tiles, zooming and drifting.
- **Twist**: a whirl round the centre that winds one way, then the other,
  over eight bars.

The lens effects move like the scenes do, with the bass presence and the
smooth clocks; none of them pulses on the beat. The **Strength** slider
blends the transform in (at 50% a mirror sits over the plain frame).
**Auto** picks a compatible effect on scene cuts, giving related transforms
a rest when possible. Video, laser and stage scenes allow only Off and
Anamorphic. The panel reports the effective effect. Pick the eligible effects
under it on the FX page (Mirror Y, Pixels and Tiles start unticked: they
turn the dancer upside down or chop up the whole picture). The Perform
page's Controls card has **Auto effects** and **Accents** switches at the
top.
It's applied in `present.wgsl` from `u.fx`, so it needs no scene support and
combines with everything (a mirrored dancer in canon is five dancers).

**Accent layer** (FX page, or **Accents** under the Perform page's
controls; off by default): on some scene cuts while
the track drives, Auto lays a light overlay over the main scene — rising
embers, soft light streaks gliding across the frame, a swarm of motes that
tightens with the bass, drifting bokeh, god-ray light shafts, rings rippling out like rain on
water, musical notes floating up, star glints, soap bubbles, fireflies,
tumbling petals, comets, low floor fog, a spectrum glowing up from the
bottom edge, the waveform as light ribbons, or a ring of sparks orbiting
the centre (16 in all, `shaders/accents/`; they never play on their
own). Timeline shows have their own switch, the **accents** pill in the
editor's toolbar: an accent is then rolled on each of the show's scene
changes. It's
screen-blended: it shows over the dark parts of the scene and fades where
the scene is bright, so it never washes a bright scene out. It fades away in
breakdowns, and never plays over 3D (`@heavy`), video or flight scenes,
in Manual mode or during timeline shows. The **Accent** slider sets how
strongly it adds in. Preview one with `--snap <scene> --snap-accent swarm`.

**Echo** (FX page, or `E`): light trails of the whole frame. Each
frame is blended with its own last echo, which drifts outward and turns
slowly (the turn swings direction every eight bars), so the dancer's arms and
moving lights leave trails that follow the motion. It keeps the brighter of
the two, so it can't build up or blow out. Trails are short while the beat
drives and long in breakdowns. **Auto** runs it through breakdowns and on
about a third of the cuts; it stays off flight scenes and scenes that leave
their own trails. It combines with the mirror and kaleido effects. Preview
with `--snap <scene> --snap-echo 0.8`.

**Lens & film** (FX page) finishes every scene and effect. Each slider
runs from 0 (off) to 1. The lights come from the frame's own
highlights, and the music changes their *shape*, not their brightness:

| Slider | What it does |
|---|---|
| Glare | a six-point star filter and glow off the lights; the star turns over 16 bars, its points reach further with the bass and stretch on kicks |
| Flare | lens ghosts and a halo ring mirrored through the centre, from the brightest lights only; the halo swells on kicks |
| Rays | light shafts streaming out of the lights, from a source that drifts over 16 bars |
| Dispersion | the spectrum fanned out toward the edges, as through a prism; wider with the bass |
| Film | a film print: richer curve, mid-tone grain, gate weave, red halation round highlights |
| Leaks | warm light leaking in from the edges, sliding round the frame over 8 and 12 bars |
| Glitch | slices of the frame torn sideways with a colour split, at the end of some bars and on big fills |

The sliders set the finish for every scene, or tick **Own settings for
<scene>** to give the scene on air its own, which replaces the global one
whenever it plays (cuts cross-fade between the two). **Clear them** puts
every scene back on the global settings. Looks save the finish on screen
and Look glides ease it. The remote and OSC set each
one with `finish_<name>` (`set` / `/trippin/set/finish_glare 0.6`), and MIDI
knobs map onto them. Preview with `--snap <scene> --snap-lens
glare,flare,rays,dispersion --snap-film film,leaks,glitch`, e.g.
`--snap-lens 0.6,0.4,0.3,0.3 --snap-film 0.5,0.3`. All seven together cost
about 0.3 ms a frame at 1080p on the dev GPU.

## Lights: WLED and Philips Hue

Settings → **Lights** makes room lights follow the show.

- **WLED strips** (found with **Find WLED**): the palette runs along the
  strip, it pulses and ripples on every beat, a bright segment chases along
  it once a bar and turns round each phrase, and it breathes slowly through
  breakdowns. Nothing needs setting up on the WLED side.
- **Philips Hue**: **Find bridge**, **Pair**, press the bridge's link
  button, then pick an entertainment area (made in the Hue app). Its lights
  get the same show by where they sit in the room, about 25 times a second.
- **Other colour lights on the bridge** (non-Hue bulbs such as Gledopto or
  Tuya can't join an entertainment area): tick them and they change colour
  once a bar, one after another across the room. Their own colours come
  back when the lights stop.
- **lead** sends the beat early so lights land on the kick (network and bulb
  delay); Hue needs more than WLED.
- **Allow white flashes** lets strobe cues and fills flash WLED strips white,
  at most 3 times a second and never on tunnel or flight scenes. Hue never
  flashes.

From the command line: `trippin --lights-demo <wled-ip> [seconds]` runs a
test groove on one strip.

### Camera scenes

With **Settings > Camera** set to **Off**, camera-only scenes and effects
are hidden. Picking an input restores them, including your favourites.
Auto waits for live frames before playing camera scenes. Turning the
camera layer off with Q leaves the input available for individual scenes.
The camera scenes are mirrored like a selfie.

- **Camera Outline**: you, traced in lines of light with trails streaming
  out from the centre. The lines thicken with the bass and ripple with the
  mids.
- **Camera Kaleidoscope**: an eight-way mandala made of you, zooming with
  the bass and turning with the track.
- **Camera Slit-Scan**: you live on the right, every move smeared away to
  the left in ribbons that run faster when the track is loud.
- **Camera Rotoscope**: you as a living cartoon: flat cel-shaded bands in
  the palette's colours and bold ink outlines that boil gently like
  hand-traced frames. The ink thickens with the bass and on the kick.
- **Camera Particles**: your shape as a living cloud of 120,000 glowing
  particles in the show's colours (none of the camera picture shows). The
  cloud streams through your outline and pours after you as you move; each
  kick blows it out from your body and it flows back, and pieces of you
  break off as dust that drifts up (more on kicks and in breakdowns).
- **Camera Flame**: you, cut out of the room and on fire: flames lick up
  off your outline, white-hot at the body to red at the tips. The bass
  makes them taller, each kick throws them higher, and the mids churn them.

Particles and Flame use the Person cut-out (below), which downloads its
model (26 MB) the first time.

**Camera layer** (FX page) puts the camera into *every*
scene:

- **behind**: the camera fills the background and the scene plays over
  it. Its dark parts show you through; lasers, particles and the dancer
  pass in front.
- **in front**: you over the scene, cut out by a **key**: **Person (AI
  cut-out)** finds you in any room with no screen (MODNet portrait
  matting, a 26 MB download the first time you use it, running on the CPU
  beside the camera; until it's downloaded a smaller built-in model stands
  in, which can leave things right behind you, like a chair, in);
  or green screen, blue screen, dark background (for a dark room), or no
  key for the whole frame. The key works behind the scenes too: with
  Person, only you sit behind the scene, not your room. **Key tolerance** sets how much of the screen colour goes;
  green or blue spill on your edges is pulled out.
- **Rotoscope** (a tick under the layer): the layer drawn as a cartoon,
  cel bands and ink outlines, behind or in front of any scene.

Each camera scene has its own **scene controls** on the Perform page, under
the scene name while it's on air (kept per scene, with Reset):

- **Camera Outline**: Glow, Detail (low traces only the big outlines),
  Trails, Ripple, Stream.
- **Camera Kaleidoscope**: Segments (3-12), Zoom, Spin, Palette.
- **Camera Slit-Scan**: Speed, Wave, Fade, Palette.
- **Camera Particles**: Dissolve (how much of you breaks off as dust),
  Burst (how hard the kick blows the cloud out), Flow (how fast it streams
  through you), Size, Colour (icy white to the show's palette),
  Trails.
- **Camera Flame**: Height, Heat, Turbulence, Body (a dark silhouette to
  you as the camera sees you), Palette (real fire colours to the show's).
- **Camera Rotoscope** (also while the camera layer is rotoscoped):
  Amount (how much cartoon over the plain camera), Detail (low: only the
  big outlines and flat shapes), Ink, Bands (2-8 flat shades) and Palette
  (your own colours to the show's palette).

**Dance as me** (Dancer page): the dancer layer becomes you, your camera
cut-out in whichever dancer look is on (shadow, neon, strobe, comic, wire),
with its trails and its particle burst on drops.

Nothing is opened until you pick a camera, the camera scenes stay out of
rotation until it sends frames, and a red **camera on** marker shows at the
top of the panel while it's capturing. `trippin --list-cameras` lists the
cameras without opening one. On macOS the first pick asks for camera
permission.

## Streaming: OBS, overlays, now playing, clips

Everything for streamers lives on the **Stream** tab.

### Photosensitive-safe mode

Tick **Photosensitive-safe** (Stream tab, video output; or Settings, director)
and nothing on screen flashes more than three times a second, the WCAG 2.3.1
limit streaming platforms point to:

- strobe cues, drum-fill strobes and the timeline's flash fills are off (fills
  still stutter video scenes), as are the white flash on a cut, the text
  **strobe** effect and the lights' white flashes;
- the picture's average brightness may fall as fast as it likes but rise only
  0.3 a second (of full white), which tames scenes' own beat flashes too. A
  steady picture looks the same; a hit that would flash the whole screen
  comes up gently instead.

It applies to the window and to Spout/NDI alike. `--snap all --snap-flash 8
--snap-size 320x180` counts each scene's flashes per second (`flash.tsv`);
add `--snap-safe` to measure with the switch on.

### Video output with Trippin Virtual Camera, Spout and NDI

The finished frame goes out as a video source: scene, dancer, post FX,
overlays, text and blackout.

- **Trippin Virtual Camera** (Windows). Install OBS Studio with its virtual camera
  driver. In Trippin open **Stream > Video output**, choose a size and
  frame rate, then enable **Trippin Virtual Camera**. Select **OBS Virtual Camera**
  as the camera in the receiving app. OBS can stay closed. If it's already
  sending its own picture, stop its virtual camera and Trippin will retry.
  This sends video only. Select your audio separately in the receiving app.
  Transparent areas appear black. To avoid feedback, choose a different
  camera input in Trippin or leave it off. Uncheck the box to stop sharing.
  Sharing starts off each time Trippin opens.
- **Spout** (Windows, same PC). This is GPU texture sharing, so there's no
  network and no runtime to install. In OBS, add *Spout2 Capture*, which
  comes from the free Spout2 OBS plugin. It also works with Resolume,
  TouchDesigner and anything else that reads Spout. It's implemented
  natively (a D3D11 shared texture plus the Spout sender registry), so no
  SpoutLibrary.dll is needed.
- **NDI** (network). In OBS, add an *NDI Source*. It also works with vMix,
  Resolume, NDI Studio Monitor, or a second machine. It needs the free NDI
  runtime: `winget install NDI.NDIRuntime`, or NDI Tools on macOS. Trippin
  loads it dynamically, so without it the app still works and the panel
  shows the error.

The output resolution (720p, 1080p or 4K) and the 30 or 60 fps cap are
independent of the window size. The render loop never blocks on an output:
if a sink falls behind, frames are dropped.

**Transparent background.** Scenes turn off, and only the dancer, its glow,
the overlays and the text go out, with straight alpha over Spout and NDI.
Use it to layer Trippin over your camera in OBS.

`trippin --ndi-monitor [name]` and `trippin --spout-grab <name> out.png`
check that frames are really arriving, without any other tools.

### Now playing

A card slides in when the track changes. The track is also written to
`nowplaying.txt`, next to `trippin.json`, for an OBS Text source. *Auto*
follows whichever source changed most recently. The sources are:

- **Spotify, Apple Music, a browser, or any media player**, via the OS media
  session. On macOS, Spotify and Music are read through AppleScript. This
  covers anyone just playing a Spotify playlist.
- **Serato**: the newest `_Serato_/History/Sessions` file.
- **VirtualDJ**: `History/tracklist.txt`.
- **rekordbox**: `master.db` play history. The database is SQLCipher, and
  Trippin decrypts it to read it.
- **Mixxx**: the library's set log.
- **A text file** kept up to date by any other tool.
- **LAN agent**: `trippin-agent` (in `agent/`) runs the same detection on
  another machine — the one running Serato — and pushes the track over the
  LAN remote protocol. When its socket drops, the track is retracted. This
  is the split-rig setup: DJ box plays music, a second machine runs
  Trippin and sends the visuals back over NDI for OBS.

The **delay** holds a new track back until it has stayed loaded for that long,
which skips tracks you only cued in your headphones. **N** shows the card
again. `trippin --nowplaying` prints what each source sees
(`TRIPPIN_ART_DEBUG=1` adds where each one's cover is).

#### Cover art

The track's cover shows on the card (**Cover art: On the card**) and feeds
the **art** palette. Each source finds it its own way:

- **Media session** (Windows): the thumbnail Spotify and other players
  publish. **macOS**: Spotify's artwork URL; for Music, the cover embedded
  in the library file.
- **Serato**, **VirtualDJ**, **Mixxx**: the cover embedded in the track's
  file (ID3, FLAC, MP4 tags), else a `cover`/`folder`/`front` image beside
  it. Mixxx's own cover choice comes first.
- **rekordbox**: its own artwork thumbnail, else the file's embedded cover.
- **Look up online** (off by default): for tracks with no cover, asks the
  iTunes Search API by artist and title. This sends the track name to Apple.
  Found covers are cached in `artcache` next to `trippin.json`.

- **LAN agent**: the agent finds the cover on the DJ machine the same way
  (embedded in the file, a cover image beside it, the media session's
  thumbnail) and sends it to the rig with the track, shrunk to 256 px. The
  rig can't read the DJ machine's files, so it couldn't find them itself.

The agent is a tray app: it finds rigs advertised over Bonjour (or takes a
`host:port`), pairs with the same PIN as the iOS remote, and its window shows
the connection status and the track it sees locally. Both installers include
it (on macOS it's a tick box in the package), and it's also a separate
`TrippinAgent-…zip` on the releases page. Build it with
`cargo build --release --manifest-path agent/Cargo.toml`.

### Branding and ticker

- **Branding**: an always-on logo PNG, DJ name and social handles, in any
  corner, with a size, an opacity and an accent colour.
- **Logo Trip** (`logo_trip`), a scene of your own logo: it runs the logo
  (or any image set as **Logo scene** under Branding) through a droste
  spiral, a melt, halftone dots, VHS tape and a kaleidoscope of tiles, a new
  one every eight bars, morphing over two beats. The music shapes it: the
  spiral turns with the track's energy, the melt runs deeper with the bass,
  the dots swell with the mids, the tape frays with the highs. With no
  image set it uses the Trippin logo.
- **Ticker**: a message scrolling along the bottom.
- **Lyrics** (Stream page, under the now-playing card; off by default): the
  playing track's choruses, or every line, go up on screen as they're sung,
  outside timeline shows. Trippin looks the artist and title up on LRCLIB
  (**Look up online**, next to it). Spotify, browsers and Apple Music report
  where they are in the track, so their lyrics land exactly. DJ software
  doesn't, so Trippin places the lyrics by matching the singing it hears:
  it needs about half a minute of the track and shows nothing until two
  matches agree. Loops, cue jumps and big pitch changes lose it until it
  matches again.

The branding, the ticker and the now-playing card are drawn by the renderer,
so Spout and NDI carry them, and so do recorded clips.

### Clips and set recording

Clips need **ffmpeg**. Install it with `winget install ffmpeg` or
`brew install ffmpeg`, or point the panel at an ffmpeg binary.

- **Replay buffer**: it keeps the last N seconds (60 by default), and **K**
  saves them.
- **Drop clips** (off by default): with the replay buffer on, Trippin saves a
  clip at every drop on its own: some seconds before it and some after (8 and
  12 by default), in the chosen format. A drop is the drums coming back after
  a breakdown. At most one every 45 s
  and 12 per run (both adjustable), and none while a timeline show plays.
- **Set recording**: **J** starts it and **J** again saves the whole set.
- **Formats**:
  - 16:9, as rendered;
  - 9:16 crop, which fills a phone screen;
  - 9:16 fit, which puts the whole frame over a blurred zoom of itself and
    keeps the overlays.
- **Encoding**: hardware H.264 when it's available (NVENC, VideoToolbox,
  QuickSync or AMF), with stereo audio of what Trippin hears.
- **Where clips go**: `Videos/Trippin` (`Movies/Trippin` on macOS).

## Timeline

The **Timeline** tab is a Clipchamp-style cue sheet for a track: load a song
(`--song`, the Load button, or dropping an mp3 / flac / wav / m4a / ogg on
either window) and it's decoded and analysed offline — the strip shows the
waveform, a beat/bar grid and a playhead. The grid is anchored to the
musical downbeat (bass-energy voting across the four beat slots), so bar
boundaries and cue transitions land on the "one", not just on beats.

- **Play** (`T`) plays the track through the speakers *and* the analyser, so
  the visuals react to the song itself; live input resumes when it ends or
  you stop it. Click/drag empty strip space to scrub the edit cursor.
- **Select cues** in the editor with Ctrl+click (Cmd+click on Mac). Shift+click
  selects a range on one lane, or all lanes between two times if you click
  another lane. Shift+drag draws a box. Ctrl+A selects all and Esc clears.
- **Move a group** by dragging any selected cue. The inspector can shift the
  group by a quarter beat, a beat, a bar or four bars. Cues stay on their own
  songs and lanes. Click one cue to trim its edges or change its text lane.
- **Edit a group** with Ctrl+C/X/V or Delete. Paste starts at the edit cursor.
  Ctrl+Z undoes a cue edit and Ctrl+Shift+Z redoes it. Use Cmd on Mac.
  Changing songs, shifting phrases or rebuilding a show resets cue history.
- **Cues** are dragged from the editor's left palette onto the strip,
  snapped to quarter-beats (the `snap` toggle), edited below, or
  right-clicked to delete. A cue can cut to a scene, step scenes, switch
  modes, toggle the dancer / canon / blackout, pick a routine or look,
  set the post effect, or switch the global colour **palette** — palette
  cues latch until the next one, restyling every scene/text/dancer glow.
- **Text** cards live on the two bottom lanes: drag a card onto a lane,
  then drag it between `text 1` / `text 2` to move lanes. Alongside the
  look (neon/fire/wave/glitch/pulse/chrome) each card gets an
  editor-style entrance — fade, rise, drop, slide, zoom, or type
  (typewriter reveal with caret).
- **Phrases**: the editor marks where each phrase starts (P1, P2, … over
  the bar lines): the grid the AI builder cut the show on. If a song's
  edit drops or adds a beat or a bar and the phrasing slips, drag that
  phrase's marker on the ruler to where the phrase really starts (it snaps
  to the beat), or right-click near it for **a bar / a beat earlier** or
  **later**: that phrase and everything after it (later phrases, bar lines,
  scenes, effects, text) moves with it, and the AI builder keeps your
  phrasing when you rebuild the show (**forget the phrasing** lets it find
  its own again).
- **Record** (`G`) arms recording: while the timeline is playing, every
  hotkey and panel action lands on the strip as a cue — perform the show
  once, then save.
- **Save** writes `timelines/<name>.json` next to `trippin.json` (dropping a
  `.json` back on the window reloads it).
- **Follow live** is the adventurous bit: it correlates the room's live
  audio onset envelope against the track's stored envelope, locks on when
  the same song is playing in the room and fires the cues at the matching
  position — a pre-programmed show that follows the DJ's deck. It's off
  until you switch it on (the **follow live** button in the editor or on
  the Timeline card): while it's locked, the timeline's cues run the
  visuals instead of Auto.
- **Strobe** (timeline cue, Cues library): while it runs the picture is
  black and cuts in on each drum hit — hard cuts, no fade — so it follows
  whatever the drums actually play.
- **Text effects** (timeline text cues, or the AI): besides the style and
  entrance animation, a card can **punch** (pops on every beat), **shake**
  (jolts on kicks), **strobe** (eighth-note flicker), **bounce** (a wave
  through the letters) or **shatter** (blocks jump apart on kicks).
- **AI show… → Scenes / FX** lets you choose what the builder can use.
  Search by scene name, toggle individual scenes or enable and disable
  the filtered list. Keep at least one available scene besides Void.
  The FX tab controls full-screen transforms. Excluding any transform
  switches off Auto FX for generated shows so it cannot pick that effect
  during playback. Text animations are separate. Choices persist across
  builds and leave existing cues and live rotation alone.
- **✦ AI show…** (editor toolbar) writes the cue list for you. Trippin
  analyses each clip locally — per-bar energy, onset density, a vocal
  likelihood, >5 kHz "air" — and segments the track into labelled ~4-bar
  phrase blocks (intro / groove / build / drop / peak / breakdown / outro).
  Sections come from where the *sound* changes (onset density, vocals,
  brightness, tonal balance), not just loudness, and drum fills — bars with
  a roll or snare run — mark the phrase ends, so even a flat-energy house
  track gets phrased. The model sees each scene's description and measured
  visual energy (1-5), each routine's pace (calm / medium / fast), the
  sections and fills, and directs the show block by block — with extra
  scene cuts inside a block (1-2 bar scenes, accelerating cuts through a
  build), a strobe / stutter / flash hit on drum fills (the strobe
  covers the fill's real hits — rolls that start mid-bar or cross the bar
  line — and flashes the picture on each drum hit it hears), and text as a
  performance (a word per beat on the drop, hook words landed on their
  beat, beat-driven text effects). Trippin expands that plan into cue
  blocks, enforcing the show rules itself: a scene can't run longer than
  ~12 bars, a frantic scene can't sit in a breakdown or a near-static one
  on a drop, breakdowns and intros only get calm routines (drops and peaks
  never do), routines rotate on section starts, a sung breakdown puts the
  dancer in neon, every drop changes the scene plus at least one more thing,
  a fill leading into a new section or drop always gets a hit (never a
  strobe on tunnel/flight scenes — those stutter), a track with no text gets
  its title hit word by word on the first drop, and `void` only ever plays a
  song out. Pacing is planned per section and enforced: intros and
  breakdowns hold a scene, grooves change every 2-4 bars, builds accelerate
  (cuts 8, 4, 2 and 1 beats before the drop, with the scenes speeding up),
  and drops and peaks cut at least every 2 bars between scenes of one
  family. Scene changes can **dissolve**, **zoom** through the old scene,
  **whip** pan, **flash**, or wipe through a neon-edged **iris**, **hex**
  or **chevron**; builds can add **echo** trails and **drive**
  (scene speed-up), and grooves an **accent** overlay. These are timeline
  cues too ("transitions & builds" in the editor library). While words are
  on screen, the show keeps out of their way: no cuts, fx, strobes, echo or
  accent under them (they wait until the words are gone), and a soft dark
  band sits behind the text. With
  Anthropic, **Look up each track online first** (Settings, on by default)
  lets the model web-search each track's genre, mood and hook words before
  planning — up to 4 searches per build. BYOAI: Anthropic,
  OpenAI, Gemini, or any OpenAI-compatible endpoint (Groq, Mistral,
  Ollama…); pick the provider and paste the key under control panel →
  **Settings** (saved to `trippin.json`), or leave it blank to use the
  provider's usual env var (`ANTHROPIC_API_KEY` etc.). Nothing but the
  feature summary and the track names leaves the machine — no audio is
  uploaded. Preview the summary with
  `--analyze <file>`, or run the whole build without the editor with
  `--ai-build <file>` (prints every cue).

## Type Field (now-playing scene)

**Type Field** is a scene made of the track playing now: rows of "Artist -
Title" scroll across the frame in three depths, the near rows big and
readable, their baselines waving with the mids. It reads the same track as
the now-playing card (any source), and shows your DJ name (or TRIPPIN) when
nothing is detected.

**Now Playing** (`now_playing`) spells the track out in 150,000 points of
light: when the track changes the points fly into the new title, kicks blow
the letters apart and they spring back, and at the end of each phrase the
text can melt into a swirl and re-form on the one. Its **scene controls**
(Perform page, and the iOS remote) pick the text (artist - title, title
only, artist only, or your DJ name), its size and height, how hard kicks
scatter it, how far it dissolves, white or palette colour, how much it
ripples with the bass, and how many points drift behind as a starfield.

Scenes can use the line through `title_mask()` in
`common.wgsl` (`title_tex`, binding 10); preview with `--snap type_field
--snap-title "Artist - Title"`.

## Silhouette dancers

Trippin ships with a library of female dancer silhouettes in the style of Bond
title sequences and 90s music videos, drawn over any scene. Auto-pilot runs it
by itself. On each scene cut it decides whether she's on screen (always during
breakdowns), picks the look (mostly the classic black shadow and neon;
sometimes a drawn look; strobe when the track is driving), goes to a three-dancer canon on
high-energy sections, and swaps to a clip whose energy suits the track:
graceful moves for breakdowns, salsa and grooves for drops.

On a drop (the drums back after a breakdown) she **disintegrates**: her
silhouette crumbles into glowing dust from the head down, the cloud swirls
in her shape for a few beats while she keeps dancing inside it, and she
re-forms from the feet up over two bars. Turn it off with "Burst into
particles on drops" on the Dancer page; P (or a MIDI pad) does it by
hand. It stays off in Manual mode and during timeline shows. Your branding logo bursts and
re-forms with her, in its own colours (turn that off under Branding on the
Stream tab).

The looks, by index (`dancer::STYLES`, which timeline cues, AI plans and the
remote use):

| # | Look | What |
|---|---|---|
| 0 | shadow | black cut-out with a rim glow that pumps with the kick |
| 1 | neon | glowing outline round a dark body |
| 2 | strobe | white body flash on the beat, outline between |
| 3 | comic | a-ha "Take On Me": a rotoscoped pencil sketch. Ink outline, graphite hatching on the shadow side, paper that picks up colour as the track drives (pure pencil in a breakdown), Ben-Day dots round the figure, radiating action lines that swell with the bass, and a 12 fps line boil |
| 4 | wire | Dire Straits "Money for Nothing": neon CGI figures. A two-colour outline split by a chromatic offset, nested contour lines inside the body, a soft halo and CRT scanlines |

Each clip is a loop of 8-bit masks in `dancers/<name>/` with a `clip.json`
giving its beat count and energy. Frame 0 lands on the downbeat, and playback
is stretched to the live BPM, switching to half or double time automatically
so the moves never look sped up or slowed down.

**The built-in library** is real dancers cut out of free Pixabay stock
footage by `tools/stock_dancer.py` (see `dancers/CREDITS.md` for sources).
It mats silhouette clips by brightness or colour, searches for the stretch
whose end pose best matches its start while she's actually moving, crossfades
the seam and loops it over a whole number of bars. The shipped clips run
8–16 beats at a calm-to-club energy range.

Add a clip from any silhouette-style footage:

```
py -m pip install -r tools/requirements.txt imageio-ffmpeg
py tools/stock_dancer.py clip.mp4 --name my_clip --matte dark    # dark dancer on bright bg
py tools/contact_sheet.py my_clip sheet.png                      # eyeball the loop
```

`--matte light` suits a bright dancer on black, `--matte green` a coloured
one, `--fill` fills glow-outline footage into a solid body, and `--beats`
sets the loop lengths to try (default 16/12/8).

A procedural library is still available: `tools/choreo.py` choreographs
shadow-dance routines on a real CMU mocap skeleton with IK-planted feet, and
`tools/mocap_dancer.py` renders them (or any BVH take) as curvy silhouettes
with simulated hair:

```
py tools/build_dancer_library.py             # downloads the takes, renders all clips
py tools/mocap_dancer.py take.bvh --name x --view three-quarter   # one clip from any BVH
```

To add dances, edit `LIBRARY` in `build_dancer_library.py`.
`cmu-mocap-index-text.txt` in github.com/una-dinosauria/cmu-mocap lists every
available take.

**Your own footage:** `py tools/roto.py <video> --name <clip> --start <downbeat s> --beats 8 --bpm <bpm>`
cuts a person out of a video. `--matte ai` (the default) uses rembg and needs
`py -m pip install rembg`; this path is untested so far. `--matte luma --invert`
suits a dark figure against a bright backdrop, and `--matte chroma` suits
green screen.

Motion data credit: *The data used in this project was obtained from
mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.*

## Layout

```
src/audio.rs     cpal capture (WASAPI loopback) + FFT analysis, onset/tempo/phase tracking
src/sysaudio.rs  macOS system audio via ScreenCaptureKit (the OBS desktop-audio API)
src/director.rs  auto-pilot: scene cuts every 8/16 bars or on a drop, intensity, palette
src/render.rs    wgpu: ping-pong HDR feedback targets, per-scene pipelines, hot reload
src/dancer.rs    dancer clips: background loading, beat-locked frame timing, auto half/double time
src/main.rs      winit app, keys, per-frame uniforms
shaders/dancer.wgsl      silhouette styles + canon, premultiplied-alpha over the scene
tools/mocap_dancer.py    BVH mocap -> female silhouette clip (loop finding, body loft, hair sim)
tools/build_dancer_library.py  downloads CMU dance takes and renders the built-in library
tools/roto.py            video -> silhouette clip (rembg / luma / chroma matte, via ffmpeg)
tools/contact_sheet.py   quick preview strip of a clip
shaders/common.wgsl      uniforms + helpers, prepended to every shader
shaders/present.wgsl     post: chromatic aberration, bloom, ACES / AgX tonemap, vignette, flash, grain
shaders/bloom.wgsl       13-tap Karis downsample / tent upsample chain (embedded, not hot-reloaded)
src/gfx.rs               baked 64³ noise volume + blue noise, bloom chain
src/snap.rs              --snap headless render + bench
src/nowplaying.rs        track detection: OS media session, Serato, VirtualDJ, rekordbox, Mixxx, text file
src/overlay.rs           now-playing card, branding, ticker (CPU-drawn, composited by shaders/overlay.wgsl)
src/output.rs            output tap: present re-run at output size, async readback, sinks
src/spout.rs             native Spout2 sender (Windows)
src/rec.rs               ffmpeg replay buffer / set recording, clip assembly
shaders/scenes/*.wgsl    one file per scene; new files are picked up live
```

### Writing a scene
`cargo run -- --check-shaders` validates every shader with naga and exits — no
window, no GPU. Add `shaders/scenes/<name>.wgsl` with `@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32>`.
Everything in `common.wgsl` is available: `u.bass/mid/high/energy`, `u.kick`,
`u.onset`, `u.beat` (beat position), `u.beat_phase`, `u.bar_phase`, `u.build`,
`u.intensity`, `u.hue`, `u.seed`, `u.flash`, `spec(x)`, `prev(uv)` (last frame,
for feedback), `palette(t)`, `fbm`, `noise`, `rot`. Output is HDR, and the present
pass tonemaps it. Save the file to reload it. A compile error is printed and the
last good version keeps running.

Header tags go in the first 8 lines of a scene:
- `// @heavy` gates the scene to dGPU and Apple Silicon.
- `// @bloom 0.7` runs the bloom chain for that scene (0 or absent means no
  bloom passes at all).
- `// @tonemap agx` uses AgX (with a punchy look) instead of ACES.

Older scenes carry none of these, so they render exactly as before.

The 2026 helpers are:
- `tnoise(p)`: the four channels of a tileable 64³ noise volume, one fetch.
  R is Perlin-Worley, G is Worley fbm, B is smooth Perlin and A is finer
  Worley. The measured value ranges are in common.wgsl.
- `bluen(frag)`: per-frame blue noise for dithering ray-march starts.
- `fresnel`, `ggx`, and `cam_ray(p, ro, ta, roll, focal)`, which handles the
  y-down flip.

## Roadmap
1. **Milestone 1 (done):** audio analysis, 5 shader scenes, feedback, auto-pilot, fullscreen.
2. **Milestone 2: AI style layer.** A Python sidecar (StreamDiffusion / SD-Turbo,
   TensorRT on the RTX 5070 Ti) restyles the shader frame with a text prompt
   ("voodoo mask, neon, smoke"). Beat and energy drive denoise strength and prompt
   blending. Frames go over shared memory.
3. ~~Silhouette dancer layer~~ (done). Next: a live webcam silhouette of the DJ.
4. Control panel (egui): scene playlist, prompt presets, sensitivity, output select.
5. ~~Outputs: Spout / NDI, MP4 clips~~ (done). Next: Syphon on macOS.
6. Deck awareness: Ableton Link, and track metadata / beatgrids from Rekordbox and
   Serato (reusing BeatDis readers) so phrase changes line up with the actual track.
