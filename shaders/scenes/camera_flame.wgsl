// @title Camera Flame
// @bloom 0.7
// @tonemap agx
// @no-dancer
// Camera Flame: the DJ on the webcam (Settings > Camera), cut out of the
// room and on fire, mirrored like a selfie. Flames lick up off the body in
// tongues that waver and break, running white-hot at the outline through
// yellow and orange to red, and light the figure from its edges. The bass
// makes the flames taller and each kick throws them higher (shape), the
// mids churn them sideways (motion), and their lean swings the other way
// each phrase. Only in rotation while a camera is sending frames.

// Its controls (Perform > scene controls): u.roto4 = height, heat,
// turbulence, body; u.roto5.x = palette.

// How much of the person is at a screen uv (the camera mirrored); lod > 0
// reads the blurred mask (the camera's mip chain blurs its alpha too).
fn body(uv: vec2<f32>, lod: f32) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(cam_tex, samp, vec2<f32>(1.0 - uv.x, uv.y), lod).a;
}

// Blackbody-ish: dark red -> red -> orange -> yellow -> white as h climbs.
fn fire_ramp(h: f32) -> vec3<f32> {
    let x = clamp(h, 0.0, 1.5);
    return vec3<f32>(
        smoothstep(0.0, 0.35, x) * 1.2,
        smoothstep(0.25, 0.75, x) * 0.85,
        smoothstep(0.65, 1.2, x) * 0.7,
    ) * (0.35 + 0.9 * x);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let asp = aspect();
    let t = u.time;
    // How far the flames reach (uv): the bass makes them taller, a kick
    // throws them higher.
    let reach = 0.2 * max(u.roto4.x, 0.05) * (0.75 + 0.5 * u.pres4.x + 0.5 * kick_swell());
    let turb = u.roto4.z * (0.6 + 1.4 * u.lvl4.y);
    let lean = 0.35 * sin(u.clock4.x * 3.14159265 / 32.0);

    // The flame: the blurred body below this pixel, looked for along a
    // wavering path (the noise climbs with the flame, so the tongues travel
    // up), fading with the distance it has to reach.
    // Each pixel starts its steps at a blue-noise offset: on a fixed grid
    // the steps showed as stacked copies of the silhouette.
    let jit = bluen(in.pos.xy);
    var heat = 0.0;
    for (var k = 0; k < 14; k++) {
        let f = (f32(k) + jit) / 14.0;
        let n = noise(vec2<f32>(uv.x * asp * 6.0, (uv.y + f * reach) * 6.0 + t * 2.6)) - 0.5;
        let off = vec2<f32>((n * 0.14 * turb + lean * 0.04) * f, f * reach);
        let falloff = (1.0 - f) * (1.0 - f);
        heat = max(heat, body(uv + off, 2.5) * falloff);
    }
    // Carved into tongues by noise rising faster than the flame.
    let tq = vec2<f32>(uv.x * asp * 10.0, uv.y * 3.0 + t * 3.4);
    let tn = 0.6 * noise(tq) + 0.4 * noise(tq * 2.3 + 11.0);
    heat *= smoothstep(0.32, 0.85, tn + heat * 0.35);
    heat *= u.roto4.y * (1.0 + 0.35 * u.hits4.x);

    let pc = palette(fract(0.1 + heat * 0.4));
    let flame = mix(fire_ramp(heat * 1.25), pc * pc * heat * 2.0, clamp(u.roto5.x, 0.0, 1.0));

    // The person: the camera dimmed by the Body control, lit by the flames
    // round its edge; the flames show over the body only faintly.
    let me = smoothstep(0.35, 0.65, body(uv, 0.0));
    let cam = untonemap(cam_lod(vec2<f32>(1.0 - uv.x, uv.y), 0.3));
    // Fire light only in a thin rim at the outline.
    let edge = smoothstep(0.55, 0.95, 1.0 - body(uv, 2.0));
    let person = cam * (0.15 + 0.85 * clamp(u.roto4.w, 0.0, 1.0)) * 0.8 + fire_ramp(0.7) * edge * 0.6 * u.roto4.y;
    let col = mix(flame, person + flame * 0.25, me);
    return vec4<f32>(finite(col), 1.0);
}
