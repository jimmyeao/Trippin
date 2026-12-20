// @heavy — raymarched; only in rotation when the GPU tier allows.
// Misty mountain valley at dawn: the camera glides down a river-valley
// corridor between ridged fbm peaks, low sun ahead, fog pooling on the floor.
// The tempo clock drives the flight; the music warms the light and stirs the
// mist. No flashes.

// common.noise with integer lattice offsets. Adjacent corners in a
// row share their seed, including on the negative side of the valley.
fn hill_noise(p: vec2<f32>) -> f32 {
    let cell = vec2<u32>(vec2<i32>(floor(p)));
    let a = cell.x + pcg(cell.y);
    let b = cell.x + pcg(cell.y + 1u);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(f32(pcg(a)), f32(pcg(a + 1u)), w.x),
               mix(f32(pcg(b)), f32(pcg(b + 1u)), w.x), w.y) / 4294967295.0;
}

// Evaluate the same five octaves as common.fbm. Allow the march to
// stop after one or two and reuse those samples if it needs the rest.
fn finish_broad(a: vec2<f32>, first_two: f32) -> f32 {
    let b = rot(0.5) * a * 2.02 + 17.0;
    let c = rot(0.5) * b * 2.02 + 17.0;
    let d = rot(0.5) * c * 2.02 + 17.0;
    return first_two + 0.125 * hill_noise(b) + 0.0625 * hill_noise(c) + 0.03125 * hill_noise(d);
}

fn finish_detail(start: vec2<f32>, first: f32) -> f32 {
    let a = rot(0.5) * start * 2.02 + 17.0;
    return finish_broad(a, first + 0.25 * hill_noise(a));
}

fn hill_fbm(start: vec2<f32>) -> f32 {
    return finish_detail(start, 0.5 * hill_noise(start));
}

const FBM_MAX = 0.96875; // 1/2 + 1/4 + 1/8 + 1/16 + 1/32
const EPS = 0.00001;     // guard against rounding at the bounds

fn ridge_gain() -> f32 {
    return 1.6 + 1.4 * u.pres4.x;
}

fn ceiling_at(wall: f32) -> f32 {
    return ((5.5 + 0.6) * FBM_MAX + ridge_gain()) * wall + 0.35 * FBM_MAX - 0.2 + EPS;
}

fn valley_wall(p: vec2<f32>) -> f32 {
    return smoothstep(0.8, 6.0, abs(p.x) + 1.2 * sin(p.y * 0.05));
}

// Normals use a wide central difference. Filter the smallest detail
// octaves to their mean there, keeping all five for the large ridges,
// intersections, rock colour and camera path.
fn detail_height(p: vec2<f32>, for_normal: bool) -> f32 {
    if !for_normal { return hill_fbm(p); }
    let a = rot(0.5) * p * 2.02 + 17.0;
    let b = rot(0.5) * a * 2.02 + 17.0;
    let mean_tail = 0.5 * (0.0625 + 0.03125);
    return 0.5 * hill_noise(p) + 0.25 * hill_noise(a) + 0.125 * hill_noise(b) + mean_tail;
}

// Terrain height at world (x, z). A carved corridor along x~0 is the valley.
fn terrain_h(x: f32, z: f32, for_normal: bool) -> f32 {
    let wall = valley_wall(vec2<f32>(x, z));
    let floor_h = 0.35 * detail_height(vec2<f32>(x * 0.4, z * 0.18), for_normal);
    if wall == 0.0 { return floor_h - 0.2; }
    let broad = hill_fbm(vec2<f32>(x * 0.09, z * 0.09));
    let ridged = 1.0 - abs(2.0 * hill_noise(vec2<f32>(x * 0.22, z * 0.22)) - 1.0);
    // Shape: ridges sharpen and rise as the bass builds.
    let h = broad * 5.5 + ridged * ridged * ridge_gain() + detail_height(vec2<f32>(x * 0.5, z * 0.5), for_normal) * 0.6;
    return h * wall + floor_h - 0.2;
}

fn field(p: vec3<f32>, for_normal: bool) -> f32 {
    return p.y - terrain_h(p.x, p.z, for_normal);
}

// Test the same height in stages. Five noise octaves are nonnegative
// and sum to at most 31/32, so the cheap bounds can reject samples
// above the valley floor and sky without losing thin peaks.
fn below_terrain(p: vec3<f32>) -> bool {
    let wall = valley_wall(p.xz);
    if p.y > ceiling_at(wall) {
        return false;
    }
    if wall == 0.0 {
        return p.y < 0.35 * hill_fbm(p.xz * vec2<f32>(0.4, 0.18)) - 0.2;
    }
    let ridge = 1.0 - abs(2.0 * hill_noise(p.xz * 0.22) - 1.0);
    let ridges = ridge * ridge * ridge_gain();
    var q = p.xz * 0.09;
    var broad = 0.5 * hill_noise(q);
    q = rot(0.5) * q * 2.02 + 17.0;
    broad += 0.25 * hill_noise(q);
    let lower = (5.5 * broad + ridges) * wall - 0.2;
    if p.y < lower - EPS { return true; }
    if p.y > lower + (5.5 * 0.21875 + 0.6 * FBM_MAX) * wall + 0.35 * FBM_MAX + EPS {
        return false;
    }
    broad = finish_broad(q, broad);
    let fine = p.xz * 0.5;
    let floor_uv = p.xz * vec2<f32>(0.4, 0.18);
    let f0 = 0.5 * hill_noise(fine);
    let v0 = 0.5 * hill_noise(floor_uv);
    let h = broad * 5.5 + ridges;
    let base = (h + f0 * 0.6) * wall + 0.35 * v0 - 0.2;
    if p.y < base - EPS { return true; }
    if p.y > base + 0.46875 * (0.6 * wall + 0.35) + EPS { return false; }
    return p.y < (h + finish_detail(fine, f0) * 0.6) * wall + 0.35 * finish_detail(floor_uv, v0) - 0.2;
}

fn sky(dir: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let y = max(dir.y, 0.0);
    var c = mix(vec3<f32>(0.95, 0.5, 0.28), vec3<f32>(0.12, 0.18, 0.38), pow(y, 0.4));
    let s = max(dot(dir, sun), 0.0);
    c += vec3<f32>(1.0, 0.55, 0.3) * pow(s, 6.0) * 0.5 + vec3<f32>(1.0, 0.9, 0.75) * pow(s, 400.0) * 4.0;
    return c;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let sun = normalize(vec3<f32>(0.15, 0.14, 1.0));

    // Fly down the valley on the tempo clock, riding a little above the floor.
    let cz = u.clock4.x * 2.0;
    let cx = sin(cz * 0.06) * 0.8;
    let floor_h = terrain_h(cx, cz, false);
    let ro = vec3<f32>(cx, floor_h + 1.5 + sin(u.time * 0.1) * 0.15, cz);
    // Direction: banking one way down the valley, then the other.
    let yaw = sin(u.clock4.x * 0.025) * 0.25 + cos(cz * 0.06) * 0.1;
    let dxz = rot(yaw) * vec2<f32>(p.x, 1.7);
    let rd = normalize(vec3<f32>(dxz.x, -p.y - 0.1 + sin(u.time * 0.08) * 0.015, dxz.y));

    var col = sky(rd, sun);

    // Trace every ray, not just downward ones: the peaks rise above the
    // camera, so rays looking up at them must hit too (tracing only
    // rd.y < 0 left just sky and haze — the mountains never appeared).
    {
        // Keep the march positions and hit test unchanged for the skyline.
        var t = 0.0;
        var hit_t = -1.0;
        for (var i = 0; i < 56; i++) {
            t += 0.12 + t * 0.06;
            if below_terrain(ro + rd * t) {
                hit_t = t;
                break;
            }
            // Above every peak and still climbing: this ray only sees sky.
            if rd.y > 0.0 && ro.y + rd.y * t > ceiling_at(1.0) {
                break;
            }
        }
        if hit_t > 0.0 {
            // Take the first two bisection samples at full detail. Use
            // their slope to estimate the crossing in the chosen half.
            let span = 0.12 + hit_t * 0.06;
            let lo = hit_t - span;
            let mid = lo + 0.5 * span;
            let d = field(ro + rd * mid, false);
            let side = select(1.0, -1.0, d < 0.0);
            let q = field(ro + rd * (mid + side * 0.25 * span), false);
            let drop = (d - q) * side;
            // If the slope flattens or reverses, the crossing is in
            // the outer quarter. Fall back to its centre.
            var f = 0.5 + side * 0.375;
            if drop > EPS {
                f = 0.5 + clamp(0.25 * d / drop, -0.5, 0.5);
            }
            // Match the old five bisections' upper-end depth grid.
            let hi = lo + span * (clamp(ceil(f * 32.0), 1.0, 32.0) / 32.0);
            let hp = ro + rd * hi;
            let e = 0.02 * hi + 0.02;
            let n = normalize(vec3<f32>(
                field(hp + vec3<f32>(e, 0.0, 0.0), true) - field(hp - vec3<f32>(e, 0.0, 0.0), true),
                2.0 * e,
                field(hp + vec3<f32>(0.0, 0.0, e), true) - field(hp - vec3<f32>(0.0, 0.0, e), true)));

            // Rock and scree, greener low down, snow on the high steep tops.
            let rock = mix(vec3<f32>(0.05, 0.045, 0.05), vec3<f32>(0.14, 0.12, 0.11),
                           hill_fbm(hp.xz * 0.8));
            let snow = smoothstep(2.6, 4.2, hp.y) * smoothstep(0.55, 0.8, n.y);
            var alb = mix(rock, vec3<f32>(0.5, 0.55, 0.6), snow);
            alb = mix(alb, vec3<f32>(0.06, 0.09, 0.05), smoothstep(1.2, 0.2, hp.y) * smoothstep(0.5, 0.85, n.y) * 0.7);
            let warm = 1.0 + 0.5 * u.intensity;
            let dif = max(dot(n, sun), 0.0);
            col = alb * (vec3<f32>(1.0, 0.6, 0.4) * dif * warm + vec3<f32>(0.1, 0.14, 0.22) * (0.5 + 0.5 * n.y));

            // Valley mist: thick on the floor, thinning with height and range.
            let mist = exp(-hi * 0.028) * (0.7 + 0.3 * exp(-hp.y * 0.5));
            let mist_c = mix(vec3<f32>(0.5, 0.5, 0.62), vec3<f32>(0.95, 0.6, 0.4),
                             pow(max(dot(rd, sun), 0.0), 3.0));
            col = mix(mist_c * (0.55 + 0.3 * u.energy), col, mist);
            // Sun glow bleeding through the mist ahead.
            col += vec3<f32>(1.0, 0.5, 0.25) * pow(max(dot(rd, sun), 0.0), 5.0) * (1.0 - mist) * 0.5;
        }
    }
    col = pow(col, vec3<f32>(1.3)) * 0.95;
    return vec4<f32>(col, 1.0);
}
