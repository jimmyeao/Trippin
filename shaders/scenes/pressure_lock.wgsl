// @title Pressure Lock
// @bloom 0.38
// A precision shutter opens on the kick, revealing a spectrum turbine.
// Work in the plane of the instrument. The casing, overlapping blades
// and light behind them each have their own depth and reflection.

const pl_rest = 0.335;
const pl_bass = 0.108;
const pl_kick = 0.208;
const pl_drop = 0.055;
const pl_case = 0.79;
// The inscribed radius undershoots the corners by cos(pi/12).
// Even with all three controls at one, keep the bevel inside the case.
const_assert pl_rest + pl_bass + pl_kick + pl_drop + 0.015 < pl_case * 0.9659;

fn pl_stripe(d: f32, width: f32, aa: f32) -> f32 {
    return 1.0-smoothstep(width-aa, width+aa, abs(d));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let px = 2.0/u.res_y;
    let r = length(p);
    let a = angle(p);
    let swing = sin(TAU*u.clock4.x/64.0);
    let spin = TAU*u.clock4.z/32.0;
    let drive = rx_kick();
    let iris = pl_rest + pl_bass*rx_bass() + pl_kick*drive + pl_drop*rx_impact();
    let sector = TAU/12.0;

    // Each blade ends on a tangent to the same inscribed circle. The
    // seam continues out from that corner and sweeps under the next lip.
    let turn = 0.40*swing + 0.85*(iris-0.4);
    let local = fract((a-turn)/sector+0.5)-0.5;
    let gap = r*cos(sector*local)-iris;
    let travel = max(0.0, r-iris/cos(0.5*sector));
    let blade = fract((a-turn-1.18*travel)/sector+0.5);
    let seam = min(blade,1.0-blade)*sector*r;
    let hue = 0.54+0.21*cos(a-0.8*swing);
    let paint = palette(hue);
    let light = paint*paint + vec3f(0.015,0.006,0.012);
    let cool = palette(0.88+0.10*sin(a+turn));
    let steel = vec3f(0.51,0.63,0.78);
    let key = 0.5+0.5*cos(2.0*a-0.65*swing+0.9);

    // A pair of mirrored spectrum runs meet at their high and low
    // ends. Quantize the lookup in rotor space, never in screen space.
    let tooth = (a+spin-0.84*r)*64.0/TAU;
    let bin = (floor(tooth)+0.5)/64.0;
    let amp = spec_eased(abs(2.0*fract(bin)-1.0));
    let tip = 0.23+0.36*amp+0.065*rx_bass();
    let channel = abs(fract(tooth)-0.5)*r*TAU/64.0;
    let vane = pl_stripe(channel, 0.031*r, px);
    let inside = 1.0-smoothstep(tip-px,tip+px,r);
    let ember = mix(light,cool*cool,smoothstep(0.16,0.61,r));
    var rotor = ember*(0.045+0.17*inside+vane*inside*(0.28+0.62*amp));
    rotor += (ember+0.22)*vane*pl_stripe(r-tip,0.007,px)*0.95;
    rotor += light*(0.38*exp(-12.0*abs(gap))+0.12*exp(-18.0*abs(r-0.17)));
    // Recessed black hub, with a polished chamfer catching the softbox.
    let hub = steel*(0.012+0.065*key) + light*0.12*smoothstep(0.08,0.16,r);
    rotor = mix(hub,rotor,smoothstep(0.145-px,0.145+px,r));
    rotor += (cool*cool+0.16)*pl_stripe(r-0.146,0.005,px)*(0.4+key);

    // A long shadow on just one side of the seam gives the overlap depth.
    let brush = 0.82+0.18*sin(820.0*r+3.0*sin(71.0*r));
    let glint = pow(0.5+0.5*cos(2.0*a+3.7*r+blade*0.72-swing), 12.0);
    let shadow = smoothstep(0.0,0.24,blade)*(1.0-smoothstep(0.73,0.79,r));
    var face = steel*(0.031+0.105*key+0.41*glint)*brush*(0.35+0.65*blade);
    face += light*(0.38*exp(-8.5*abs(gap))+0.07*glint);
    face *= (0.26+0.74*shadow)*(1.0-0.7*exp(-120.0*seam));
    face += (steel*key+light*0.42)*pl_stripe((1.0-blade)*r*sector-0.006,0.002,px);
    face += (light+0.18)*pl_stripe(gap-0.009,0.006,px)*1.35;
    var col = mix(rotor,face,smoothstep(-px,px,gap));

    // Stationary retaining ring and countersunk fasteners.
    let edge = pl_case;
    let ticks = abs(fract(a*120.0/TAU+0.5)-0.5);
    let mark = pl_stripe(ticks,0.095,px*23.0)*pl_stripe(r-0.839,0.014,px);
    let bolt = length(vec2f(r-0.913,(fract(a/sector+0.5)-0.5)*sector*0.913));
    let specular = pow(key,9.0);
    var rim = steel*(0.042+0.26*specular)*brush + light*0.056;
    rim += light*(mark*0.62+0.79*pl_stripe(r-0.807,0.004,px));
    rim += steel*specular*(pl_stripe(r-0.876,0.004,px)+pl_stripe(r-0.949,0.006,px));
    rim *= 0.14+0.86*smoothstep(0.017,0.024,bolt);
    rim += steel*(0.09+0.32*key)*pl_stripe(bolt-0.017,0.0025,px);
    col *= 1.0-0.76*smoothstep(0.706,edge,r);
    col = mix(col,rim,smoothstep(edge-px,edge+px,r));
    let halo = exp(-4.0*abs(r-0.96))*(0.02+0.09*specular);
    let back = light*halo+steel*0.006;
    col = mix(col,back,smoothstep(0.959-px,0.959+px,r));
    return vec4f(col,1.0);
}
