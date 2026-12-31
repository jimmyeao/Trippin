// Scene-change transitions (render.rs `start_transition`, a timeline show's
// Transition cue). On the cut the old scene's last frame is snapped; this
// pass draws it over the new scene, moving out, for the transition's length.
// Premultiplied alpha over the scene target.
//   1 dissolve: drifts in a touch and fades (calm sections)
//   2 zoom through: rushes at the camera with a radial blur, the new scene
//     behind it (into a drop)
//   3 whip pan: slides off sideways with a motion blur (grooves)
//   4 iris, 5 hex, 6 chevron: the new scene grows out of a shape whose
//     edge is a neon rim in the palette's colours (wipes)

struct TU {
    kind: f32,
    p: f32,      // 0..1 through the transition
    seed: f32,   // 0..1, picks the whip's direction
    _pad: f32,
};

@group(1) @binding(0) var old_tex: texture_2d<f32>;
@group(1) @binding(1) var<uniform> tu: TU;

fn old(uv: vec2<f32>) -> vec3<f32> {
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    return select(vec3<f32>(0.0), finite(textureSampleLevel(old_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb), inside);
}

fn inside1(uv: vec2<f32>) -> f32 {
    return select(0.0, 1.0, all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)));
}

// Signed distance (aspect-corrected, screen heights) to the wipe's edge at
// progress e: negative inside the opening, where the new scene shows.
fn wipe_sd(kind: i32, uv: vec2<f32>, e: f32, seed: f32) -> f32 {
    let c = (uv - 0.5) * vec2<f32>(aspect(), 1.0);
    let reach = 0.5 * length(vec2<f32>(aspect(), 1.0)) + 0.1;
    if kind == 4 {
        return length(c) - e * reach;
    }
    if kind == 5 {
        // A hexagon turning a sixth of a turn as it opens.
        let q = rot(e * 1.0472 * select(-1.0, 1.0, seed > 0.5)) * c;
        let k = vec3<f32>(-0.866025, 0.5, 0.57735);
        var h = abs(q);
        h -= 2.0 * min(dot(k.xy, h), 0.0) * k.xy;
        let r = e * reach * 1.16;
        h -= vec2<f32>(clamp(h.x, -k.z * r, k.z * r), r);
        return length(h) * sign(h.y);
    }
    // Chevron: a > pointing the way it travels, sweeping across.
    let dir = select(-1.0, 1.0, seed > 0.5);
    let x = c.x * dir + abs(c.y) * 0.6;
    let front = mix(-0.5 * aspect() - 0.3, 0.5 * aspect() + 1.0, e);
    return x - front;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = i32(tu.kind + 0.5);
    let p = clamp(tu.p, 0.0, 1.0);
    var col = vec3<f32>(0.0);
    var a = 0.0;
    // Beat freeze / chop. p is the opacity of a stationary sample.
    if kind == 7 {
        return vec4<f32>(old(in.uv) * p, p);
    }
    if kind >= 4 {
        // Eased so the shape opens fast and settles onto the full frame.
        let e = 1.0 - (1.0 - p) * (1.0 - p);
        let sd = wipe_sd(kind, in.uv, e, tu.seed);
        let px = 1.5 / u.res_y;
        let keep = smoothstep(-px, px, sd);
        // The rim: a hot core and a soft halo either side, fading as it
        // leaves the frame.
        let w = abs(sd);
        let tint = palette(fract(0.15 + angle(in.uv - 0.5) * 0.08 + p * 0.3));
        let fade = 1.0 - smoothstep(0.75, 1.0, p);
        let rim = (exp(-w * 260.0) * 2.5 + exp(-w * 28.0) * 0.6) * fade;
        col = old(in.uv) * keep + (tint * tint * 1.5 + vec3<f32>(0.4)) * rim;
        a = max(keep, 0.0);
        return vec4<f32>(col, a);
    }
    if kind == 1 {
        // Dissolve: a slow push in while it fades, so the held frame never
        // reads as frozen.
        let s = 1.0 + 0.05 * p;
        let uv = (in.uv - 0.5) / s + 0.5;
        col = old(uv);
        a = 1.0 - smoothstep(0.0, 1.0, p);
    } else if kind == 2 {
        // Zoom through: the old frame accelerates toward the lens, blurred
        // along the rays, and thins out to reveal the new scene.
        let e = p * p;
        let s = 1.0 + 3.0 * e;
        let c = in.uv - 0.5;
        var acc = vec3<f32>(0.0);
        var wsum = 0.0;
        for (var i = 0; i < 8; i++) {
            let f = f32(i) / 7.0;
            let ss = s * (1.0 + 0.35 * e * f);
            let uv = c / ss + 0.5;
            let w = inside1(uv);
            acc += old(uv) * w;
            wsum += 1.0;
        }
        col = acc / wsum;
        // Its centre opens first, like flying through it.
        let r = length(c * vec2<f32>(aspect(), 1.0));
        let hole = smoothstep(1.6 * e - 0.15, 1.6 * e + 0.25, r);
        a = (1.0 - smoothstep(0.55, 1.0, p)) * hole;
    } else {
        // Whip pan: out sideways, fast in the middle, smeared by its speed.
        let dir = select(-1.0, 1.0, tu.seed > 0.5);
        let e = p * p * (3.0 - 2.0 * p);
        let off = e * 1.15 * dir;
        let speed = 6.0 * p * (1.0 - p); // ease's slope: blur peaks mid-pan
        var acc = vec3<f32>(0.0);
        var cov = 0.0;
        for (var i = 0; i < 10; i++) {
            let f = f32(i) / 9.0 - 0.5;
            let uv = in.uv - vec2<f32>(off + f * 0.12 * speed * dir, 0.0);
            let w = inside1(uv);
            acc += old(uv) * w;
            cov += w;
        }
        col = acc / 10.0;
        a = cov / 10.0;
    }
    a = clamp(a, 0.0, 1.0);
    // Premultiplied: `col` is already weighted by coverage for the blurs.
    if kind == 3 {
        return vec4<f32>(col, a);
    }
    return vec4<f32>(col * a, a);
}
