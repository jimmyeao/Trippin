// @native laser_tunnel
// @title Laser Tunnel 3D
// @bloom 0.16
// @heavy
// A club laser wraps the audience in rotating tunnels of light through drifting smoke.
// Drawn by Trippin's native renderer before the scene pass.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
