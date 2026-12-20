// @heavy
// @title Clouds
// Flight above a broken cloud deck at sunset. Bass parts the near banks
// and each kick pushes a roll through the mist. The sun stays steady.

// The volume's blue channel is centred on .5, red on .22. Red has a
// long upper tail which gives the high turrets above the main layer.
fn cloud_bank(q: vec3<f32>, h: f32) -> f32 {
    let n = tnoise(q);
    let mass = 1.6 * (n.b - 0.49) + 0.95 * (n.r - 0.21) + 0.48 * (n.g - 0.43);
    let dome = h - 0.39;
    return mass + 0.07 - 1.7 * dome * dome;
}

fn cloud_sky(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let alt = max(rd.y, 0.0);
    let horizon = vec3<f32>(1.04, 0.45, 0.17);
    let rose = mix(horizon, vec3<f32>(0.51, 0.22, 0.32), smoothstep(0.0, 0.18, alt));
    let sky = mix(rose, vec3<f32>(0.048, 0.092, 0.27), smoothstep(0.05, 0.61, alt));
    let s = clamp(dot(rd, sun), 0.0, 1.0);
    return sky + vec3<f32>(1.0, 0.53, 0.23) * (0.43 * pow(s, 9.0) + 1.4 * pow(s, 145.0))
               + vec3<f32>(6.0, 4.9, 3.4) * pow(s, 810.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let clock = u.clock4.x;
    let sun = normalize(vec3<f32>(0.25, 0.104, 1.0));
    let ro = vec3<f32>(2.3 * sin(clock * 0.022), 0.85, clock * 0.58);
    // Turn about world up so the horizon cannot roll.
    let dxz = rot(0.235 * sin(clock * 0.031)) * vec2<f32>(p.x, 1.5);
    let rd = normalize(vec3<f32>(dxz.x, -p.y - 0.18 + 0.015 * sin(u.time * 0.06), dxz.y));
    let sky = cloud_sky(rd, sun);
    let top = -0.15;
    let bottom = -1.85;
    let enter = (ro.y - top) / max(-rd.y, 0.001);
    if enter >= 36.0 {
        return vec4<f32>(sky, 1.0);
    }

    // The integration domain is just the cloud slab. Keep enough steps
    // for slant views, shade only occupied samples and stop at opacity.
    let span = min((top - bottom) / -rd.y, 24.0);
    let stride = span / 26.0;
    let scale = vec3<f32>(0.098, 0.167, 0.083);
    let drift = vec3<f32>(u.time * 0.0038, 0.0, 0.0);
    let sunlight = vec3<f32>(1.55, 0.81, 0.39) * (0.8 + 0.63 * pow(max(dot(rd, sun), 0.0), 7.0));
    let jitter = (bluen(in.pos.xy) - 0.5) * 0.55;
    let breeze = 0.48 * rx_bass() + 0.78 * rx_kick();
    var light = vec3<f32>(0.0);
    var trans = 1.0;
    for (var i = 0; i < 26; i++) {
        let t = enter + (f32(i) + 0.5 + jitter) * stride;
        let pos = ro + rd * t;
        let h = (pos.y - bottom) / (top - bottom);
        let near = 1.0 - smoothstep(3.0, 14.0, t);
        // Pull the banks apart in the slipstream and lift their scalloped
        // sides. Displace the density coordinates, never the exposure.
        let x = pos.x - ro.x + 0.57 * sin(pos.z * 0.86);
        let push = near * breeze * x / sqrt(0.7 + x * x);
        let wind = vec3<f32>(-0.92 * push, 0.35 * near * breeze - 0.73 * abs(push), 0.16 * push);
        let q = (pos + wind) * scale + drift;
        let mass = cloud_bank(q, h);
        if mass < -0.075 {
            continue;
        }
        let detail = tnoise(q * 3.75 + vec3<f32>(0.0, u.time * 0.006, 0.2));
        // Limit outward growth to the margin in the empty-space test.
        let erosion = near * min(0.02, 0.33 * (detail.b - 0.52) + 0.21 * (detail.a - 0.53));
        let d = smoothstep(-0.055, 0.21, mass + erosion) *
            smoothstep(0.0, 0.21, h) * (1.0 - smoothstep(0.83, 1.0, h));
        if d > 0.002 {
            // Two coarse optical depth probes give short self-shadow and
            // long shadows from a neighbouring bank without a second march.
            let close = cloud_bank(q + sun * scale * 0.31, h + 0.019);
            let far_mass = cloud_bank(q + sun * scale * 1.06, h + 0.065);
            let sunlit = exp(-5.8 * max(close, 0.0) - 3.1 * max(far_mass, 0.0));
            let bounce = mix(vec3<f32>(0.036, 0.04, 0.10), vec3<f32>(0.31, 0.37, 0.58), h * h);
            let c = bounce + sunlight * sunlit * (0.35 + 0.73 * h);
            let a = 1.0 - exp(-d * stride * 3.25);
            light += c * (trans * a);
            trans *= 1.0 - a;
            if trans < 0.014 { break; }
        }
    }
    let deck = light + vec3<f32>(0.035, 0.052, 0.119) * trans;
    let col = mix(deck, sky, smoothstep(6.0, 36.0, enter));
    return vec4<f32>(finite(col), 1.0);
}
