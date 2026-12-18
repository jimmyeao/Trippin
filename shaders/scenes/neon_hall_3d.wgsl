// @native neon_hall
// @title Neon Hall 3D
// @bloom 0.6
// Neon hall, native: a hall of brushed steel over wet concrete framed by ten neon-tube portals, the lit length of each loop following the spectrum and a wave of light running through them on every beat, travelling forward down the hall.
// Drawn by Trippin's own 3D renderer (src/native3d/neon_hall.rs,
// shaders/native3d/neon_hall.wgsl) into the scene target before the scene
// pass; this file only names it. fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
