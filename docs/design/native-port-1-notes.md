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
