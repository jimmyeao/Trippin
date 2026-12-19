// @native neon_shapes
// @title Neon Shapes
// @bloom 0.6
// Neon shapes: four nested neon outlines standing over wet concrete, flipping edge-on from the inside out into a new shape on every bar (hexagon, circle, triangle, square, diamond, pentagon), growing on the beat and turning against each other.
// Drawn by Trippin's own 3D renderer (src/native3d/neon_shapes.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
