// Diffraction (accent layer): split-colour caustics sweep around the edges like light catching cut glass.
// On a portrait screen the glints travel vertically. The mids steer their
// separate sweeps and bass opens the fan of fine spectral edges.

fn glancing_light(p: vec2f, t: f32, hue: f32, aa: f32) -> vec3f {
    let x = p.x - 0.54 * sin(t);
    let slope = 0.30 + 0.26 * cos(t);
    let y = p.y + slope * x - 0.47 * x * x;
    let split = 0.038 + 0.06 * u.pres4.x + 0.09 * x * x;
    let d = y - (0.81 + 0.14 * cos(t * 2.) - 0.06 * rx_bass());
    let reach = 0.38 + 0.23 * u.pres4.y;
    let taper = bell(x / reach);
    let c = palette(hue);
    let edge = palette(hue + 0.22);
    let hot = x + 0.18 * sin(3. * t);
    let glint = bell(hot * 17.);
    let w = max(0.004, aa);
    // A soft one-sided band, a white grazing reflection and a separate
    // secondary image. No full-frame tint or hard cut at the light's ends.
    let band = bell((d - 0.38 * split) / (0.42 * split));
    let core = bell(d / w);
    let ghost = bell((d - split) / (w * 1.45));
    let body = mix(c, edge, smoothstep(0., split, d));
    let wash = 0.22 * bell(d * 7.0) + 0.36 * band;
    let rim = mix(c, vec3f(1.), 0.35) * core * (0.83 + glint);
    return taper * (body * wash + rim + edge * ghost * 0.65
        + (c + 0.4) * glint * bell(d * 23.));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = in.uv * 2. - 1.;
    let q = select(p, vec2f(-p.y, p.x), aspect() < 1.);
    let aa = 2.4 / min(u.res_x, u.res_y);
    let t = u.clock4.z * (TAU / 32.);
    let upper = glancing_light(vec2f(q.x, -q.y), t, 0.08, aa);
    let lower = glancing_light(vec2f(-q.x, q.y), t + 1.73, 0.55, aa);
    return vec4f(finite(upper + lower), 1.);
}
