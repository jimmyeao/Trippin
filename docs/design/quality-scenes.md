# Quality scenes

## Round 1

Start with **Black Current** on a melodic passage that brings the kick back in. Look through the largest drop as the gold vein passes underneath. Then try **Escapement** on a steady four-on-the-floor section. The pink coil should tighten against the much slower brass train.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `black_current` | Built, rendered, awaiting owner review | 0.21 | 0.57 | 1.47 | 0.48 |
| `escapement_3d` | Built, rendered, awaiting owner review | 0.20 | 0.47 | 1.13 | 0.69 |

Local release measurements on the RTX 5070 Ti with Vulkan and Sunset. Timing uses 480 frames per scene at 1920×1080. Reactivity uses a separate 14-second 320×180 run of the *Silence* remix by Niels van Gogh and Thomas Gold, starting the track feed at 90 seconds. Kick r measures the correlation of frame-to-frame luminance changes with bass hits. The automatic run may sample a different passage. Both scenes are below the 0.8 ms heavy threshold. Auto energy is hand-set as in the [overnight run](new-scenes-from-research.md).

### Black Current

**Reference.** Chromosoom’s [AnalogueLiquids](https://resolume.com/footage/AnalogueLiquids) for Resolume uses tangible oils and ink. The detail worth carrying over is the difference in scale between a drop rolling across the frame and the tiny suspended particles inside its reflection. The separate band clocks and hits in the [Synesthesia research](competitor-research.md#synesthesia) suggested how to keep that motion alive between kicks.

**Design.** An original procedural macro shot in `shaders/scenes/black_current.wgsl`. Two opposing eddies fold a ribbon of palette pigment, champagne foil and fine flecks into blue-black ink. Each convex lens magnifies that same flow. Fresnel edges, a GGX highlight, reflected strip lights and a warm crescent describe its curvature. The soft shadows accumulate independently so the nearest tiny bead cannot cut a polygon out of the large drop’s shadow.

**Music.** Eased kick and bass shear the pigment, tighten the eddies and stretch the largest lens along one axis while compressing the other. The whole-mix clock carries the lenses. The bass and mid clocks separately move the grain and the folds. Watch for shimmer in the fine gold dust after stream compression.

### Escapement

**Reference.** Ghosteam’s [BeatMachines](https://resolume.com/footage/BeatMachines) for Resolume pairs precise rhythmic machinery with a restrained colour scheme. The [Resolume research](competitor-research.md#resolume-avenue-arena-and-wire) suggested separating the continuous gear drive from the transient response of the balance.

**Design.** A native 3D watch movement in `src/native3d/escapement.rs` and `shaders/native3d/escapement.wgsl`. A forked brass balance sits above a nine-turn spring and three bevelled gears. Ruby bearings, cut screw slots, circular brushing and strip reflections catch the light at different angles. The backplate receives soft wheel and spoke shadows from the same shaft positions and angles used for the meshes. The camera starts on its own path and favours the nearer bearing at the ends of the orbit.

**Music.** Eased kick winds the balance and pulls the coils inward. Fast bass adds travel, and the eased spectrum sets the length of 96 bezel marks. The smooth bass clock drives the orbit and the 48-tooth wheel. Both 32-tooth wheels turn in the opposite direction at 1.5× speed. A slower mid-band swing changes the balance’s resting angle and the strip reflection. In portrait, the central bezel stays in frame and the outer gears extend beyond the sides by design.

**Checks.** Rust tests cover tooth spacing and phase, mesh winding, and camera clearance at 128 points in the orbit for 16:9 and 9:16. Both scenes have tags, catalogue descriptions and energy entries. Both suppress only the default radial colour split so the fine edges stay intact with explicit lens settings still available. Owner playback and M2 timing remain open.

## Round 2

Try **Lyra Cascade** first on a vocal build. Look along the brightest row as the focus passes through it. For **Ember Meridian**, watch the separation between the two tallest loops just as the kick returns.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `lyra_cascade_3d` | New, rendered and measured | 0.37 | 0.65 | 1.22 | 0.55 |
| `ember_meridian` | New, rendered and measured | 0.28 | 0.61 | 1.21 | 0.71 |
| `black_current` | Refined refraction and highlights | 0.23 | 0.57 | 1.47 | 0.48 |
| `escapement_3d` | Refined bearings, rim and contact shadows | 0.20 | 0.46 | 1.13 | 0.69 |

### Lyra Cascade

Laak’s [LightLines](https://www.resolume.com/footage/lightlines) suggested using the overlap of coloured lines to describe space. Here a suspended chandelier carries 2,304 glass drops in twelve rows. Near and distant beads spread into soft discs while the in-focus row resolves into individual rims, glints and caustics. Thin reflections are filtered at screen resolution. The same native 3D curve positions each fibre and its tip.

The eased spectrum sets payout along the rail. Kick lifts and swings the fringe while bass bends its profile. Independent bass and mid clocks carry the wave, shift the focal plane and move the camera on its own arc. The rail stays fixed. The tips ease into the ends of their travel to leave room below the lowest row.

### Ember Meridian

FixPix’s [Planets](https://resolume.com/footage/Planets) suggested bringing a stellar surface close enough to see its texture. This procedural scene projects convection cells onto a rotating sphere. Above its curved horizon, multiple layers of fine strands follow arched magnetic fields. White-hot knots separate from the cooler red gas. The two outer loops have independent heights, inclinations and flow directions.

Kick stretches the main arch and bass spreads its footpoints. Spectrum bins set the height of the small jets along the horizon. The whole-mix clock steers the view, the bass clock advects plasma along the loops and the mid clock evolves the surface grain.

### Returning scenes and checks

- **Black Current** now shows an inverted return of the gold seam inside each lens. The reflected strip varies with the bead’s position and the smallest flecks soften where the flow compresses.
- **Escapement** now reveals the spindle beneath the ruby, catches light on its far facets and seats the screws in machined recesses. The front bezel casts a shadow over the rear teeth.
- **Build repair.** The automatic run stopped before rendering because CMake cached a deleted Vulkan SDK. The vendored Windows Whisper build refreshes the Vulkan discovery entries on configure. A separate stale-cache reproduction found the current SDK after the change. Local release compilation used Ninja and an installed libclang. Shader validation passed. Seven loopback socket tests still need the unrestricted runner.
- **Review basis.** Local Sunset renders at 9, 20 and 31 seconds on the same track and offset as round 1. Timings use 360 frames at 1080p on the 5070 Ti. Reactivity uses 14 seconds at 320×180. Auto energy is hand-set. No scene needed the heavy flag. Check the fine strands and solar grain after stream compression. Owner playback and M2 measurements remain open.
