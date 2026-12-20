// @heavy — Fly over a spectrum made of smoked glass prisms. The bright
// collars climb the risers as a pressure wave passes under the caps.
// Each tower stays inside its cell, so we can skip the air above the
// tallest possible crest and walk the grid front to back without marching.
const CELL: f32 = 0.72;
const RISE: f32 = 2.25;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let travel = u.clock4.x;
    let sway = sin(TAU * travel / 64.0);
    let ro = vec3<f32>(0.75 * sway, 4.65, travel * CELL * 0.375);
    let heading = rot(0.23 + 0.11 * sway) * vec2<f32>(p.x * 0.61, 1.0);
    let rd = normalize(vec3<f32>(heading.x, -0.52 - p.y * 0.61, heading.y));
    let sky = mix(vec3<f32>(0.008, 0.011, 0.031), vec3<f32>(0.061, 0.028, 0.102), exp(-abs(rd.y) * 6.0));
    let down = max(0.0001, -rd.y);
    let begin = (ro.y - RISE) / down;
    let end_t = min(ro.y / down, 23.0);
    if begin >= end_t { return vec4<f32>(sky, 1.0); }

    let dir = select(vec2<f32>(-1.0), vec2<f32>(1.0), rd.xz >= vec2<f32>(0.0));
    let inv = 1.0 / max(abs(rd.xz), vec2<f32>(0.00001));
    var id = floor((ro.xz + begin * rd.xz) / CELL);
    var boundary = ((id + max(dir, vec2<f32>(0.0))) * CELL - ro.xz) * inv * dir;
    var col = vec3<f32>(0.006, 0.008, 0.021);
    var t = end_t;
    for (var i = 0; i < 32; i++) {
        let centre = (id + 0.5) * CELL;
        let m = (centre - ro.xz) * inv * dir;
        let margin = inv * (0.413 * CELL);
        let enter = m - margin;
        let leave = m + margin;
        let side_t = max(enter.x, enter.y);
        let far_t = min(min(leave.x, leave.y), end_t);
        if side_t < far_t {
            // A continuous spectrum folded back on itself. Periods divide
            // the travelled distance at clock wrap (1536 rows).
            let phase = TAU * (id.x / 32.0 + id.y / 64.0);
            let band = 0.46 - 0.45 * cos(phase);
            let level = clamp(spec_eased(band), 0.0, 1.0);
            let ridge = 0.5 + 0.5 * cos(phase * 2.0 - TAU * rx_beat() / 8.0);
            let height = 0.19 + 1.22 * level + 0.22 * ridge + 0.60 * rx_kick() * ridge;
            let cap_t = (ro.y - height) / down;
            t = max(cap_t, side_t);
            if t < far_t {
                let q = ro + rd * t;
                let local = abs(q.xz - centre);
                let edge = CELL * 0.413 - max(local.x, local.y);
                let bevel = max(0.018, 1.5 * t / u.res_y);
                let hue = palette(0.08 + band * 0.82);
                let glass = hue * hue;
                let depth = clamp(height - q.y, 0.0, height);
                if cap_t >= side_t {
                    let lip = 1.0 - smoothstep(0.0, bevel, edge);
                    let sheen = 0.5 + 0.5 * cos(5.0 * q.x + 0.9 * q.z);
                    col = glass * (0.34 + 0.32 * sheen + lip) + vec3<f32>(0.028, 0.05, 0.09) * (1.0 + lip);
                } else {
                    let wall = select(0.22, 0.54, enter.x > enter.y);
                    let collar = 1.0 - smoothstep(0.026, 0.026 + bevel, abs(depth - 0.072));
                    col = glass * (wall * exp(-depth * 2.6) + 1.55 * collar) + vec3<f32>(0.009, 0.014, 0.034);
                }
                break;
            }
            t = end_t;
        }
        if min(boundary.x, boundary.y) > end_t { break; }
        if boundary.x < boundary.y {
            id.x += dir.x;
            boundary.x += CELL * inv.x;
        } else {
            id.y += dir.y;
            boundary.y += CELL * inv.y;
        }
    }
    return vec4<f32>(mix(col, sky, smoothstep(6.0, 22.5, t)), 1.0);
}
