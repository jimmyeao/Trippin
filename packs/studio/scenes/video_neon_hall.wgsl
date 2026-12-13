// @bloom 0.55
// @title Neon Hall
// @video-lock
// A hall of brushed steel over wet concrete framed by neon-tube portals in amber and white, a wave of light running through them on every beat (a path-traced loop, locked to the bar). The kick lifts the
// tubes into a soft glare; the colour stays the footage's own (two colours, not the palette).

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let bp = u.beat_phase;
    let kick = smoothstep(0.0, 0.06, bp) * exp(-bp * 4.0) * (1.0 - u.calm) * (0.4 + 0.6 * min(u.hits4.x, 1.0));
    let phrase = sin(u.flow / 32.0 * TAU);
    let zoom = 1.04 + 0.02 * u.pres4.x;
    let pan = vec2<f32>(0.008 * phrase, 0.0);
    let base = vid_cam(in.uv, zoom, pan);
    // Glare from the tubes: their highlights smeared a little along x and y.
    var g = vec3<f32>(0.0);
    let len = 0.006 + 0.02 * kick + 0.01 * u.pres4.z;
    for (var i = 1; i <= 5; i++) {
        let o = f32(i) / 5.0 * len;
        let w = 1.0 - f32(i) / 6.0;
        g += (vid_hl(vid_cam(in.uv + vec2<f32>(o, 0.0), zoom, pan)) + vid_hl(vid_cam(in.uv - vec2<f32>(o, 0.0), zoom, pan))
            + vid_hl(vid_cam(in.uv + vec2<f32>(0.0, o), zoom, pan)) + vid_hl(vid_cam(in.uv - vec2<f32>(0.0, o), zoom, pan))) * w * w;
    }
    var c = untonemap(base) * (1.0 + 0.1 * kick);
    c += untonemap(g / 10.0) * (0.4 + 0.9 * kick);
    return vec4<f32>(c, 1.0);
}
