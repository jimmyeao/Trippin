// @title Arc Furnace
// @bloom 0.41
// A live waveform pulls a braid of electricity apart between two fixed copper electrodes.

const AF_BALL = 1.147;
const AF_RADIUS = 0.156;
const AF_GAP = 1.016;
// The discharge terminates inside both contact spheres.
const_assert AF_BALL-AF_RADIUS < AF_GAP;
const_assert AF_GAP < AF_BALL;

fn af_glint(x: f32) -> f32 { return exp(-x*x); }

// A pair of turned feedthroughs seen side-on. The shoulders pick up
// strips of the plasma colour in the otherwise dark cabinet.
fn af_hardware(p: vec2f, light: vec3f, back: vec3f, px: f32) -> vec3f {
    let x = abs(p.x);
    let y = p.y;
    let copper = vec3f(0.96,0.33,0.115);
    let steel = vec3f(0.41,0.56,0.75);
    let gold = vec3f(1.0,0.69,0.34);
    var col = back;
    let stem = x-AF_BALL;
    if stem > 0.0 {
        let v = y/0.069;
        let stem_light = 0.13+0.19*af_glint(2.0*v)+1.13*af_glint(6.0*(v+0.4));
        col = mix(col,steel*stem_light,1.0-smoothstep(0.069-px,0.069+px,abs(y)));
    }

    let turn = (x-1.354)/0.078;
    if turn >= 0.0 {
        let i = floor(turn);
        let u = fract(turn)-0.5;
        let radius = 0.194+0.039*min(i,9.0);
        let v = y/radius;
        let z = sqrt(max(0.0,1.0-v*v));
        let shoulder = (1.0-z)*0.031;
        let d = abs(u)*0.078+shoulder-0.037;
        let ceramic = vec3f(0.026,0.031,0.047)+steel*(0.08+0.22*af_glint(6.0*(v+0.34)));
        col = mix(col,ceramic,1.0-smoothstep(0.68,0.71,abs(v)));
        let shine = 0.13+0.19*z+0.41*af_glint((u+0.13)*5.0);
        let box = af_glint(6.5*(v+0.4+0.08*u));
        let metal = mix(copper,steel,select(0.0,0.82,i==0.0 || i==4.0));
        var ring = metal*shine+gold*(0.96*box+0.18*af_glint(11.0*(v-0.69)));
        ring += light*(0.21+0.48*af_glint((u+0.31)*8.0))*af_glint(v*1.8);
        ring *= (0.22+0.78*z)*(0.24+0.76*af_glint(2.3*u));
        col = mix(col,ring,1.0-smoothstep(-px,px,max(d,abs(y)-radius)));
    }

    let q = vec2f(stem,y)/AF_RADIUS;
    let z = sqrt(max(0.0,1.0-dot(q,q)));
    let n = vec3f(q,z);
    let ray = reflect(vec3f(0.0,0.0,-1.0),n);
    let fresnel = (1.0-z)*(1.0-z);
    // Break the studio strip at the black flag. The two narrow blue
    // reflections facing the gap belong to the discharge itself.
    let softbox = af_glint((ray.y+0.59-0.23*ray.x)*9.0)
        *smoothstep(-0.26,0.08,ray.z)*(1.0-smoothstep(0.32,0.48,ray.x));
    let glint = af_glint(12.0*(ray.x+0.78))*af_glint(2.8*(ray.y-0.16));
    let bounce = af_glint(15.0*(ray.y-0.52-0.24*ray.x))*smoothstep(-0.56,0.3,ray.x);
    let source = af_glint((q.x+0.8)*3.2)*af_glint(q.y*2.7);
    let ball = copper*(0.032+0.24*af_glint(2.6*(ray.y+0.36))+0.33*fresnel)
        + gold*(1.47*softbox+0.47*bounce)+light*(1.22*source+0.26*fresnel+1.1*glint);
    return mix(col,ball,1.0-smoothstep(AF_RADIUS-px,AF_RADIUS+px,length(vec2f(stem,y))));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let zoom = max(1.0,1.59/aspect());
    let p = centred(in.uv)*zoom;
    let px = 2.0*zoom/u.res_y;
    let t = u.clock4.x/8.0;
    let sway = sin(TAU*u.clock4.y/32.0);
    let x = clamp(0.5+0.5*p.x/AF_GAP,0.0,1.0);
    let envelope = 4.0*x*(1.0-x);
    let azure = vec3f(0.045,0.29,1.0);
    let tint = palette(0.44+0.15*sway);
    let light = mix(tint*tint,azure,0.43);
    let vapour = tnoise(vec3f(0.17*p,t*0.25));
    var col = vec3f(0.004,0.006,0.014)+light*(0.014+0.19*vapour.r)*af_glint(2.2*p.y);
    let s = rx_kick();
    let span = 0.21+0.316*s+0.09*rx_bass();
    let axis = 0.132*sway+0.132*wave_eased(x);
    let turn = TAU*rx_beat()/8.0;
    // Sample continuously along the arc. Even the short, jagged branches
    // stay pinned to the electrodes as the two outer lobes separate.
    var discharge = vec3f(0.0);
    for (var i=0; i<5; i++) {
        let k = f32(i)-2.0;
        let seed = 0.171*k;
        let rough = tnoise(vec3f(0.32*x,seed,t*0.5)).b-0.5;
        let twist = cos(TAU*x+turn+0.5*k);
        let fuzz = tnoise(vec3f(2.38*x,seed,t)).b-0.5;
        let hair = tnoise(vec3f(6.2*x,seed,t)).b-0.5;
        let bend = 0.5*k*span+0.108*twist+rough*0.73+fuzz*0.231+hair*0.094;
        let y = envelope*(axis+bend);
        let d = abs(p.y-y);
        let slope = min(4.0,abs(dpdx(y))/px);
        let width = select(0.0036,0.0082,i==2);
        let dist = d*inverseSqrt(1.0+slope*slope);
        let core = af_glint(dist/max(width,px));
        let halo = af_glint(d/(0.025+0.016*abs(rough)))+0.23*af_glint(d*11.0);
        let colour = mix(light,azure,0.23*k+0.48);
        discharge += (colour*2.1+vec3f(0.72,0.82,1.0))*core+colour*halo*(0.47+0.72*vapour.r);
    }
    col += discharge*(1.0-smoothstep(AF_GAP-0.018,AF_GAP,abs(p.x)));
    col = af_hardware(p,light,col,px);
    let contact = length(vec2f(abs(p.x)-(AF_BALL-AF_RADIUS),p.y));
    col += (light+0.44)*(2.4*af_glint(contact*37.0)+0.51*af_glint(contact*9.0));
    return vec4f(col,1.0);
}
