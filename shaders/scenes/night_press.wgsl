// @title Night Press
// @no-dancer
// @bloom 0.23
// Brushed rollers stamp the playing track into a band of hot foil.
// Keep the line registered while the music cuts into both margins.

const np_clear = 0.246;
const np_max_height = 0.47;
const np_roll = 0.232;
const np_axle = 0.704;
// Neither short names nor the moving teeth can enter the other's space.
const_assert np_max_height*0.5 < np_clear;
const_assert np_clear+0.038+0.069+0.098 < np_axle-np_roll;

fn np_line(d: f32, width: f32, aa: f32) -> f32 {
    return 1.0-smoothstep(width-aa,width+aa,abs(d));
}

fn np_letter(p: vec2f, box_size: vec2f) -> f32 {
    if u.look4.w<0.0005 {
        let wave_y = 0.115*wave_eased(0.5+0.45*p.x/aspect());
        return np_line(p.y-wave_y,0.012,2.0/u.res_y);
    }
    return title_mask(p/box_size+0.5);
}

fn np_roller(p: vec2f, dye: vec3f, t: f32, px: f32) -> vec3f {
    // Convert screen y to a coordinate glued to the cylinder. The
    // brushed highlights stay in the studio while the knurl rolls past.
    let v = clamp((abs(p.y)-np_axle)/np_roll,-1.0,1.0);
    let z = sqrt(max(0.0,1.0-v*v));
    let phi = asin(v);
    let travel = phi+4.0*t;
    let axial = abs(p.x)/aspect();
    let spindle = smoothstep(0.78,0.79,axial);
    let collar = smoothstep(0.80,0.81,axial)*(1.0-smoothstep(0.93,0.94,axial));
    let gear = sin(39.0*travel+146.0*p.x)*sin(39.0*travel-146.0*p.x);
    let grain = 0.84+0.16*hash21(vec2f(floor(p.x*532.0),1.0));
    let shine = exp(-33.0*abs(v+0.27))+0.58*exp(-16.0*abs(v-0.68));
    let soft = exp(-4.0*abs(v+0.22));
    let reflection = exp(-5.0*abs(v+0.83));
    let lamp = 0.45+0.55*cos(3.0*axial+0.83*sin(t));
    let alloy = vec3f(0.57,0.66,0.78);
    var metal = alloy*(0.022+grain*(0.21*soft+0.63*shine)*(0.35+lamp));
    metal += dye*reflection*0.52;
    // The die carries interrupted registration marks at both ends.
    let cut = np_line(fract(travel*8.0/TAU)-0.5,0.062,px*9.0);
    let stamp = smoothstep(0.44,0.69,axial)*(1.0-spindle);
    metal *= 1.0-0.67*cut*stamp;
    metal *= 0.75+0.25*z;
    let shaft = alloy*(0.034+0.17*soft+0.18*shine);
    let grip = (alloy*0.09+dye*0.16)*(0.73+0.4*gear)*(0.5+soft+shine);
    metal = mix(metal,mix(shaft,grip,collar),spindle);
    let rings = np_line(axial-0.783,0.004,px)+np_line(axial-0.94,0.006,px);
    metal += (dye+0.14)*rings*(0.23+0.91*z);
    return metal;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let px = 2.0/u.res_y;
    let t = TAU*u.clock4.y/32.0;
    let swing = sin(TAU*u.clock4.x/64.0);
    let x = p.x/aspect();
    let y = abs(p.y);
    let gold = palette(0.76+0.08*swing);
    let copper = palette(0.40+0.17*cos(2.1*p.x+0.62*swing));
    let dye = mix(copper*copper,gold*gold,0.34);
    let foil = mix(gold*gold,vec3f(1.0,0.71,0.36),0.43);
    let glint = exp(-4.5*abs(p.x-0.54*p.y-1.5*sin(t)));
    let kick = rx_kick();
    let gap = np_axle-np_roll;
    let grain = hash21(floor(in.pos.xy));
    var col = vec3f(0.008,0.010,0.014)*(0.7+0.55*grain);
    if y<gap {
        // A dark, brushed foil web lets even a very long name read.
        let sheen = (0.88+0.18*grain)*(0.041+0.095*glint+0.048*cos(4.2*p.x+0.6*swing));
        col += dye*max(0.0,sheen)+vec3f(0.009,0.008,0.012);
        let ar = max(0.1,u.look4.w*2048.0/160.0);
        let h = min(np_max_height,1.74*aspect()/ar);
        let box_size = vec2f(h*ar,h);
        // Raise one lip and leave a displaced dark impression below it.
        let delta = vec2f(0.48,1.0)*min(0.065*h,0.004+0.012*kick);
        let ink = np_letter(p,box_size);
        let lower = np_letter(p-delta,box_size);
        let upper = np_letter(p+delta,box_size);
        let relief = max(0.0,lower-ink);
        let type_col = mix(foil,vec3f(1.0,0.94,0.80),0.32+0.26*glint);
        col = mix(col,dye*0.34,relief);
        col = mix(col,type_col*(0.69+0.19*cos(13.0*p.y)+0.65*glint),ink);
        col += (foil+0.36)*max(0.0,ink-lower)*1.12;
        col *= 1.0-0.40*max(0.0,ink-upper);

        // The jaws punch deeper into the unprinted margins on a kick.
        // An unchanging pitch lets each notch keep its own spectrum bin.
        let index = 48.0*x;
        let s = (floor(index)+0.5)/48.0;
        let amp = spec_eased(abs(s));
        let tooth = np_line(fract(index)-0.5,0.355,px*48.0/aspect());
        let height = 0.038+0.069*amp+0.098*kick;
        let d = y-np_clear;
        let inside = smoothstep(-px,px,d)*(1.0-smoothstep(height-px,height+px,d));
        let teeth = dye*(0.28+0.72*amp)+foil*0.22;
        col += teeth*tooth*inside*(0.42+0.34*cos(31.0*d+t));
        col += foil*tooth*np_line(d-height,0.004,px);
        col += foil*0.48*np_line(d-0.002,0.0018,px);
        col *= 0.34+0.66*smoothstep(0.0,0.062,gap-y);
    } else if y<np_axle+np_roll {
        col = np_roller(p,dye,t,px);
    }
    col *= 1.0-0.54*smoothstep(0.85,1.03,abs(x));
    return vec4f(col,1.0);
}
