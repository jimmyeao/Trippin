// @native gobo
// @title Gobo Projectors
// @bloom 0.6
// Gobo projectors: three club stage projectors hung over a wet concrete floor throw patterned beams through drifting smoke, their stencils landing on the floor and wall as real light; the pattern changes on the bar, widens with the kick and turns with the music.
// Drawn by Trippin's own 3D renderer (src/native3d/gobo.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
