// @native lava
// @title Lava 3D
// @bloom 0.6
// @heavy
// Three glass lava lamps send molten wax rising through coloured liquid over a dark mirror.
// Drawn by Trippin's own 3D renderer (src/native3d/lava.rs, shaders/native3d/lava.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
