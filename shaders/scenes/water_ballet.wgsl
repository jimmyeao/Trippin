// @sim 135168
// @title Water Ballet
// @bloom 0.36
// Beat-timed water bursts cross a night lake, with a lower row of dancing fountains.

// Each nozzle has four two-beat slots. A new shot can leave while an
// older one is still falling. The second draw half mirrors the same drops.
const WB_ARCH = 12u * 4u * 1024u;
const WB_COUNT = WB_ARCH + 48u * 4u * 96u;
const_assert WB_COUNT * 2u == 135168u;
const WB_PLINTH = 0.39;
const WB_G = 7.6;
const WB_CYCLE = 8.0;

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

// Throw distance and peak height at full pressure.
fn wb_cue(k: f32, f: f32) -> vec2f {
    if k < 0.5 { return vec2f(1.14+1.23*f,0.51+0.49*f); }
    if k < 1.5 { return vec2f(0.68+1.35*f,0.98-0.41*f); }
    if k < 2.5 { return vec2f(2.18-0.57*f,0.54+0.46*f); }
    return vec2f(0.52+1.64*f,0.57+0.37*sin(PI*f));
}

// Score the banks in pairs of beats. A downbeat fan, left/right
// answers, a travelling chase, then both banks sweeping together.
// Compute the cue from the slot's own downbeat, including across wraps.
fn wb_schedule(i: u32, beat: f32) -> vec3f {
    let arch = i < WB_ARCH;
    let slot = select((i-WB_ARCH)/96u, i/1024u, arch);
    let jet = slot/4u;
    let mode = slot%4u;
    let base = 2.0*f32(mode);
    let since = fract((beat-base)/WB_CYCLE)*WB_CYCLE;
    let cue = floor(round(beat-since)/16.0);
    var delay = 0.0;
    if arch {
        let side = f32(jet/6u);
        let f = f32(jet%6u)/5.0;
        if mode == 1u { delay = side; }
        if mode == 2u { delay = 0.75*f+0.5*(1.0-side); }
        if mode == 3u { delay = 0.5*(1.0-f); }
    } else {
        // The little jets answer in waves from the middle to the edges.
        let band = abs(f32(jet)-23.5)/23.5;
        delay = select(band,1.0-band,mode%2u==1u)*0.75+0.5;
    }
    return vec3f(fract((since-delay)/WB_CYCLE)*WB_CYCLE,
                 cue-4.0*floor(cue/4.0), f32(mode));
}

// Store each drop's launch conditions once. Its age starts negative
// while waiting for its turn in the pulse. Gravity acts in seconds.
fn wb_launch(i: u32, score: vec3f) -> Particle {
    let arch = i < WB_ARCH;
    let jet = select((i-WB_ARCH)/(4u*96u),i/(4u*1024u),arch);
    let side = select(1.0,-1.0,jet>=6u);
    let f = f32(jet%6u)/5.0;
    let s = sim_rand(i,0u);
    let j = sim_rand(i,1u)-0.5;
    let k = sim_rand(i,2u)-0.5;
    let beat_s = 60.0/clamp(u.bpm,65.0,205.0);
    let pressure = clamp(0.52*rx_bass()+0.31*rx_kick()+0.17*rx_impact(),0.0,1.0);
    var open = 0.46;
    var h = 0.0;
    var span = 0.0;
    var origin = 0.0;
    if arch {
        let form = wb_cue(score.y,f);
        let accent = select(0.88,1.0,score.z==0.0);
        open = select(0.52,0.91,score.z==0.0)+0.16*pressure;
        h = form.y*accent*(0.86+0.40*pressure);
        span = side*form.x*(0.91+0.14*pressure);
        origin = -side*(1.33-0.14*f);
    } else {
        let band = abs(f32(jet)-23.5)/23.5;
        h = 0.06+0.28*spec_eased(band)+0.09*pressure;
        origin = (f32(jet)-23.5)/15.0;
    }
    // A dense head, then falling pump pressure at shutoff. The lower
    // velocity at the tail makes the last water fall short of the head.
    let tail = smoothstep(0.64,1.0,s);
    let spray = sim_rand(i,3u);
    let scatter = 0.009 + 0.115*spray*spray*spray + 0.052*tail;
    let speed = 1.0-0.19*tail;
    let up = sqrt(2.0*WB_G*h);
    // A full-pressure drop returns to lake level after 2*up/g seconds.
    let v = vec2f(0.5*WB_G*span/up,up)*speed + vec2f(j,k)*scatter*up;
    let age = (score.x-open*s)*beat_s;
    return Particle(vec4f(origin,u.time,age,score.x), vec4f(v,select(0.48,f,arch),spray));
}

fn sim_spawn(i: u32) -> Particle {
    if i>=WB_COUNT { return Particle(vec4f(0.),vec4f(0.)); }
    return wb_launch(i,wb_schedule(i,rx_beat()));
}

fn sim_step(i: u32, p: Particle, dt: f32) -> Particle {
    if i>=WB_COUNT { return p; }
    // Thumbnails step a frozen frame for two seconds. Keep the valves
    // running at the preview tempo even when that input never advances.
    let preview = u.beat+u.beat_phase+f32(simc.frame-1u)*dt*u.bpm/60.0;
    let beat = select(rx_beat(),preview,p.pos.y==u.time && dt>0.0);
    let score = wb_schedule(i,beat);
    if p.pos.w-score.x>0.5*WB_CYCLE { return wb_launch(i,score); }
    return Particle(vec4f(p.pos.x,u.time,p.pos.z+dt,score.x),p.vel);
}

fn wb_lights() -> mat2x3f {
    let phase = TAU*u.clock4.z/32.0;
    let amber = palette(0.79+0.09*sin(phase));
    let rose = palette(0.31+0.09*sin(phase));
    return mat2x3f(1.52*rose*rose+vec3f(0.023,0.067,0.164),1.32*amber*amber*amber+0.036);
}

struct WbOut {
    @builtin(position) pos: vec4f,
    @location(0) q: vec2f,
    @location(1) col: vec3f,
}

@vertex
fn vs_particles(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> WbOut {
    let i = ii%WB_COUNT;
    let p = sim_p[i];
    let age = p.pos.z;
    let flight = 2.0*p.vel.y/WB_G;
    let after = age-flight;
    var o = WbOut(vec4f(2.,2.,2.,1.),vec2f(0.),vec3f(0.));
    if age<0. || after>0.26 { return o; }
    let arch = i<WB_ARCH;
    let mirror = ii>=WB_COUNT;
    let scatter = p.vel.w;
    let mist = smoothstep(0.25,0.94,age/flight);
    var v = p.vel.xy;
    var t = age;
    var x = p.pos.x;
    var strength = select(0.25,0.32,arch);
    if after>=0.0 {
        // The landing throws a much shorter fan out from the actual
        // contact point. A few drops skim along the surface.
        x += v.x*flight;
        t = after;
        v = vec2f(0.14*v.x+1.64*(sim_rand(i,4u)-0.5),0.12+0.78*scatter);
        if t*WB_G>2.0*v.y { return o; }
        strength *= 0.36*(1.0-t/0.26);
    }
    var pt = vec2f(x,-WB_PLINTH)+t*v-vec2f(0.,0.5*WB_G*t*t);
    var velocity = v-vec2f(0.,WB_G*t);
    let lamps = wb_lights();
    var colour = mix(lamps[0],lamps[1],0.12+0.78*p.vel.z);
    if !arch { colour = mix(lamps[1],vec3f(0.13,0.37,0.91),0.32+0.2*abs(x)); }
    // Keep the launch visible in portrait. Frame the water more
    // tightly across the lake, leaving the vertical acceleration alone.
    let framing = min(1.0,aspect()/1.53);
    pt.x *= framing;
    velocity.x *= framing;
    let fine = scatter>0.61;
    var size = select(0.0095,0.0042,fine)*(1.0+0.28*mist)*sqrt(framing);
    strength *= mix(0.72,1.0,framing)*select(0.68,2.3,fine);
    if mirror {
        let depth = pt.y+WB_PLINTH;
        if depth>0.69 { return o; }
        let wave = tnoise(vec3f(0.15*pt.x,2.9*(depth+WB_PLINTH),u.clock4.x/16.0));
        let chop = smoothstep(0.0,0.21,depth);
        pt = vec2f(pt.x+chop*0.49*(wave.b-0.5),-WB_PLINTH-depth*(1.0+0.53*(wave.r-0.22)));
        velocity = vec2f(4.3,0.);
        size *= 1.15;
        strength *= 0.30*exp(-3.0*depth)*smoothstep(0.27,0.70,wave.a);
    }
    // A highlight slides outward when the head strikes the lake.
    if after>=0.0 && scatter<0.19 {
        pt.y = -WB_PLINTH - 0.036*t;
        velocity = vec2f(3.5,0.);
        strength *= 1.55;
    }
    let a = vec3f(pt,1.);
    let b = vec3f(pt-velocity*select(0.014,0.0045,fine),1.);
    let quad = sim_quad(a,b,vi,size,1.);
    o.pos = quad.pos;
    o.q = quad.q;
    let coverage = min(1.0,size*u.res_y*0.5);
    o.col = (colour+select(0.012,0.18,fine))*strength*quad.dim*coverage*coverage;
    return o;
}

@fragment
fn fs_particles(in: WbOut) -> @location(0) vec4f {
    let w = max(0.0,1.0-dot(in.q,in.q));
    return vec4f(in.col*w*w,0.);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let t = u.clock4.x/4.0;
    let below = max(0.0,p.y-WB_PLINTH);
    let lake = tnoise(vec3f(0.15*p.x,2.9*p.y,t*0.25));
    let chop = smoothstep(0.0,0.26,below);
    let q = vec2f(p.x+chop*0.39*(lake.b-0.5),abs(WB_PLINTH-p.y)*(1.0+chop*(0.61+1.41*(lake.r-0.22))));
    var col = wb_city(q);
    let lamps = wb_lights();
    col += mix(lamps[0],lamps[1],0.5+0.4*cos(5.0*q.x))*0.22*exp(-11.0*q.y);
    col += lamps[1]*wb_soft(159.0*q.y)*0.56;
    if below > 0.0 {
        col *= (0.56+1.1*(lake.b-0.5))*exp(-2.6*below);
        col += vec3f(0.004,0.012,0.026);
    }
    return vec4f(col,1.0);
}
