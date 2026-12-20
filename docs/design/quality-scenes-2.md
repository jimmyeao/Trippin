# Quality scenes, second set

## Round 1

Two of ten scenes are ready for review. Start with **Malachite Coil** on a steady kick to see the scales rise in sequence. Switch to **Opal Narrows** on a breakdown and watch the crystal pocket contract while the polish keeps catching light.

| Scene | Idea | Shape | Motion | Energy | 1080p ms/frame | Kick r | Status |
| --- | --- | --- | --- | ---: | ---: | ---: | --- |
| `malachite_coil_3d` | A close pass along a winding serpent in emerald, blue and gold enamel. | Eased kick deepens the bend, thickens the body and lifts the scales. Mids and four eased spectrum regions vary the lift around the body. | The bass clock carries a wave down the spine. The full-band clock rolls each section and moves the camera along a gentle arc. | 0.77 | 0.18 | 0.50 | Built and previewed |
| `opal_narrows` | A slice of agate with translucent bands, gold seams and a hollow lined with quartz. | Eased kick and bass open the hollow. Three eased spectrum bins shape the lip across the stone. | The bass clock rocks the slice, eased mids tilt it and the mid-high clock moves a ripple and the glints across the crystal bed. | 0.50 | 0.18 | 0.63 | Built and previewed |

### Finish and checks

- **Malachite Coil** uses 2,184 overlapping scales on a continuous skin. The native vertex shader bends both layers together. Dark roots, fine growth lines, raised centres and narrow gold reflections separate adjacent scales. A test checks that a kick leaves the camera and geometry counts alone in both orientations.
- **Opal Narrows** uses a procedural mineral cross-section. Coarse quartz sits deeper than the fine crystals at the lip, so their reflections shift at different rates. The outer rind holds its outline as the inner bands move. The stone turns lengthwise for portrait output.
- Both scenes use fixed shader array indices. Each has tags, a catalogue entry and an energy rating from an isolated run of `--snap all --snap-energy` over the built-ins. Only the two new ratings were copied back.
- Local checks used an RTX 5070 Ti on Vulkan, 120 frames at 1920×1080 for cost and 12 seconds at 320×180 for reactivity on *Silence* starting 90 seconds into the track. Inspected sunset frames at 9, 20 and 31 seconds and synthetic 9:16 previews including cut-in.
- Release build and shader validation passed. The sandbox run passed 373 tests and ignored three. Seven localhost tests failed on socket access or timeouts and await the automatic run. M2 timing is unmeasured.

## Round 2

Four of ten scenes are ready for review. Start with **Gloaming Gill** to see light travel along the folds. Watch **Mercury Cadence** for a full eight beats. The 9, 20 and 31 second stills happen to catch the same end raised on this track.

| Scene | Work and response | 1080p ms/frame | Kick r | Status |
| --- | --- | ---: | ---: | --- |
| `malachite_coil_3d` | Filtered the gold lip and fine growth lines over each pixel to reduce broken highlights at grazing angles. Kept the original bend and lift. | 0.19 | 0.48 | Refined, previewed |
| `opal_narrows` | Added a displaced back edge, rough side bands and a narrow reflected gold line. The changing thickness makes the tilt easier to see while the quartz pocket opens. | 0.19 | 0.64 | Refined, previewed |
| `gloaming_gill_3d` | Low-angle view of a luminous chanterelle. Kick and bass spread the cap, kick and three eased spectrum regions lift local folds. The mid-high clock carries a ripple around the rim while the full-band clock guides the camera and drifting spores. | 0.19 | 0.54 | Built, previewed |
| `mercury_cadence` | Five polished weights on paired wires over black lacquer. The continuous beat grid passes the swing between ends. Bass and kick set the arc. Kick separates and counter-rotates the enamel inlays, with five eased frequency bins varying their width. | 0.26 | 0.41 | Built, previewed |

### Review notes

- The previous automatic run passed the build, all shaders and 380 tests with three ignored. Both original names stand. The third row, `laser_tunnel_3d`, is an existing scene. Its smoke outline is darkest in the blue square at 20 seconds but stays distinct. Left it unchanged and excluded it from the ten.
- **Gloaming Gill** uses 112 pleats on one native 3D surface with alternating short and long ribs. Fixed the winding that left holes in the first preview, lowered the cap and softened the broad highlights. A test verifies that the kick and spectrum reach the geometry without changing the camera or fold count.
- **Mercury Cadence** traces the neighbouring weight in each reflection and mirrors the assembly in the floor. Added visible support rails for portrait. Widening the bands alone left too little movement when the weights met. Opposing rotations and the coupled swing raised kick r from 0.20 to 0.41 without pulsing exposure.
- Local timings and real-track measurements use the Round 1 setup. Checked both orientations and additional points in the swing. All four shaders use fixed array indices. M2 performance awaits hardware testing.
- Both additions have catalogue entries and tags. An isolated built-in energy run rated Gloaming Gill 0.70 and Mercury Cadence 0.59. Local release build and shader checks passed, with 374 tests passing, three ignored and the seven localhost tests left for the automatic run.

## Round 3

Six of ten scenes are ready for review. Try **Amber Draw** first in portrait to see the bubbles travel through the main drop. On **Oxide Waltz**, watch how the tape follows the tension rollers and how the two reels turn at different speeds.

| Scene | Work and response | 1080p ms/frame | Kick r | Status |
| --- | --- | ---: | ---: | --- |
| `amber_draw` | Backlit wax cells with five suspended threads of honey. Eased kick and bass lengthen and thicken the central drop. Three eased spectrum bins stretch the smaller drops. Mid and full-band clocks steer the sway, refraction and drifting bubbles. | 0.30 | 0.64 | Built, previewed |
| `oxide_waltz` | Open-reel recorder with brushed aluminium, copper tape and twin needle meters. Kick opens the illuminated scales, swings the tension arms and moves the tape. Eased spectrum bins set the light visible through the reels. The full-band clock turns the reels at speeds matched to their winding radii. | 0.32 | 0.42 | Built, previewed |
| `gloaming_gill_3d` | Replaced the fine fluting at the narrow stem with broader fibres, a soft blue rim and reflected cap colour. Eased mids now widen the drift of the spores. | 0.19 | 0.54 | Refined, previewed |
| `mercury_cadence` | Spread the floor reflection along the lacquer grain, keeping the image sharper near each weight. Kept the swing and opposing inlay motion. | 0.33 | 0.41 | Refined, previewed |
| `malachite_coil_3d` | Overlapping gold rims and the curved silhouette stay distinct through the bend. | 0.19 | 0.48 | Reviewed, unchanged |
| `opal_narrows` | The rough side and polished face stay separated and the crystal pocket retains a dark centre. | 0.20 | 0.64 | Reviewed, unchanged |

### Review notes

- Round 2 passed the build, all shaders and 381 tests with three ignored. All names in this set are original. The comparison row `laser_tunnel_3d` still has a darker middle formation with a visible square and smoke, matching the previous sheet. Left it alone.
- **Amber Draw** uses a continuous liquid profile with curved normals, thickness-dependent absorption and two layers of trapped air. Smoothed the thread axes and joins to remove refraction seams, then filtered the narrow strip lights at grazing angles.
- **Oxide Waltz** separates the faceplate, winding, flange and hub in depth. Fixed the cutout mask, followed the tape tangent from each reel to its roller and blended the two lights behind the deck to remove a centre seam in portrait. The winding radii stay fixed for a seamless loop.
- Both additions use procedural shading and constant spectrum indices. The built-in energy pass rated Amber Draw 0.63 and Oxide Waltz 0.49. Both have catalogue entries and tags.
- Local RTX 5070 Ti timings use 120 frames at 1080p. Reactivity uses the same 12-second track excerpt as Round 1. Checked both orientations and the 9, 20 and 31 second track frames. Release build and shader validation passed. 374 tests passed with three ignored and seven localhost tests left for the automatic run. M2 timings remain unmeasured.

## Round 4

Eight of ten scenes are ready for review. Try **Vermilion Lock** in portrait on a driving section. Watch how the two rows of teeth meet behind the slider. Cut to **Borrowed Noon** as the drums ease off and follow the stream down to the moving crest.

| Scene | Work and response | 1080p ms/frame | Kick r | Status |
| --- | --- | ---: | ---: | --- |
| `vermilion_lock` | A copper zip parts midnight twill to reveal luminous silk. Eased kick and bass move the slider. Kick and mids widen the opening. The mid-high clock swings the pull tab and carries folds through the lining, with two spectrum bands varying their depth. | 0.24 | 0.57 | Built, previewed |
| `borrowed_noon` | An hourglass with turned brass collars and layers of coloured sand. Eased kick and bass deepen the funnel and raise the heap. The bass clock drives ripples through both beds. Mids bend the falling stream as the mid-high clock swings it across the crest. | 0.23 | 0.52 | Built, previewed |
| `amber_draw` | Partly filled comb cells now show a curved liquid surface catching a moving highlight. Preserved the drop profiles and sway. | 0.32 | 0.64 | Refined, previewed |
| `oxide_waltz` | Separated long and short meter ticks, widened the red zone and added a second glass reflection. Kept the reel and tension-arm motion. | 0.33 | 0.42 | Refined, previewed |
| `gloaming_gill_3d` | The rim and shadows between pleats hold through the change of viewing angle. | 0.19 | 0.54 | Reviewed, unchanged |
| `malachite_coil_3d` | Scale highlights follow the bend without obscuring the darker roots. | 0.19 | 0.48 | Reviewed, unchanged |
| `mercury_cadence` | Paired wires and weights remain distinct from the softened floor reflections. | 0.34 | 0.41 | Reviewed, unchanged |
| `opal_narrows` | The polished face, gold edge and recessed crystals remain distinct at all three angles. | 0.21 | 0.64 | Reviewed, unchanged |

### Review notes

- Round 3 passed the build, shader checks and 381 tests with three ignored. The four unchanged rows use those measurements. The existing `laser_tunnel_3d` comparison still shows a darker blue square at 20 seconds with visible smoke. It stays outside this set. All eight names are original.
- **Vermilion Lock** has staggered teeth, recessed stitches and a bevel around the opening in the pull tab. The zip turns lengthwise for portrait. **Borrowed Noon** uses a shorter refraction path for grains against the glass than for distant dust. This fixed a streak across the widest part of the bowl. The sand levels cycle for continuous playback.
- Both procedural shaders use fixed spectrum indices and preserve explicit lens choices. Both have tags and catalogue entries. The isolated built-in energy pass rated Vermilion Lock 0.78 and Borrowed Noon 0.24.
- Checked the four changed scenes at portrait cut-in and at 9, 20 and 31 seconds on the sunset track run. Local timings use 120 frames at 1920×1080 on the RTX 5070 Ti and the Round 1 reactivity setup. M2 performance remains unmeasured.
- Release build and shader validation passed. The local test run passed 374 tests with three ignored. Seven localhost tests were filtered out for the sandbox and remain for the automatic run.

## Round 5

All ten scenes are ready for review. Try **Nacre Vow** first where a quiet section gives way to a steady kick. The porcelain opens around the bowl while the mouth and foot hold the silhouette. On **Rosewood Hush**, follow the bronze strings across the sound hole. The portrait view turns the neck uphill and keeps the bridge in frame.

| Scene | Work and response | 1080p ms/frame | Kick r | Status |
| --- | --- | ---: | ---: | --- |
| `nacre_vow_3d` | A rotating cobalt vase in 77 curved pieces with a glazed scallop pattern and gold fracture faces. Eased kick and bass separate and twist the pieces. Three eased spectrum regions vary the opening as a wave travels around the bowl on the mid-high clock. The full-band clock turns the vase and guides the camera. | 0.16 | 0.60 | Built, previewed |
| `rosewood_hush` | Six strings above a rosewood guitar with an abalone rosette. Kick and bass set the pluck depth. Each string follows its own eased spectrum bin and swings at a different rate on the mid-high clock. The full-band clock moves the viewpoint and reflections. | 0.32 | 0.53 | Built, previewed |
| `borrowed_noon` | Confined the stream and impact spray to the glass, kept the radius positive beyond the caps and added finer moving grains to the pour. | 0.23 | 0.53 | Refined, previewed |
| `vermilion_lock` | Added fine silk strands that follow the folds, with cool reflections on the reverse. Filtered the weave where the folds compress. | 0.24 | 0.57 | Refined, previewed |
| `amber_draw` | The comb pools and hanging threads remain distinct against the changing background. | 0.31 | 0.64 | Reviewed, unchanged |
| `gloaming_gill_3d` | The cap stays in view and the shadowed ribs converge cleanly at the stem. | 0.19 | 0.54 | Reviewed, unchanged |
| `malachite_coil_3d` | The bend reads clearly and the scalloped edges retain their highlights. | 0.18 | 0.48 | Reviewed, unchanged |
| `mercury_cadence` | The raised weight is on the right in all three samples. The reflections stay softer than the weights. | 0.32 | 0.41 | Reviewed, unchanged |
| `opal_narrows` | The central quartz pocket and rough edge retain their depth through the tilt. | 0.20 | 0.64 | Reviewed, unchanged |
| `oxide_waltz` | The reels stay in frame and the red meter zones remain visible at sheet size. | 0.34 | 0.42 | Reviewed, unchanged |

### Review notes

- Round 4 passed the build, shader checks and 381 tests with three ignored. The six unchanged rows use that report. The existing `laser_tunnel_3d` comparison retains its dark blue square and visible smoke at 20 seconds. It remains outside the ten. All ten names are original.
- **Nacre Vow** uses native 3D strips. Neighbouring edges share the same coordinates before separation. Reduced the travel at the neck and foot after the first preview. A test checks that the kick leaves the camera and geometry counts alone in both orientations.
- **Rosewood Hush** uses procedural shading. Limited opposite plucks so adjacent strings stay apart and filtered the reflections on the thin steel strings. The wood grain runs beneath the neck, inlay and bridge at different apparent depths.
- Both additions use fixed shader array indices and have tags and catalogue entries. The isolated built-in energy pass rated Nacre Vow 0.43 and Rosewood Hush 0.47.
- Inspected the four changed scenes in portrait and at 9, 20 and 31 seconds on the sunset track run. Also checked both new scenes in calm mode. Cost uses 120 frames at 1920×1080 on the RTX 5070 Ti. Kick correlation uses the Round 1 excerpt. M2 performance remains unmeasured.
- Release build and shader validation passed. Local tests passed 375 with three ignored. Seven localhost tests were filtered out in the sandbox and remain for the automatic run.
