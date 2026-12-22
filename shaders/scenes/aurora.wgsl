// @title Aurora
// @bloom 0.28
// Northern lights over a mountain lake. Sustained notes lift the curtains
// and draw out violet rays. Drums deepen the folds when the groove returns.

// Project each folded sheet along its rays. Keep the viewpoint over the
// lake: a camera advancing with absolute time eventually passed the lights.
fn curtain(p: vec2f, k: f32, sweep: f32) -> vec3f {
    let wind = TAU*u.clock4.z/32.0;
    let drift = TAU*u.flow/64.0;
    let near = 1.0-0.32*k;
    let bend = 0.14*sin(drift+1.5*k) + 0.096*p.x;
    let x = p.x - p.y*bend;
    let phase = wind + 2.3*k;
    let song = smoothstep(0.05,0.75,rx_mids());
    let focus = x - sweep*near + (0.19+0.18*k)*sin(phase+0.8*song);
    let lobe = bell(focus*(1.06+0.23*k));
    // Voices and pads move the whole canopy. Sample neighbouring bands
    // together so each part of the hem can follow a different note.
    let band = 0.09+0.59*abs(2.0*fract(0.18*x+0.14*k+0.29)-1.0);
    let tone = 0.5*spec_eased(band)+0.25*(spec_eased(band-0.045)+spec_eased(band+0.045));
    let rise = 0.48*song+0.52*tone;
    let crest = sin(x*2.6+phase+0.68*sin(3.4*x-drift));
    let veil = tnoise(vec3f(x*0.082+0.21*k, u.clock4.z/256.0, 0.54*k));
    let ripple = (veil.b-0.5)*0.56+0.014*sin(17.0*x-phase);
    // A consonant can trip the kick detector in an exposed vocal.
    // Give the folds a kick only when the low end comes with it.
    let kick = rx_kick()*smoothstep(0.06,0.44,rx_bass());
    let fold = (0.095+0.124*rise+0.112*kick)*crest + ripple;
    let edge = 0.16 + near*(0.073+0.24*lobe+fold+0.20*rise) + 0.04*rx_impact();
    let h = p.y-edge;
    let height = near*(0.36+0.34*rise+0.30*lobe+0.12*rx_tension());
    let z = h/height;
    if z < -0.48 || z > 1.64 { return vec3f(0.0); }

    // Parallel filaments stream upward inside each sheet. Their texture
    // travels on smooth clocks independently of the notes bending the hem.
    let strand = x + 0.054*sin(8.0*x-phase) + 0.066*veil.g
        + 0.075*sin(3.0*x+phase+1.15*rise);
    let threads = tnoise(vec3f(strand*1.23+0.31*k, x*0.37+h*0.12-u.clock4.z/128.0, x*0.19+u.clock4.w/256.0));
    let silk = tnoise(vec3f(strand*4.24, x*0.81+h*0.22-u.clock4.w/128.0, x*0.74+k*0.21));
    let ray = smoothstep(0.22,0.74,threads.g)*0.56+0.44*smoothstep(0.22,0.75,silk.a);
    let density = 0.13+ray*ray*2.38;
    let foot = smoothstep(-0.075,0.06,z);
    let fall = exp(-max(0.0,z)*(3.95-1.85*ray))*(1.0-smoothstep(0.68,1.60,z));
    let emerald = mix(vec3f(0.018,1.00,0.19),vec3f(0.012,0.86,0.90),0.5+0.46*sin(1.8*x+phase));
    let violet = mix(vec3f(0.24,0.065,0.87),vec3f(0.94,0.09,0.57),veil.g);
    let hue = mix(emerald,violet,smoothstep(0.11,0.63,z+0.18*rise));
    let glow = 0.091*bell(z*4.2);
    let rim = 0.32*bell((z-0.028)*31.0);
    let light = hue*(foot*fall*density+glow)+emerald*rim;
    return light*(0.21+0.79*lobe)*(0.42+0.89*veil.g)*(0.75+0.55*rise)*near;
}

fn stars(p: vec2f) -> vec3f {
    let q = p*82.0;
    let cell = floor(q);
    let seed = hash22(cell);
    let d = length(fract(q)-0.25-0.50*seed);
    let radius = max(0.074,96.0/u.res_y);
    return vec3f(0.39,0.49,0.67)*smoothstep(0.966,1.0,hash21(cell+4.0))
        *bell(d/radius)*min(1.0,0.12/radius);
}

fn sky(p: vec2f) -> vec3f {
    let sweep = 0.56*min(aspect(),1.6)*sin(TAU*u.flow/32.0);
    var col = vec3f(0.002,0.005,0.021)+vec3f(0.024,0.056,0.106)*exp(-p.y*4.1);
    col += stars(p);
    for (var i=0; i<3; i++) {
        col += curtain(p,f32(i),sweep);
    }
    return col;
}

fn mountains(x: f32) -> f32 {
    let ridge = 1.0-abs(2.0*fbm(vec2f(x*2.0,6.3))-1.0);
    return 0.03+0.16*ridge*ridge + 0.044*fbm(vec2f(x*13.0,9.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let horizon = 0.22;
    let depth = p.y-horizon;
    var q = vec2f(p.x,abs(depth));
    let lake = depth>0.0;
    if lake {
        let waves = tnoise(vec3f(p.x*0.48,p.y*3.7-u.clock4.x/256.0,u.clock4.z/128.0));
        q += (waves.ga-0.5)*vec2f(0.113,0.39)*depth;
    }
    let ridge = mountains(q.x);
    var col = sky(q);
    if q.y < ridge {
        let slope = (ridge-mountains(q.x-0.014))*28.0;
        let snow = smoothstep(ridge-0.088,ridge,q.y)*smoothstep(0.10,0.22,ridge);
        col = vec3f(0.003,0.006,0.015)+snow*(0.18+clamp(slope,0.0,0.8))*(vec3f(0.083,0.14,0.20)+0.24*col);
    }
    if lake {
        col *= 0.50*exp(-1.41*depth);
    }
    return vec4f(col,1.0);
}
