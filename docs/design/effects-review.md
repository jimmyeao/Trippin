# Effects review

## Fix run

**Round 6 · Owner review** — All ten priorities are implemented across 33 scenes. Wake Print is the unchanged camera reference. All 31 removal candidates, including Highlands, were left alone. The [original review](#summary) below still describes the baseline.

**Start here in the app**

1. **Warehouse Haze → Robot Band → Stage Rig** at phone size. Follow the spectrum through the shafts, the drummer behind the singer and the crowd beneath the main screen. The foreground used to compete with all three.
2. **Fluid 3D → Chladni → Particle Fountain** on a strong downbeat. Watch the dye feeds, plate centre and spray bases. All three reached kick r 0.40–0.41 while the existing curls, rings and airborne particles keep moving.
3. **Laser Cavern → Laser Show → Drone Christmas** across two changes of formation. Look for dark gaps in the smoke and a clean transition from lettering to sleigh to tree.
4. **CDJ → Decks → Groovebox** for the closest judgement call. Let the first two play through a 32-bar handover. Check whether the waveform, meter peaks and reflections carry enough rhythm in the wide shots. Follow the last white step through the Groovebox side view.

### Results by priority

“Done” means implemented for review. Arrows compare the original review with the last measured version of each scene (round 6 for Groovebox, round 5 for the rest). Times are ms/frame at 1080p on the RTX 5070 Ti. Kick r measures how closely frame changes follow the kick. Lower motion is desirable on the fast flights.

| # | Status | What changed | Before → after |
|---:|---|---|---|
| 1 | done | Flame and Particles use Wake Print’s shirt repair. Flames spread on hits and the moving grains keep a solid torso. Outline blends hues and limits trails. | Kick r for Flame 0.10 → 0.22, Particles −0.07 → 0.33, Outline 0.19 → 0.27. |
| 2 | done | Both meters rise from fixed bases. LED Wall has domed lenses and a moving crest. VU has recessed banks and falling peaks without the bright storage patch. | LED Wall kick r 0.57 → 0.73. VU 0.28 → 0.27, with motion 0.0194 → 0.0099 after removing the edge flash. |
| 3 | done | Clouds uses a baked volume to skip empty space. Dunes finds ridges before adding fine sand, wind ripples and kick-driven spray. Both keep level horizons and heavy GPU gating. | Clouds 6.57 → 0.27 ms, Dunes 5.01 → 0.14 ms. Clouds kick r −0.01 → 0.60. |
| 4 | done | Broader strip reflections separate metal from black. Raised the helix above its rail, enlarged and bowed the chains, spaced the spheres and raised the view of the plate crests. | Kick r for Chrome Helix 0.04 → 0.31, Chains 0.36 → 0.55, Gallery Cube 0.15 → 0.41, Bass Core 0.25 → 0.39. |
| 5 | done | Four-bar cues blend over one beat. Cavern changes colour with the pose, Fan stays in frame and Show keeps gaps in the smoke. Lasers 3D pulls back and fades close crossings. | Kick r for Cavern −0.01 → 0.29, Fan 0.20 → 0.63, Show 0.08 → 0.37, Lasers 3D 0.27 → 0.69. |
| 6 | done | Opposing jets and a brief surface shear preserve Fluid’s marbling. Chladni lifts at the centre. Fountain opens the spray at the nozzles before the arcs travel. | Kick r for Fluid −0.07 → 0.40, Chladni 0.01 → 0.40, Fountain −0.24 → 0.41. |
| 7 | done | Portals fades its floor independently. Prism separates tile caps from sides. Lattice slows into turns with light inlays. Coaster groups windows and shortens city traces while keeping rails fixed. | Coaster 2.11 → 1.00 ms, Prism 0.36 → 0.12 ms. Motion for Portals 0.0638 → 0.0346, Lattice 0.0718 → 0.0399. |
| 8 | done | Ordered drone paths and longer holds leave a sphere, readable title and tree at 31 s. Added a tracker correction test. Iso separates the column tops and Morph holds its shapes through breakdowns. | Kick r for Show 0.04 → 0.27, Title 0.16 → 0.68, Christmas 0.03 → 0.46, Iso −0.04 → 0.34, Morph 0.23 → 0.26. |
| 9 | done | Kept the models. Higher wide shots, longer meter travel, moving reflections and a 32-band CDJ waveform put motion on the gear. Round 6 reframes all five Groovebox angles to keep the sequencer visible. | Motion for Decks 0.0032 → 0.0064, CDJ 0.0040 → 0.0084, Groovebox 0.0037 → 0.0039. Groovebox kick r 0.12 → 0.41. |
| 10 | done | Cleared LEDs behind the band, raised the drummer sightline and gave the players more movement. Warehouse concentrates haze in shafts and masks reflections at pillars. Stage Rig enlarges the screen and restores audience silhouettes. | Kick r for Robot Band 0.30 → 0.49, Warehouse Haze 0.29 → 0.58, Stage Rig 0.42 → 0.54. |

### Final checks

- **Round 6 found one missed crop.** Beyond the three standard frames, I checked eight more views per booth and stage scene from 5 to 75 s. At 35 s the Groovebox side view cut off the last steps. After reframing, all 16 keys and indicators fit in 12 real-track renders at 1080p. A new test checks 640 camera positions at 16:9, default distance, normal and maximum drift. Cost was 0.27 ms and kick r held at 0.41.
- **Onset check.** Stepping through a synthetic kick at 60 fps showed the dye bending, the plate centre rising and the spray lifting as the hit arrived. Exact onset latency on live audio remains unmeasured.
- **Validation.** Round 5 passed the build, 365 tests and shader checks. The local round 6 release build reused the previous run’s native Whisper libraries. All shaders validated and both Groovebox tests passed. The full local run had 359 passes, three ignored and seven socket failures in remote, lighting and OSC tests. Full verification needs the automatic run outside the sandbox.

### What still needs a look

- **Booth.** Decks and CDJ still have weak kick correlation (0.17 and −0.01). Their beat ratios measured 1.39× and 1.26×. Meter peaks and waveform detail are clearest in close-up. The cameras stay steady on hits. All six booth and stage scenes suppress the default colour split while respecting explicit dispersion.
- **Live inputs.** The stand-in shows a connected torso in Flame and Particles. Live backlighting, a black shirt, crossed hands and two people remain untested. No camera was opened.
- **Playback.** Check the VU peak return on a rising tone, chrome silhouettes on a dim phone and two laser transitions in another palette. Watch the Portals floor through a bank and check peak flight speed. Portals, Lattice and Coaster still score near zero on kick r. Their priority was smooth travel with rigid architecture and no flashes.
- **Hardware.** Clouds and Dunes still need M2 checks for horizon detail and fine motion. All 30 non-camera rows cleared 1.30 ms on the 5070 Ti in round 5. Camera Particles was borderline even after subtracting prep.

<details>
<summary>All 34 measurements · original review → latest result</summary>

At 1080p the review timed 60 frames and the fix run timed 120. The Groovebox row uses the local round 6 rerun. All other rows use the round 5 report. Motion, beat ratio and kick r use a separate 12-second run at 320×180. Still comparisons use Sunset at 9, 20 and 31 s. See [measurement notes](#how-to-read-the-evidence) for definitions.

| Scene | ms/frame | Motion | Beat × | Kick r |
|---|---:|---:|---:|---:|
| `camera_flame` | 32.53 → 29.30 | 0.0054 → 0.0188 | 1.16 → 1.22 | 0.10 → 0.22 |
| `camera_particles` | 26.86 → 31.33 | 0.0080 → 0.0101 | 1.01 → 1.19 | -0.07 → 0.33 |
| `camera_outline` | 2.67 → 2.34 | 0.0130 → 0.0078 | 1.04 → 1.09 | 0.19 → 0.27 |
| `camera_wake` | 24.89 → 28.00 | 0.0202 → 0.0202 | 1.25 → 1.25 | 0.38 → 0.38 |
| `led_wall` | 0.07 → 0.17 | 0.0111 → 0.0160 | 2.44 → 1.39 | 0.57 → 0.73 |
| `vu` | 0.07 → 0.14 | 0.0194 → 0.0099 | 1.75 → 1.38 | 0.28 → 0.27 |
| `clouds` | 6.57 → 0.27 | 0.0083 → 0.0078 | 0.97 → 1.27 | -0.01 → 0.60 |
| `dunes` | 5.01 → 0.14 | 0.0073 → 0.0071 | 1.14 → 1.07 | 0.35 → 0.36 |
| `chrome_helix_3d` | 0.34 → 0.34 | 0.0165 → 0.0221 | 0.92 → 1.18 | 0.04 → 0.31 |
| `chains_3d` | 0.43 → 0.42 | 0.0075 → 0.0193 | 1.07 → 1.30 | 0.36 → 0.55 |
| `gallery_cube_3d` | 0.33 → 0.33 | 0.0093 → 0.0152 | 1.06 → 1.08 | 0.15 → 0.41 |
| `basscore_3d` | 0.37 → 0.35 | 0.0034 → 0.0044 | 1.14 → 1.12 | 0.25 → 0.39 |
| `laser_cavern` | 0.98 → 0.67 | 0.0165 → 0.0197 | 1.00 → 1.17 | -0.01 → 0.29 |
| `laser_fan` | 0.65 → 0.59 | 0.0115 → 0.0139 | 1.12 → 1.31 | 0.20 → 0.63 |
| `laser_show` | 0.53 → 0.50 | 0.0099 → 0.0197 | 1.41 → 1.23 | 0.08 → 0.37 |
| `lasers_3d` | 0.69 → 0.64 | 0.0383 → 0.0204 | 1.08 → 1.16 | 0.27 → 0.69 |
| `fluid_3d` | 0.25 → 0.25 | 0.0151 → 0.0218 | 0.99 → 1.12 | -0.07 → 0.40 |
| `chladni_3d` | 0.21 → 0.19 | 0.0265 → 0.0140 | 0.79 → 1.04 | 0.01 → 0.40 |
| `particle_fountain` | 0.27 → 0.25 | 0.0153 → 0.0127 | 0.99 → 1.08 | -0.24 → 0.41 |
| `neon_portals` | 0.49 → 0.48 | 0.0638 → 0.0346 | 0.92 → 0.97 | 0.03 → 0.00 |
| `prism_field` | 0.36 → 0.12 | 0.0445 → 0.0410 | 1.56 → 1.14 | 0.36 → 0.45 |
| `lattice` | 0.60 → 0.57 | 0.0718 → 0.0399 | 1.19 → 0.96 | 0.10 → 0.05 |
| `neon_coaster` | 2.11 → 1.00 | 0.0520 → 0.0297 | 0.99 → 1.02 | 0.14 → -0.06 |
| `drone_show` | 0.20 → 0.18 | 0.0133 → 0.0118 | 1.20 → 0.94 | 0.04 → 0.27 |
| `drone_title` | 0.22 → 0.18 | 0.0127 → 0.0123 | 1.45 → 1.26 | 0.16 → 0.68 |
| `drone_xmas` | 0.25 → 0.19 | 0.0191 → 0.0147 | 1.15 → 1.12 | 0.03 → 0.46 |
| `particle_iso` | 0.24 → 0.21 | 0.0096 → 0.0162 | 1.04 → 1.23 | -0.04 → 0.34 |
| `particle_morph` | 0.28 → 0.28 | 0.0088 → 0.0091 | 1.46 → 1.30 | 0.23 → 0.26 |
| `decks_3d` | 0.27 → 0.21 | 0.0032 → 0.0064 | 1.18 → 1.39 | -0.03 → 0.17 |
| `cdj_3d` | 0.28 → 0.23 | 0.0040 → 0.0084 | 1.27 → 1.26 | -0.05 → -0.01 |
| `groovebox_3d` | 0.29 → 0.27 | 0.0037 → 0.0039 | 1.06 → 1.20 | 0.12 → 0.41 |
| `robot_band_3d` | 0.26 → 0.23 | 0.0194 → 0.0158 | 1.02 → 1.12 | 0.30 → 0.49 |
| `warehouse_haze` | 1.01 → 0.76 | 0.0061 → 0.0156 | 1.18 → 1.45 | 0.29 → 0.58 |
| `stage_rig` | 1.08 → 0.66 | 0.0088 → 0.0093 | 1.40 → 1.14 | 0.42 → 0.54 |

Camera totals above include stand-in preparation. The remainder includes upload. Timings are rounded independently.

| Camera scene | Prep ms | Remainder ms |
|---|---:|---:|
| Flame | 31.82 → 28.07 | 0.71 → 1.23 |
| Particles | 26.17 → 30.01 | 0.69 → 1.32 |
| Outline | 2.01 → 1.82 | 0.66 → 0.52 |
| Wake Print (reference) | 24.37 → 27.00 | 0.52 → 1.00 |

</details>

## Summary

**281 scenes reviewed across 12 sheets, 843 frames.** The initial recommendation was to leave 76 alone, polish 106, rework 68 and put 31 to the owner for possible removal.

| Source | Total | Keep | Polish | Rework | Remove candidate | Kick r < 0.20 | Over 1.3 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Built-in scenes excluding camera | 235 | 56 | 84 | 65 | 30 | 69 | 9 |
| Camera | 7 | 2 | 2 | 3 | 0 | 4 | 7 |
| Installed video | 39 | 18 | 20 | 0 | 1 | 22 | 39 |
| **All** | **281** | **76** | **106** | **68** | **31** | **95** | **55** |

The best scenes give the viewer one thing to watch and a clear reason it moved. **Pressure Lock, Faultline, Pin Atlas and Spectrum 3D** do that at phone size. **Neon Hall 3D** sets the lighting bar. You can trace each reflection to an actual light. **Night Press and Sleeve Notes** earn their space on a DJ stream even with the sound off. **Koi Current and Water Ballet** cover a quiet passage and a big chorus equally well. All 65 native shows fit the measured budget.

The biggest quality gap is between those and a long run of soft rings, thin line drawings, anonymous particles and brown fog. Several score well because lots of pixels change. At thumbnail size there is little to follow. No unexpected all-black row. `void` is deliberately black. The clearest orientation problems are two top-down meters. The clearest broken subject is the missing middle of the camera performer.

[Priority fixes](#top-10-improvements) · [Removal shortlist](#removal-candidates) · [Overlaps](#near-duplicates) · [Measurements](#how-to-read-the-evidence) · [Built-in scenes](#built-in-scenes) · [Camera](#camera) · [Video packs](#video-packs)

## Top 10 improvements

| Priority | Where to look | Recommended change and acceptance check |
|---:|---|---|
| 1 | Camera Flame, Particles and Outline, sheet 01 | The performer breaks in half or vanishes in clipped glow. Compare the same pose in Wake Print on 02. Share its mask repair with the first two, keep optical flow intact, and remove Outline’s hard hue wrap. Check a backlit black shirt, hands crossing the chest and a second person. |
| 2 | LED Wall and VU, 05 and 12 | Both count from screen top. Invert the **meter** coordinate including peaks, leave the feedback lookup consistent and hide VU’s little storage patch at bottom centre. Verify a rising tone climbs from a fixed base and the peak falls back without a flash. |
| 3 | Clouds, Highlands and Dunes, 04, 05 and 03 | These three alone range from 5.01 to 6.57 ms each. Prioritise cheaper cloud lighting and a coarse dune height lookup. Decide on Highlands before spending time on it. Retain heavy gating and compare the horizon and fine motion on M2. |
| 4 | Chrome Helix, Chains, Gallery Cube and Bass Core, 01–04 | Rescue dark practical lighting. Widen the reflected light sources on the materials, keep black gaps and give framing priority to the object. Check silhouettes in a dim phone preview. Avoid a global exposure lift. |
| 5 | Laser Cavern, Fan, Show and Lasers 3D, 05 | Keep Show’s bright smoke patches and dark gaps. Cavern selects a new pose and colour every bar. Switch both to four bars with a one-beat morph. Ease raw bundle angles in Fan and Show. Fade close crossings in 3D. Verify two phrase changes facing the stage, with clean output. |
| 6 | Fluid 3D, Chladni and Particle Fountain, 04, 02 and 07 | Kick r is −0.07, 0.01 and −0.24 respectively. Check onset to first visible motion frame by frame. Let the hit move dyed fluid, the plate centre or the nozzle immediately, while curls, rings and spray continue travelling. Preserve Fluid’s marbling. |
| 7 | Neon Portals, Prism Field, Lattice and Neon Coaster, 06 and 08 | Fade or reframe surfaces near the lens. Reduce roll and distant detail. Verify the floor join through a bank and count repeats at peak speed. Keep the road, rails and buildings rigid and put the music in travelling light. |
| 8 | Drone trio, Particle Iso and Morph, 03 and 07 | The 31 s drone transitions look like loose dust. Use ordered source-to-destination paths, readable holds and a continuous beat for interpolation. Test a tracker correction through a transition. The drone source generator is `tools/drone_scenes.py`. |
| 9 | Decks, CDJ and Groovebox, 02, 03 and 04 | Keep the accurate models. Give meter strips, waveforms and the currently playing step enough screen area to read. The three motion scores are only 0.0032–0.0040. Test a wide shot and a close-up without moving the camera on hits. |
| 10 | Robot Band, Warehouse Haze and Stage Rig, 08, 12 and 09 | Preserve one readable act. Quiet the wall directly behind the band, clear the foreground air in Warehouse and frame the main screen larger in Stage Rig. Compare with the single backlit performer in `video_dance_solo`. |

## Removal candidates

I would audition the first nine together in Auto. These are editorial choices. A specialised manual cue may justify keeping an otherwise weak Auto pick.

- **Most likely to spoil a cut (9)** — `data_fall`, `glitch_grid`, `sparks`, `highlands`, `wire_terrain`, `ring_runner`, `firefly_forest`, `gimbal_rings_3d`, `video_fluid_ferro`.
- **Better covered by another scene (12)** — `aurora_wave`, `beam_sweep`, `comets`, `cube_spin`, `dot_wave`, `helix`, `ink`, `light_trails`, `metaballs`, `ripple`, `sun_rays`, `synthwave`.
- **Keep only if there is demand for these simple retro looks (10)** — `bokeh_lights`, `bounce`, `chevrons`, `echo_rings`, `hypno`, `plasma`, `ribbons`, `scope`, `sunburst`, `tide_lines`.

These are the exact current IDs. A similarly named retired Unity show is useful context. The verdict here comes from the current renders.

## Near-duplicates

| Overlap | Preferred scene and decision |
|---|---|
| `fireflies_3d` / `firefly_forest` | **Fireflies 3D** has a legible path, foliage and a visible swarm. The alternative reads as empty posts. |
| `synthwave_3d` / `synthwave` / `wire_terrain` / `warp_grid` | **Synthwave 3D** has the strongest road silhouette. Save Warp Grid only for the spectrum horizon. |
| `neon_hall_3d` / `video_neon_hall` / `neon_portals` | **Neon Hall 3D** wins on reflected surfaces, variation and cost. Reserve the footage for a warmer look and Portals for polygon geometry. |
| `laser_show` / `laser_fan` / `beam_sweep` | **Laser Show** wins on smoke. Keep Fan’s two origins. Drop the flat sweep. **Laser Tunnel 3D** is a distinct continuous shell, unlike the separated rays of `video_club_lasertunnel`. |
| `tesseract_3d` / `cube_spin` / `particle_cube` | **Tesseract 3D** wins on dimensional motion. Particle Cube has a flexible grid worth separating from it. |
| `gyro_core` / `gimbal_rings_3d` / `glass_orb_3d` / `particle_orbits` | **Gyro Core** has the clearest centre. Keep the latter two only if the shell and particle depth become distinct. |
| `particle_dna` / `helix` / `chrome_helix_3d` | **Particle DNA** reads immediately. Chrome has a distinct material opportunity if relit. |
| `dot_field` / `dot_wave` / `grid_flash` | **Dot Field** has more shape variation. Grid Flash earns a separate place with larger physical tiles. |
| `eq_skyline` / `strobe_bars` / `pulse_grid` / `led_wall` | **Strobe Bars** has the best range. Keep one clearly segmented wall after the orientation fix. |
| `eclipse_3d` / `eq_round` / `polar_bloom` / `sun_rays` / `spectrum_rings` | **Eclipse 3D** preserves a clear negative centre. Polar Bloom’s asymmetry is the strongest alternative. |
| `vortex` / `hypno` / `spiral_galaxy` | **Vortex** has depth and good coupling. Galaxy needs real dust structure to justify another spiral. |
| `sonic_loom` / `ribbons` / `tide_lines` | **Sonic Loom** gives moving bands a material, weave and depth. |
| `fluid_3d` / `fluid` / `ink` / `ink_3d` | **Fluid 3D** wins on marbling. The 2D fluid has stronger timing. Reserve Ink 3D for vertical plumes. |
| `surface_tension` / `metaballs` / `bokeh_lights` | **Surface Tension** gives merging circles convincing film edges. |
| `meteors_3d` / `comets` / `light_trails` | **Meteors 3D** grounds streaks in a landscape with a reflected path. |
| `aurora` / `aurora_veil` / `aurora_wave` | **Aurora Veil** wins on musical curtain shape. Keep Aurora for its quiet landscape. |
| `night_press` / `now_playing` / `type_field` / `neon_wall_3d` | **Night Press** is most readable. The neon sign provides a useful two-line alternative. |
| `pin_atlas_3d` / `particle_iso` | **Pin Atlas** makes height changes visible across a much larger surface. Iso needs a quicker centre response. |
| `video_fluid_ferropulse` / `video_fluid_ferro` / `chrome_ferro` | **Ferropulse** shows the clearest spikes. Retain one clip. Make the procedural alternative visibly grow spines. |
| `video_fluid_inkdrop` / `video_ink_water` | **Inkdrop** holds separate coloured curls. Use Ink Water for a softer passage only. |
| `video_dance_solo` / `video_dance_popper` | **Solo** has the cleanest silhouette. Check the double arm on Popper before scheduling both. |
| `video_fpv_rooftops` / `video_fpv_dive` / `video_aerial_city` | **Rooftops** has the strongest fixed landmark. Space the three apart in a set. |

## How to read the evidence

- **Pictures.** Sheets 01–12 in `C:\codex-review\review` show 9, 20 and 31 seconds into a real trance excerpt in Sunset. The runner resizes 480×270 frames to 320×180. That is useful for phone readability. Fine coloured edges may include resampling and the default kick dispersion in `shaders/present.wgsl`. Check the native output before changing a mesh.
- **Motion.** `react.tsv` covers 12 seconds at 320×180 after warm-up. In `src/snap.rs`, motion is mean absolute frame-to-frame luma change. Beat × compares the first quarter of the beat with phase 0.50–0.95. The two correlations compare that change with weighted loudness and kick. These measurements include camera travel and brightness changes. Three stills cannot establish smoothness, actual strobing, loop continuity or timing through a tracker correction.
- **Triage.** 95 rows fall below 0.20 kick r, including black. Only 28 non-black rows also fall below 0.010 mean motion, a useful second screen here. For example, `cathedral` scores 0.0096 motion, 0.99× beat, −0.15 loud and −0.16 kick. By contrast `laser_show` scores 1.41× beat despite 0.08 kick and clearly changes formation. `orbit_night` barely moves at 0.0014 despite 0.43 kick. Thirteen removal candidates reach at least 0.40 kick. The pictures decide.
- **Cost.** `bench.txt` is a separate 60-frame 1080p wall-time run on the 5070 Ti. Bold ms means over 1.30. The nine non-input outliers are `clouds` 6.57, `highlands` 6.04, `dunes` 5.01, `neon_coaster` 2.11, `block_tunnel` 2.06, `crystal_cave` 1.91, `fireworks` 1.83, `wire_terrain` 1.82 and `christmas` 1.63. The seven raymarched entries already carry `@heavy`. The two seasonal entries deserve particular attention on weaker machines. No live or M2 timings were supplied.
- **Direction.** Use eased bands and waveform for shape, `rx_beat()` or native `rx.beat_s` for visible rhythm, and the smooth energy clocks for travel. Keep counts and architecture fixed. Morph formations over a beat. Keep flights below roughly two repeats per beat and avoid flashes. For stage and laser work keep the optics clean, fade beams near the lens and across 14–5 m horizontally, and check in a second palette. Retest changes through a breakdown, a drop and a beat correction.

## Built-in scenes

**Keep** means leave alone. **Polish** preserves the composition. **Rework** changes the main visual treatment or behaviour. **Remove candidate** needs an owner decision. Entries follow sheet order, with camera and video separated below.

Each scene ID links to the proposed edit target. Ordinary scenes live in `shaders/scenes/<id>.wgsl`. Native links go to `src/native3d/<name>.rs` for staging or `shaders/native3d/<name>.wgsl` for material work. Additional shared shader names refer to `shaders/native3d/`. The native files in `shaders/scenes/` are registration stubs. Times and kick r below are the supplied measurements.

### Sheet 01 · after_hours – bulb_grid_3d

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`after_hours`](../../shaders/scenes/after_hours.wgsl) | keep | 0.67 | 0.30 | Blind stripes play beautifully against the still skyline. | — |
| [`arc_furnace`](../../shaders/scenes/arc_furnace.wgsl) | keep | 0.68 | 0.24 | Five arcs stay distinct right to the copper contacts. | — |
| [`arc_sweep`](../../shaders/scenes/arc_sweep.wgsl) | rework | 0.45 | 0.10 | Fuzzy cropped radar sectors have no scale. | Fit the dial, etch range marks and let spectral echoes stretch behind a beat-timed sweep. |
| [`arch_run`](../../shaders/scenes/arch_run.wgsl) | rework | 0.07 | 0.13 | Amber fog fills a featureless corridor. | Thin the fog, bevel the fixed arch stones and run bass-length grazing light along the floor. |
| [`assembly_3d`](../../src/native3d/assembly.rs) | polish | 0.26 | 0.26 | The front arms hide the workpiece. | Raise the orbit and stagger elbow lifts by half beats. |
| [`atlas_moth_3d`](../../src/native3d/atlas_moth.rs) | keep | 0.51 | 0.19 | Eyespots and wing veins survive the thumbnail. | — |
| [`aurora`](../../shaders/scenes/aurora.wgsl) | polish | 0.24 | 0.66 | The black shore cuts a thick stripe through the reflection. | Break the lower silhouette with wind ripples and thin the ridge glow. |
| [`aurora_veil`](../../shaders/scenes/aurora_veil.wgsl) | polish | 0.65 | 0.76 | The curtain breaks into grainy rectangular panels. | Overlap sample footprints and filter distant opacity along the curtain. |
| [`aurora_wave`](../../shaders/scenes/aurora_wave.wgsl) | remove candidate | -0.13 | 0.09 | Blurry equal stripes lack the sky and folds of aurora_veil. | — |
| [`barcode`](../../shaders/scenes/barcode.wgsl) | rework | 0.33 | 0.07 | Soft scanner glare obscures a thin stripe plot. | Confine the glint to bevelled slats and widen the waveform envelope on kicks. |
| [`bass_blocks`](../../shaders/scenes/bass_blocks.wgsl) | rework | 0.18 | 0.45 | Close black boxes swallow the roadway. | Set the facades back, add wet lane reflections and let spectrum fill fixed window strips. |
| [`basscore_3d`](../../src/native3d/basscore.rs) | polish | 0.25 | 0.37 | Favourite plate is barely visible in sunset. | Raise the view and widen displaced crest highlights at oblique angles in `stage.wgsl`. |
| [`beam_sweep`](../../shaders/scenes/beam_sweep.wgsl) | remove candidate | 0.49 | 0.11 | Broad flat strokes lack the smoke and depth of laser_show. | — |
| [`block_tunnel`](../../shaders/scenes/block_tunnel.wgsl) | rework | -0.03 | **2.06** | Coloured bricks crush together in the bore and cost 2.06 ms. | Skip empty bore space with a conservative inner bound, fade distant grout and run spectral light down fixed tiles. |
| [`bokeh_lights`](../../shaders/scenes/bokeh_lights.wgsl) | remove candidate | 0.54 | 0.46 | Stacked blurry doughnuts revisit the disliked bokeh look. | — |
| [`bounce`](../../shaders/scenes/bounce.wgsl) | remove candidate | 0.61 | 0.16 | Eight soft dots on a stripe read like a physics demo despite strong timing. | — |
| [`breakwater`](../../shaders/scenes/breakwater.wgsl) | keep | 0.62 | 0.29 | Foam and mist now carry the eye back to the beacon. | — |
| [`bubbles_3d`](../../src/native3d/bubbles.rs) | polish | 0.38 | 0.33 | Rainbow fringes bunch against the bottom corners. | Fade close bubbles by projected size and spread the spawn depth. |
| [`bulb_grid_3d`](../../src/native3d/bulb_grid.rs) | polish | 0.32 | 0.57 | At 20 s the nearest bulbs crop out the pattern. | Bound the orbit against the panel corners and retain visible sockets. |

### Sheet 02 · canyon_run – cube_spin

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`canyon_run`](../../shaders/scenes/canyon_run.wgsl) | rework | 0.12 | 0.61 | Muddy rock and blurred roadside blobs flatten depth. | Use raking strata shadows and narrower lamps with bass-driven throw along the verge. |
| [`cathedral`](../../shaders/scenes/cathedral.wgsl) | rework | -0.16 | 0.48 | Nave is almost black and the organ tiny. | Level the view down the aisle, bounce window colours onto stone and enlarge the spectrum projection. |
| [`caustics`](../../shaders/scenes/caustics.wgsl) | keep | 0.47 | 0.15 | Soft pool caustics work as a quiet overlay bed. | — |
| [`cdj_3d`](../../src/native3d/cdj.rs) | polish | -0.05 | 0.28 | Excellent gear, but the wide shot loses the mix. | Fill more of the displays with eased waveform and meter travel in `gear.wgsl`. |
| [`chains_3d`](../../src/native3d/chains.rs) | rework | 0.36 | 0.43 | Links vanish into isolated purple pixels. | Frame fewer foreground strands and use broad reflected strips along the steel. |
| [`chevrons`](../../shaders/scenes/chevrons.wgsl) | remove candidate | 0.59 | 0.08 | Plain concentric diamonds duplicate richer geometric pulses in pressure_lock. | — |
| [`chladni_3d`](../../src/native3d/chladni.rs) | polish | 0.01 | 0.21 | Good changing folds but almost no kick coupling. | Give the outgoing ripple more displacement near the centre and expose its crest against calmer modes. |
| [`christmas`](../../shaders/scenes/christmas.wgsl) | rework | 0.10 | **1.63** | Flat tree silhouette, grey snow and weak rhythm at 1.63 ms. | Evaluate only nearby turns of both bulb spirals, shape branch shadows and drive snow drift with bass. |
| [`chrome_3d`](../../src/native3d/chrome.rs) | keep | 0.46 | 0.46 | Blob silhouettes and crisp room reflections hold together. | — |
| [`chrome_bloom`](../../shaders/scenes/chrome_bloom.wgsl) | polish | 0.38 | 0.99 | The closed bud nearly vanishes against black. | Catch a broad cool reflection on outer petals through the whole opening. |
| [`chrome_ferro`](../../shaders/scenes/chrome_ferro.wgsl) | rework | 0.54 | 0.72 | Smooth little bell with specks on top barely suggests ferrofluid. | Frame tighter and distribute taller bass-driven spikes around the visible shoulder. |
| [`chrome_helix_3d`](../../src/native3d/chrome_helix.rs) | rework | 0.04 | 0.34 | Black slabs hide most of the twist at 20 s. | Keep the camera above the rail, widen reflected sources and increase eased kick torsion. |
| [`chrome_spheres`](../../shaders/scenes/chrome_spheres.wgsl) | rework | 0.30 | 0.77 | Reflections crowd the lens and collapse to dark flecks. | Exclude spheres from a camera safety volume and soften secondary reflections around one hero cluster. |
| [`city_rain`](../../shaders/scenes/city_rain.wgsl) | rework | 0.24 | 0.10 | Flat strips in a black corridor barely suggest rain. | Add wet asphalt breakup and spectrum-length reflections beneath stationary signs. |
| [`clouds`](../../shaders/scenes/clouds.wgsl) | rework | -0.01 | **6.57** | Beautiful but nearly unchanged sun and very costly cloud deck. | Coarse-sample occupancy before the five-octave density, use cheaper sun probes and let bass part near wisps. |
| [`colossus_3d`](../../src/native3d/colossus.rs) | keep | 0.34 | 0.29 | The skyline sells the giant’s scale. | — |
| [`comets`](../../shaders/scenes/comets.wgsl) | remove candidate | 0.02 | 0.13 | Faint dots in muddy haze lose to meteors_3d. | — |
| [`cosmic_nest`](../../shaders/scenes/cosmic_nest.wgsl) | polish | 0.47 | 0.73 | The 31 s dust bank turns to red speckle. | Filter distant stars and preserve a dark channel through the cloud. |
| [`crown_tide_3d`](../../src/native3d/crown_tide.rs) | keep | 0.62 | 0.25 | Clear droplet separation and strong liquid silhouette. | — |
| [`crystal_cave`](../../shaders/scenes/crystal_cave.wgsl) | rework | 0.12 | **1.91** | Tiny candy specks in brown fog cost 1.91 ms. | Bound the wall intersections, enlarge fixed facets and vary refracted streak length with bass. |
| [`crystals_3d`](../../src/native3d/crystals.rs) | polish | 0.38 | 0.30 | Shards merge into a dense pink knot. | Fade distant instances by projected size and reserve a clear central opening. |
| [`cube_spin`](../../shaders/scenes/cube_spin.wgsl) | remove candidate | 0.45 | 0.17 | Nested line cubes are a weaker version of tesseract_3d. | — |

### Sheet 03 · cymatics – fire_mandala

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`cymatics`](../../shaders/scenes/cymatics.wgsl) | rework | 0.29 | 0.60 | Flat pink trapezoid and crawling-looking contour fragments. | Raise the camera, use a dark brushed plate and gather pale grains into broad nodal bands. |
| [`data_fall`](../../shaders/scenes/data_fall.wgsl) | remove candidate | 0.28 | 0.07 | All three frames read as green digital static at phone size. | — |
| [`decks_3d`](../../src/native3d/decks.rs) | polish | -0.03 | 0.27 | Beautiful platter detail but almost no visible mix change. | Bring the meter bank into the wide shot and lengthen LED travel in `gear.wgsl`. |
| [`deep_blue`](../../shaders/scenes/deep_blue.wgsl) | polish | 0.10 | 0.44 | The bright bottom overwhelms tiny distant jellyfish. | Attenuate caustics with depth and give the nearest bell a larger bass contraction. |
| [`desert_highway`](../../shaders/scenes/desert_highway.wgsl) | polish | 0.16 | 0.30 | Nearly identical dark road at all three times. | Vary the headlight footprint with eased bass and let verge glints travel on the energy clock. |
| [`dj_battle_3d`](../../src/native3d/dj_battle.rs) | polish | 0.20 | 0.31 | Tiny rivals merge into the bright EQ backdrop. | Bring booths closer together in frame and leave dark pockets behind each gesture. |
| [`djbot_3d`](../../src/native3d/djbot.rs) | keep | 0.27 | 0.26 | Clean silhouette and readable raised arm. | — |
| [`dot_field`](../../shaders/scenes/dot_field.wgsl) | polish | 0.79 | 0.12 | Strong response hides in a fine moiré grid. | Filter dots by pixel footprint and widen the travelling density bands. |
| [`dot_wave`](../../shaders/scenes/dot_wave.wgsl) | remove candidate | 0.69 | 0.08 | Same LED cloth as dot_field with much less contour variation. | — |
| [`drone_show`](../../shaders/scenes/drone_show.wgsl) | polish | 0.04 | 0.20 | The spiral dissolves into a shapeless ball. | Route ordered points through a one-beat transition and pulse formation depth on kick. |
| [`drone_title`](../../shaders/scenes/drone_title.wgsl) | polish | 0.16 | 0.22 | Strong lettering disappears into spray at 31 s. | Hold the words longer, morph directly between glyphs and move the reflection with bass. |
| [`drone_xmas`](../../shaders/scenes/drone_xmas.wgsl) | rework | 0.03 | 0.25 | The sleigh and tree dissolve against busy snow. | Fade snow behind the formation, preserve outline points and send bass waves down the garland. |
| [`dunes`](../../shaders/scenes/dunes.wgsl) | rework | 0.35 | **5.01** | Attractive sun but hazy relief costs 5.01 ms. | March a coarse height proxy, restore wind detail once at the hit and rake light across crests. |
| [`echo_rings`](../../shaders/scenes/echo_rings.wgsl) | remove candidate | 0.23 | 0.07 | Soft target rings have neither surface nor clear depth. | — |
| [`echo_tunnel`](../../shaders/scenes/echo_tunnel.wgsl) | rework | 0.01 | 0.16 | Pastel bloom erases the tunnel walls and the mouth barely changes. | Reduce feedback, resolve separate facets and vary the light band width with bass. |
| [`eclipse_3d`](../../src/native3d/eclipse.rs) | keep | 0.26 | 0.39 | Spikes stay crisp against the black disc. | — |
| [`ember_rise`](../../shaders/scenes/ember_rise.wgsl) | polish | 0.45 | 0.12 | Fine sparks float above a washed yellow floor. | Lower the base fog and group sparks into coherent drifting plumes. |
| [`eq_bars`](../../shaders/scenes/eq_bars.wgsl) | keep | 0.48 | 0.07 | Simple mirrored spectrum remains easy to read. | — |
| [`eq_round`](../../shaders/scenes/eq_round.wgsl) | rework | 0.63 | 0.07 | Tiny fuzzy centre and stray flecks waste the frame. | Expand to three quarters height, sharpen bar caps and remove isolated sparks. |
| [`eq_skyline`](../../shaders/scenes/eq_skyline.wgsl) | polish | 0.50 | 0.07 | Blurred caps sit low with little vertical range. | Increase eased band travel from the fixed baseline and tighten the cap glow. |
| [`faultline`](../../shaders/scenes/faultline.wgsl) | keep | 0.78 | 0.22 | Both waveform and fracture depth read instantly. | — |
| [`fibres_3d`](../../shaders/native3d/fibres.wgsl) | polish | 0.52 | 0.30 | Strand tips look like a strip of orange noise. | Lift the view and expose graded shafts below groups of tips. |
| [`fire_3d`](../../shaders/native3d/fire.wgsl) | polish | 0.36 | 0.41 | White columns lose flame detail at 9 s. | Compress overlapping emission and keep orange tongues visible through the core. |
| [`fire_mandala`](../../shaders/scenes/fire_mandala.wgsl) | keep | 0.29 | 0.50 | Blue lace and amber centre stay clearly separated. | — |

### Sheet 04 · fire_wall – harbour_lights

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`fire_wall`](../../shaders/scenes/fire_wall.wgsl) | rework | 0.60 | 0.15 | Solid yellow strip has little flame structure. | Break the front into rolling transparent tongues with bass-driven reach and cooler gaps. |
| [`fireflies_3d`](../../src/native3d/fireflies.rs) | keep | 0.42 | 0.22 | Layered forest keeps the swarm legible. | — |
| [`firefly_forest`](../../shaders/scenes/firefly_forest.wgsl) | remove candidate | -0.06 | 0.95 | Empty pole forest loses on depth and response to fireflies_3d. | — |
| [`fireworks`](../../shaders/scenes/fireworks.wgsl) | polish | 0.08 | **1.83** | Good event cue but clipped bursts and high cost. | Reject pixels outside each burst before the spark loop, inset centres and ease trail length. |
| [`flare_ring`](../../shaders/scenes/flare_ring.wgsl) | rework | 0.10 | 0.08 | Very high motion for a fuzzy double ring. | Use one eased spectral crest with weaker echoes and transfer centre flash energy to radial travel. |
| [`flow_field`](../../shaders/scenes/flow_field.wgsl) | polish | 0.45 | 0.21 | Short dots bury the central eddy. | Lengthen coherent streaks and suppress faint background seeds. |
| [`fluid`](../../shaders/scenes/fluid.wgsl) | polish | 0.70 | 0.23 | Concentric brown ripples overpower the smoke. | Reduce repeated ring opacity and advect the leading edge with the dye. |
| [`fluid_3d`](../../src/native3d/fluid.rs) | polish | -0.07 | 0.25 | Exceptional marbling, weak measured coupling here. | Check impulse timing against dye motion, then split compact kick splats across the two bright lobes. |
| [`fold_theatre_3d`](../../src/native3d/fold_theatre.rs) | keep | 0.62 | 0.24 | Pleats catch the chase without obscuring the form. | — |
| [`fractal_flight`](../../shaders/scenes/fractal_flight.wgsl) | rework | 0.08 | 1.28 | High-speed orange gravel fills every pixel. | Slow travel, filter fine octaves at distance and let bass vary the visible light channels. |
| [`gallery_cube_3d`](../../src/native3d/gallery_cube.rs) | rework | 0.15 | 0.33 | Black balls merge against a beige light box. | Add broad side reflections and increase eased impulse separation within the cage. |
| [`gimbal_rings_3d`](../../src/native3d/gimbal_rings.rs) | remove candidate | 0.07 | 0.48 | Broken-looking hairlines and occlusion lose to gyro_core. | — |
| [`glacier_cave`](../../shaders/scenes/glacier_cave.wgsl) | polish | 0.14 | 0.47 | Flat dark floor meets cloudy walls abruptly. | Blend wet edge reflections into the ice and stretch light pools on bass. |
| [`glass_keys`](../../shaders/scenes/glass_keys.wgsl) | keep | 0.35 | 0.19 | Key travel and stepped light columns stay readable. | — |
| [`glass_monoliths`](../../shaders/scenes/glass_monoliths.wgsl) | polish | 0.47 | 0.72 | Rear bars cut straight across transparent pillars. | Increase parallax through glass and darken the back wall around refractions. |
| [`glass_orb_3d`](../../src/native3d/glass_orb.rs) | rework | 0.08 | 0.58 | Floating neon loops obscure the glass and a cropped echo intrudes below. | Reframe the reflection, add a softbox rim and expand inner orbits on kicks. |
| [`glitch_grid`](../../shaders/scenes/glitch_grid.wgsl) | remove candidate | 0.14 | 0.09 | Broken brick wallpaper with little musical organisation. | — |
| [`glow_surf`](../../shaders/scenes/glow_surf.wgsl) | rework | 0.39 | 0.42 | Surf reads as a straight luminous fence. | Stagger crest arrival alongshore and break the foam into thinning projected patches. |
| [`grid_flash`](../../shaders/scenes/grid_flash.wgsl) | polish | 0.43 | 0.07 | Soft tile chase lacks dimension. | Shade bevels from lit neighbours and modulate the ripple footprint with bass. |
| [`groovebox_3d`](../../src/native3d/groovebox.rs) | polish | 0.12 | 0.29 | Two close-ups hide most playing pads. | Bias shots toward the active step row and show sequenced pad presses. |
| [`gyro_core`](../../shaders/scenes/gyro_core.wgsl) | keep | 0.43 | 0.76 | Bright nucleus anchors the crossing orbits. | — |
| [`gyroid_drift`](../../shaders/scenes/gyroid_drift.wgsl) | polish | 0.10 | 0.30 | Top and bottom are cropped throughout. | Back off the lens and vary pore width gently with eased bass. |
| [`halloween`](../../shaders/scenes/halloween.wgsl) | rework | 0.22 | 1.26 | Cut-paper bats and cloned pumpkins look dated. | Layer ground mist, model pumpkin ribs and drive wing extension from eased mids. |
| [`harbour_lights`](../../shaders/scenes/harbour_lights.wgsl) | keep | 0.61 | 0.19 | Logo holds its own against the reflected light fans. | — |

### Sheet 05 · heartbeat – led_wall

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`heartbeat`](../../shaders/scenes/heartbeat.wgsl) | polish | 0.37 | 0.22 | ECG nearly vanishes between passes. | Keep a dim continuous trace and vary peak width with bass. |
| [`helix`](../../shaders/scenes/helix.wgsl) | remove candidate | 0.08 | 0.25 | Sparse dots and hairline rungs feel like the rejected early helix. | — |
| [`highlands`](../../shaders/scenes/highlands.wgsl) | remove candidate | 0.04 | **6.04** | Beige silhouettes barely change at 6.04 ms, with less definition than dunes. | — |
| [`hot_shop_3d`](../../src/native3d/hot_shop.rs) | keep | 0.62 | 0.21 | Glass pinches cleanly between two bright lobes. | — |
| [`hypno`](../../shaders/scenes/hypno.wgsl) | remove candidate | 0.37 | 0.07 | Flat two-colour spiral has little beyond its rotation. | — |
| [`infinity_room`](../../shaders/scenes/infinity_room.wgsl) | rework | 0.47 | 0.85 | Room dissolves into dim red pinholes. | Limit visible reflection depth, enlarge foreground lights and separate mirrored planes. |
| [`ink`](../../shaders/native3d/ink.wgsl) | remove candidate | 0.52 | 0.12 | Brown blur lacks the legible folds of fluid_3d. | — |
| [`ink_3d`](../../shaders/native3d/ink.wgsl) | polish | 0.36 | 0.59 | Thin disconnected drops and grainy plumes. | Overlap the neck with the plume and filter low-density samples. |
| [`jellyfish_3d`](../../src/native3d/jellyfish.rs) | polish | 0.23 | 0.38 | Subjects drift off both sides leaving a void. | Track the school centroid slowly and strengthen bell compression on kick. |
| [`julia_portal`](../../shaders/scenes/julia_portal.wgsl) | rework | 0.24 | 0.25 | Fractal detail collapses to a peach cutout. | Shade interior orbit distance with contrasting lacquer layers and bass-driven relief. |
| [`kaleido`](../../shaders/native3d/kaleido.wgsl) | polish | 0.37 | 0.24 | Gold and cream merge across most of the disc. | Lower midtone gain and retain dark channels between lobes. |
| [`kaleido_3d`](../../shaders/native3d/kaleido.wgsl) | polish | 0.30 | 0.25 | Repeated glass tiles overwhelm the centre at 20 s. | Use larger glass motifs and dim peripheral chamber copies. |
| [`kifs_cathedral`](../../shaders/scenes/kifs_cathedral.wgsl) | rework | 0.19 | 0.89 | Dense granular walls surround a tiny black hole. | Open the sightline, simplify distant folds and slow the approach. |
| [`kinetic_3d`](../../src/native3d/kinetic.rs) | polish | 0.20 | 0.33 | Side shots flatten the hanging wave into dots. | Keep a slightly elevated angle and let narrow reflections describe the suspension wires. |
| [`koi_current`](../../shaders/scenes/koi_current.wgsl) | keep | 0.64 | 0.19 | Fin silhouettes carry the chase even at phone size. | — |
| [`laser_cavern`](../../shaders/scenes/laser_cavern.wgsl) | rework | -0.01 | 0.98 | Brown rock competes with barely visible beams. | Cue pose and colour with `rx_formation(4.0, 4.0)`, widen the fan on eased kick and darken stone. |
| [`laser_fan`](../../shaders/scenes/laser_fan.wgsl) | polish | 0.20 | 0.65 | Right projector hugs the edge and smoke looks solid. | Inset the source, ease the bundle spread and flare, and break up haze with fine drifting density. |
| [`laser_show`](../../shaders/scenes/laser_show.wgsl) | polish | 0.08 | 0.53 | Excellent hazy cores, but bundle spread reads raw hits. | Keep the smoke. Ease the bundle angle with `rx_kick()` and cue from `rx_beat()` over 16 beats. |
| [`laser_tunnel_3d`](../../src/native3d/laser_tunnel.rs) | keep | 0.35 | 0.30 | Clean head-on silhouette and recognisable lit smoke. | — |
| [`lasers_3d`](../../shaders/native3d/lasers.wgsl) | polish | 0.27 | 0.69 | Dense crossings and a near sheet overwhelm the stage at 20 s. | Strengthen edge and lens fades and soften secondary fans during the main sweep. |
| [`lattice`](../../shaders/scenes/lattice.wgsl) | rework | 0.10 | 0.60 | Competing vanishing lines and very high motion risk strobing. | Cap travel to two cells per beat, fade fine repeats and widen spectral light strips. |
| [`lava_3d`](../../shaders/native3d/lava.wgsl) | polish | 0.38 | 0.30 | Visible contour bands inside the blue glass. | Smooth the transmission falloff and dither the final gradient. |
| [`led_chase`](../../shaders/scenes/led_chase.wgsl) | rework | 0.29 | 0.08 | Empty centre leaves a frame of disconnected wedges. | Draw recessed light channels, round the corners and vary inward spill length with bass. |
| [`led_wall`](../../shaders/scenes/led_wall.wgsl) | rework | 0.57 | 0.07 | Bars hang from the top and leave most of the wall unlit. | Measure rows upward from the bottom, use spec_eased and replace raw kick with an eased travelling crest. |

### Sheet 06 · levels – neon_portals

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`levels`](../../shaders/scenes/levels.wgsl) | rework | 0.32 | 0.07 | Three pale bars resemble a settings widget. | Recess the meters in brushed metal with peak holds, reflected LEDs and darker unlit segments. |
| [`leviathan_3d`](../../src/native3d/leviathan.rs) | keep | 0.55 | 0.24 | Strong stroke silhouette and trailing spots. | — |
| [`light_cage`](../../shaders/scenes/light_cage.wgsl) | polish | 0.25 | 0.23 | Sharp black spokes flatten the cage. | Reveal bevels with reflected strips and vary illuminated depth with bass. |
| [`light_forest_3d`](../../src/native3d/light_forest.rs) | rework | 0.17 | 0.53 | Thin cropped sticks lack a readable ground plane. | Raise the view, fade near poles and grow lit lengths from the spectrum. |
| [`light_trails`](../../shaders/scenes/light_trails.wgsl) | remove candidate | 0.20 | 0.47 | Nearly parallel soft dashes on grey lack a focal point. | — |
| [`lightning`](../../shaders/scenes/lightning.wgsl) | rework | -0.06 | 0.25 | Polygonal bolts alternate with empty brown cloud. | Add fine branching, persistent sky depth and eased kick-driven fork extension. |
| [`lightstorm_3d`](../../src/native3d/lightstorm.rs) | polish | 0.46 | 0.50 | Overlapping gold beams swamp the right edge at 31 s. | Fade near shafts earlier and cap combined scatter along shared paths. |
| [`lissajous`](../../shaders/scenes/lissajous.wgsl) | rework | 0.14 | 0.64 | Ribbon collapses edge-on and shows abrupt joins. | Limit foreshortening, close the phase seam and widen loops on kick. |
| [`logo_trip`](../../shaders/scenes/logo_trip.wgsl) | polish | 0.23 | 0.18 | Distortion nearly erases the logo at 9 s. | Keep an undistorted centre and confine audio displacement to a surrounding print. |
| [`marble_3d`](../../src/native3d/marble.rs) | keep | 0.52 | 0.33 | Strong liquid contours read through the palette changes. | — |
| [`megastructure`](../../shaders/scenes/megastructure.wgsl) | polish | 0.09 | 0.80 | Golden fog obscures the same bridge line in all views. | Reduce centre scatter and vary window chase length with eased bands. |
| [`metaballs`](../../shaders/scenes/metaballs.wgsl) | remove candidate | 0.57 | 0.11 | Tiny pastel blob on brown is eclipsed by surface_tension. | — |
| [`meteors_3d`](../../src/native3d/meteors.rs) | keep | 0.70 | 0.28 | Lake reflection frames the sparse kick trails beautifully. | — |
| [`mirror_cubes_3d`](../../src/native3d/mirror_cubes.rs) | rework | 0.08 | 0.77 | Cropped grey checker cube recalls the disliked disco ball. | Reframe the entire array and animate coloured reflection paths across tile banks on bass. |
| [`mirrors_3d`](../../src/native3d/mirrors.rs) | keep | 0.46 | 0.45 | Small patches of lit mirrors clearly redirect the shafts. | — |
| [`moire`](../../shaders/scenes/moire.wgsl) | polish | 0.50 | 0.08 | Fine checks risk shimmer on a stream. | Filter the interference fringes by pixel footprint and darken the centre glare. |
| [`morph_sculpture`](../../shaders/scenes/morph_sculpture.wgsl) | polish | 0.37 | 0.37 | Black faces disappear during the middle morph. | Add a broad secondary studio reflection on the shadow side. |
| [`moving_heads_3d`](../../src/native3d/moving_heads.rs) | polish | 0.02 | 0.92 | Formation changes read well but the 9 s convergence washes out. | Limit concentrated shaft gain and widen opposing head angles on eased kick. |
| [`murmuration_3d`](../../src/native3d/murmuration.rs) | polish | 0.40 | 0.35 | Flock resembles loose red beads. | Stretch sprites along velocity and grade far layers for coherent banking. |
| [`nebula`](../../shaders/scenes/nebula.wgsl) | keep | 0.40 | 0.29 | Rich shadow channels make a useful background. | — |
| [`neon_alley`](../../shaders/scenes/neon_alley.wgsl) | polish | 0.04 | 0.97 | Empty brickwork dominates the few dim signs. | Group signs at mid-distance and vary reflected streak lengths on bass. |
| [`neon_coaster`](../../shaders/scenes/neon_coaster.wgsl) | rework | 0.14 | **2.11** | Confetti windows fight the track at 2.11 ms. | Cull distant blocks, prefilter facade lights and keep a clear rail corridor. |
| [`neon_hall_3d`](../../src/native3d/neon_hall.rs) | keep | 0.19 | 1.06 | Practical reflections give a convincing sense of travel. | — |
| [`neon_portals`](../../shaders/scenes/neon_portals.wgsl) | rework | 0.03 | 0.49 | Diagonal boundary cuts the hoops and motion is extreme. | Feather the floor mix at its 40-unit cutoff, halve the roll and slow clock travel. |

### Sheet 07 · neon_shapes_3d – particle_tornado

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`neon_shapes_3d`](../../src/native3d/neon_shapes.rs) | polish | 0.27 | 0.47 | Black gaps make square tubes look broken. | Leave a low glass reflection on the unlit lengths and soften the wall joint. |
| [`neon_wall_3d`](../../src/native3d/neon_wall.rs) | polish | 0.42 | 0.43 | Fine letters nearly hit the sides. | Increase tube thickness and reserve safe margins at maximum yaw. |
| [`night_press`](../../shaders/scenes/night_press.wgsl) | keep | 0.58 | 0.19 | Foil title remains sharp between moving margins. | — |
| [`now_playing`](../../shaders/scenes/now_playing.wgsl) | polish | 0.26 | 0.29 | Brown particle field crowds the glowing type. | Feather a clear zone around the text and reduce glyph bloom. |
| [`ocean`](../../shaders/native3d/ocean.wgsl) | polish | -0.06 | 1.11 | Sunset glints break into hard noisy patches. | Filter distant normals and vary near swell steepness with eased lows. |
| [`ocean_3d`](../../shaders/native3d/ocean.wgsl) | polish | 0.51 | 0.23 | Sea and sky share a muddy brown midtone. | Cool the water shadows and preserve the moon path between light shafts. |
| [`orbit_night`](../../shaders/scenes/orbit_night.wgsl) | polish | 0.43 | 0.24 | Strong correlation but barely more than a hairline moves. | Spread a bass-driven auroral curtain along the fixed limb. |
| [`orbiters`](../../shaders/scenes/orbiters.wgsl) | rework | 0.58 | 0.24 | Dotted trails fragment at the frame edges. | Fit the orbits and taper continuous tails with spectral length. |
| [`particle_cube`](../../shaders/scenes/particle_cube.wgsl) | polish | 0.42 | 0.22 | Wire crossings lose depth at mid twist. | Dim receding ribs and keep a minimum projected cell gap. |
| [`particle_dandelion`](../../shaders/scenes/particle_dandelion.wgsl) | keep | 0.32 | 0.21 | Windblown seeds make the silhouette distinctive. | — |
| [`particle_dna`](../../shaders/scenes/particle_dna.wgsl) | keep | 0.46 | 0.22 | Linked hot strands form a readable moving waveform. | — |
| [`particle_flow`](../../shaders/scenes/particle_flow.wgsl) | polish | 0.07 | 0.23 | Fine hair fills every pixel with little rhythmic accent. | Replace the uniform surge with a broad transverse kick gust and fade faint strands. |
| [`particle_fountain`](../../shaders/scenes/particle_fountain.wgsl) | polish | -0.24 | 0.27 | Strong spray shape peaks away from the measured hit. | Check flight lag and add an immediate eased kick flare in nozzle angle. |
| [`particle_iso`](../../shaders/scenes/particle_iso.wgsl) | rework | -0.04 | 0.24 | Small fuzzy block hardly changes height. | Frame closer, sharpen cap edges and drive the centre directly from eased kick before clamping. Use `rx_beat()` for turns. |
| [`particle_knot`](../../shaders/scenes/particle_knot.wgsl) | polish | 0.26 | 0.29 | Fuzzy crossings obscure the knot. | Thin the diffuse layer and attenuate rear crossings. |
| [`particle_morph`](../../shaders/scenes/particle_morph.wgsl) | polish | 0.23 | 0.28 | Solid geometry, but pose timing still depends on `u.bar_phase`. | Keep the shapes and use `rx_beat()` for the morph and release to survive tracker corrections. |
| [`particle_nebula`](../../shaders/scenes/particle_nebula.wgsl) | polish | 0.44 | 0.32 | Orange fuzz crowds the frame. | Pull the cloud in and carve darker channels between arm currents. |
| [`particle_orbits`](../../shaders/scenes/particle_orbits.wgsl) | rework | 0.30 | 0.30 | Thick overlapping bands become a ball of lint. | Narrow the orbit tubes and separate near and far colour values. |
| [`particle_polygons`](../../shaders/scenes/particle_polygons.wgsl) | keep | 0.35 | 0.28 | Nested planes have a distinct folded silhouette. | — |
| [`particle_rose`](../../shaders/scenes/particle_rose.wgsl) | keep | 0.42 | 0.29 | Light filaments trace individual petal edges. | — |
| [`particle_sea`](../../shaders/scenes/particle_sea.wgsl) | polish | 0.19 | 0.25 | Grainy foreground overwhelms the rolling ridges. | Lower near density by fading and push a broad bass swell across the surface. |
| [`particle_smoke_rings`](../../shaders/scenes/particle_smoke_rings.wgsl) | rework | 0.33 | 0.27 | Uniform floating hoops feel solid. | Let old rims fray into trailing wisps and vary expansion with bass. |
| [`particle_sphere`](../../shaders/scenes/particle_sphere.wgsl) | polish | 0.49 | 0.29 | Orange fibres flatten into a fuzzy disc. | Light the leading wave tangentially and thin the centre. |
| [`particle_tornado`](../../shaders/scenes/particle_tornado.wgsl) | keep | 0.37 | 0.33 | Simple taper gives the rotating bands a clear outline. | — |

### Sheet 08 · pearl_diver_3d – robot_club_3d

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`pearl_diver_3d`](../../src/native3d/pearl_diver.rs) | keep | 0.51 | 0.27 | Pearl holds the foreground through the shell opening. | — |
| [`pendulum_3d`](../../src/native3d/pendulum.rs) | polish | 0.54 | 0.34 | Tight overlaps bleach the front swing. | Attenuate older trail sections and keep the lead bob distinct. |
| [`pillars_3d`](../../src/native3d/pillars.rs) | polish | 0.64 | 0.32 | Fine shafts merge in the far rows. | Filter distant tips and bias the view a little higher at the low point. |
| [`pin_atlas_3d`](../../src/native3d/pin_atlas.rs) | keep | 0.68 | 0.34 | Relief crest reads cleanly across the whole tray. | — |
| [`pinwheel`](../../shaders/scenes/pinwheel.wgsl) | polish | 0.53 | 0.07 | Soft blades flatten at overlaps. | Shade over-under crossings and pull back the central white spot. |
| [`pixel_fall`](../../shaders/scenes/pixel_fall.wgsl) | rework | -0.01 | 0.07 | Block rain looks random and disconnected from the beat. | Group columns by band and let kick stretch their trailing reflections. |
| [`pixelbars_3d`](../../src/native3d/pixelbars.rs) | keep | 0.27 | 0.30 | Individual lit lengths remain readable against the mirror. | — |
| [`plasma`](../../shaders/scenes/plasma.wgsl) | remove candidate | 0.08 | 0.09 | Soft magenta screensaver with little visible musical structure. | — |
| [`polar_bloom`](../../shaders/scenes/polar_bloom.wgsl) | polish | 0.67 | 0.08 | Reactive lobes blur into a tiny sun. | Increase disc size and sharpen the illuminated rim against darker faces. |
| [`portal_zoom`](../../shaders/scenes/portal_zoom.wgsl) | rework | 0.15 | 0.10 | Busy orange web competes with the gate. | Fade subpixel branches, slow zoom and vary the lit border depth with bass. |
| [`pressure_lock`](../../shaders/scenes/pressure_lock.wgsl) | keep | 0.67 | 0.20 | Machined iris makes the beat obvious at phone size. | — |
| [`prism_3d`](../../src/native3d/prism.rs) | polish | 0.62 | 0.36 | Bright cage breaks into dashes at 31 s. | Widen projected cores slightly in the distant formation and soften rear strands. |
| [`prism_field`](../../shaders/scenes/prism_field.wgsl) | rework | 0.36 | 0.36 | Near yellow slabs fill the lower frame. | Raise and level the view, limit crest height near the eye and shade prism sides separately. |
| [`pulse_grid`](../../shaders/scenes/pulse_grid.wgsl) | rework | 0.20 | 0.09 | Grid response is trapped at the bottom beneath a brown band. | Increase eased spectral range above the fixed base and remove overhead haze. |
| [`radar_3d`](../../src/native3d/radar.rs) | keep | 0.43 | 0.31 | Sweep, returns and perimeter bars are separately readable. | — |
| [`rain_window`](../../shaders/scenes/rain_window.wgsl) | rework | 0.65 | 0.97 | Dark overlapping discs mask the raindrops despite high correlation. | Use fewer prominent background highlights and refract them sharply through travelling drops. |
| [`rave_hall`](../../shaders/scenes/rave_hall.wgsl) | rework | 0.23 | 0.30 | Beige fog and close candy-striped columns erase depth. | Clear a central aisle, darken air and carry the stripe light onto a wet floor. |
| [`reed_engine_3d`](../../src/native3d/reed_engine.rs) | keep | 0.60 | 0.27 | Brass tips remain distinct through the bend. | — |
| [`ribbons`](../../shaders/scenes/ribbons.wgsl) | remove candidate | 0.58 | 0.10 | Four soft lines reprise the disliked wave_lines look. | — |
| [`ring_runner`](../../shaders/scenes/ring_runner.wgsl) | remove candidate | 0.07 | 0.61 | Large flat targets dominate the lens with high motion and weak musical shape. | — |
| [`rings`](../../shaders/scenes/rings.wgsl) | rework | 0.56 | 0.08 | Flat grooves read like a target graphic. | Give ridges brushed relief and carry kick displacement outward with a moving reflection. |
| [`ripple`](../../shaders/scenes/ripple.wgsl) | remove candidate | 0.37 | 0.17 | Blurred overlapping hoops offer less than the pool in crown_tide_3d. | — |
| [`robot_band_3d`](../../src/native3d/robot_band.rs) | polish | 0.30 | 0.26 | Fine orange wall and floor compete with performers. | Lower wall density behind heads and soften floor reflections under the band. |
| [`robot_club_3d`](../../src/native3d/djbot.rs) | polish | 0.19 | 0.49 | Wide amber haze band separates the DJ from the crowd. | Feather the fog in `robot.wgsl` and increase staggered shoulder travel on strong beats. |

### Sheet 09 · robot_rave_3d – surface_tension

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`robot_rave_3d`](../../src/native3d/robot_rave.rs) | keep | 0.42 | 0.30 | Distinct poses make the cypher readable. | — |
| [`rooftop_city`](../../shaders/scenes/rooftop_city.wgsl) | polish | 0.40 | 0.93 | Tiny windows turn the skyline into static. | Prefilter far windows into grouped office floors and keep the searchlights distinct. |
| [`salt_flats`](../../shaders/scenes/salt_flats.wgsl) | keep | 0.43 | 0.25 | The reflection doubles a small but clear spectrum. | — |
| [`scope`](../../shaders/scenes/scope.wgsl) | remove candidate | 0.57 | 0.10 | Green oscilloscope grid repeats the disliked scope idea despite good response. | — |
| [`shockwaves`](../../shaders/scenes/shockwaves.wgsl) | rework | 0.37 | 0.10 | Small translucent circles barely disturb the empty field. | Refract one broad patterned membrane with expanding bass fronts. |
| [`silk_flow`](../../shaders/scenes/silk_flow.wgsl) | polish | 0.09 | 0.33 | Busy multicolour folds pool into brown shadows. | Limit competing hues and send a single broad kick crease across the cloth. |
| [`silk_screen`](../../shaders/scenes/silk_screen.wgsl) | keep | 0.61 | 0.26 | Clear offset ink shapes and fine registration detail. | — |
| [`sleeve_notes`](../../shaders/scenes/sleeve_notes.wgsl) | keep | 0.57 | 0.23 | Excellent balance of stationary branding and moving vinyl. | — |
| [`sonic_loom`](../../shaders/scenes/sonic_loom.wgsl) | keep | 0.66 | 0.19 | Woven highlights make the travelling ridge tangible. | — |
| [`sparks`](../../shaders/scenes/sparks.wgsl) | remove candidate | 0.53 | 1.24 | Tiny bursts leave almost a black screen at 20 s. | — |
| [`spectrogram`](../../shaders/scenes/spectrogram.wgsl) | polish | 0.26 | 0.07 | Left-heavy glow smears the history. | Normalise eased bands, tighten cell edges and extend readable decay to the right. |
| [`spectrum_3d`](../../src/native3d/spectrum.rs) | keep | 0.26 | 0.39 | The spectrum itself carries the composition. | — |
| [`spectrum_rings`](../../shaders/scenes/spectrum_rings.wgsl) | rework | 0.07 | 0.07 | Small cloudy ring loses the envelope. | Open the middle, separate frequency ridges and grow a defined outer crest on kick. |
| [`spiral_galaxy`](../../shaders/scenes/spiral_galaxy.wgsl) | rework | 0.59 | 0.08 | Evenly blurred spiral arms read as a spinner. | Tilt the disc, carve irregular dust lanes and vary arm thickness with bass. |
| [`stage_rig`](../../shaders/scenes/stage_rig.wgsl) | polish | 0.42 | 1.08 | Audience dots rival a distant main screen. | Move the framing toward the stage and dim far crowd rims. |
| [`stardrive`](../../shaders/scenes/stardrive.wgsl) | rework | 0.23 | 0.10 | Dim dotted spokes barely change between frames. | Vary trail depth with bass, soften central crowding and introduce slow steering. |
| [`storm_front`](../../shaders/scenes/storm_front.wgsl) | polish | 0.02 | 1.13 | Cloud edges look grainy and the horizon is muddy. | Filter distant vapour and use eased lows to spread wind streaks over water. |
| [`stripes_flow`](../../shaders/scenes/stripes_flow.wgsl) | polish | 0.41 | 0.08 | Bold print risks crawling at very high motion. | Slow phase travel and antialias the narrowest stripes by screen footprint. |
| [`strobe_bars`](../../shaders/scenes/strobe_bars.wgsl) | keep | 0.45 | 0.07 | Tall edged strips show individual peaks well. | — |
| [`subway_rush`](../../shaders/scenes/subway_rush.wgsl) | rework | 0.16 | 0.28 | Little more than rails survive the dark tunnel. | Light sleepers from passing fixtures and vary lit cable length with eased mids. |
| [`sun_rays`](../../shaders/scenes/sun_rays.wgsl) | remove candidate | 0.56 | 0.18 | Overexposed disc with stubby petals loses to eclipse_3d. | — |
| [`sunburst`](../../shaders/scenes/sunburst.wgsl) | remove candidate | 0.20 | 0.11 | Flat pink radial wedges look like a transition card. | — |
| [`sunset_waves`](../../shaders/scenes/sunset_waves.wgsl) | rework | 0.34 | 0.09 | Flat brown strips under a retro sun. | Add grazing wave light, atmospheric separation and bass-driven crest curl. |
| [`surface_tension`](../../shaders/scenes/surface_tension.wgsl) | keep | 0.57 | 0.22 | Distinct wet silhouette and lively contact between pools. | — |

### Sheet 10 · switchyard_3d – velvet_bloom

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`switchyard_3d`](../../src/native3d/switchyard.rs) | keep | 0.52 | 0.27 | Moving light trains keep their routes through crossings. | — |
| [`synthwave`](../../shaders/native3d/synthwave.wgsl) | remove candidate | 0.08 | 0.08 | Flat beige grid and tiny sawtooth skyline lose to synthwave_3d. | — |
| [`synthwave_3d`](../../src/native3d/synthwave.rs) | keep | 0.24 | 0.22 | Large sun and banking road make the retro reference intentional. | — |
| [`tentacle_bloom`](../../shaders/scenes/tentacle_bloom.wgsl) | polish | 0.59 | 0.76 | Thin violet branches disappear near their tips. | Give the strands a tapered reflective body around the travelling pulse. |
| [`tesseract_3d`](../../src/native3d/tesseract.rs) | keep | 0.69 | 0.33 | Inner cage remains readable through large changes in perspective. | — |
| [`tidal_cathedral_3d`](../../src/native3d/tidal_cathedral.rs) | keep | 0.52 | 0.23 | Receding arches and luminous membranes separate well. | — |
| [`tide_lines`](../../shaders/scenes/tide_lines.wgsl) | remove candidate | 0.52 | 0.14 | Blurry stacked sine waves recall the removed wave_lines. | — |
| [`torus_dance`](../../shaders/scenes/torus_dance.wgsl) | rework | 0.47 | 0.14 | Small generic torus collapses into a capsule. | Limit edge-on rotation and distribute spectrum-driven ridges round a larger sculpted band. |
| [`tunnel`](../../shaders/native3d/tunnel.wgsl) | rework | -0.12 | 0.13 | Near rings blow out into a full-frame wash. | Fade the closest rings, cap bloom and vary emissive strip length with bass. |
| [`tunnel_3d`](../../shaders/native3d/tunnel.wgsl) | polish | 0.19 | 0.20 | Dense orange fog erases depth in the bore. | Reduce central emission and vary panel chase length with eased mids. |
| [`type_field`](../../shaders/scenes/type_field.wgsl) | rework | 0.05 | 0.18 | Cropped repeated titles compete for attention. | Hold one fitted title on a stable baseline and let bass spread the receding copies. |
| [`velvet_bloom`](../../shaders/scenes/velvet_bloom.wgsl) | keep | 0.60 | 0.25 | Soft rim detail separates seven tiers at small size. | — |

### Sheet 12 · void – xmas_snowflakes

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`void`](../../shaders/scenes/void.wgsl) | keep | 0.00 | 0.07 | Intentional black between timeline cues. | — |
| [`voronoi_pulse`](../../shaders/scenes/voronoi_pulse.wgsl) | polish | 0.55 | 0.16 | Uniform flat cells have little hierarchy. | Widen selected seams on bass and give neighbouring faces different grazing reflections. |
| [`vortex`](../../shaders/scenes/vortex.wgsl) | keep | 0.64 | 0.07 | Soft sculpted spiral has more depth than hypno. | — |
| [`vu`](../../shaders/scenes/vu.wgsl) | rework | 0.28 | 0.07 | Meters fill from above and the peaks hang below. | Invert fill and hold together, hide feedback texels and replace the edge flash with eased meter travel. |
| [`warehouse_haze`](../../shaders/scenes/warehouse_haze.wgsl) | rework | 0.29 | 1.01 | A distant stage disappears in brown murk. | Move closer within a safe aisle, clear foreground fog and localise scatter to moving shafts. |
| [`warp_grid`](../../shaders/scenes/warp_grid.wgsl) | rework | 0.29 | 0.11 | Bright horizon washes out the tiny skyline. | Reduce horizon bloom and give spectrum bars more vertical travel above fixed grid. |
| [`water_ballet`](../../shaders/scenes/water_ballet.wgsl) | keep | 0.61 | 0.23 | Clear arch choreography and convincing reflected light. | — |
| [`waveform`](../../shaders/scenes/waveform.wgsl) | rework | 0.60 | 0.11 | Layered pink traces and crosshair bury the signal. | Keep one sharp `wave_eased` trace with a restrained echo and dim the graticule. |
| [`waveshaper`](../../shaders/scenes/waveshaper.wgsl) | polish | 0.51 | 0.12 | Strong envelope loses detail in horizontal smears. | Shorten the history tail and sharpen the leading ridge. |
| [`weather_map`](../../shaders/scenes/weather_map.wgsl) | keep | 0.55 | 0.32 | Cloud shadows and negative space make the eye pop. | — |
| [`winter_3d`](../../src/native3d/winter.rs) | polish | 0.43 | 0.28 | Fine snow and bright bulbs compete with the village. | Attenuate distant flakes and reduce glow over rooflines. |
| [`wire_terrain`](../../shaders/scenes/wire_terrain.wgsl) | remove candidate | 0.14 | **1.82** | Coarse near wires and purple fog lose to synthwave_3d at 1.82 ms. | — |
| [`xmas_icons`](../../shaders/scenes/xmas_icons.wgsl) | polish | 0.18 | 0.59 | Ghosted star and busy snow obscure transitions. | Shorten shape trails, clear the silhouette and vary bell swing with bass. |
| [`xmas_snowflakes`](../../shaders/scenes/xmas_snowflakes.wgsl) | polish | 0.45 | 0.50 | Symmetric icons float on dense noise. | Thin snow by depth and give the foreground crystal a refractive bevel. |

## Camera

The seven inclusive times include preparing a stand-in clip. The remaining wall time, including upload, is **0.46–0.71 ms**. All seven fit the rendering target on that measure. These are still important end-to-end costs. Check lag with a live backlit subject before inferring live frame rate.

Flame and Particles use a person mask. Wake Print has additional repair in `src/segment.rs`. Share that repair behind its own switch in `src/main.rs` and `src/snap.rs`. Keep `src/camera.rs`’s Wake-only shortcut for skipping mip levels separate, as the others need the blurred mask or flow. For Outline the abrupt boundary lines up with `palette(fract(...))` across screen y. Try a smooth return through the palette before touching capture.

The two extra columns split input preparation from the remaining time in ms.

| Scene ↗ | Verdict | Kick r | ms | Prep | Rest | Reason | Proposed change |
|---|---|---:|---:|---:|---:|---|---|
| [`camera_flame`](../../shaders/scenes/camera_flame.wgsl) | rework | 0.10 | **32.53** | 31.82 | 0.71 | The figure breaks into a head and burning legs. | Share the connected shirt repair from `src/segment.rs` and extend tongues from the repaired contour. |
| [`camera_kaleido`](../../shaders/scenes/camera_kaleido.wgsl) | polish | 0.28 | **2.65** | 2.00 | 0.65 | A pale central disc dominates a dim rosette. | Move the sampling centre off the hot spot and open the inner fold on bass. |
| [`camera_outline`](../../shaders/scenes/camera_outline.wgsl) | rework | 0.19 | **2.67** | 2.01 | 0.66 | Hard horizontal colour splits and clipped rays obscure the DJ. | Replace the vertical `fract` hue wrap with a smooth return, cap feedback and ease line width. |
| [`camera_particles`](../../shaders/scenes/camera_particles.wgsl) | rework | -0.07 | **26.86** | 26.17 | 0.69 | White torso blobs lose the dancer and barely follow the beat. | Share the repaired matte, cap overlapping particle energy and push edge particles outward on kicks. |
| [`camera_roto`](../../shaders/scenes/camera_roto.wgsl) | keep | 0.36 | **2.43** | 1.87 | 0.56 | Comic contours separate the performer from the club. | — |
| [`camera_slitscan`](../../shaders/scenes/camera_slitscan.wgsl) | polish | 0.10 | **2.42** | 1.96 | 0.46 | Broad smears barely change width with the track. | Keep the performer intact and vary the trailing slice span with eased mids and kick. |
| [`camera_wake`](../../shaders/scenes/camera_wake.wgsl) | keep | 0.38 | **24.89** | 24.37 | 0.52 | Six clean copies keep the live face distinct. | — |

## Video packs

**39 installed clips across seven packs.** I would lead with `video_club_decks`, `video_club_lights`, `video_dance_solo`, `video_fluid_marble` and `video_fluid_inkdrop`. All supplied clips have a visible subject. The only removal recommendation here is the weaker ferrofluid clip.

The **6.68–9.46 ms** readings include two JPEG decodes and uploads per snap step in `src/snap.rs`. Measure decode, upload and the effect separately before cutting visual quality. Check reuse of adjacent decoded frames against live `src/video.rs`. The snap clip clock uses a synthetic 126 BPM reference for beat-locked playback. A low footage correlation alone cannot establish a live sync fault. Check doubled limbs against the original frames as well as the interpolated pair.

For footage, keep framing intact and respond through the extent of glints or reflected light. Avoid zoom punches, white crowd washes and distortion. Pack IDs below link to `packs/<pack>/scenes/<id>.wgsl`. For a trim, replacement or bad source frame, edit the corresponding source and repack `videos/<id without video_>.tvid` with `tools/video_pack.py`. The installed Studio shader is only present under `%APPDATA%/Trippin/packs/studio/scenes/video_neon_hall.wgsl` in this review.

### club-nights · 4 · sheets 10, 11

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_club_lasers`](../../packs/club-nights/scenes/video_club_lasers.wgsl) | polish | 0.23 | **7.12** | White haze merges raised arms and fan. | Lower diffuse lift around the projector and favour darker crowd sections in the loop. |
| [`video_club_lights`](../../packs/club-nights/scenes/video_club_lights.wgsl) | keep | 0.45 | **7.10** | Lit smoke gives the blue and amber rig scale. | — |
| [`video_fpv_club`](../../packs/club-nights/scenes/video_fpv_club.wgsl) | polish | 0.02 | **7.09** | Haze obscures the DJ and the phones dominate. | Lower the diffuse lift and favour the clearer approach to the booth. |
| [`video_fpv_warehouse`](../../packs/club-nights/scenes/video_fpv_warehouse.wgsl) | polish | 0.19 | **7.76** | White smoke swallows the stage. | Protect highlights and retain the red rake across the upper haze. |

### club-nights-2 · 4 · sheet 10

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_club_decks`](../../packs/club-nights-2/scenes/video_club_decks.wgsl) | keep | 0.46 | **8.47** | Hands and jog wheel immediately establish the DJ context. | — |
| [`video_club_lasertunnel`](../../packs/club-nights-2/scenes/video_club_lasertunnel.wgsl) | polish | 0.11 | **7.44** | Green source clips over a wash of identical raised arms. | Trim to the clearest fan sweeps and reduce centre glare. |
| [`video_club_ledwall`](../../packs/club-nights-2/scenes/video_club_ledwall.wgsl) | keep | 0.32 | **7.45** | Strong screen image behind a legible performer. | — |
| [`video_club_speaker`](../../packs/club-nights-2/scenes/video_club_speaker.wgsl) | keep | 0.27 | **7.77** | Droplets make the cone close-up tactile. | — |

### dance-floor · 9 · sheets 10, 11

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_club_drummer`](../../packs/dance-floor/scenes/video_club_drummer.wgsl) | keep | 0.32 | **7.68** | Clear stick gestures and copper reflections. | — |
| [`video_club_mixer`](../../packs/dance-floor/scenes/video_club_mixer.wgsl) | polish | 0.44 | **7.30** | Twin needle meters suggest a studio console. | Use a verified DJ channel strip clip and key glints to its meters. |
| [`video_club_movingheads`](../../packs/dance-floor/scenes/video_club_movingheads.wgsl) | keep | 0.34 | **8.22** | Floor pools show exactly where the lights point. | — |
| [`video_club_vinyl`](../../packs/dance-floor/scenes/video_club_vinyl.wgsl) | keep | 0.49 | **7.17** | Gold reflections sweep cleanly over real grooves. | — |
| [`video_dance_bboy`](../../packs/dance-floor/scenes/video_dance_bboy.wgsl) | keep | 0.04 | **7.61** | The grounded freeze reads against side-lit smoke. | — |
| [`video_dance_feet`](../../packs/dance-floor/scenes/video_dance_feet.wgsl) | polish | 0.18 | **7.93** | Ghosted shoes blur the landing at 31 s. | Check source and loop blend for a doubled step. Place the splice away from contact. |
| [`video_dance_poi`](../../packs/dance-floor/scenes/video_dance_poi.wgsl) | keep | 0.17 | **6.73** | The luminous arcs follow a clearly visible performer. | — |
| [`video_dance_popper`](../../packs/dance-floor/scenes/video_dance_popper.wgsl) | polish | 0.25 | **7.19** | Doubled forearm at 9 s distracts from the pose. | Inspect the source frame by frame and use a cleaner take or splice at rest. |
| [`video_dance_solo`](../../packs/dance-floor/scenes/video_dance_solo.wgsl) | keep | 0.42 | **7.25** | Strongest solo silhouette against the backlight. | — |

### liquid · 3 · sheets 11, 12

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_ink_water`](../../packs/liquid/scenes/video_ink_water.wgsl) | polish | 0.04 | **7.69** | Pastel clouds merge and barely change shape. | Use the earlier separated plumes and feather a travelling edge glint with mids. |
| [`video_liquid_chrome`](../../packs/liquid/scenes/video_liquid_chrome.wgsl) | polish | -0.02 | **8.68** | Gorgeous but nearly fixed impact point. | Carry a restrained bass-driven glint outward along existing ripples. |
| [`video_smoke_colour`](../../packs/liquid/scenes/video_smoke_colour.wgsl) | keep | 0.29 | **7.43** | Detailed interlocking curls retain a clear silhouette. | — |

### liquid-2 · 9 · sheet 11

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_fluid_ferro`](../../packs/liquid-2/scenes/video_fluid_ferro.wgsl) | remove candidate | 0.05 | **6.68** | Low black mound barely changes and duplicates the better-defined ferropulse. | — |
| [`video_fluid_ferropulse`](../../packs/liquid-2/scenes/video_fluid_ferropulse.wgsl) | polish | 0.12 | **6.99** | Clear spikes but near-identical poses. | Use a wider rise-and-collapse section and move rim glints with eased bass. |
| [`video_fluid_gold`](../../packs/liquid-2/scenes/video_fluid_gold.wgsl) | polish | 0.07 | **7.25** | Rich fold sits in almost the same pose. | Move the narrow highlight along the fold with eased mids. |
| [`video_fluid_inkdrop`](../../packs/liquid-2/scenes/video_fluid_inkdrop.wgsl) | keep | 0.29 | **7.60** | Separate cyan and pink plumes keep fine curling detail. | — |
| [`video_fluid_jelly`](../../packs/liquid-2/scenes/video_fluid_jelly.wgsl) | keep | 0.18 | **7.32** | Restrained drift suits a breakdown and the bell is clear. | — |
| [`video_fluid_marble`](../../packs/liquid-2/scenes/video_fluid_marble.wgsl) | keep | 0.47 | **8.56** | The curl gives a busy liquid surface one focal point. | — |
| [`video_fluid_oilwater`](../../packs/liquid-2/scenes/video_fluid_oilwater.wgsl) | polish | 0.08 | **7.46** | Excellent optics with little apparent beat response. | Let eased bass widen glints along existing drop rims. |
| [`video_fluid_powder`](../../packs/liquid-2/scenes/video_fluid_powder.wgsl) | polish | 0.36 | **8.34** | Powder fills the frame without a clear impact point. | Use a cut that includes the approach and first collision. |
| [`video_fluid_speakerpaint`](../../packs/liquid-2/scenes/video_fluid_speakerpaint.wgsl) | keep | 0.27 | **7.69** | Distinct coloured jets above a real cone. | — |

### night-city · 9 · sheets 10, 11, 12

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| [`video_aerial_city`](../../packs/night-city/scenes/video_aerial_city.wgsl) | polish | 0.09 | **8.28** | Great composition but almost identical light patterns. | Lengthen glints only along the bright traffic corridor with eased mids. |
| [`video_city_drive`](../../packs/night-city/scenes/video_city_drive.wgsl) | polish | 0.06 | **7.78** | Headlights flatten into white patches. | Compress the brightest lamps and let bass extend their wet-road reflections. |
| [`video_fpv_bridge`](../../packs/night-city/scenes/video_fpv_bridge.wgsl) | polish | -0.03 | **8.39** | Clean view, little change apart from bridge position. | Vary vertical streak length in the water with eased bass. |
| [`video_fpv_city`](../../packs/night-city/scenes/video_fpv_city.wgsl) | keep | 0.04 | **8.25** | Wet street and lit signs give a strong travel axis. | — |
| [`video_fpv_dive`](../../packs/night-city/scenes/video_fpv_dive.wgsl) | polish | -0.17 | **8.29** | Near window edges compete with the dive. | Trim the closest pass and soften peripheral highlights. |
| [`video_fpv_rooftops`](../../packs/night-city/scenes/video_fpv_rooftops.wgsl) | keep | -0.01 | **7.88** | Landmark anchors the view as the foreground moves. | — |
| [`video_highway_trails`](../../packs/night-city/scenes/video_highway_trails.wgsl) | keep | 0.31 | **8.31** | Opposing light trails keep a strong vanishing point. | — |
| [`video_neon_alley`](../../packs/night-city/scenes/video_neon_alley.wgsl) | polish | -0.02 | **8.08** | The wet alley looks static across samples. | Vary the length of reflected sign glints on the pavement with bass. |
| [`video_tunnel_drive`](../../packs/night-city/scenes/video_tunnel_drive.wgsl) | polish | 0.02 | **7.20** | Concrete passage and ceiling lights barely vary. | Extend glints along passing fixtures with smooth mids and preserve steady exposure. |

### studio · 1 · sheet 12

| Scene ↗ | Verdict | Kick r | ms | Reason | Proposed change |
|---|---|---:|---:|---|---|
| `video_neon_hall` | polish | 0.14 | **9.46** | Clean frame motif, very similar to neon_hall_3d. | Use a section with pronounced floor reflections and stretch their highlights with bass. |
