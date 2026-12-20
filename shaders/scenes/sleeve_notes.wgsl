// @title Sleeve Notes
// @no-dancer
// @bloom 0.19
// A black vinyl record slips out of a foil-printed DJ sleeve under a moving studio light.

const SN_COVER = 0.797;
const SN_DISC = 0.754;
const SN_REST = 0.962;
const SN_PULL = 0.286;
const SN_BASS = 0.106;
// Even the strongest stroke leaves the vinyl captured by the sleeve.
const_assert SN_DISC < SN_COVER;
const_assert SN_REST + SN_PULL + SN_BASS < SN_COVER + SN_DISC;

fn sn_glint(x: f32) -> f32 { return exp(-x*x); }

fn sn_record(p: vec2f, r: f32, t: f32, swing: f32, px: f32) -> vec3f {
    let a = angle(p);
    // Annular highlights follow the light box. Only the label and the
    // tiny eccentricity in the cutting lathe turn with the record.
    let specular = cos(a+0.52-0.53*swing);
    let sheen = sn_glint(3.0*specular)+0.53*sn_glint(12.0*specular);
    let run = r+0.0017*sin(a-t);
    let groove = 0.5+0.5*cos(TAU*run*102.0);
    let tooth = mix(groove,0.5,smoothstep(0.0028,0.005,px));
    let tracks = smoothstep(0.309,0.314,r)*(1.0-smoothstep(0.721,0.728,r));
    let quiet = 1.0-0.66*sn_glint(206.0*(r-0.496))-0.69*sn_glint(180.0*(r-0.611));
    let lacquer = vec3f(0.34,0.48,0.74);
    var col = vec3f(0.008,0.009,0.016)+lacquer*(0.024+tracks*0.036*tooth);
    col += lacquer*sheen*(0.12+tracks*quiet*(0.29+0.28*tooth));
    col += vec3f(0.89,0.57,0.33)*sn_glint(7.4*sin(a-0.36*swing))*tracks*(0.19+0.22*tooth);
    col += lacquer*(0.19+0.74*sheen)*(sn_glint(205.0*(r-0.746))+sn_glint(270.0*(r-0.294)));
    if r < 0.252 {
        let q = rot(-t)*p;
        let dye = palette(0.53+0.32*sin(12.0*q.x+3.4*q.y));
        let gold = vec3f(1.03,0.61,0.24);
        let divider = smoothstep(-0.004,0.004,q.y+0.072);
        let label = mix(gold,dye*dye,divider)*(0.64+0.15*sheen);
        let cut = sn_glint(213.0*(r-0.226))+sn_glint(243.0*(r-0.083));
        // Soften the print by one pixel as the bars turn across the grid.
        let aa = min(1.0,225.0*px);
        let bars = smoothstep(-aa,aa,cos(279.0*q.x))
            *(1.0-smoothstep(0.073-px,0.073+px,abs(q.x)))
            *(1.0-smoothstep(0.022-px,0.022+px,abs(q.y-0.146)));
        col = mix(col,label*(1.0-0.83*bars)+0.57*gold*cut,1.0-smoothstep(0.245,0.25,r));
        col *= smoothstep(0.015,0.021,r);
    }
    return col;
}

fn sn_art(p: vec2f, t: f32, sweep: f32, px: f32) -> vec3f {
    let a = angle(p);
    let r = length(p);
    let ink = palette(0.36+0.13*cos(a+t));
    let foil = palette(0.77+0.114*sin(a*3.0-t));
    let band = 0.5+0.5*cos(a+t);
    let note = spec_eased(band);
    let ray = floor((a+PI)*96.0/TAU+0.5);
    let ridge = (a+PI)*96.0/TAU-ray;
    let foil_end = 0.452+0.142*note+0.126*rx_kick()+0.033*cos(a*3.0-2.0*t);
    let brush = smoothstep(0.335,0.36,r)*(1.0-smoothstep(foil_end-px,foil_end+px,r));
    let line = 1.0-smoothstep(0.255,0.348,abs(ridge));
    let emboss = sn_glint((ridge+0.25)*14.0);
    let beam = sn_glint(5.2*(p.x+0.5*p.y-0.68*sweep));
    let gilding = vec3f(1.0,0.64,0.31);
    var col = vec3f(0.015,0.016,0.029)+ink*ink*(0.057+0.24*sn_glint((r-0.55)*5.2));
    col += foil*foil*line*brush*(0.52+0.71*beam+0.41*emboss);
    col += gilding*(0.27+0.58*beam)*sn_glint(175.0*(r-0.389));
    let edge = max(abs(p.x),abs(p.y));
    col += gilding*(0.5+beam)*(sn_glint(209.0*(edge-0.758))+0.27*sn_glint(214.0*(edge-0.741)));
    col += vec3f(0.062,0.071,0.095)*beam;
    // A full square image can touch the foil only at its four corners.
    let badge = logo(p/0.534+0.5);
    return mix(col,min(untonemap(badge.rgb),vec3f(2.4)),badge.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/16.0;
    let sweep = sin(TAU*u.clock4.z/32.0);
    let p = centred(in.uv)*max(1.0,1.56/aspect());
    let px = 2.0/u.res_y;
    let q = rot(0.066+0.043*sweep)*p+vec2f(0.575,0.0);
    let disc = q-vec2f(SN_REST+SN_PULL*rx_kick()+SN_BASS*rx_bass(),0.0);
    let delta = abs(q)-SN_COVER;
    // The distance to a corner is radial. Extending the two straight
    // penumbras beyond it left a diagonal crease in the tabletop.
    let edge = length(max(delta,vec2f(0.0)))+min(max(delta.x,delta.y),0.0);
    let paper = hash21(floor(in.pos.xy));
    let v = p.y+0.33*p.x-0.54*sweep;
    var col = mix(vec3f(0.019,0.025,0.046),vec3f(0.147,0.118,0.158),sn_glint(1.35*v));
    col *= 1.0-0.87*exp(-16.0*max(0.0,length(disc-vec2f(0.024,0.051))-SN_DISC));
    let r = length(disc);
    if r < SN_DISC+px {
        col = mix(col,sn_record(disc,r,t,sweep,px),1.0-smoothstep(SN_DISC-px,SN_DISC+px,r));
    }
    col *= 1.0-0.88*exp(-14.0*max(edge-0.029,0.0));
    if edge < px {
        let cover = sn_art(q,0.5*t,sweep,px)+vec3f(0.21)*sn_glint(298.0*(edge+0.006));
        col = mix(col,cover,1.0-smoothstep(-px,px,edge));
    }
    return vec4f(col*(0.929+0.142*paper),1.0);
}
