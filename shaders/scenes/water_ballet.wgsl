// @title Water Ballet
// @bloom 0.36
// Two banks of floodlit water jets cross above a night lake and a curtain of smaller fountains.

const WB_PLINTH = 0.39;
const WB_HIGH = 0.78;
const WB_THROW = 0.355;
const WB_LIFT = 0.15;
const_assert WB_HIGH+WB_THROW+WB_LIFT < 1.0+WB_PLINTH;

fn wb_soft(x: f32) -> f32 { return exp(-x*x); }

fn wb_city(p: vec2f) -> vec3f {
    let glow = exp(-3.9*p.y);
    var sky = vec3f(0.004,0.008,0.028)+glow*vec3f(0.22,0.073,0.127);
    for (var j=0; j<2; j++) {
        let k = f32(j);
        let x = p.x*(9.0-3.0*k)+43.4*k;
        let block = floor(x);
        let seed = hash22(vec2f(block,k));
        let top = 0.14+(0.18+0.16*abs(p.x))*seed.x-0.08*k;
        if p.y < top {
            let ledge = fract(vec2f(x*5.0,p.y*64.0));
            let light = hash21(floor(vec2f(x*5.0,p.y*64.0))+k*22.0);
            let pane = smoothstep(0.77,0.92,light)*wb_soft((ledge.x-0.5)*5.0)*wb_soft((ledge.y-0.5)*4.0);
            sky = mix(vec3f(0.033,0.025,0.058),vec3f(0.006,0.011,0.024),k);
            sky += mix(vec3f(0.12,0.29,0.55),vec3f(0.73,0.33,0.09),seed.y)*pane;
        }
    }
    return sky;
}

// Interpolate the endpoint and apex of each parabola. A nozzle stays at
// its anchor when a bank changes from a low fan to a crossing arch.
fn wb_cue(k: f32, f: f32) -> vec2f {
    if k < 0.5 { return vec2f(1.14+1.23*f,0.51+0.49*f); }
    if k < 1.5 { return vec2f(0.68+1.35*f,0.98-0.41*f); }
    if k < 2.5 { return vec2f(2.18-0.57*f,0.54+0.46*f); }
    return vec2f(0.52+1.64*f,0.57+0.37*sin(PI*f));
}

fn wb_bank(p: vec2f, phase: f32, cue: vec2f, beat: f32, tint: vec3f, tip: vec3f) -> vec3f {
    var light = vec3f(0.0);
    for (var i=0; i<6; i++) {
        let f = f32(i)/5.0;
        let form = mix(wb_cue(select(cue.x-1.0,3.0,cue.x<0.5),f),wb_cue(cue.x,f),cue.y);
        let lift = 0.5+0.5*cos(TAU*(beat+f32(i)*0.5)/8.0);
        let span = form.x*(0.83+0.21*rx_kick()+0.071*lift);
        let a = (p.x+1.33-0.14*f)/span;
        if a < -0.02 || a > 1.02 { continue; }
        let h = form.y*(WB_HIGH+WB_THROW*rx_kick()+WB_LIFT*rx_bass())*(0.87+0.13*lift);
        let slope = 4.0*h*(1.0-2.0*a)/span;
        let normal_y = inverseSqrt(1.0+slope*slope);
        let dist = (p.y-4.0*a*(1.0-a)*h)*normal_y;
        let mist = smoothstep(0.14,0.94,a);
        let width = 0.008+0.024*mist;
        if abs(dist) > width*5.2 { continue; }
        // Horizontal distance along a ballistic arc is proportional to
        // flight time. Sample the nozzle at emission time so a pause
        // travels over the crest and down into the lake with the spray.
        // Project onto the tangent so the ends stay round on steep jets.
        let along = a+clamp(dist*slope*normal_y/span,-0.055,0.055);
        let water = 1.8*along-1.375*phase;
        let pulse = 1.5*water+1.65*f;
        // The energy clock wraps after 4096 beats (2112 valve cycles).
        let valve = hash22(vec2f(floor(pulse)-2112.0*floor(pulse/2112.0),f32(i)));
        let gap = abs(fract(pulse)-(0.32+0.36*valve.x))-(0.06+0.09*valve.y);
        let droplets = tnoise(vec3f(water,dist*4.6,f*0.73));
        let beads = tnoise(vec3f(water*4.0,dist*6.0,f*0.53));
        let flow = smoothstep(-0.025,0.041,gap+(beads.g-0.5)*(0.04+0.18*mist));
        // Taper the broken ends, leaving a few detached drops in the mist.
        let d = dist/width+(droplets.b-0.5)*(1.0+4.3*mist);
        let spray = (1.0-smoothstep(0.17,0.40,beads.a))*wb_soft(d*0.78)
            *smoothstep(-0.105,-0.015,gap)*(0.05+0.22*mist+0.45*(1.0-flow));
        let core = d/(0.54+0.46*flow);
        let scatter = clamp(0.84+3.9*(droplets.b-0.5)+mist*1.4*(droplets.r-0.22),0.08,1.49);
        let body = wb_soft(core*1.31)*(1.0-0.68*mist);
        let haze = 0.086*wb_soft(d*0.39);
        let colour = mix(tint,tip,0.12+0.78*f);
        light += scatter*flow*(colour*(body+haze)+vec3f(0.64,0.76,0.94)*wb_soft(core*3.0)*(0.39-0.34*mist))
            +spray*(colour+0.12);
    }
    return light;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let t = u.clock4.x/4.0;
    let phase = TAU*u.clock4.z/32.0;
    let below = max(0.0,p.y-WB_PLINTH);
    let lake = tnoise(vec3f(0.15*p.x,2.9*p.y,t*0.25));
    let chop = smoothstep(0.0,0.26,below);
    let q = vec2f(p.x+chop*0.39*(lake.b-0.5),abs(WB_PLINTH-p.y)*(1.0+chop*(0.61+1.41*(lake.r-0.22))));
    var col = wb_city(q);
    let cue = rx_formation(4.0,4.0);
    let amber = palette(0.79+0.09*sin(phase));
    let rose = palette(0.31+0.09*sin(phase));
    let ice = vec3f(0.13,0.37,0.91);
    let warm = 1.32*amber*amber*amber+0.036;
    let cool = 1.52*rose*rose+0.18*ice;
    let jets = wb_bank(q,t,cue,rx_beat(),cool,warm)
        + wb_bank(vec2f(-q.x,q.y),t+0.31,cue,rx_beat()+0.5,cool,warm);
    // The same light passes through several layers of spray. Roll off
    // the overlap as a whole so the crossings keep their colour.
    let peak = max(jets.x,max(jets.y,jets.z));
    col += jets/(1.0+0.54*max(peak-0.81,0.0));

    // A row of narrow jets sits in front. The spray broadens near each
    // apex and the same silhouette is reflected in the moving water.
    let cell = q.x*15.0;
    let key = floor(cell+0.5);
    let band = abs(key)/24.0;
    if band <= 1.0 {
        let a = spec_eased(band);
        let plume = 0.5+0.5*cos(band*8.0-TAU*rx_beat()/4.0);
        let h = 0.065+0.26*a+0.12*rx_kick()+0.105*plume;
        let spray = tnoise(vec3f(q.x*1.5,q.y*1.48-t,key*0.09));
        let lift = q.y/h;
        let width = 0.086+0.123*min(lift,1.0);
        let d = (cell-key+(spray.b-0.5)*0.62*lift)/width;
        let crown = 1.0-smoothstep(0.65,1.11,lift+0.46*(spray.b-0.5));
        let nozzle = mix(warm,ice,0.32+0.31*band);
        col += nozzle*crown*(0.09+wb_soft(d)*(0.46+spray.r));
    }
    col += mix(cool,warm,0.5+0.4*cos(5.0*q.x))*0.22*exp(-11.0*q.y);
    col += warm*wb_soft(159.0*q.y)*0.56;
    if below > 0.0 {
        col *= (0.56+1.1*(lake.b-0.5))*exp(-2.6*below);
        col += vec3f(0.004,0.012,0.026);
    }
    return vec4f(col,1.0);
}
