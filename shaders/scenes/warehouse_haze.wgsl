// @heavy — 2026 tier. @bloom 0.8 @tonemap agx
// Hangar-scale warehouse rave seen from the centre aisle: two trusses of
// moving-head beam fixtures plus a row of floor uplights cutting through
// thick haze, a huge LED wall behind the rig, beams landing as hot spots on
// a damp concrete floor between rows of pillars.
// Beams are *analytic*: each is a Gaussian tube, and its in-scattering along
// the view ray is the closed-form line integral at the closest approach
// (P / (√π·r·sinα) · e^(−d²/r²)) — 22 volumetric beams for the price of a few
// dot products each, with one noise fetch per beam for haze texture.
// The beat times each sweep. The mids and kick open the fans.

const N_A: i32 = 10;          // front truss (rear truss/uplights below)
const N_B: i32 = 6;           // rear truss
const N_UP: i32 = 6;          // floor uplights
const N_BEAMS: i32 = 22;
const ROOM_W: f32 = 22.0;
const ROOM_H: f32 = 17.0;
const WALL_Z: f32 = 34.0;

fn beam_pos(i: i32) -> vec3<f32> {
    if i < N_A {
        return vec3<f32>((f32(i) - 4.5) * 3.2, 11.0, 16.0);
    }
    if i < N_A + N_B {
        return vec3<f32>((f32(i - N_A) - 2.5) * 5.4, 14.0, 25.0);
    }
    return vec3<f32>((f32(i - N_A - N_B) - 2.5) * 5.0, 0.4, 28.0);
}

// Beam direction: a choreography of poses over bar/phrase time.
fn beam_dir(i: i32) -> vec3<f32> {
    let fi = f32(i);
    let ph = rx_beat() * 0.125;
    let form = 0.5 + 0.5 * sin(u.clock4.x * 0.03125 * PI); // slow formation morph
    if i >= N_A + N_B {
        // Uplights: tall fans up into the roof haze, swaying.
        let k = f32(i - N_A - N_B) - 2.5;
        let pan = k * (0.08 + 0.12 * rx_kick()) + sin(ph * TAU * 0.5 + k * 0.4) * 0.3;
        let lean = 0.25 + 0.15 * sin(ph * TAU + k);
        return normalize(vec3<f32>(sin(pan), 1.0, -lean));
    }
    let n = select(f32(N_A), f32(N_B), i >= N_A);
    let k = select(fi, fi - f32(N_A), i >= N_A) - (n - 1.0) * 0.5;
    let rear = select(0.0, 1.0, i >= N_A);
    // Fan: spread symmetrically; sweep: all pan together; cross: mirrored.
    // Shape: the fan spreads wider as the mids build.
    let fan = k * (0.06 + 0.08 * rx_mids()) * (0.6 + 0.4 * sin(ph * TAU));
    let sweep = sin(ph * TAU * 0.5 + fi * 0.15 + rear) * 0.5;
    let cross = sin(ph * TAU + rear * PI) * 0.45 * sign(k);
    let pan = mix(fan + sweep * 0.4, cross, form) + sign(k) * 0.24 * rx_kick();
    let tilt = 0.72 + 0.16 * sin(ph * TAU * 0.5 + fi * 0.6) * (0.5 + 0.5 * form) - rear * 0.12;
    // Tilt measured down from pointing at the crowd (−z).
    return normalize(vec3<f32>(sin(pan), -sin(tilt), -cos(pan) * cos(tilt)));
}

fn beam_col(i: i32) -> vec3<f32> {
    if i >= N_A + N_B {
        return mix(palette(0.74 + f32(i) * 0.01), vec3f(0.42,0.68,1.0), 0.46);
    }
    let ink = palette(f32(i % N_A) / f32(N_A) * 0.5 + select(0.05, 0.4, i >= N_A));
    return mix(ink, vec3f(0.065,0.3,1.0), select(0.07,0.72,i >= N_A));
}

fn beam_power(i: i32) -> f32 {
    let s = spec_eased(f32(i % 10) / 10.0 * 0.8 + 0.05);
    return (0.55 + 0.82 * s) * (0.70 + 0.35 * rx_mids());
}

fn box_t(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, h: vec3<f32>) -> f32 {
    let inv = 1.0 / rd;
    let t0 = (c - h - ro) * inv;
    let t1 = (c + h - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    return select(-1.0, tn, tn < tf && tn > 0.0);
}

// Nearest opaque hit. Returns (t, material):
// 0 floor, 1 wall/ceiling, 2 pillar, 3 truss, 4 LED back wall.
fn scene(ro: vec3<f32>, rd: vec3<f32>) -> vec2<f32> {
    var best = vec2<f32>(1e5, 1.0);
    if rd.y < 0.0 {
        best = vec2<f32>(-ro.y / rd.y, 0.0);
    } else if rd.y > 0.0 {
        best = vec2<f32>((ROOM_H - ro.y) / rd.y, 1.0);
    }
    let tw = (sign(rd.x) * ROOM_W - ro.x) / rd.x;
    if tw > 0.0 && tw < best.x {
        best = vec2<f32>(tw, 1.0);
    }
    let tb = (WALL_Z - ro.z) / rd.z;
    if rd.z > 0.0 && tb < best.x {
        best = vec2<f32>(tb, 4.0);
    }
    // Pillars: square columns in two rows.
    for (var k = 0; k < 5; k++) {
        for (var sgn = -1; sgn <= 1; sgn += 2) {
            let tp = box_t(ro, rd, vec3<f32>(f32(sgn) * 13.0, ROOM_H * 0.5, f32(k) * 8.0 - 2.0), vec3<f32>(0.6, ROOM_H * 0.5, 0.6));
            if tp > 0.0 && tp < best.x {
                best = vec2<f32>(tp, 2.0);
            }
        }
    }
    // Trusses.
    let ta = box_t(ro, rd, vec3<f32>(0.0, 11.3, 16.0), vec3<f32>(17.0, 0.3, 0.3));
    if ta > 0.0 && ta < best.x {
        best = vec2<f32>(ta, 3.0);
    }
    let tt = box_t(ro, rd, vec3<f32>(0.0, 14.3, 25.0), vec3<f32>(19.0, 0.3, 0.3));
    if tt > 0.0 && tt < best.x {
        best = vec2<f32>(tt, 3.0);
    }
    return best;
}

fn led_wall(q: vec2<f32>) -> vec3<f32> {
    let cell = fract(q * 2.0);
    let px = 1.0-smoothstep(0.35,0.5,max(abs(cell.x - 0.5), abs(cell.y - 0.5)));
    let xn = (floor(abs(q.x))+0.5)/ROOM_W;
    let bar = spec_eased(xn * 0.90);
    let height = 0.6 + 7.2 * bar + 2.7 * rx_kick() * (1.0-xn);
    let lvl = 1.0 - smoothstep(height-0.25,height+0.25,q.y);
    let crest = 1.0 - smoothstep(0.08,0.32,abs(q.y-height));
    let base = palette(xn * 0.44 + q.y * 0.035 + u.flow * 0.009);
    return (vec3f(0.009,0.012,0.04) + base*(0.36*lvl+0.68*crest))*px;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let ro = vec3f(sin(u.flow * 0.011) * 1.9, 4.8 + 0.3 * sin(u.flow * 0.017), 1.0 + sin(u.flow * 0.007) * 1.2);
    let ta = vec3f(sin(u.flow * 0.009) * 0.4, 6.4, 27.0);
    let rd = cam_ray(p, ro, ta, 0.0, 1.68);

    let hit = scene(ro, rd);
    let t_hit = hit.x;
    let hp = ro + rd * t_hit;
    let drift = vec3<f32>(u.time * 0.012, u.time * 0.004, u.time * -0.006);

    // --- Surfaces ----------------------------------------------------------
    let mat = i32(hit.y + 0.5);
    let conc = tnoise(hp * 0.12 + 0.5);
    var albedo = vec3<f32>(0.14, 0.14, 0.145) * (0.55 + 0.9 * conc.b);
    if mat == 3 {
        albedo = vec3<f32>(0.3);
    }
    // Evaluate each fixture once for both its surface footprint and its
    // scatter in the air. Keep the first few metres of the aisle clear.
    let wall_glow = vec3f(0.065,0.085,0.2) * exp(-(WALL_Z-hp.z)*0.085);
    var irr = vec3f(0.012,0.015,0.028) + wall_glow;
    var scatter = vec3f(0.0);
    var spec_c = vec3f(0.0);
    let reflected = reflect(rd,vec3f(0.0,1.0,0.0));
    for (var i = 0; i < N_BEAMS; i++) {
        let bp = beam_pos(i);
        let bd = beam_dir(i);
        let lamp = beam_col(i)*beam_power(i);
        let v = hp-bp;
        let along = dot(v,bd);
        if along > 0.0 {
            let radius = 0.075 + along*0.022;
            let footprint = max(0.0,dot(v,v)-along*along)/(radius*radius);
            irr += lamp*exp(-footprint)*0.18/(radius*radius);
        }
        if mat == 0 && i < N_A + N_B {
            spec_c += lamp*pow(max(dot(reflected,-normalize(v)),0.0),320.0)*3.0;
        }

        // Closest point on the finite shaft. Reproject after clamping,
        // so the hot core doesn't extend past a lens or through a pillar.
        let w0 = ro-bp;
        let b = dot(rd,bd);
        let dd = dot(rd,w0);
        let den = max(1.0-b*b,1e-4);
        let end_y = select(0.0,ROOM_H,bd.y > 0.0);
        let s = clamp((dot(bd,w0)-b*dd)/den,0.0,(end_y-bp.y)/bd.y);
        let tc = b*s-dd;
        let ray = ro+rd*tc;
        let delta = ray-(bp+bd*s);
        let rr = 0.075+s*0.022;
        let d2 = dot(delta,delta)/(rr*rr);
        if d2 < 20.0 && tc > 4.0 && tc < t_hit {
            let vis = smoothstep(4.0,10.0,tc)*smoothstep(0.0,0.55,t_hit-tc);
            let smoke = tnoise((ray-0.5*delta)*0.085+drift).r;
            let density = 0.22+1.35*smoothstep(0.08,0.50,smoke);
            let profile = exp(-d2)+0.085*exp(-0.23*d2);
            let lat = profile/(1.7725*rr*max(sqrt(den),0.20));
            scatter += lamp*lat*density*exp(-s*0.027)*vis*0.21;
        }
        let ld = length(w0-rd*dd)/max(-dd,1.0);
        let lens = 1.0-smoothstep(0.002,0.009,ld);
        scatter += lamp*lens*step(-dd,t_hit+0.15)*(0.7+2.5*pow(max(dot(bd,normalize(w0)),0.0),8.0));
    }
    var col = albedo*irr;
    if mat == 4 {
        col = led_wall(hp.xy)+col*0.15;
    }
    if mat == 0 {
        let grain = tnoise(vec3f(hp.xz*vec2f(0.15,0.44),0.3));
        let wet = smoothstep(0.30,0.73,grain.g);
        let wq = hp + reflected*((WALL_Z-hp.z)/max(0.01,reflected.z));
        if wq.y < ROOM_H && abs(wq.x) < ROOM_W {
            // The vertical columns also mask the mirrored LED image.
            // The reflected ray has the same horizontal path as the eye.
            var clear = 1.0;
            for (var j=1; j<5; j++) {
                let dz = 8.0*f32(j)-2.0-hp.z;
                let reach = dz/max(0.01,reflected.z);
                let x = hp.x+reflected.x*reach;
                let edge = abs(abs(x)-13.0)-0.6*(1.0+abs(reflected.x)/max(0.01,reflected.z));
                if dz>0.0 { clear *= smoothstep(-0.12,0.12,edge); }
            }
            let ripple = (grain.rg-vec2f(0.22,0.50))*vec2f(0.9,1.6);
            spec_c += led_wall(wq.xy+ripple*smoothstep(0.0,5.0,wq.y))*0.4*clear;
        }
        col += spec_c*(0.18+wet)*fresnel(0.04,-rd.y)*1.8;
    }
    let fog = 1.0-exp(-max(t_hit-8.0,0.0)*0.009);
    col = mix(col,vec3f(0.016,0.022,0.058),fog)+scatter;
    col += (bluen(in.pos.xy) - 0.5) * 0.003;
    return vec4<f32>(col, 1.0);
}
