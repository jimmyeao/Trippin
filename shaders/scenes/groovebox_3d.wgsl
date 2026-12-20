// @native groovebox
// @title Groovebox 3D
// @bloom 0.6
// A sixteen-step drum machine plays the beat as the keys dip and the instrument selector turns.
// Drawn by Trippin's own 3D renderer (src/native3d/groovebox.rs, shaders/native3d/booth.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
