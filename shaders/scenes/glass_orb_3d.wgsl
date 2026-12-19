// @native glass_orb
// @title Glass Orb
// @bloom 0.6
// Glass orb: a clear glass sphere hanging over a black mirror floor with five neon rings turning inside, re-forming every four bars into bands, a globe, a gyroscope or a bullseye, each ring drawing round with its band.
// Drawn by Trippin's own 3D renderer (src/native3d/glass_orb.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
