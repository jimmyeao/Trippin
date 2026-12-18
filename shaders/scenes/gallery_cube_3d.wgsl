// @native gallery_cube
// @title Gallery Cube 3D
// @bloom 0.6
// Gallery cube, native: a bare concrete gallery with a wall of light, polished black spheres bursting out on every kick inside a turning chrome cube cage.
// Drawn by Trippin's own 3D renderer (src/native3d/gallery_cube.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_gallery_cube.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
