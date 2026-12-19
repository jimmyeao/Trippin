// @native moving_heads
// @title Moving Heads
// @bloom 0.6
// Moving heads: a club rig of sixteen moving-head lights in a ring in the smoke firing beams in formations (a burst, a converging point, a fan, a travelling wave, crossing pairs, a tunnel), a new one every four bars, with a dimmer chase round the ring on every beat.
// Drawn by Trippin's own 3D renderer (src/native3d/moving_heads.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
