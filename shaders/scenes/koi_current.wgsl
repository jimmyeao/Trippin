// @title Koi Current
// @no-dancer
// @bloom 0.22
// Two long-finned koi circle a moonlit pool, opening their tails to the kick.

// Measure backwards from the nose along a curved spine. Leave a little
// open water before the other fish's nose, even at maximum tail extension.
const KC_ARC = 0.56;
const KC_END = 1.57;
const_assert KC_END < PI*KC_ARC;

fn kc_glint(x: f32) -> f32 { return exp(-x*x); }

fn kc_fish(water: vec3f, p: vec2f, id: f32, t: f32, aa: f32) -> vec3f {
    let s = 0.78-KC_ARC*angle(p);
    if s < -0.08 || s > KC_END+0.08 { return water; }
    let kick = rx_kick();
    let stroke = PI*(rx_beat()+0.5*id);
    let flex = smoothstep(0.14,1.36,s);
    let sway = (0.051+0.032*rx_bass()+0.025*kick)*sin(4.9*s-stroke);
    let spine = 0.534+0.084*kick+0.021*cos(t+PI*id)+flex*sway;
    let y = length(p)-spine;
    let d = abs(y);
    if d > 0.44 { return water; }

    // Long fins rooted just behind the gills. The outer fingers lag
    // the trunk. Each lobe of the forked tail comes to its own point.
    let reach = 0.252+0.075*kick+0.018*cos(stroke);
    let flap = (d-0.13)/(reach-0.13);
    let wing_x = (s-0.36-0.24*flap-0.036*flap*sin(stroke))/0.172;
    let wing_y = (flap-0.38)/0.62;
    let wing = (wing_x*wing_x+wing_y*wing_y-1.0)*0.052;
    let u_tail = clamp((s-1.00)/(KC_END-1.00),0.0,1.0);
    let fork = u_tail*(0.099+0.063*kick+0.012*cos(stroke));
    let tail_w = (0.044+0.097*sin(PI*u_tail))*(1.0-u_tail);
    let tail = max(max(d-fork-tail_w,fork-d-0.94*tail_w),max(1.00-s,s-KC_END));
    let fin = min(wing,tail);
    let red = palette(0.58+0.23*id+0.06*sin(t));
    let pigment = mix(red*red,vec3f(0.89,0.085,0.014),0.46-0.31*id);
    let ivory = mix(vec3f(0.99,0.81,0.58),vec3f(0.7,0.85,1.0),id);
    let filament = select(angle(vec2f(s-0.29,d-0.109)),angle(vec2f(s-0.91,d)),tail<wing);
    let rays = 0.5+0.5*cos(72.0*filament+0.9*sin(14.0*s));
    let silk = mix(pigment,ivory,0.39+0.17*rays)*(0.62+0.41*rays)+0.49*ivory*kc_glint(fin*180.0);
    let shadow = kc_glint(4.3*(y-0.055))*smoothstep(-0.07,0.19,s)*(1.0-smoothstep(0.75,1.59,s));
    var col = mix(water*(1.0-0.76*shadow),silk,0.85*(1.0-smoothstep(-aa,aa,fin)));

    let snout = clamp(1.0-s/0.25,0.0,1.0);
    let width = (0.177-0.14*smoothstep(0.29,1.13,s))*sqrt(max(0.0,1.0-snout*snout));
    let dist = max(d-width,max(-s,s-1.12));
    if dist > aa { return col; }
    let flank = y/max(width,0.001);
    let z = sqrt(max(0.0,1.0-flank*flank));
    let skin = vec2f(s,y);
    // Pigment and staggered scales travel with the skin, while the broad
    // reflected window above the pool stays in world space.
    let mottling = noise(skin*6.6+id*43.0)+0.22*noise(skin*28.0);
    let ink = smoothstep(0.67,0.72,mottling);
    let marking = smoothstep(0.43,0.475,mottling);
    var base = mix(ivory,pigment,marking);
    base = mix(base,vec3f(0.012,0.014,0.032),ink);
    let row = y*38.0;
    let cell = fract(vec2f(28.0*s-0.5*floor(row),row))-0.5;
    let scale_edge = kc_glint((cell.x+1.32*cell.y*cell.y-0.32)*8.0)*smoothstep(0.24,0.38,s);
    let shine = kc_glint(4.2*(flank+0.24*cos(4.0*s+t+id*PI)));
    var fish = base*(0.26+0.58*z+0.18*flank)+ivory*(0.19*shine+0.12*scale_edge);
    fish += vec3f(0.68,0.87,1.0)*kc_glint(110.0*dist)*0.32;
    let gill = s-0.28+1.6*y*y;
    fish *= 1.0-0.41*kc_glint(145.0*gill)*smoothstep(0.06,0.13,d);
    let eye = vec2f(s-0.143,d-0.126);
    fish = mix(fish,vec3f(0.013,0.009,0.004)+vec3f(0.96,0.51,0.14)*kc_glint(260.0*(length(eye)-0.021)),
        1.0-smoothstep(0.023,0.029,length(eye)));
    fish += vec3f(1.45)*kc_glint(160.0*length(eye+vec2f(0.006,0.005)));
    return mix(col,fish,1.0-smoothstep(-aa,aa,dist));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let t = TAU*u.clock4.x/32.0;
    let drift = TAU*u.clock4.z/64.0;
    let current = tnoise(vec3f(0.118*p+0.062*vec2f(cos(t),sin(t)),0.09*sin(drift)));
    let caustic = kc_glint(32.0*(current.b-0.49));
    let water = vec3f(0.005,0.021,0.038)+vec3f(0.012,0.105,0.123)*(0.25+current.r+0.51*caustic);
    let ripple = vec2f(current.b-0.5,current.r-0.22);
    let q = (p+0.027*ripple)*vec2f(0.68,1.0);
    let orbit = rot(-t-0.18*sin(drift))*q;
    let aa = 2.4/u.res_y;
    var col = kc_fish(water,orbit,0.0,t,aa);
    col = kc_fish(col,-orbit,1.0,t,aa);
    col += vec3f(0.17,0.31,0.36)*caustic*current.r;
    return vec4f(col*(1.0-0.86*smoothstep(0.68,1.33,length(q))),1.0);
}
