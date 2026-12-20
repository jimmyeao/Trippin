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

## Round 3

Start with **Inner Weather** as the kick returns. Watch the blue and amber fibres compress around the pupil while the window reflection moves independently. Try **Vesper Quill** in a breakdown, then bring in the bass to see the shaft bow and the highlights travel across both sides.

| Scene | Status | 1080p ms/frame | Kick r | Beat × | Auto energy |
| --- | --- | ---: | ---: | ---: | ---: |
| `inner_weather` | New, rendered and measured | 0.16 | 0.67 | 1.42 | 0.61 |
| `vesper_quill_3d` | New, rendered and measured | 0.16 | 0.64 | 1.21 | 0.39 |
| `black_current` | Refined the glass contact line | 0.24 | 0.57 | 1.47 | 0.48 |
| `ember_meridian` | Filtered fine surface detail at the horizon | 0.28 | 0.63 | 1.22 | 0.71 |
| `escapement_3d` | Relit outer teeth and textured the backplate | 0.20 | 0.44 | 1.12 | 0.69 |
| `lyra_cascade_3d` | Separated the two glass highlights | 0.36 | 0.66 | 1.22 | 0.55 |

### Inner Weather

STVinMotion’s [OrnaMental](https://resolume.com/footage/OrnaMental) in Resolume’s Eye category suggested a single hypnotic centre. The original procedural macro in `shaders/scenes/inner_weather.wgsl` builds radial bundles, branching fibres, dark pits, amber flecks and contraction furrows. The pigment stays attached to the tissue under a glossy cornea with a split softbox reflection, Fresnel rim and GGX glint.

Eased kick and bass dilate the pupil. The spectrum bunches fibres locally, with much less displacement at the edge of the pupil to keep it round. The whole-mix and mid clocks steer the gaze on separate axes. The corneal reflection has a shorter excursion, giving the two layers parallax.

### Vesper Quill

The sheen across the folds of RAW Designs’ [DeepSilk](https://resolume.com/footage/DeepSilk) suggested a material whose colour changes with the angle of the fibres. A native 3D feather in `src/native3d/vesper_quill.rs` and `shaders/native3d/vesper_quill.wgsl` carries 720 curved strips along a shared shaft. Tangent highlights cross the barbs as they twist. Neighbouring roots join to prevent dotted gaps at phone size, while groups of tips separate in the wind.

Kick bends the shaft and rolls the vanes. Eased bass adds spread and the spectrum adjusts the length and lift along each side. Separate smooth clocks drive the camera arc, twist and travelling breeze. The feather turns upright in portrait. A Rust test checks that the kick leaves the camera and strip counts alone.

### Returning scenes and checks

- **Black Current** keeps the warm focal arc inside each lens so a smaller neighbour cannot cut it short. Tiny drops lose the hard white strip before it aliases.
- **Ember Meridian** rolls off small cells as they compress towards the limb. Darker patches break up the convection under the arcs.
- **Escapement** catches a grazing light on the outer wheels. Staggered circular polishing marks pick up cool fill behind their shadows.
- **Lyra Cascade** separates the lower caustic from the upper glint and softens the aperture rings outside the focal plane.
- **Laser Tunnel** is the runner’s comparison row. Its smoke leaves a deliberate dark centre around a visible source. It stays unchanged at 0.26 ms and kick r 0.35 in the supplied report.

Local Sunset checks used the same track and offset as round 1, with frames at 9, 20 and 31 seconds, 12 seconds of reactivity at 320×180 and separate 360-frame timings at 1080p on the 5070 Ti. Both new scenes also got portrait and first-frame checks. Energy is hand-set. None requires the heavy flag. All names are original. Release build and shader validation passed. The sandbox passed 370 tests with three ignored. Seven loopback tests need the unrestricted runner. Check the fine iris fibres and feather edges under stream compression. M2 performance remains unmeasured.
