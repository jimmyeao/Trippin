// @native bulb_grid
// @title Bulb Grid 3D
// @bloom 0.6
// Bulb grid, native: a wall of glass bulbs in steel sockets over a wet floor, playing a new formation every four bars (ripples on the beat, a sweeping cross, the spectrum, a checker), lit bulbs pushing out of their sockets.
// Drawn by Trippin's own 3D renderer (src/native3d/bulb_grid.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_bulb_grid.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
