// @title Velvet Bloom
// @bloom 0.21
// A dew-covered dahlia opens in seven tiers, with the spectrum curling individual petals.

const VB_OUTER = 0.694;
const VB_OPEN = 0.155;
const VB_NOTE = 0.064;
const VB_TIDE = 0.041;
const_assert VB_OUTER + VB_OPEN + VB_NOTE + VB_TIDE < 0.96;

fn vb_soft(x: f32) -> f32 { return exp(-x*x); }

fn vb_dew(col: vec3f, v: vec2f, light: vec2f, aa: f32) -> vec3f {
    let d = length(v);
    let lamp = dot(v,light);
    let shine = vb_soft(5.8*length(v-0.45*light));
    let caustic = vb_soft(5.1*(lamp+0.59));
    let shadow = vb_soft(1.35*length(v+light*0.54));
    let drop = col*(0.27+1.51*caustic)+vec3f(2.1,2.3,2.5)*shine
        + vec3f(0.18,0.27,0.39)*vb_soft(8.0*(d-0.88));
    return mix(col*(1.0-0.57*shadow),drop,1.0-smoothstep(1.0-aa,1.0+aa,d));
}

// The edges tuck under the petal clockwise from them. Evaluate just
// the two possible petals in a sector, wrapping the seed at the seam.
fn vb_tier(bg: vec3f, r: f32, a: f32, k: f32, sway: f32, t: f32, px: f32) -> vec3f {
    let level = k/6.0;
    let size = 1.0-0.80*level;
    let base = 0.32*size;
    if r < base-0.02 || r > size+0.02 { return bg; }
    let count = 18.0-k;
    let unfurl = rx_kick()*(1.0-0.36*level)+rx_mids()*0.34*level;
    let phase = 2.39996*k+0.13*sin(t+0.53*k)+0.084*unfurl*level;
    let coord = (a-phase)*count/TAU;
    let palette_a = palette(0.17+0.37*level+0.042*sway);
    let palette_b = palette(0.53+0.28*level+0.051*sway);
    var col = bg;
    for (var j=1; j>=0; j--) {
        let index = floor(coord)+f32(j);
        let seed = hash22(vec2f(index-floor(index/count)*count,k));
        let dir = index*TAU/count+phase;
        let note = spec_eased(0.5+0.5*cos(dir+0.47*k));
        let reach = size*(VB_OUTER+VB_OPEN*unfurl+VB_NOTE*note+VB_TIDE*rx_bass()-0.035*seed.y);
        let u = (r-base)/(reach-base);
        if u < -0.04 || u > 1.06 { continue; }
        let h = clamp(u,0.0,1.0);
        let curl = 0.103*sin(PI*h)*(0.6+seed.x)+0.077*(note-0.5)*h;
        let v = (coord-index-curl)/(0.623+0.06*seed.y);
        let width = max(0.01,r*TAU/count*0.64);
        let ribs = v*(11.0+5.0*h)+1.47*sin(5.0*h+seed.y);
        let profile = v*v+(2.0*h-1.0)*(2.0*h-1.0)+0.031*cos(ribs*1.7)*h*h;
        let d = max(0.45*width*(profile-1.0),max(base-r,r-reach));
        if d > 0.019 { continue; }

        let light = vec2f(cos(dir+2.32),-sin(dir+2.32));
        let roll = 0.52+0.31*v*light.y+0.16*light.x;
        let vein = 0.083*cos(ribs)+0.042*cos(3.0*ribs+0.47*sin(7.0*h));
        let ridge = vb_soft(4.2*(v+0.18*sin(h*3.6)));
        let body = mix(palette_a*palette_a,palette_b*palette_b,h*h);
        let pigment = body*(0.82+0.24*seed.x)+vec3f(0.058,0.005,0.026);
        let rim = vb_soft(d/(0.002+0.005*size));
        let lip = mix(palette_b,vec3f(1.0,0.75,0.55),0.38);
        var petal = pigment*(roll+vein+0.26*ridge)*(0.14+1.22*h);
        petal += lip*(0.11+0.72*h)*rim*(0.73+0.35*light.x);
        petal += vec3f(0.26,0.12,0.19)*vb_soft((h-0.84+v*0.18)*13.0);
        if seed.x>0.62 && k<4.0 {
            let rad = (0.019+0.016*seed.y)*size;
            let drop = vec2f(r-base-0.72*(reach-base),(v-0.24)*width)/rad;
            petal = vb_dew(petal,drop,light,px/rad);
        }
        let shadow = 0.51*vb_soft(max(0.0,d)*108.0);
        col = mix(col*(1.0-shadow),petal,1.0-smoothstep(-px,px,d));
    }
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/32.0;
    let sway = sin(TAU*u.clock4.z/64.0);
    let px = 2.0/u.res_y;
    let p = centred(in.uv);
    let q = rot(0.17*sway)*vec2f(p.x*0.86,p.y);
    let r = length(q);
    let a = angle(q)+0.28*sin(t);
    let leaf = tnoise(vec3f(p*0.086,0.034*sway));
    var col = vec3f(0.005,0.009,0.016)+vec3f(0.014,0.11,0.094)*leaf.r*vb_soft(r-0.86);
    for (var i=0; i<7; i++) {
        col = vb_tier(col,r,a,f32(i),sway,t,px);
    }
    // Tiny packed florets disappear under the innermost petals.
    let heart = 0.086+0.014*rx_bass();
    if r<heart+px {
        let z = rot(-0.36*sway)*q*106.0;
        let b = vec2f(z.x-0.5*floor(z.y),z.y);
        let pollen = length(fract(b)-0.5);
        let fleck = hash21(floor(b));
        let gold = vec3f(1.32,0.53,0.046)*(0.24+fleck)*vb_soft(2.9*pollen);
        col = mix(col,gold+vec3f(0.15,0.018,0.002),1.0-smoothstep(heart-px,heart+px,r));
    }
    return vec4f(col*(0.951+0.098*hash21(floor(in.pos.xy))),1.0);
}
