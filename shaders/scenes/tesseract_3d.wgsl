// @native tesseract
// @title Tesseract 3D
// @bloom 0.6
// Two nested hypercubes of laser light turn through six planes and fold through themselves with the bass.
// Drawn by Trippin's own 3D renderer (src/native3d/tesseract.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
