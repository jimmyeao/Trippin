// @title Camera Outline
// @bloom 0.36
// @no-dancer
// Camera Outline: the webcam (Settings > Camera) traced as glowing lines of
// light: the DJ's own outline drawn in the palette, mirrored like a selfie,
// with trails streaming out from the centre. The lines thicken with the
// bass presence and swell on the kick (shape), ripple along a flowing field
// that the mids stir up (motion), and the hue drifts down the figure on the
// energy clock. Only in rotation while a camera is sending frames.

// Its controls (Perform > scene controls): u.roto4 = glow, detail, trails,
// ripple; u.roto5.x = stream.

// The camera's luminance at uv (mirrored like a selfie), at a blur level:
// tracing the sharp image scribbles hair, skin and sensor noise.
fn cam_l(uv: vec2<f32>, lod: f32) -> f32 {
    let c = cam_lod(vec2<f32>(1.0 - uv.x, uv.y), lod);
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let detail = clamp(u.roto4.y, 0.0, 1.0);
    let lod = mix(2.2, 0.3, detail);
    // The lines ripple along a flowing field; the mids stir it.
    let t = u.clock4.z * 0.05;
    let warp = vec2<f32>(
        noise(uv * vec2<f32>(6.0, 4.0) + vec2<f32>(t, 0.0)) - 0.5,
        noise(uv * vec2<f32>(4.0, 6.0) + vec2<f32>(0.0, t) + 7.0) - 0.5,
    ) * (0.003 + 0.024 * rx_mids()) * u.roto4.w;
    let q = uv + warp;
    // Sobel on the blurred luminance; the step (line weight) follows the
    // bass presence and the kick.
    let px = exp2(lod) * (0.58 + 0.38 * rx_bass() + 0.94 * rx_kick()) / vec2<f32>(1280.0, 720.0);
    let tl = cam_l(q + vec2<f32>(-px.x, -px.y), lod);
    let tc = cam_l(q + vec2<f32>(0.0, -px.y), lod);
    let tr = cam_l(q + vec2<f32>(px.x, -px.y), lod);
    let ml = cam_l(q + vec2<f32>(-px.x, 0.0), lod);
    let mr = cam_l(q + vec2<f32>(px.x, 0.0), lod);
    let bl = cam_l(q + vec2<f32>(-px.x, px.y), lod);
    let bc = cam_l(q + vec2<f32>(0.0, px.y), lod);
    let br = cam_l(q + vec2<f32>(px.x, px.y), lod);
    let gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
    let gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
    // Work in camera range. Inverting the display curve first made small
    // gradients on a white backdrop as strong as the silhouette itself.
    let g = vec2<f32>(gx, gy);
    let mag = length(g);
    let thr = mix(0.24, 0.045, detail);
    let edge = smoothstep(thr, thr + 0.25, mag);
    let slope = g.y / max(mag, 0.01);
    let phase = uv.y * 4.3 + 0.6 * slope - u.clock4.x * 0.16;
    let c = palette(0.5 + 0.46 * sin(phase));
    let ink = (c * c + vec3<f32>(0.04, 0.025, 0.09)) * (0.55 + 0.95 * smoothstep(0.5, 2.8, mag));
    let line = ink * edge * u.roto4.x;

    // Carry just the brighter of the new contour and its departing echo.
    // A stationary edge can stay on indefinitely without whitening out.
    let stream = (0.005 + 0.018 * rx_kick()) * u.roto5.x;
    let back = prev(0.5 + (uv - 0.5) * (1.0 - stream)) * clamp(u.roto4.z, 0.0, 0.95);
    let trail = back / (1.0 + 0.17 * max(back.r, max(back.g, back.b)));
    let room = vec3<f32>(0.002, 0.003, 0.012);
    return vec4<f32>(finite(mix(max(room, trail), line + room, edge)), 1.0);
}
