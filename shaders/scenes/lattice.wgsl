// @heavy — infinite cube lattice flythrough: the camera rides the corridors
// of a repeating lattice of glowing cube frames, turning 90 degrees every
// two bars into the crossing corridor.
// The spectrum and kick extend luminous strips along the fixed frames.

const PATH_D: f32 = 4.8;  // three cells per leg
const PATH_START: vec3<f32> = vec3<f32>(0.8, 0.8, 0.8); // a corridor crossing
const TURN_W: f32 = 1.7;  // beats either side of the bar line to round a corner
const HEAD_A: vec3<f32> = vec3<f32>(1.0, 0.0, 0.0);
const HEAD_B: vec3<f32> = vec3<f32>(0.0, 1.0, 0.0);

// The camera's up for a heading: +y, except straight up or down the
// lattice, where it is the way it came from (as a pitch would leave it).
fn up_of(h: vec3<f32>) -> vec3<f32> {
    if abs(h.y) > 0.5 {
        return vec3<f32>(0.0, 0.0, -h.y);
    }
    return vec3<f32>(0.0, 1.0, 0.0);
}

// Eight legs alternate forwards and sideways. Side trips cancel and each
// leg covers a whole number of cells, so a cut always lands in a corridor.
fn fsgn(b: bool) -> f32 {
    return select(-1.0, 1.0, b);
}

// Leg n's heading.
fn head(n: u32) -> vec3<f32> {
    let k = n % 8u;
    if k % 2u == 0u {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    let v = pcg((n / 8u) * 7919u + 13u);
    let a = HEAD_A * fsgn((v & 1u) != 0u);
    let b = HEAD_B * fsgn((v & 2u) != 0u);
    let swap = (v & 4u) != 0u;
    let first = select(a, b, swap);
    let second = select(b, a, swap);
    switch k {
        case 1u: { return first; }
        case 3u: { return second; }
        case 5u: { return -first; }
        default: { return -second; }
    }
}

// Where the camera is at the start of leg n.
fn bar_pos(n: u32) -> vec3<f32> {
    var p = PATH_START + vec3<f32>(0.0, 0.0, f32(n / 8u) * 4.0 * PATH_D);
    let k = n % 8u;
    for (var j = 0u; j < k; j++) {
        p += head(n - k + j) * PATH_D;
    }
    return p;
}

struct Cam {
    pos: vec3<f32>,
    fwd: vec3<f32>,
    up: vec3<f32>,
};

fn flight() -> Cam {
    let n = u32(floor(rx_beat() / 8.0)) % 512u;
    let fb = rx_beat() % 8.0;
    let v = PATH_D / 8.0;
    let w = TURN_W;
    let h = head(n);
    var o: Cam;
    o.pos = bar_pos(n) + h * v * fb;
    o.fwd = h;
    o.up = up_of(h);
    var a = h;
    var b = h;
    var c = vec3<f32>(0.0);
    var s = -1.0;
    if fb < w {
        a = head((n + 511u) % 512u);
        c = bar_pos(n);
        s = (fb + w) / (2.0 * w);
    } else if fb > 8.0 - w {
        b = head((n + 1u) % 512u);
        c = bar_pos(n) + h * PATH_D;
        s = (fb - (8.0 - w)) / (2.0 * w);
    }
    if s >= 0.0 {
        // Round the corner on a quadratic curve; the view follows it.
        let l = v * w;
        let p0 = c - a * l;
        let p2 = c + b * l;
        o.pos = (1.0 - s) * (1.0 - s) * p0 + 2.0 * (1.0 - s) * s * c + s * s * p2;
        o.fwd = normalize((1.0 - s) * a + s * b);
        o.up = mix(up_of(a), up_of(b), s);
    }
    o.up = normalize(o.up - o.fwd * dot(o.up, o.fwd));
    return o;
}


// Returns (distance, cell hash, edge proximity 0..1).
fn map3(p: vec3<f32>) -> vec3<f32> {
    // Fixed cell size — putting bass in the world scale made the geometry
    // visibly lurch. Bass lives in the glow instead.
    let s = 1.6;
    let id = floor(p / s + 0.5);
    // The 4096 beat wrap advances exactly 256 forward legs.
    let h = hash21(vec2<f32>(id.x, id.z - 768.0 * floor(id.z / 768.0)) + id.y * 3.0);
    let c = p - id * s;
    // Cube frame as 12 edge struts: distance to the nearest edge line of a
    // cube of half-size k (the old box-minus-box left the faces solid, so
    // cells read as flat colour tiles).
    // IQ's box-frame SDF: a cube of half-size k made of struts of radius r.
    let k = 0.35;
    // All displacement is in the runs of light.
    let r = 0.032;
    let pp = abs(c) - vec3<f32>(k);
    let qq = abs(pp + vec3<f32>(r)) - vec3<f32>(r);
    let f1 = length(max(vec3<f32>(pp.x, qq.y, qq.z), vec3<f32>(0.0))) + min(max(pp.x, max(qq.y, qq.z)), 0.0);
    let f2 = length(max(vec3<f32>(qq.x, pp.y, qq.z), vec3<f32>(0.0))) + min(max(qq.x, max(pp.y, qq.z)), 0.0);
    let f3 = length(max(vec3<f32>(qq.x, qq.y, pp.z), vec3<f32>(0.0))) + min(max(qq.x, max(qq.y, pp.z)), 0.0);
    let frame = min(min(f1, f2), f3);
    return vec3<f32>(frame, h, 0.0);
}

fn map(p: vec3<f32>) -> vec2<f32> {
    return map3(p).xy;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    // Look a little farther down the corridor to keep corners out of the lens.
    let cam = flight();
    let right = cross(cam.up, cam.fwd);
    let z = u.flow;
    let ro = cam.pos + (right * sin(z * 0.37) + cam.up * sin(z * 0.29)) * 0.035;
    // A gentle roll that swings one way, then the other, on the phrase.
    let rl = rot(0.03 * sin(TAU * u.flow / 32.0)) * vec2<f32>(p.x, -p.y) * 0.56;
    var rd = normalize(right * rl.x + cam.up * rl.y + cam.fwd);

    var t = 0.0;
    var hit = 0.0;
    var pos = ro;
    var glow = vec3<f32>(0.0);
    var found = false;
    for (var i = 0; i < 90; i++) {
        pos = ro + rd * t;
        let m = map(pos);
        // Neon: struts glow through the haze as the ray passes near them.
        glow += palette(0.15 + 0.55 * m.y) * exp(-m.x * 24.0 - t * 0.46) * 0.007 * smoothstep(0.7, 1.65, t);
        if m.x < 0.002 * (1.0 + t) { hit = m.y; found = true; break; }
        t += m.x * 0.8;
        if t > 10.0 { break; }
    }

    var col = vec3<f32>(0.004, 0.005, 0.014);
    let drive = 0.5 + 0.8 * u.intensity;
    if found {
        let e = 0.003;
        let kk = vec2<f32>(1.0, -1.0);
        let n = normalize(kk.xyy * map(pos + kk.xyy * e).x + kk.yyx * map(pos + kk.yyx * e).x + kk.yxy * map(pos + kk.yxy * e).x + kk.xxx * map(pos + kk.xxx * e).x);
        let fade = smoothstep(0.65, 1.55, t) * (1.0 - smoothstep(2.1, 6.4, t));
        // The shortest component runs along a bar. The middle component
        // runs across its face. Inlay a luminous strip in the dark metal
        // and let it reach farther on the hit, leaving the corners intact.
        let local = abs(fract(pos / 1.6 + 0.5) - 0.5) * 1.6;
        let along = min(local.x, min(local.y, local.z));
        let across = local.x + local.y + local.z - along - max(local.x, max(local.y, local.z));
        let reach = 0.045 + 0.14 * spec_eased(hit) + 0.092 * rx_kick();
        let strip = (1.0 - smoothstep(reach, reach + 0.035, along))
            * (1.0 - smoothstep(0.009, 0.023, abs(across - 0.318)));
        let fres = 1.0 - clamp(dot(n, -rd), 0.0, 1.0);
        let tint = palette(0.15 + 0.55 * hit);
        let metal = vec3<f32>(0.012, 0.019, 0.04) + (0.023 + 0.07 * fres * fres) * tint;
        col = mix(col, metal + tint * tint * strip * 1.65 * drive, fade);
    }
    col += glow * drive;
    // Distance fog toward the vanishing point.
    col += palette(0.7 + u.hue) * (1.0 - exp(-t * 0.06)) * 0.019;
    return vec4<f32>(col, 1.0);
}
