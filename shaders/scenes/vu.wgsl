// @title VU
// @bloom 0.32
// Three recessed meters with independent falling needles of light.
// The green, amber and red zones stay on the same rungs in every palette.

fn vu_bank(q: vec2<f32>, level: f32, peak: f32, band: f32) -> vec3<f32> {
    let x = abs(q.x);
    let y = q.y * 24.0;
    let rung = floor(y);
    let local = fract(y) - 0.5;
    let a = abs(local);
    let aa = clamp(24.0 / (u.res_y * 0.83), 0.015, 0.14);
    let aluminium = vec3<f32>(0.23, 0.26, 0.32);
    // Signed distance to the inner lip of the milled slot.
    let edge = max(x - 0.73, (abs(y - 12.0) - 12.2) * 0.116);
    if edge > 0.0 {
        let groove = exp(-abs(edge - 0.038) * 90.0);
        let tick = (1.0 - smoothstep(0.035, 0.035 + aa, a)) *
            step(0.84, x) * step(x, select(0.91, 0.98, rung % 4.0 == 3.0)) *
            step(0.0, y) * step(y, 24.0);
        let rim = groove * (0.48 - 0.29 * q.x);
        let brush = 0.054 + 0.016 * sin(q.y * 7.0) + 0.012 * hash21(floor(q * vec2<f32>(5.0, 600.0)));
        return aluminium * (brush + rim + tick * 0.68);
    }
    if y < 0.0 || y >= 24.0 {
        return vec3<f32>(0.003);
    }

    let fill = smoothstep(-0.5, 0.5, level * 24.0 - rung - 0.5);
    let pin = (1.0 - smoothstep(0.15, 1.02, abs(peak * 23.0 - rung))) * smoothstep(0.0, 0.05, peak);
    var hue = mix(vec3<f32>(0.022, 0.74, 0.37), vec3<f32>(1.36, 0.46, 0.032), step(15.0, rung));
    hue = mix(hue, vec3<f32>(1.45, 0.043, 0.021), step(20.0, rung));
    hue = mix(hue, palette(band), 0.1);
    let face = (1.0 - smoothstep(0.36 - aa, 0.36 + aa, a)) * (1.0 - smoothstep(0.635, 0.68, x));
    let shine = exp(-abs(local - 0.23) * 22.0);
    let glass = vec3<f32>(0.016, 0.019, 0.026) * (1.0 + 1.6 * shine);
    let tube = hue * (0.82 * fill + 0.66 * pin) + vec3<f32>(0.23) * pin;
    let lamp = glass + tube * (1.1 - x * x - 1.4 * a * a + 0.28 * shine);
    return lamp * face + tube * 0.075 + vec3<f32>(0.002);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let treble = (spec_eased(0.71) + spec_eased(0.79) + spec_eased(0.89) + spec_eased(0.96)) * 0.25;
    let levels = clamp(vec3<f32>(
        0.78 * rx_bass() + 0.48 * rx_kick(),
        0.96 * rx_mids() + 0.29 * rx_snare(),
        0.85 * treble + 0.39 * rx_hats()), vec3<f32>(0.0), vec3<f32>(1.0));

    // Store all three heights in a single dark corner texel. Load it
    // without filtering, independent of the meter's bottom-up coordinates.
    let memory = finite(textureLoad(prev_tex, vec2<i32>(0, 0), 0).rgb) * 256.0;
    let valid = all(memory >= vec3<f32>(0.0)) && all(memory <= vec3<f32>(1.0));
    let peaks = max(levels, select(vec3<f32>(0.0), memory, valid) - vec3<f32>(u.dt * 0.46));
    if all(in.pos.xy < vec2<f32>(1.0)) {
        return vec4<f32>(peaks / 256.0, 1.0);
    }
    let slot = (in.uv.x - 0.5) / 0.258 + 1.5;
    let idx = u32(clamp(floor(slot), 0.0, 2.0));
    let q = vec2<f32>(2.0 * (slot - f32(idx)) - 1.0, (0.915 - in.uv.y) / 0.83);
    let col = vu_bank(q, levels[idx], peaks[idx], f32(idx) * 0.44);
    return vec4<f32>(finite(col), 1.0);
}
