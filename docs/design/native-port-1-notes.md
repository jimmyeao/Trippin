# Native Spectrum and Bass Core

Both scenes are additions. The Unity scenes, thumbnails and replacement mappings are unchanged. I checked the 14 native stub IDs against the show registry, parsed both JSON files and compared the four new values with their Unity originals. I also checked the shader entry point names against the pipelines. I did not build, run tests, run Naga, render or benchmark in this checkout.

## Round 2

- The shared floor now fades to black by 140 m in Spectrum and 150 m in Bass Core. Puddle transmission is unchanged through the first 40% of that distance. The two haze sheets contribute half as much tint looking down at the floor. Spectrum's bars and camera are unchanged.
- Bass Core keeps 24 shafts. At default height they range from 2 to 11.5 m. Each fades from full strength at 14 m to zero at 5 m horizontally from the eased camera. The membrane gets 1.5× its previous light.
- Rebuild for the embedded floor shader. Check sunset and rainbow at 960×540 for a seamless horizon and visible puddles, then watch the near shafts through a build and drop. I checked the camera projection numerically. Round 2 still needs a build, shader validation and renders.

## Files and API

| File | Changes |
| --- | --- |
| `src/native3d/mod.rs` | Exposes the two shows and the stage helpers. |
| `src/native3d/show.rs` | Registers `spectrum` and `basscore`. Adds the frame calls below. The renderer clears all three lists and the mirror request before each show frame. |
| `src/native3d/stage.rs` | Defines the instance layouts, beam settings and reflection selection. Shares the camera clearance, haze layers and control definitions between the two ports. |
| `src/native3d/pass.rs` | Shares pipeline construction, preserving the old depth, opaque and additive settings. Lazily creates the extra resources on first use. Appends floor and fog values to the original frame uniform. |
| `shaders/native3d/effects.wgsl` | Billboard expansion, Beam smoke and falloff, Backglow and the Ground puddles, paving and fog. Embedded like the bloom shader. Rebuild after edits. |
| `src/native3d/mesh.rs` | `grid(nu, nv)` gives a unit XY grid facing −Z. `polar_disc(radius, segments, rings)` faces +Y with UVs in turns and normalized radius. The seam has separate UVs at identical positions. |
| `src/native3d/rx.rs` | Adds `bpm`, `drums`, `clk_bass`, `clk_mh` and one-frame `kick_onset`. The four clocks in band order are `clk_bass`, `clk`, `clk_mh`, `clk_high`. The existing kick envelope and smoothed impact are unchanged. |
| `src/native3d/spectrum.rs` | Three 64-bar rings, delayed spectrum history, counter-rotation, orbit and five Unity controls. |
| `src/native3d/basscore.rs` | 192 × 72 polar plate, four travelling pulse slots, staggered drop, 24 shafts, raised orbit and eight Unity controls. |
| `shaders/native3d/stage.wgsl` | Shared additive haze and Bass Core's displaced wire membrane. Both new native shaders apply `ACES_MATCH = 0.6`. |
| `shaders/scenes/spectrum_3d.wgsl`, `shaders/scenes/basscore_3d.wgsl` | Native stubs with titles, descriptions and the existing native bloom convention of 0.6. |
| `shaders/scene_tags.json`, `shaders/scene_catalog.json` | Copied the corresponding Unity entries under the new names. |
| `AGENTS.md` | Documents the reflection ordering, batch sizes and kick event. |

- `out.beam(a, b, width, colour, intensity, style)` takes endpoints in world space, source width in metres, RGB and a separate intensity for the white core. `stage::BeamStyle` supplies spread per metre, core sharpness, smoke amount, fade start and hot core amount. The volumetric `Lit::beam` is unchanged.
- `out.glow(pos, size, colour)` takes the full diameter in metres and final linear HDR RGB. For Unity Backglow colours use the palette sample squared times the glow strength. Neither reference show uses sprites.
- `out.mirror_floor(y, fog, gain)` marks the current end of each list. Submit the objects to reflect first, call it once, then add anything to leave out. Keep reflected geometry above the plane. The ground is a 1200 m square centred on the world origin in XZ. Fog is a distance in metres. Gain scales reflection visibility from 0 to 1 before the puddle and fog attenuation. Both shows use 0.3.
- There are 4096 beam and 8192 glow slots independent of the 1024 mesh draws. Excess items are dropped with one stderr warning per list. Each nonempty batch costs one six-vertex instanced draw per view. Both views share the uploads.
- Real opaque depth masks the mirrored view. That view flips winding for solids and writes depth for their light. The floor blends over it and writes depth, then real opaque shading and additive draws follow. Billboards use LessEqual with no depth write. The older shows submit no stage effects.

## Differences to check against Unity

- The floor attenuates all reflected light, including additive geometry. Unity's transparent queue can put additive reflections over the floor. The native reflection uses the same smoke field as the source. Compare reflection brightness, especially outside puddles. There is no laser smoke volume, optional far fade or Unity post stack.
- Spectrum interpolates the 100 ms history samples to keep the outer rings moving smoothly. The history clears on cut-in. The middle and outer rings trail by about 0.3 and 0.6 seconds.
- Bass Core launches on the rising edge of the kick envelope's normalized input jump at 0.55, with 120 ms retrigger protection. It also checks drums and spaces launches by the shorter of 350 ms and 0.7 beats. Check this on real music with a high bass floor. The plate trough is limited to 5 cm above the floor at extreme Ripple depth.
- The cameras snap to their own paths on cut-in. The closest zoom is limited to keep 5.5 m horizontal clearance even at full expansion. The near smoke sheet stays at least 6 m ahead in Z. Both shows use the stage's 52° vertical field of view.

## Verification on the build machine

```text
cargo test --release native3d
cargo run --release -- --check-shaders
cargo run --release -- --snap spectrum_3d,basscore_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
cargo run --release -- --snap spectrum_3d,basscore_3d --snap-track track.flac --snap-track-from 60 --palette sunset
```

The unit tests cover winding and seam closure, reflected projection at a nonzero floor height, batch capacity and reset, camera clearance, kick edges, spectrum delays and ring scheduling. Check stderr for pipeline validation errors as well as the standalone shader check.

1. Compare a recording with Unity using the same track, offset and palette through groove, breakdown, build and drop. Watch the first frame, both ends of the camera swing and minimum zoom. Check the 1080p budget of 1.3 ms on the 5070 Ti and 60 fps on M2.
2. Spectrum should show fixed feet and mirrored bin pairs on each ring. Look for a clear outward echo, opposite turns, smooth contraction and a readable drop without a full-frame flash.
3. Bass Core should read as a disc with a closed seam. Check that the shafts leave the wires visible, individual kicks reach the rim, slow rings yield to new kicks, and the drop adds three staggered pulses. Only the plate should reflect.
4. Compare the original 12 native shows with their previous renders, especially neon_hall_3d, bulb_grid_3d, moving_heads_3d and mirror_cubes_3d. For a separate renderer check, put a solid in front of a beam and glow over a raised floor. Check occlusion in both views and the reversed winding of the reflected solid.

## Round 3

These six ports replace their Unity scenes, as Spectrum and Bass Core now do. Each has a show in `src/native3d/`, registration in `mod.rs` and `show.rs`, a native scene stub and a mapping after Bass Core in `src/config.rs`. The six tag and catalog records moved intact. The old stubs and PNGs are gone. New thumbnails need native renders.

`stage.rs` now fades each beam by the closest point on its horizontal projection to the current camera, from full at 14 m to invisible at 5 m. The shader still fades fragments near the lens. `BeatClock` keeps six-part sequences continuous through the 4096-beat wrap. All six use the existing eased impact in `Rx` and the shared `stage.wgsl`. The wet floor retains Round 2's fade to black. Unity's post-processing and depth of field are omitted.

| Show | Port and differences from Unity | Check in motion |
| --- | --- | --- |
| `pillars_3d` | 225 fixed feet, radial bass waves, crossing mid waves, kick lift and a 36 m/s drop front. Uses the shared mid follower, keeps the eye outside the square and adds a faint reflection to Unity's wet ground. | Watch both diagonal views at minimum zoom. Near columns should disappear smoothly. The field should sink on a build and the drop should travel from the centre out. |
| `chladni_3d` | WireSurface's six modes, nodal sand and beat flex on a 180 × 180 grid. Modes blend for one beat every four bars. Four overlapping kick ripples replace the single resetting ripple. The camera sits higher and farther out. | The lines should remain visible as the plate passes through flat. Watch the corners at high depth, successive kick crests and the transition to the next figure. |
| `eclipse_3d` | An opaque sphere masks three glows behind 96 rotating spectrum streamers. Simplified Structure shading omits the UV strips. Lowered the unreflected ground to keep the lower corona visible. | Look for a dark round centre through the full swing, a readable spectrum and a smooth halo expansion on the drop. Check the brightest palette for washout. |
| `radar_3d` | Scope's 96-bin plot, four-bar sweep, 20 drifting contacts, four echo slots and 72 rim bars. Contacts use small coplanar quads. The wall and plot share the same bass direction. The wider, higher view clears the rim. A simultaneous kick and drop launch one echo. | Check north on the first downbeat of each four-bar cycle, persistence across the angle seam, the near rim and fresh rings at minimum Ring speed. |
| `tesseract_3d` | Two 32-edge hypercubes rotate through all six planes. Bass changes the 4D projection. The taller placement, slightly smaller base size and soft radius limit keep vertices above the mirror with room for the kick pulse. | Follow a corner through a fold. Check for unbroken edges, visible pumping on loud bass, no floor crossings at maximum Size and Pulse, and a glimpse of reflection at default zoom. |
| `prism_3d` | 96 mirrored lasers draw the hourglass, tent, curtain, double cone, forest and braid. Endpoints and colour blend from the displayed pose for one beat. The widest poses scale down together to clear the camera. | Watch all six formations, cut in mid-phrase and change Formation bars during a morph. Check thin saturated cores, patchy smoke and a clearly visible build contraction despite the camera push. |

Static checks matched all 20 native stubs to the registry, compared the six moves in both JSON files and checked all 32 show controls against the C# definitions. Added Rust tests for camera clearance, fixed counts, horizontal fading, slow radar echoes and Prism's wrap and cut-in. Build, tests, Naga validation and rendering are pending. Compare sunset and rainbow at 960 × 540 on a real track through a build and drop, then benchmark at 1080p. Include Spectrum and Bass Core in the shader regression check.

```text
cargo test --release native3d
cargo run --release -- --check-shaders
cargo run --release -- --snap pillars_3d,chladni_3d,eclipse_3d,radar_3d,tesseract_3d,prism_3d --snap-size 960x540 --snap-track track.flac --snap-track-from 60 --palette sunset
```

## Round 4

Eclipse and Radar are unchanged. The figures below come from projection calculations at 16:9. No build, shader validation, tests or renders ran here.

- **Pillars** now looks down across the rows from a 57–68 m orbit at default zoom. The sampled pitch was 25.6–28.6°. The 48 m minimum radius leaves 6.42 m beyond the corners. The nearest columns shorten before the existing 14–5 m horizontal fade removes their light and reflections. Check the left edge at 9 s and both diagonal views at closest zoom.
- **Chladni** has a lower camera and a thin rim just inside the edge fade. At default zoom the flat rim averaged 80% of the width over a sampled orbit, 82% at full tension. The four ripple slots now catch the eased kick peak during the first 100 ms after onset. Each crest lifts the surface and carries a narrow highlight out at 32 m/s. Mode changes and flex still follow the beat. Check that successive kicks read through the nodal lines and remeasure the real-track kick correlation against 0.06.
- **Prism** replaces the straight curtain rails with a closed, pleated cage. The forest is more compact and its rows follow the turn of the ring during morphs. The camera fits a cylinder enclosing all six shapes and their blends, including a full kick. Sampled transitions kept at least 15 m of unscaled spread across the top in every tested direction. Check the 20 s view, all six changes, and the build contraction at maximum Cage size.
- **Tesseract** targets 1.3× magnification, widening the lens only where a projected corner would clip at full pulse. The lens fit is independent of the current kick. Check the top and bottom corners through a loud fold and confirm the cage still pumps.

Added Rust tests for Pillars' diagonal cut-in, Chladni's delayed kick peak, Prism's spread and framing through the six morphs, and Tesseract's kick with a steady lens. Compare sunset at 960 × 540 on the same track at 9 s and 20 s, then watch a full orbit and a drop.

## Round 5

The seven new shows replace their Unity entries in `src/config.rs`, the scene catalog and the tags. Each has a Rust module in `src/native3d/`, registration in `mod.rs` and `show.rs`, and a native stub in `shaders/scenes/`. Removed the seven Unity stubs and thumbnails. Native thumbnails await renders. The Unity engine sources are unchanged.

### Renderer

- In `show.rs` and `pass.rs`, the existing 20 shows retain the default `Geometry::Mesh` path. `Frame::up` resets to world Y each frame. Crystals supplies a rolled up vector.
- `Geometry::Instanced` packs up to 8,192 draws as a second vertex stream. Locations 3–5 hold model rows, 6–8 normal rows and 9–10 the material parameters. The mirrored prefix and remaining draws are grouped separately. Each mesh and blend group gets one indexed draw per pass, with the same instance ranges in depth and colour. An overflow warning names the show, count and limit.
- `Geometry::Strips` and `Frame::strips(vertices, instances, p, add)` generate triangles from vertex and instance indices without a mesh buffer. Fibres submits 985,600 strand vertices and four for the backdrop.
- `gear.rs` and `gear.wgsl` share untextured GGX materials, four local lights, broad environment highlights, LED lenses, haze and wet reflections. The installation scripts specify metres. The rig, lights, ranges and camera scale together to 10 cm units after the horizontal beam fade. No depth of field. `stage.rs` shares the camera cuts and beam fade, and `stage.wgsl` adds Lightstorm's floor pools.

### Shows

| Show | Port and differences from Unity | Check on a real track |
| --- | --- | --- |
| Murmuration | 1,500 glow sprites follow the figure eight. Four kick waves fold the wings. Gradient noise approximates Perlin, with a wider orbit and compression at the outer limits. | Watch the fold travel across the flock and check the nearest wing at maximum spread. |
| Crystals | 600 instanced chrome bipyramids, 2,048 motes, roll and delayed kick displacement. Deterministic seeds and a simpler sky combine the nebula and sun in one plane. The longest tips clear the camera and the stones shrink before recycling. | Watch the near edge through a kick and a wrap. Check the sun behind the facets and the four-bar bloom. |
| Fibres | All 320 × 220 roots, four gusts, four kick ripples and spectrum tips. Three curved spans replace six, with the tip in the same strip. Gusts cross sooner so the slots can be reused. | Check for lines joining tips, shimmer and gaps in the closest shot. Time this one especially. |
| Kinetic | 324 winches, paying cables, five figures and kick rings. The spectrum history uses 50 ms per row. Balls use a lighter 12 × 8 mesh. | Follow a crest through the rows. Check that the ceiling and winches stay fixed and the cables meet the balls. |
| Pixel Bars | 32 tilting bars, five patterns, eight twin blinders and a fixed truss. One batch of 768 lens quads carries neighbouring levels for spill. | Check the VU peaks, moving chase and palette handover, then the hinges and the blinders on a drop. |
| Mirrors | 144 tilting panels, four figures and two moving spots. The reflected rays blend between sources near ties and end at 8 m. The camera stays behind the lights. | Check the glints against the moving pools, watch for rows flipping at the crossover and inspect the panel corners against the board. |
| Lightstorm | 48 fixtures, six formations, paired shafts and cores, 30 floor pools and three haze layers. Uses the shared beam smoke, a 14–5 m horizontal fade and a setback orbit. | Watch all six one-beat changes. Check saturation, the nearest shafts and the fade to black beyond the puddles. |

### Verification

Static checks covered the 27 native registrations, all seven replacement records and all 41 control definitions. Rustfmt parsed the edited Rust. Added CPU tests in `batch_tests.rs` and `pass.rs` for cut-ins, beat wrap, counts, clearance, fixed supports, morph timing, instance ranges and roll. Builds, tests, shader validation, renders and timings still need the owner's machine.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap murmuration_3d,crystals_3d,fibres_3d,kinetic_3d,pixelbars_3d,mirrors_3d,lightstorm_3d --snap-size 960x540 --palette sunset --snap-bench 120
```

Compare the previous 20 native shows with the merged Round 4 baseline. Target about 0.5 ms per new show at 960 × 540 and 1.3 ms at 1080p on the 5070 Ti. Review at least 160 beats including a breakdown and drop, and try the closest zoom on each shot.

## Round 6

Crystals, Kinetic and Pixel Bars retain their Round 5 settings and shaders. The new beam fade defaults off. Only Lightstorm enables it.

- **Murmuration** spreads the wings, keeps the turn around broadside and tracks part of the figure eight with a fixed 44.5° lens. The original camera clearance and near-wing compression stay in place. A 16:9 projection estimate across 128 cut-ins put the central 98% of the flock at a median 75% of frame width with bass at 0.5 and kick at 0.32. Check the visible span in sunset, the contraction on the kick and the outer wing on a drop.
- **Mirrors** darkens the room and removes the constant glow across each spot. Two small moving footprints light the wall, with sharper glints where the tilted glass catches a source. The eased kick fans the tiles, opens both irises and shifts the pools in opposite directions by up to two rows. The direct footprints alone averaged about 7 of 144 tiles above 0.25 emission at rest and 15 at full kick in a white-palette calculation. Check dark gaps and glints across all four figures, including the spot crossover.
- **Lightstorm** keeps the eye at least 48 m from the centre and eases the floor intercepts into a 35 m radius. The stretched pools stay clear of the lens. `Frame::beam_depth` in `show.rs` and `pass.rs` gives `effects.wgsl` an optional fade in both views. Shafts fade in over 11–23 m of camera depth at the centre and 25–40 m at the edges, in addition to the horizontal fade. Recheck 20 s, the closest zoom and wide cones during drops.
- **Fibres** keeps the slow gusts and radial ripples. Four independent fronts in `fibres.rs` and `fibres.wgsl` launch on every kick onset, catch the eased peak over 100 ms and roll diagonally from front to back in under half a second. Check the sideways bend and recovery between kicks from the low and side shots.

Added CPU regression tests in `batch_tests.rs` for framing, tile emission and movement, beam bounds and successive gusts. Rustfmt parsed the edits. The estimates above still need render verification. Run the tests and shader checks, then compare 1080p timings and real-track kick correlation with Round 5, particularly Mirrors (0.07) and Fibres (0.00).

## Round 7

### Batch 3 and renderer

Nine native replacements follow Lightstorm in `src/config.rs`. Each has its own Rust show, standalone native WGSL and `*_3d` scene header. The tags and catalog records moved intact, and the corresponding Unity stubs and thumbnails are gone. The unsuffixed Tunnel, Ocean, Synthwave and Ink scenes are independent. This checkout had 27 native headers before the batch and now has 36, with 20 Unity headers remaining.

- `show.rs` and `pass.rs` add optional `Show::screens()`. `Screen::Sky` draws at far depth against the opaque pre-pass. `Screen::Add` and `Screen::Alpha` composite into the same HDR attachment after the lights. A foreground shader can supply world depth via `frag_depth`. `vs_full` reconstructs a Y-up ray from the actual projection, including roll. `Geometry::Screen` skips mesh pipelines. `Show::alpha()` switches the double-sided transparent mesh list to straight alpha in submission order for Tidal Cathedral.
- `ribbon.rs` packs a show's curves into one mesh. `Show::dynamic_mesh()` supplies a slot and vertex slice for one write per frame. The index buffer and vertex allocation persist. Normal length carries intensity. `scenery.rs` shares palette, eased bands, spectrum, camera helpers and the clock-delta flight cap.
- `gfx.rs`, `render.rs` and `snap.rs` pass the device's existing resources to native materials. `maps.rs` binds the repeat sampler, the existing linear 64³ noise volume and up to two images selected by `Show::images()` at group 1. PNGs are embedded and decoded once per device on first use. Mips average in linear light with alpha weighting. Check the first cut separately from steady-state timings.

The four sRGB PNGs in `assets/native3d/` total 3,859,014 bytes. The Unity texture import settings and origin references were checked. `HqChrome.shader` attributes HqStudio and HqNeonRoom (both now 1024 × 512) to Alice, `SynthwaveShow.cs` identifies HqSynthSky (896 × 512), and `unity/README.md` identifies TidalRose (768 × 768, alpha retained). No separate licence files were found alongside them. No other Unity textures were copied.

### Shows and visual checks

- **Tunnel** uses a curved cylinder intersection, 32 spectrum shutters, ribs, travelling packets and phrase roll. The light openings change shape while the structure stays fixed. The 4 m pitch limits travel to 8 m per beat. Check the vanishing point, the angular seam and distant shimmer at maximum bend and Speed.
- **Lava** has three glass lamps, seven blobs and a pool in each, alternating kick lift, drop heat, metal caps and floor reflections. Each ray tests lamp cylinders before adaptive shell and wax steps. Refraction and liquid absorption are approximations. Check caps, wax joining the pool and lamp separation at closest zoom.
- **Chrome** carries the spectrum on smooth-union radii and passes spring impulses around the cluster. Two room maps, film tint, ground reflections and one secondary bounce use bounded sphere tracing and analytic normals. A softer mip replaces background defocus. Check self-reflections, floor contact and camera clearance at maximum Melt and Spread on a drop.
- **Ocean** uses a 256 × 256 grid, eight spectral swells with analytic slopes, four kick fronts, moonlight, foam and four searchlights. The sky reflection is procedural. Zoom adjusts the lens to keep the camera above the water. Check crest silhouettes, ripple travel and the merge into the distant sky.
- **Synthwave** banks through a fixed ridged valley on a 300 × 360 grid. The illustrated sun is aligned to the mountain horizon. Kick packets travel along the side grid and fade before the lens. The flight cap uses the shorter grid or dash pitch. The local speed control is `roadspeed` (Road speed) to avoid colliding with built-in Speed. Check the horizon through banks and aliasing at minimum Grid size.
- **Ink** seeds three established plumes, then uses eight slots for bar kicks, quiet drips and drop bursts. Separate head and stem bounds limit each ray to at most 26 adaptive jittered steps per intersected drop. Two volume fetches warp the lobes and veil. The shader composites whole drops in camera order, approximating the mixing of overlapping dyes. Check grain, falling direction, overlap order and peak cost on a burst.
- **Pendulum** packs three 260-point, eight-sided harmonograph trails with paired supports, bright heads and wet-floor reflections. Six ratios change every eight bars by interpolating positions for one beat. Check trail continuity during the morph and the floor at large Size.
- **Jellyfish** combines eight bell grids with 72 trails, six tentacles and three arms per animal. The stroke drives recoil and a delayed travelling wave. All trails use six sides. Optional marine snow uses 5,000 batched glows. Check bell attachments, tip clearance and recycling at the top and sides.
- **Tidal Cathedral** keeps eight arches and feet rigid. Sail folds, the sea and eight beams respond to the track. Four beam cues morph over one beat. The rose projects onto a distant plane, the sea and sails blend in draw order and the mist tests waterline depth against the arches. Check translucent crossings, the rose edges and mist occlusion over a full camera cycle.

### Verification

`batch_tests.rs` adds CPU tests for cut-in and wrap, fixed uploads, finite poses, ribbon clearance, travel limits and rigid arches. Rustfmt parsed the edits. Static checks covered registrations, migrated metadata, controls and shader entry points. No build, test execution, shader validation, scene renders or GPU timings were possible here.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap tunnel_3d,lava_3d,chrome_3d,ocean_3d,synthwave_3d,ink_3d,pendulum_3d,jellyfish_3d,tidal_cathedral_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

Lava, Chrome and Ink use the existing `// @heavy` gate on their scene headers pending measurements. Target 1.3 ms per frame at 1080p on the 5070 Ti. Compare the earlier native shows against 3fbaf817 and review the new ones on a real track through quiet sections, drops and cuts. Unity depth of field remains off.

## Round 8

The owner's Batch 3 build passed 297 tests and shader validation. Reported 1080p times were 0.70 ms for Ink, 0.61 ms for Chrome, 0.31 ms for Lava and 0.23–0.25 ms for the others. The existing performance tags stay in place. Tidal Cathedral's unused frame argument is now `_dt`. No visual changes to the six accepted shows.

- **Chrome** uses the full room panorama, including its glossy floor, with a gradual falloff in both the background and the metal. The old plane replaced the lower hemisphere and traced the balls a second time. That reflection could produce a detached dark sphere at the bottom edge. Chrome has no separate sphere draw. The extra floor trace is gone and the balls still reflect each other. The orbit now eases inward near the frame edges, accounting for radius, smooth union and aspect ratio without a kick-driven zoom. Recheck 20 s and 31 s in both rooms, plus maximum Spread and Melt at closest zoom.
- **Synthwave** maps 16 smoothed spectrum samples across the distant ridges. Displacement fades in from 80 to 205 m and stays clear of the road. The shader widens the eight painted gaps in HqSynthSky using `rx.bass_fast` and expands the disc by up to 5.5% on `rx.kick`. The zoom fades out at the horizon and in the halo. Check stripe stability through banks, the mountain silhouette against the sun and the fixed foreground grid. Compare loudness and kick correlations with the previous 0.00 on both.
- **Jellyfish** contracts every bell on the eased kick while preserving individual swim cycles. A bounded velocity follower adds upward thrust. Three successive delays carry the squeeze from the rim to the tentacle tips. Check the rim attachments, relaxation between kicks and ascent on a dense passage. Previous kick correlation was 0.14.

Added regression tests in `batch_tests.rs` for Chrome's blended silhouettes in landscape and portrait, Synthwave's independent shape inputs and Jellyfish's contraction, lift and release. Rustfmt passed. The diagnosis of Chrome's stray sphere is based on shader inspection. The new tests, shader validation, track replay and timing checks still need the render machine.

## Round 9

### DJ booth and materials

- `gear_mesh.rs` adds the GearKit lathe, knobs, finishes and instanced parts. Repeated profile points split the normals at a crease. The panel drawings use millimetres from the near left corner. Geometry, camera and lights use 10 cm units throughout. The existing rounded boxes, swept tubes and upward quads cover the other parts. The box truss already lives in `gear.rs`. These booths use HqClub's distant lights without a physical truss. Kinetic, Pixelbars and Mirrors retain their original meshes and shader.
- `booth.rs` shares the table, four lights, 32-bar mix and four-channel mixer. Channels 2 and 3 trade duties. The incoming channel cues at bar 20 and fades in from 24 to 28. The low EQ swaps at 28 and the outgoing fader reaches zero at 32. Filters follow tension, meters follow the eased music through the faders and EQ, and the drop triggers a bar of Beat FX.
- `show.rs`, `pass.rs` and `maps.rs` let mesh colour passes opt into group 1 with `Show::mesh_map_slots()`. The booth declares nine image slots, filled in `images()` order from binding 2. Unused bindings get the renderer's fallback view. The depth pass uses the same instance transforms. Earlier shows keep their sampler and layouts.
- `shaders/native3d/booth.wgsl` combines the HqClub background with the HqGear modes used here. It uses anisotropic GGX, procedural reflections, printed tops, knurling, vinyl, strobe dots, tinted buttons, 15-segment meters and the LCDs. The background uses a different scatter of distant lights. The camera evaluates each shot directly on its rail at cut-in, with height limits for close-ups. Everything stays in focus.
- `assets/native3d/gear/` contains 13 prints from the Unity project's `Textures` directory, generated by `tools/gear_textures.py`, totalling 2,599,073 bytes. The four faceplates and START button retain their original resolution as quality-96 JPEGs. The slipmat is a 768² JPEG. Labels and screen legends retain their original PNGs. Maps decode once per device as sRGB with mips averaged in linear light and 4× anisotropic filtering. Check cold load time separately from steady frame cost.

### Shows and visual checks

- **Groovebox** (`groovebox.rs`) follows the 500 × 300 mm drawing, all eleven instrument patterns, four-bar selector changes and five eight-bar shots. The key stroke follows the fraction of a sixteenth so a cut lands at the right depth. Unity used a fixed decay. Check the running light against the depressed keys, the knob pointers against their scales and the low view along the keys.
- **Decks** (`decks.rs`) keeps both records playing at 33⅓ rpm adjusted for 124 and 126 BPM within ±8%. The pitch faders follow the drives. Each S arm tracks the groove, casts a shadow and resets with a new label only during a close-up of the other deck. The arms stay down as in Unity. All four dot rows fit the 7.5 mm of rim above the plate. Check the stylus against the vinyl, rotating labels, groove highlights and the matching row holding still under the illuminator at bars 26–28.
- **CDJ** (`cdj.rs`) loads the incoming player at bar 10, cues at 20 and starts playback at 24. A breakdown loops four beats on the master. The drop releases it and fires a hot cue. The physical jog stays still while its display turns with pitch. The two players retain distinct printed legends including the baked time and BPM. As in Unity, the waveform is a simulated track. Here it scrolls on `rx.beat_s` with live band and kick detail near the playhead. Check both grids through the handoff, the shaded loop and the deck indicators. The pads or screen shot stays on its chosen subject if a loop ends mid-shot.

`mod.rs` and `show.rs` register all three. Added native stubs, moved tags and catalog entries, removed the three Unity stubs and thumbnails, and added the saved-name mappings in `config.rs`. The scene directory now has 39 native and 17 Unity shows.

### Verification

`batch_tests.rs` adds checks for winding, fixed panel transforms, camera clearance, step timing through beat wrap, platter drift, CDJ start phase and loop release. Rustfmt and static checks of registrations, JSON, texture paths and shader bindings passed. Build, test execution, shader validation and rendering remain for the render machine. Compare the three installation shows against bdddb7d5 and check the booth on a real track over two 32-bar cycles at the default and closest camera settings. Target 1.3 ms per frame at 1080p on the 5070 Ti.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap groovebox_3d,decks_3d,cdj_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

## Round 10

### Sprites, particles and assets

- `show.rs` and `pass.rs` add two procedural layers. Both run `vs_sprite` and `fs_sprite` over six vertices per instance. `Screen::Cutout` draws after the sky and writes depth only where the fragment survives. The corners never enter the depth buffer. `Screen::Sprites` draws additively with depth testing and no depth writes.
- `sim.rs` factors out the existing storage buffer, control uniform and read/write bind groups. `particles.rs` uses these with `SimKit` and the native camera. `Show::particle_counts` declares up to two independent rings. Each frame, set gravity, optional bounce, streak, crackle, gain, reflection or smoke on `out.fields[i]` and call `burst` for each source. A field accepts 64 bursts per frame and warns once on overflow. Cut-in clears both GPU and CPU state.
- `shaders/native3d/particles.wgsl` holds emission, integration and drawing. Each particle has four vec4s. Trail copies share their parent's randoms and start later. The CPU tracks the oldest potentially live batch using the maximum lifetime jitter and delay. Only that window gets stepped and drawn, in two draw ranges if it crosses the ring boundary. Reflections share the original simulation. Smoke expands, rotates and picks up light from the fire.
- `maps.rs` loads three 1344 × 768 sRGB backdrops with linear-light mips. The Unity scripts for Fireflies, Winter and Meteors explicitly credit Alice. `Editor/StageBuilder.cs` identifies the art and binds `HqForest.png`, `HqVillage.png` and `HqLake.png`. The copies under `assets/native3d/` are quality-97 JPEGs at source resolution, **1,481,462 bytes total**. Bubbles reuses Chrome's studio and neon maps. No substitute artwork was needed.

### Shows and visual checks

- **Fireflies** (`fireflies.rs`, `clearing.wgsl`) draws 1,200 individually wandering, blinking discs. Bass gathers them around three drifting centres and mids lift them. Each kick sends an expanding wave from one centre, with a small outward displacement as the front passes. Drops launch three. Check the gathering and the waves on a real feed, especially through dense kicks and breakdowns.
- **Winter** (`winter.rs`, `clearing.wgsl`) draws 9,000 falling flakes and three strands of 44 bulbs. Wind reverses with the phrase, kicks feed two eased counter-rotating gusts and the chase laps each string once a bar. Check downward travel, the top and bottom wraps, and round silhouettes where bulbs overlap snow. Both photographic disc shows retain the `pull` control as **Depth emphasis**. A slow eight-bar change in light balance replaces Unity's focus rack. There is no blur or depth of field.
- **Meteors** (`meteors.rs`, `clearing.wgsl`) launches two streaks per kick, with 24 delayed copies apiece, plus a quieter background shower. Bass lengthens the trails. The drop fireball splits into 70 smaller streaks after the head travels to the split point. The radiant sits lower than in Unity to keep launches visible. The mirror axis follows the photographed shore at eye level. A 12-point approximation of the mountain silhouette fades the streaks and their reflections. Check both sides of the ridge, the split delay and water shimmer during the sideways drift.
- **Bubbles** (`bubbles.rs`, `bubbles.wgsl`) shades both intersections with each wobbling ellipsoid. Draining films show interference over the two studio reflections. Kicks tear a visible bubble and emit 140 droplets. Drops can tear six. Respawns ease in from below and the current steers clear of the lens. Check that near bubbles stay round at rest, wobble without clipped silhouettes and keep rising during repeated pops.
- **Fire** (`fire.rs`, `fire.wgsl`) opens the outer, inner, centre and full row of valves in turn. The nozzle positions stay fixed. Kick events drive eased column heights with no beat flash. Embers and independently rising smoke have separate rings. The shader intersects each column and adapts step count to the visible interval, up to 22 direct and 10 reflected samples using the renderer's baked 64³ noise. This changes the turbulence from Unity's hash noise. Check pilot flames, full-row peaks, rising smoke and broken floor reflections. Fire carries `@heavy` pending timings.

### Replacement and verification

`mod.rs` and `show.rs` register the five shows. New native stubs replace the Unity stubs and thumbnails, with unchanged tags and catalog descriptions under the new IDs. `config.rs` migrates the five old names. The scene directory now contains 44 native and 12 Unity shows.

Rustfmt parsed the edits. Static checks covered shader entry points, bindings and delimiters, asset paths, migrated JSON and scene mappings. Five new tests in `particles.rs` and `batch_tests.rs` cover delayed copies, ring wrap and expiry, cut-ins, onset events, camera clearance and the valve sequence. The build, tests, shader validation, renders and timings still need the render machine.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap fireflies_3d,winter_3d,meteors_3d,bubbles_3d,fire_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

Target 1.3 ms per frame at 1080p on the 5070 Ti. Include a long real-track run through a drop and a cut back into each particle show. Check the full row of jets with smoke, and compare an existing `@sim` scene and an earlier native show against Batch 4.

## Round 11

Batch 5 passed 309 tests and shader validation on the render machine. The five shows took 0.19–0.47 ms at 1080p. The real-track check found weak kick correlations for Bubbles (0.00), Fireflies (0.08) and Winter (0.09). This pass leaves Meteors, Fire, the photographs and the owner's `carry_replaced` change alone.

- **Bubbles** (`bubbles.rs`, `bubbles.wgsl`) now get an outward and upward velocity impulse from low in the shot. Each film relaxes towards a rise speed set by eased bass. The eased kick stretches the vertical radius by up to 10% and squeezes the horizontal radius reciprocally. Check the spread with Pops off, then check the largest films through repeated pops.
- **Fireflies** (`fireflies.rs`, `clearing.wgsl`) use one critically damped spring projected along each fly's stable random direction. All three swarms expand together and drift home. The kick briefly enlarges the discs. The travelling waves now move the flies without boosting their light, and the `waves` control reads **Wave motion**. Check that the pulse reads through the independent blinking and the slower gathering.
- **Winter** (`winter.rs`, `clearing.wgsl`) adds a decaying sideways gust and a small pendulum swing to the light strings. The bar chase keeps a steady amplitude. Eased bass changes the fall rate and brings flakes in by radius in a stable random order. Check the snow through a breakdown and a wind reversal, with no jumps in the strings or movement of the village beyond the existing camera drift.

Three new checks in `batch_tests.rs` cover the push with pops disabled, spring return under a held envelope, and gust decay, cut reset and snowfall changes. Rustfmt passed. An independent numerical check of the spring, gust and swing gave matching displacements at 30, 60 and 120 fps. Build, tests, WGSL validation and a repeat of the real-track measurements remain for the render machine.

## Round 12

### RobotKit and assets

- `src/native3d/robot.rs` implements PartPool with the existing instanced draw list. RobotMats selects ceramic, chrome, dark metal or palette emission. Android takes an AndroidPose with world-space wrist and ankle targets, left first. At zero yaw the android faces −z and its left hand is on world +x. Two-bone IK clamps both ends of the reach interval and handles a pole parallel to the limb.
- The kit unwraps `rx.beat_s` before computing routine phases, platter advance and one-beat laser morphs. A backward correction holds the pose clock until the grid catches up. `rx.clk` drives continuous drift, including the plasma noise, assembly tools and crowd sway. Native Rx already eases drop impact. Each camera starts directly on its own path.
- `shaders/native3d/robot.wgsl` combines studio reflections, visor and chest lights, LED walls and floors, plasma, crowd shading and a camera-facing haze card. The wet floor reflects the performers. Halo discs, audience, lights and air stay outside the reflection pass.
- `robot_club.rs` decodes the six Alice TCRW files under `assets/native3d/robots/` (630,256 bytes total). It reflects positions and normals in X, reverses winding and packs vertex colours into the unused UVs. The separate Android mesh belongs to Colossus. None of these shows uses the human Crowd files.
- `booth.rs` and `decks.rs` expose the Batch 4 table, mixer, turntables and tonearms to the stage. The battle stations share mesh handles and keep separate meter and scratch state. The robot shader uses simplified finishes, radial cues and luminous rims at audience distance. The original gear shows keep their close-up textures, mix automation and shader.

### Shows and visual checks

- **DJ Bot** (`djbot.rs`) cycles through scratching, mixer work, pumping and resting both hands on vinyl. Check wrist contact on the new deck layout, the headphone reach in a build, and the scratch-to-free-spin transition. The camera has extra clearance in front of the table.
- **Robot Rave** (`robot_rave.rs`) places seven dancers in a V with five routines, separate band levels, visor spectra, floor pools and overhead spots. The stair steps, waves and nods use grid subdivisions. Check that all seven dip together even as the energy clock drifts.
- **Assembly** (`assembly.rs`) poses eight arms around a displaced plasma core. A dense UV sphere replaces the icosphere. The tool direction blends at the reach limit and phrase reversals scale the excursion to avoid jumps. Check the tips and sparks through reversals and the core silhouette at maximum ripple.
- **Robot Club** (`robot_club.rs` and `DjBot::club`) puts the enlarged stage behind 9 × 18 robots, following the Unity loop's 162 instances despite its comment saying 144. Bounce offsets are on the half-beat grid. Check the six silhouettes, upper-body sway and view over the nearest row during the shortened build push.
- **Robot Band** (`robot_band.rs`) coordinates the kit, fret changes, arpeggio and singer. The crash uses the arm on the cymbal side and keyboard hands travel while raised. Check snare on 2 and 4, half-beat hat and keys, cymbal swing, breakdown rests and the singer's drop gesture.
- **DJ Battle** (`dj_battle.rs`) hands off between two stations, moving the camera, spotlights, towers and halos with the lead. Check a cut directly into the second DJ's turn, the four-bar swap and both DJs raising their arms on a drop.

### Replacement and verification

`mod.rs` and `show.rs` register all six. Native stubs replace the Unity stubs and thumbnails. Both JSON files retain the original metadata under the new IDs, including `character` to suppress the dancer. `config.rs` adds six mappings and preserves the owner's disabled-scene migration. There are 50 native and six Unity stubs.

Rustfmt and static checks covered Rust syntax, shader bindings and delimiters, mesh lengths, finite vertices, indices, winding, asset identity, JSON and scene mappings. Six new Rust tests cover mesh decoding, IK, handedness, clock corrections, pose timing, draw counts and camera clearance. The build, tests, shader validation, visual match and GPU timings remain unverified here.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap djbot_3d,robot_rave_3d,assembly_3d,robot_club_3d,robot_band_3d,dj_battle_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

Target 1.3 ms per show on the 5070 Ti. Check Robot Club first for triangle cost, then compare Decks and CDJ against Batch 5. Replay a real track through a breakdown, a tracker correction and a drop.

## Round 13

### Renderer and replacements

- `pass.rs` and `private.rs` let a show own compute dispatches, offscreen draws and procedural layers. Pipelines and bind groups are made on show creation. The frame uniform is shared. Only Lasers requests sampleable depth and a second HDR pass, rebinding the read-only depth view on resize. The existing 2D laser scenes are unchanged.
- `maps.rs` caches the two sRGB glass maps with linear-light mips. The two Alice originals from the Unity textures directory and the skinned android and rig from Resources/Android are copied verbatim into `assets/native3d/` (4,507,392 bytes together). `scenery.rs` shares the energy clock delta across cuts and wraps.
- `mod.rs` and `show.rs` register all six. Their native stubs replace the six Unity stubs. Removed the old thumbnails, moved both JSON entries for each show and appended the six replacement pairs in `config.rs`. Kept the original C# control IDs, labels, ranges and defaults, the owner's disabled-scene migration, the Colossus character tag and the Lasers stage tag. There are 56 built-in native stubs and no built-in Unity stubs. The external engine and Unity sources remain in place.

### Shows and parity checks

- **Fluid** (`fluid.rs`, shared `paint.rs` and `paint.wgsl`) runs the free-slip 256×144 velocity solver with curl confinement, divergence, 24 Jacobi iterations, gradient subtraction and semi-Lagrangian advection. The 1280×720 RGBA16F dye carries colour and height for glossy shading. Three band jets, one-shot kick velocity, lingering kick ink and an eased central drop flood drive it. The native onset replaces Unity's threshold crossing, and the radial drift wraps cleanly. Watch the plumes after several seconds, at phrase reversals and in quiet passages. The native renderer owns one active show, so leaving the show for another native scene releases the simulation.
- **Marble** (`marble.rs`, same solver and shader) uses two moving vortices, 20 pressure iterations and paired 1920×1080 pigment and relief/metal fields. The bounded cubic resampling, inverse area displacement, four growing drop slots, two-bar breakdown drops, drop burst, alternating eight-bar comb, relief, softboxes and gold flakes are present. Initial bands are laid in the first advection dispatch with a fixed seed. Check nested rings at the bar's site, comb direction, long-run edge retention and whether the gold catches the light. Benchmark after the first frame, when both cubic samples run.
- **Kaleido** (`kaleido.rs`, `kaleido.wgsl`) renders a light box and 110 tumbling extruded glass polygons back to front into a private 1024² HDR chamber. A separate pass samples it through radial and triangular mirrors, with colour separation, tube rim and faint outer reflection. Transmission and specular glints share a single blend per pane. A kick adds angular velocity and the mirror mode morphs for a beat every eight bars. The Unity raw-chamber debug switch is omitted. Check the jewel colours, edge glints, overlap order and a full mirror change.
- **Lasers** (`lasers.rs`, `lasers.wgsl`) uses four overhead and two low projectors, real truss and housings, 84 beams, six formations, four audience rails and four subdivisions between each pair of rays. The 96×32×120 RGBA16F compute bake sums narrow and wide light kernels and writes density in alpha. The 24-step jittered march clips to the box and opaque depth, using one volume fetch and at most one fine noise fetch per step. Sheets and cores evaluate the same wind and density, fade near the lens and use hardware depth testing. The noise octaves use offsets of the renderer's baked smooth channel. The one-beat morph interpolates two moving formations and hue, and the close-beam fade reaches zero. Unity's formation pin is omitted. Marked `@heavy` for the screen-wide march. Check smoke wisps against the saturated cores, the closed cone, the low rail, truss occlusion and a live resize. Benchmark the widest fan and rolling sheet.
- **Colossus** (`colossus.rs`, `colossus.wgsl`) decodes the 18,364-vertex TCRC body. Both active weights, bone IDs and RGB8 fit exactly in two UV floats. All 11 joint transforms drive the same skinning in depth, colour and reflection. The head uses a displaced UV sphere, camera-tracking pupils and a hinged jaw driven by eased upper mids. The pump uses the aligned beat. The native city uses a different deterministic layout, a procedural sky glow, ten searchlights and the shared puddle floor. Four overlapping city waves let the front reach the first towers 80 m away even above 105 BPM. The camera stays on a front arc at 17–54 m. Check silhouette, seams and eye direction at the extremes, the wet reflection and the skyline during sustained kicks.
- **Leviathan** (`leviathan.rs`, `leviathan.wgsl`) follows a 96-point spine, computes 33 samples per rib and integrates 1,024 strands of 24 nodes with Verlet length constraints. The opaque spotted skin has gills, moving caustics and glowing margins. Additive filaments and 6,000 drifting motes respect its depth. The unused Unity stringer buffer is omitted. Tangent frames come from the swimming spine, steering uses smooth sines, motes wrap analytically and the pulse history measures 0.75 seconds independent of frame rate. Wing beats and sway follow the beat grid. The camera starts on the creature's own orbit and clears the projected bounds of every rib. Check the bank into a turn, wing-tip sweep, tail pulse and strand roots on a cut and a drop at minimum camera distance.

### Verification

Rustfmt parsed the changed Rust. Static checks covered shader delimiters, reserved identifiers and per-entry resource lists, all six registrations and metadata moves, original asset identity, TCRC lengths, index bounds, weights and winding. `batch_tests.rs` adds one CPU test per show. No build, Rust tests, Naga validation, GPU rendering or timings were run here. Visual parity and the 1.3 ms target at 1080p on the 5070 Ti remain open, particularly for Lasers and Marble.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap fluid_3d,marble_3d,kaleido_3d,lasers_3d,colossus_3d,leviathan_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

## Round 14

### Robot shows

- **Robot Club** (`djbot.rs`, `robot_club.rs`, `robot.rs`, `robot.wgsl`, scene stub). Raised and pulled back the club camera. At full tension the nearest row centres are still over 9.6 m away along Z. The first three rows use 45 articulated Androids facing the booth, with lower-detail instanced parts and no hidden visor electronics. Half-beat offsets, individual bounce heights and seven gesture choices mix pumps on 1 and 3, raised arms, breakdown sway and three phones. Eased impact and sustained loudness bring different pockets of the crowd up. The 117 Alice instances farther back lean, turn and bounce in staggered, tighter ranks.
- The audience is outside the reflected draw range. I found no duplicate additive crowd draw. The old material had a broad coloured rim over front-lit bodies, a likely source of the fringe. The new opaque silhouettes have tiny ambient light and a narrow grazing rim facing the LED wall. Depth-tested wall and floor spill light the gaps. Reduced club bloom from 0.60 to 0.36. The referenced club PNG was unavailable here. Check the shoulder crop, thin outlines at 1080p, separation between rows and the DJ's visibility during a drop. Measure against **1.0 ms** with all 162 present.
- **Robot Rave** (`robot_rave.rs`, `robot.rs`, scene stub). Seven staggered two-bar routines blend over half a beat. Toprock, running man, half-beat robot holds with 60 ms transitions, arm wave, shuffle, one-beat freeze, windmill, six-step and tuck jump use full-body IK. Breakdowns use slower grooves. A drop starts a bar of power moves. In the last bar of every eight the centre takes a rotating solo while the others step back and clap. The sequencer uses the kit's continuous, non-reversing beat. Dancers adjust hip height for planted feet, turn toes in the air and constrain low elbows, knees and palms. Tension no longer slides their floor marks. Watch the freeze hand, scissoring legs, transitions into ground moves and cypher clearance at minimum spread.

### Audio and assets

- **Fluid** (`fluid.rs`). Each onset pushes once across a broad patch of the dyed ring. The emitter swings with the phrase, eased bass sets impulse strength and eased mids feed both the continuous jets and the decaying dye deposit. Check that a kick visibly turns the flow even after the canvas fills.
- **Lasers** (`lasers.rs`). The eased kick widens the fan by up to 15%. Onsets move the scan to the next bounded stop over 80 ms. Both sides of the four-bar formation morph use the same aim for beams, sheets and smoke. The existing laser name and stage tag keep distortion off. Check the sheet and cone through a morph on a real track.
- **Leviathan** (`leviathan.rs`, `leviathan.wgsl`). The leading fin tips bottom out on whole beats, with amplitude from eased bass and extra kick downstroke. The existing 0.75 s head-to-tail pulse now expands luminous spots. Camera bounds are unchanged. Check the downstroke against the track and the trailing spots at minimum zoom.
- **Kaleido** (`maps.rs`, `assets/native3d/HqGlass*.jpg`). The shader uses only RGB. Quality-95 JPEGs retain both 1024 × 1024 maps, sRGB sampling and linear-light mips. Combined size fell from 3,626,093 to 865,438 bytes. Unity originals are unchanged. Check fine coloured edges for compression.

### Verification

Added tests for post-IK hand and foot clearance, planted ankles, spin direction across tracker wrap and correction, freeze duration, cypher selection and laser timing. Extended the crowd, fluid and fin checks in `batch_tests.rs`. Rustfmt parsed the edits and both JPEGs decoded locally. Build, tests, Naga validation, real-track response, rendered appearance and GPU timings still need the owner's machine.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap robot_club_3d,robot_rave_3d,fluid_3d,lasers_3d,leviathan_3d,kaleido_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

## Round 15

- **Robot Club** (`robot.wgsl`, `robot_club.rs`). The old grazing cutoff left much less than a pixel on many heads, and the stage-facing mask rejected much of that. A wider warm palette rim now wraps the light from the wall around the visible contour, with a stronger contribution on the 45 articulated robots. Low haze accumulates with scene depth up to each visible surface. The existing two additive planes catch the light behind the last row and on the floor, with a little bounce on the undersides of the front figures. No additional draws. Check heads, bent elbows and fingers of light between rows against the floor in both sunset and rainbow. Check that the booth stays brightest and the club remains under 1 ms at 1080p.
- **Fringe** (`render.rs`, `snap.rs`, `common.wgsl`, `present.wgsl`). The final pass offsets red and blue radially even at zero dispersion. Robot Club now skips that default split in live output, snaps and thumbnails. Explicit dispersion and glitch settings still apply. Compare the outside silhouettes on and off a kick.
- **Fluid** (`fluid.rs`, `paint.wgsl`). Tripled the one-shot splat, widened its footprint and added a tank-wide circulation impulse with zero normal velocity at the walls. The old speed clamp of 2 UV/s would have clipped the stronger jet. The Fluid kernels allow 8 and brake fast currents before the next hit. Slow drift keeps the Flow life control. Marble uses separate kernels. Check the first frame of the turn and the separation between successive kicks after the dye fills the tank.
- **Lasers** (`lasers.rs`, `rx.rs`). A 32 ms onset attack opens the fan by up to 25%, with a return to about 5% of the added motion in 250 ms. The cubed eased kick carries the tail. This drives both sides of the formation morph, including the smoke bake. The scan still steps over 80 ms. Check that the fan opens promptly and recovers between hits.
- **Leviathan** (`leviathan.rs`, `leviathan.wgsl`). The same onset drives a broader downstroke across the fins, adding 4 m at full default throw, and launches the travelling spot ripple. The lens follows the projected resting outline at roughly 45% width at default zoom, with vertical clearance on turns. The initial side view projects to about 44% including the tail sway. The lens ignores kick displacement and keeps the existing eye clearance checks. Watch for clipping at minimum zoom and through a bank.

### Verification

Traced `hits4.x` through the native feed, pulse detector and show frame into the compute and draw inputs. With `TRIPPIN_RX_DEBUG=1`, filter stderr for `native_rx` to compare the hit, onset and eased kick with Fluid's XY impulse and circulation, Lasers' fan multiplier, scan and outer ray, and Leviathan's phase, amplitude, downstroke and field of view. The separate global `rx` lines precede per-show Reactivity. Disable logging before timing.

`batch_tests.rs` exercises the uniform path with two kicks above a nonzero floor, the laser release, fluid impulse and projected side view. The renderer test checks that the lens exception is scoped to the club. Rustfmt parsed the changed Rust. The club2 images were unavailable in this checkout. Build, tests, Naga validation, real-track firing and kick correlations, appearance and GPU times remain unverified here. Compare a frame strip across a logged onset as well as the motion correlation.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap fluid_3d,lasers_3d,leviathan_3d --snap-track <track> --snap-track-from 90 --snap-react 12 --snap-size 320x180
cargo run --release -- --snap robot_club_3d,fluid_3d,lasers_3d,leviathan_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

## Round 16

- **Robot Club** (`robot_club.rs`, `robot.rs`, `djbot.rs`, `robot.wgsl`). The animated heads now come from the same Ceramic, Chrome, Deco and Neon meshes as the rear crowd. The other two designs have shoulder hardware above the neckline. The 45 articulated robots have broader shoulder plates, collars, back plates and forearm shells over chrome joints. Both groups use the same wall rim, with a cool metal reflection and softer ceramic floor bounce. Kept the depth haze and lens settings. Moved the nearest row 2.2 m toward the stage, reduced its scale and raised the club camera. Check the shoulder crop at full tension, helmet seams and arm silhouettes during a drop, and the 1 ms crowd budget at 1080p.
- **Fluid** (`fluid.rs`, `paint.rs`, `paint.wgsl`). Kept the one-shot tank turn. The local jet radius went from 0.195 to 0.078 screen heights at default size, with a narrower dye pulse that decays twice as fast. Dye already in the water dissipates 30% more slowly. There was no velocity blur pass. Long straight backtraces and repeated bilinear sampling could stretch and soften the dye. Velocity and pigment now follow two midpoint steps through the projected current. Pigment uses Marble's bounded cubic filter only at the departure point. Curl now uses cell velocities before confinement converts the force back to UV units. The fastest jets roll off toward 2.2 screen heights/s before projection. Marble keeps its original kernels. Watch the leading turn, fine curls and filament edges after several bars of kicks. Recheck Fluid's GPU time and kick correlation.
- **Lasers** (`lasers.rs`, `lasers.wgsl`). Traced `hits4[0]` through the native pulse detector. `rx.kick_onset` starts the 32 ms throw and 80 ms scan step. The eased `rx.kick` also drives spread directly, now raised to 2.4 for the return. The fan opens up to 25% over the slow bass aperture. Both sides of the four-bar morph write the final directions to `g[32..116]`, consumed by the beam vertices, sheets and smoke bake. I found no disconnected input. Flat fans now hinge in opposite directions in elevation, and the upper and lower cones separate as they expand. Smoke keeps the same per-pixel sampling offsets between frames. Check the opening from the audience on each formation and through a morph.

### Verification

Set `TRIPPIN_LASERS_DEBUG=1` for a line per simulated second with formation, current and peak kick, onset count, current spread and range, and the largest angular step of the first projector's outer ray across all frames and on onset frames. `TRIPPIN_RX_DEBUG=1` still gives the per-frame multiplier and ray in `native_rx`. Disable both for timings. For the 60 Hz two-hit test input, the calculated first throw is 1.193× at onset, 1.246× the following frame and 1.019× after 250 ms. These are envelope calculations, not track measurements.

Extended the CPU checks for the helmet cut and clearance, both crowd finishes, compact dye pulse, fan opening and scanner timing, and actual outer-ray movement from eased kick alone across all formations. Rustfmt passed. The `polish_snaps/port15` images weren't available here. Builds, tests, shader validation, real-track logs, renders, correlations and timings still need the owner's machine.

## Round 17

- **Laser Tunnel 3D** is a new show. One projector draws a continuous closed surface, with an optional second scan at 63% radius. There are no individual beam draws. The 240 angular samples include every polygon and star corner. Each four-bar change blends corresponding points over one beat, including at beat wrap. The camera cuts between morphs, looking down the axis, across the cone from the audience and up from below. Sheet visibility falls to zero from 6 m to 3 m from the lens.
- **Music** (`src/native3d/laser_tunnel.rs`). Eased bass opens the tunnel. Each onset launches a smooth bulge down the 32 m cone. Rotation integrates the energy clock with a phrase-length reversal. Tension tightens and accelerates the scan. The native impact envelope already has the quarter-second attack and widens the cone while bringing in the inner surface. Calm returns to one soft, slow circle. The show controls are Opening, Smoke, Rotation and Laser power.
- **Smoke and light** (`private.rs`, `pass.rs`, `shaders/native3d/laser_tunnel.wgsl`). Reused the unmodified `lasers.wgsl` fixture and depth-limited march. The tunnel's extra WGSL module is embedded like the particle kernels. It bakes 96 × 32 × 120 voxels of density, light scattered from the sheets and soft interior spill. The bake and surface read the same outline and wave profile. Drifting haze banks reveal the cross section from inside. The surface samples that density and the march's fine noise. Shared vertex normals keep the white grazing highlights smooth. No changes to the existing laser show's code or assets.
- **Registration** (`mod.rs`, `show.rs`, scene stub and three scene JSON files). The name selects clean effects and suppresses flight strobes. The closed tag vocabulary uses stage, neon, geometric and driving. Club and laser appear in the catalog. Energy 0.65 is an estimate pending measurement. Marked heavy like Lasers 3D.

### Verification

Added CPU tests for continuity at all eight transitions, near-lens fade using the uploaded thresholds, camera clearance, travelling kick crests, drop nesting and calm. Rustfmt parsed the edits. Checked JSON, tag vocabulary and shader binding slots. Sampled camera paths stayed at least 8.65 m from the aperture. Build, tests, Naga validation, visual checks and GPU times remain pending. At 1080p check for a closed contour without spokes or a seam, especially on square corners and the spinning star. Check the low shot for a sheet crossing the lens, and the axial shot for distinct nested outlines in the smoke. Time the double scan against 1.3 ms.

```
cargo test --release
cargo run --release -- --check-shaders
cargo run --release -- --snap laser_tunnel_3d --snap-size 1920x1080 --palette sunset --snap-bench 120
```

## Round 18

- **Dark air** — `laser_tunnel.wgsl`, `laser_tunnel.rs`, `private.rs`. The tunnel now has its own depth-limited smoke march. The old march added palette light in every cloud and the tunnel bake lit the interior. The new 96 × 64 × 120 volume stores signed radial offsets from both shells and drifting density. Each segment integrates a soft profile within 5 cm of a shell crossing, with fine noise for wisps. Empty air adds zero light. The projector still uses the unchanged `lasers.wgsl`. Rebuild to pick up the embedded tunnel shader.
- **Thin walls** — The additive surface uses a clamped reciprocal view cosine with a low face-on contribution. Screen derivatives size the hot silhouette and the narrow cross sections visible from inside to roughly 1–3 pixels. Reduced the scene stub's bloom from 0.52 to 0.16.
- **Seams** — At the opening axial pose the floor's far edge projects to row 741 of 1080 and the 11 m truss to row 523. These match the reported heights. There was no mirror floor. Removed the room slabs and truss, centred the volume vertically around the aperture and faded the sheet before its bounds. Only the projector writes depth. All camera paths, including the low shot, are unchanged.
- **Kick** — Eased bass varies opening by 10%. Each onset launches a 15% radial bulge with a 45 ms attack. Its bright crest travels at 44 m/s and follows the continuous wave position between mesh samples. Illumination is local to the crest. Added CPU checks for the bass range, projector-only geometry, crest position, amplitude and cut reset.

Rustfmt passed. Checked shader bindings against the pass layouts and checked the halo integral numerically across different step counts. The tunnel PNGs were unavailable here. Build, tests, Naga validation, real-track response and timings remain unverified. At 1080p check for dark gaps and no horizontal seams on axis, both silhouette edges through the side shot, and a distinct outward ripple on the low purple shot. Compare single and double scans against 1.3 ms.

## Round 19

Round 17 lit the entire fog bank and the inside of the cone. Warm palette spill obscured the sheet. Round 18 darkened the room but drew bright contours at regular depths and left very little light on the intervening smoke. That made the outlines look drawn. Both versions lacked the falloff from a brilliant source and the saturated colour and rolling, broken wisps that give the 2D laser shows their character.

- **Light path** — `laser_tunnel.wgsl` divides each swept shell into closed cells bounded by the two chords at successive depths. The GPU rasterizes entry faces and intersects each camera ray with the exit planes and opaque scene depth. The path is exact for this piecewise planar outline, including star recesses and the moving kick bulge. The circle uses 120 chords. The shell is 3.8 cm thick in the radial profile. Long grazing paths collect more light. There are no contour lines or room-wide fog pass.
- **Smoke** — The 96 × 64 × 120 bake now holds drifting bank density and flow, independent of scan rotation. The shader integrates 2–8 samples per clipped interval. It adds two finer scales of the renderer's 3D noise at each sample, using the contrast and domain warping from `smoke2d`. The sheet fades with distance from the aperture. The kick still moves the surface and locally strengthens its scattered light. The only shutter pattern is a faint angular modulation.
- **Projector** — `laser_tunnel.rs` adds Laser colours, on by default even with an old four-control preset. RGB and two-diode combinations follow the existing one-beat morph. Set it to zero for the global palette. A small white-hot core and six diffraction spikes follow the projected aperture. Bloom is 0.42. All camera paths, formation timing, breathing, 15% kick displacement and the 3–6 m lens fade are unchanged. The separate `lasers_3d` show is untouched.

Added tests for saturation during morphs, the palette control and the narrowest inner wall. Rustfmt passed. Checked binding slots and compared summed cell path lengths with direct analytic square-shell clipping for 384 rays across the three camera positions. These were independent numerical checks. The sandbox denied access to the requested `polish_snaps` folders and the read approval failed. The diagnosis uses the supplied render descriptions and shader review.

Rebuild for the embedded WGSL. Check the sunset palette with Laser colours at 1, including a side shot of a double scan, the axial view through the drifting smoke and the low shot. Look for clear gaps in the smoke, a continuous bright grazing rim, no facets or repeated rings, and no room glow at Smoke 0. Build, unit tests, Naga validation, appearance, real-track response and the 1.3 ms budget at 1080p remain unverified here.

## Round 20

- **Axial views only** — `laser_tunnel.rs` sends the projected rim scale in `g[25].x`, zero for the side and low cuts. Those keep Round 19's smoke, colours and path gain. The camera, aperture flare, scan, bass breathing, kick wave and formation timing are unchanged.
- **Exposure** — `laser_tunnel.wgsl` compresses grazing paths above 6 cm with a square root. It derives the gain from the full slab so crossing a cell boundary doesn't reset it. A broad falloff follows each projected outline, leaving a dark gap between the source and the smoky rim. With Laser colours on, the red axial double now has a dimmer cyan inner scan. Its gain is 38% of the outer scan's before path length and density.
- **Air** — Axial drift runs at 30% speed. Large banks determine where the gaps are. One soft Perlin sample adds wisps within those banks, saving one noise lookup per integration step on axis. No extra passes.

Extended the saturation test and added a cut sequence covering drift, rim placement and double colours. Rustfmt passed. An independent numerical check of 495 circular double scans with uniform smoke found a trough between the two peaks across the sampled camera offsets, openings and bass levels. This checks the exposure profile only.

The sandbox blocked access to `polish_snaps/tunnel3` and read approval failed. Rebuild for the embedded shader and compare frames 0, 3 and especially 4 for slow haze, an open centre and separate colours through the kick. Compare the side and low cuts to Round 19. Build, tests, shader validation, renders and the ~0.36 ms timing at 1080p remain unverified here.

## Overnight round 1

Laser Tunnel now stays on the projector. Removed both the side cut and the low cut, which looked up across the wall. The Round 20 axial path keeps its lateral and distance drift and adds a slow six-degree roll on the energy clock. Removed the unused oblique smoke and colour branches. The camera test now samples all 128 beats for centring, clearance and continuity. Check the former cuts at beats 24 and 88 and the double scans during the roll.
