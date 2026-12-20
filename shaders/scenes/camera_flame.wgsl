// @title Camera Flame
// @bloom 0.44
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
    let t = u.clock4.z * 0.13 + u.time * 0.16;
    let kick = rx_kick();
    let reach = max(u.roto4.x, 0.05) * (0.14 + 0.11 * rx_bass() + 0.22 * kick);
    let turb = u.roto4.z * (0.68 + 1.1 * rx_mids());
    let lean = 0.28 * sin(u.clock4.x * TAU / 64.0);

    // Advect two scales of flame together. A lateral search as well as a
    // vertical one lets tongues peel off upright arms and legs.
    let q = vec3<f32>(uv.x * asp * 2.4, uv.y * 0.95 + t, t * 0.34);
    let roll = tnoise(q);
    let curl = tnoise(q * 2.8 + vec3<f32>(roll.b, 0.0, t * 0.2));
    let wind = (roll.b - 0.5) * 1.9 + (curl.g - 0.48) * 0.55;
    // The head is often near the top crop. Throw the front sideways
    // along the arms too, so a kick survives that crop.
    let side = (0.025 + 0.195 * kick) * turb / asp;
    var heat = 0.0;
    for (var k = 0; k < 12; k++) {
        let f = (f32(k) + 0.2) / 12.0;
        let rise = f * reach;
        let plume = tnoise(q + vec3<f32>(0.0, rise * 1.65, f * 0.18));
        let shift = (lean + turb * (wind + 1.6 * (plume.b - 0.5))) * rise / asp;
        let p = uv + vec2<f32>(shift, rise);
        let dx = vec2<f32>(side * (0.12 + 1.6 * sqrt(f)) * (0.8 + wind), 0.0);
        let mask = max(body(p, 2.0), 0.8 * max(body(p + dx, 2.4), body(p - dx, 2.4)));
        heat = max(heat, mask * (1.0 - f) * (1.0 - f));
    }
    let fuel = roll.g * 0.68 + curl.a * 0.32;
    heat *= smoothstep(0.34, 0.79, fuel + heat * 0.33);
    let alpha = body(uv, 0.0);
    let me = smoothstep(0.34, 0.66, alpha);
    // A narrow hot seam lights the inside of the outline. Keep the camera
    // image in shadow so an arm crossing the torso still reads as skin.
    let edge = 1.0 - smoothstep(0.48, 0.97, body(uv, 3.0));
    let h = mix(heat * 1.32, edge * 0.89 + heat * 0.055, me) * u.roto4.y;
    let pc = palette(clamp(0.06 + h * 0.76, 0.0, 1.0));
    let flame = mix(fire_ramp(h), pc * pc * h * 1.9, clamp(u.roto5.x, 0.0, 1.0));
    let cam = cam_lod(vec2<f32>(1.0 - uv.x, uv.y), 0.3);
    let person = cam * (0.08 + 0.9 * clamp(u.roto4.w, 0.0, 1.0));
    return vec4<f32>(finite(flame + person * me), 1.0);
}
