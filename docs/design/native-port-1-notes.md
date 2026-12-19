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
