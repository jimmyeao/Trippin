// @native mirror_cubes
// @title Mirror Cubes
// @bloom 0.6
// Mirror cubes: a cube tiled in mirrors turns under two club pin spots, every tile throwing its own beam through the smoke and a sparkle onto the walls; the tiles burst off on the kick, scatter on a drop and drift apart in breakdowns.
// Drawn by Trippin's own 3D renderer (src/native3d/mirror_cubes.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
