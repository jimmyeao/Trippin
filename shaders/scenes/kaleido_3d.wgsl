// @native kaleido
// @title Kaleido 3D
// @bloom 0.6
// Tumbling backlit stained glass folds into mandalas and repeating triangles.
// Drawn by Trippin's own 3D renderer (src/native3d/kaleido.rs, shaders/native3d/kaleido.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
