// @heavy
// @title Dunes
// A low flight across crescent dunes at dusk. The slip faces stay put
// under a skin of wind ripples that fans out with the kick and bass.

// A single volume lookup bends a family of ridges and varies their
// elevation. Leave the individual grains out of the intersection test.
fn dune_profile(p: vec2<f32>) -> vec2<f32> {
    let n = tnoise(vec3<f32>(p * 0.019, 0.43));
    let phase = dot(p, vec2<f32>(0.298, 0.11)) + 0.77 * sin(0.245 * p.y + 0.13 * p.x)
        + 2.6 * (n.b - 0.5);
    let ridge = 1.0 - abs(sin(phase));
    let sand = 0.52 + clamp((n.g - 0.48) * 1.95, -0.42, 0.42) + 0.26 * sin(0.24 * p.x - 0.18 * p.y);
    let height = sand + ridge * (1.69 + 0.36 * cos(phase * 2.0 - 0.86));
    return vec2<f32>(height, ridge);
}

fn dune_sky(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let y = max(rd.y, 0.0);
    let rose = mix(vec3<f32>(1.0, 0.37, 0.115), vec3<f32>(0.51, 0.117, 0.21), smoothstep(0.0, 0.21, y));
    var sky = mix(rose, vec3<f32>(0.043, 0.035, 0.16), smoothstep(0.05, 0.59, y));
    let s = clamp(dot(rd, sun), 0.0, 1.0);
    sky += vec3<f32>(1.0, 0.47, 0.19) * (0.54 * pow(s, 9.0) + 1.11 * pow(s, 138.0));
    sky += vec3<f32>(5.0, 4.0, 2.5) * pow(s, 420.0);
    let star = step(0.997, hash21(floor(rd.xy / max(rd.z, 0.1) * 300.0)));
    return sky + vec3<f32>(0.46, 0.5, 0.63) * star * smoothstep(0.24, 0.69, y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let sun = normalize(vec3<f32>(0.48, 0.134, 1.0));
    let travel = u.clock4.x;
    let shimmer = (noise(vec2<f32>(p.y * 23.0, u.time * 2.1)) - 0.5)
        * 0.005 * (1.0 - smoothstep(0.0, 0.28, abs(p.y + 0.14)));
    // The highest possible ridge is 0.52 + 0.42 + 0.26 + 2.05.
    // Independent altitude keeps the lens off the sand even at cut-in.
    let ro = vec3<f32>(3.0 * sin(travel * 0.05), 4.66 + 0.13 * sin(u.time * 0.09), travel * 1.1);
    let dxz = rot(0.24 * sin(travel * 0.025)) * vec2<f32>(p.x + shimmer, 1.7);
    let rd = normalize(vec3<f32>(dxz.x, -p.y - 0.18, dxz.y));
    let sky = dune_sky(rd, sun);

    // Start at the upper bound. Fade all the way to sky before the
    // far limit, including any unhit rays between distant ridges.
    var lo = (ro.y - 3.25) / max(-rd.y, 0.001);
    if lo >= 84.0 { return vec4<f32>(sky, 1.0); }
    var hi = lo;
    var hit = false;
    for (var i = 0; i < 41; i++) {
        hi = lo + min(0.145 + 0.084 * lo, 2.3);
        let pos = ro + rd * hi;
        if pos.y < dune_profile(pos.xz).x {
            hit = true;
            break;
        }
        lo = hi;
        if lo >= 84.0 { break; }
    }
    if !hit { return vec4<f32>(sky, 1.0); }
    for (var j = 0; j < 6; j++) {
        let mid = 0.5 * (lo + hi);
        let pos = ro + rd * mid;
        if pos.y < dune_profile(pos.xz).x { hi = mid; } else { lo = mid; }
    }
    let hp = ro + rd * hi;
    let xz = hp.xz;
    let profile = dune_profile(xz);
    let e = 0.021 + 0.004 * hi;
    let ex = vec2<f32>(e, 0.0);
    let slope = vec2<f32>(
        dune_profile(xz - ex).x - dune_profile(xz + ex).x,
        dune_profile(xz - ex.yx).x - dune_profile(xz + ex.yx).x) / (2.0 * e);
    let normal = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let close = 1.0 - smoothstep(9.0, 25.0, hi);
    let wind = sin(u.clock4.z * TAU / 64.0);
    let grains = tnoise(vec3<f32>(xz * 0.113, u.time * 0.018));
    let gust = rx_kick() * 0.31 + rx_bass() * 0.22;
    let ripple = dot(xz, vec2<f32>(2.3, 0.72)) + 0.45 * sin(xz.y * 1.65 + wind)
        + 1.9 * grains.b - u.clock4.z * 0.077 - gust * (0.67 + 0.48 * profile.y);
    // Fade the fine slopes before a grazing view can turn them to moire.
    let atten = smoothstep(0.04, 0.35, dot(normal, -rd)) * close;
    let rippled = normalize(normal + vec3<f32>(0.97, 0.0, 0.26) *
        (0.125 + gust * 0.22) * sin(TAU * ripple) * atten);

    // Low cross-light, with distant ridges shielding the lee slopes.
    let block1 = dune_profile(xz + sun.xz * 1.3).x - hp.y - sun.y * 1.3;
    let block2 = dune_profile(xz + sun.xz * 3.8).x - hp.y - sun.y * 3.8;
    let light = 1.0 - smoothstep(0.0, 0.48, max(block1, block2));
    let direct = max(dot(rippled, sun), 0.0) * light;
    let violet = mix(vec3<f32>(0.049, 0.021, 0.061), vec3<f32>(0.175, 0.079, 0.134), normal.y * normal.y);
    let sand = vec3<f32>(1.83, 0.64, 0.18) * (0.88 + 0.32 * grains.a);
    var col = violet + sand * direct;
    // Backlit spindrift streams downwind in ribbons at the crest.
    let drift = tnoise(vec3<f32>(xz * vec2<f32>(0.21, 0.46) - vec2<f32>(u.clock4.z * 0.042, 0.0), 0.25));
    let veil = smoothstep(0.91 - 0.28 * gust, 1.0, profile.y + 0.22 * (drift.g - 0.5));
    col += vec3<f32>(1.0, 0.59, 0.25) * veil * (0.17 + 0.68 * light) * (0.29 + drift.a);
    let haze = 0.35 * smoothstep(4.0, 44.0, hi) + 0.65 * smoothstep(28.0, 84.0, hi);
    return vec4<f32>(finite(mix(col, sky, haze)), 1.0);
}
