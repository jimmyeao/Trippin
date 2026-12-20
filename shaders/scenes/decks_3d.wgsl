// @native decks
// @title Decks 3D
// @bloom 0.6
// Two direct-drive turntables spin at the track tempo while the mixer trades bass between channels.
// Drawn by Trippin's own 3D renderer (src/native3d/decks.rs, shaders/native3d/booth.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
