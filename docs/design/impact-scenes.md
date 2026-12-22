# Impact scenes

Nine native 3D shows share the instanced materials in `shaders/native3d/impact.wgsl`.
The Rust scene order and the material IDs in `src/native3d/impact/mod.rs` must match
the shader constants. Geometry is built at startup for each show. Each frame
updates the transforms, lighting, camera and eased music inputs. The four most
recent kick ages reset on a cut. Auto energy values are hand-set.

| Scene | What to watch | 1080p ms/frame | Kick r |
| --- | --- | ---: | ---: |
| The Leviathan Engine | Three tracks turn around the sun. The kick releases the inner latches first. | 0.29 | 0.71 |
| Liquid God | Watch reflections cross the eyelids and lips. The mid band approximates vocal energy. | 0.27 | 0.50 |
| The Reactor | A build pinches the plasma and draws the coils together. The arc endpoints follow the innermost coils. | 0.38 | 0.52 |
| Shard Storm | The 2,400 glass fragments contract during a break and fan out on the drop. | 0.60 | 0.57 |
| Infinity Cathedral | Four beam formations cross a mirrored nave. The kick widens the sweep and extends the light strips. | 0.45 | 0.28 |
| Chrome Serpent | The head leads each S-curve down the body. Bass drives the pace, kicks lift the neck and each row of scales tilts to its own frequency. | 0.22 | 0.21 |
| The Singularity | Each of 13 layers twists to its band. The 2,197 blocks scatter on drops and on a 32-beat cycle during steady drums. | 0.36 | 0.25 |
| Neon Downpour | Kicks alternate between sides at varying depths. Smaller rain impacts continue between kicks. Each crown and its ripple share a landing point. | 0.24 | — |
| Gravity Well | Five streams of molten droplets spiral inward while kick waves travel outward across the disk. | 0.64 | 0.40 |

Timings use 480 frames per scene with the Sunset palette on an RTX 5070 Ti
under Windows and Vulkan. Kick r measures how closely frame changes follow
bass hits. These values come from a 12-second run at 320×180 starting 15
seconds into an excerpt of the Niels van Gogh and Thomas Gold remix of
*Silence* that starts at 75 seconds. The measurements cover one musical
passage. The M2 still needs a separate performance check.

The Neon Downpour frame time was measured again after adding multiple splashes. Its original
kick correlation of 0.38 applies only to the single central splash.

## Reproduce the render checks

Run from the checkout containing the new scenes with a release build.

```powershell
$scenes = 'leviathan_engine_3d,liquid_god_3d,reactor_3d,shard_storm_3d,infinity_cathedral_3d,chrome_serpent_3d,singularity_3d,neon_downpour_3d,gravity_well_3d'
$exe = '.\target\release\trippin.exe'
& $exe --snap $scenes --snap-size 1920x1080 --snap-bench 480 --palette sunset --snap-at 5
& $exe --snap $scenes --snap-size 360x640 --snap-calm 1 --snap-at 0.01,5,14 --snap-bench 0
& $exe --snap $scenes --snap-size 320x180 --snap-flash 12
& $exe --snap $scenes --snap-size 320x180 --snap-track $track --snap-track-from 15 --snap-react 12
```

Set `$track` to a local audio file for the last command. A full song and a
trimmed excerpt can give different results because the analyser sees
different lead-ins.
