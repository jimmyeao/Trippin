// @title Harbour Lights
// @no-dancer
// @bloom 0.38
// A DJ sign stands over the water between two fans of spectrum light.

// The image lives inside the square part of the rounded frame, including
// full bleed album covers. Reflection distortion only acts below the quay.
const HL_LOGO = 0.423;
const HL_FRAME = 0.507;
const HL_CORNER = 0.064;
const HL_QUAY = 0.26;
const_assert HL_LOGO + HL_CORNER < HL_FRAME;
const_assert HL_QUAY - 0.56 + HL_FRAME < HL_QUAY;

fn hl_square(p: vec2f) -> f32 {
    let q = abs(p)-vec2f(HL_FRAME-HL_CORNER);
    return length(max(q,vec2f(0.0)))+min(max(q.x,q.y),0.0)-HL_CORNER;
}

fn hl_line(x: f32, width: f32) -> f32 {
    let d = x/width;
    return exp(-d*d);
}

fn hl_stage(p: vec2f, phase: f32, haze: vec3f, gold: vec3f) -> vec3f {
    let h = HL_QUAY-p.y;
    let x = abs(p.x);
    let q = p-vec2f(0.0,HL_QUAY-0.56);
    let frame = hl_square(q);
    let blue = vec3f(0.061,0.186,0.52);
    // Distant harbour and a few isolated navigation lights behind the rig.
    let bank = exp(-2.75*abs(h));
    var col = vec3f(0.003,0.006,0.021)+blue*(0.16*bank+0.097*hl_line(x,1.5));
    col += haze*(0.22*bank+0.15*exp(-6.5*abs(frame)));
    let arclight = p.x*7.6;
    let pier = hash22(vec2f(floor(arclight),23.0));
    let d = vec2f(fract(arclight)-0.5,7.6*(h-0.044-0.067*pier.x));
    col += mix(blue,gold,pier.y)*pier.y*(2.3*exp(-309.0*dot(d,d))+0.37*exp(-13.0*dot(d,d)));

    // Invert the curvature of a rigid bank of 20 glass light guides
    // on each side. Vary the length of the luminous column inside.
    let rail = (x-0.539-0.47*h*h)*16.4;
    let id = floor(rail);
    let s = (clamp(id,0.0,19.0)+0.5)/20.0;
    let axis = fract(rail)-0.5;
    let side = sign(p.x);
    let freq = spec_eased(0.035+0.94*s);
    let chase = 0.5+0.5*cos(8.5*s-phase+side*0.42);
    let up = 0.18+0.39*freq+0.27*rx_kick()+0.12*chase+0.034*rx_impact();
    let tube = 1.11-0.49*s;
    let tip = tube*up;
    let hue = palette(0.28+0.57*s+0.07*sin(phase+side));
    let dye = hue*hue;
    let glass = smoothstep(0.0,0.12,rail)*(1.0-smoothstep(19.88,20.0,rail))
              *smoothstep(0.025,0.055,h)*(1.0-smoothstep(tube-0.015,tube,h));
    let foot = 1.0-smoothstep(0.048,0.092,h);
    let width = 0.107+0.050*chase;
    let led = hl_line(axis,width);
    let lit = 1.0-smoothstep(tip-0.02,tip+0.005,h);
    let glint = hl_line(h-tip,0.014);
    let coating = blue*(0.059+0.32*hl_line(axis+0.24,0.048));
    col = mix(col,coating,glass*hl_line(axis,0.34));
    col += glass*(dye*(lit*(2.75*led+0.22)+glint*0.46)+led*(0.54*glint+gold*foot));
    col += gold*(1.85*hl_line(h-0.027,0.005)+0.1*hl_line(h-0.027,0.034));

    let plate = vec3f(0.049,0.062,0.099)+haze*0.18+0.053*hl_line(q.y+0.36*q.x+0.28,0.14);
    col = mix(col,plate,1.0-smoothstep(-0.005,0.0,frame));
    let rim = mix(gold,haze,0.5+0.5*sin(5.0*q.y+phase));
    col += rim*(2.53*hl_line(frame,0.009)+0.32*exp(-abs(frame)*22.0))
         + vec3f(0.46)*hl_line(frame+0.025,0.003);
    let image = logo(q/(2.0*HL_LOGO)+0.5);
    return mix(col,min(untonemap(image.rgb),vec3f(2.6)),image.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let depth = max(p.y-HL_QUAY,0.0);
    let phase = TAU*u.clock4.z/16.0 + 1.8*sin(TAU*u.clock4.x/64.0);
    let colour = palette(0.40+0.15*sin(phase));
    let haze = colour*colour;
    let gold = mix(vec3f(1.0,0.39,0.11),palette(0.84),0.53);
    var point = p;
    var reflection = 1.0;
    if depth > 0.0 {
        // Long swells carry shorter, wind-driven facets. The same slopes
        // break up both the reflected artwork and the reflected guides.
        let water = vec2f(p.x,depth)/(depth+0.51);
        let swell = tnoise(vec3f(water*vec2f(0.54,4.0),u.clock4.y/64.0));
        let wind = tnoise(vec3f(water*vec2f(1.6,12.0)+swell.bg*0.18,u.clock4.w/32.0));
        let ripple = (swell.b-0.5)+0.54*(wind.b-0.5);
        let wake = sin(49.0*water.y-2.0*phase+2.1*p.x)*rx_kick();
        let rough = smoothstep(0.0,0.62,depth);
        point = vec2f(p.x+0.39*rough*(wind.g-0.48),
            HL_QUAY-1.36*depth+(0.98*ripple+0.061*wake)*rough);
        reflection = (0.50+0.28*wind.a)*exp(-1.74*depth);
    }
    let col = hl_stage(point,phase,haze,gold)*reflection;
    return vec4f(col*(1.0-0.48*smoothstep(1.29,2.07,length(p))),1.0);
}
