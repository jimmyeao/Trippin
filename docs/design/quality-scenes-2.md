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
