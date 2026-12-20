// @title Sonic Loom
// @bloom 0.23
// A wave rolls down a woven length of satin, lifting individual threads to the spectrum.

// The same surface coordinates decide which ribbon is uppermost and
// where it dives under its neighbour. Gaps show through to the dark set.
const SL_ROWS = 4.0;
const SL_WIDTH = 0.433;
const_assert SL_WIDTH < 0.5;

fn sl_shine(x: f32) -> f32 { return exp(-x*x); }

fn sl_satin(xy: vec2f, strand: f32, side: f32, colour: vec3f, phase: f32,
            tilt: f32, footprint: f32) -> vec3f {
    let x = xy.x;
    let bend = sin(PI*xy.y)*side;
    let top = cos(PI*xy.y)*side;
    let light = clamp(0.70+0.49*top+0.28*bend,0.11,1.32);
    // The highlight runs across the grain. Fade individual fibres
    // when they fall below two pixels.
    let strand_id = hash21(vec2f(strand,3.0));
    let fibres = 0.09*cos(82.0*x+strand_id*5.0+0.19*sin(8.0*xy.y))
               + 0.055*sin(173.0*x+strand_id*15.0);
    let tooth = 1.0+fibres*(1.0-smoothstep(0.012,0.043,footprint));
    let glint = sl_shine(5.8*(bend-0.41*sin(phase+strand*0.24)-tilt+0.18*x));
    let bevel = sl_shine(47.0*(abs(x)-0.369));
    let selvedge = sl_shine(54.0*(x+0.31));
    let gloss = colour*0.53+vec3f(0.44,0.36,0.29);
    var c = (colour*(0.52+0.34*strand_id)+gloss*(0.79*glint+0.42*bevel))*tooth;
    c += vec3f(0.85,0.47,0.16)*selvedge;
    return c*light*(1.0-0.4*smoothstep(0.32,SL_WIDTH,abs(x)));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let mid = TAU*u.clock4.z/32.0;
    let high = TAU*u.clock4.w/16.0;
    let swing = sin(TAU*u.clock4.x/64.0);
    let drive = rx_kick();
    let bass = rx_bass();
    // Invert two shears, one at a time. The cloth stays continuous
    // even as a kick pushes the two sides of the fold apart.
    let q = rot(-0.18+0.074*swing)*p;
    let x = q.x + (0.105+0.045*bass)*sin(3.0*q.y+mid);
    let axis = 0.17*sin(2.76*x-mid)+0.097*sin(4.7*x+mid+0.8);
    let y = q.y-axis;
    let front = abs(x-0.56*swing)-0.21-0.73*drive;
    let ridge = sl_shine(front*2.9);
    let width = 0.456+0.057*bass+0.104*drive+0.11*ridge;
    let loom = vec2f(x*8.65+0.49*sin(mid), SL_ROWS*(y/width)+0.19*sin(high));
    let cell = floor(loom+0.5);
    let loc = loom-cell;
    let parity = select(-1.0,1.0,fract((cell.x+cell.y)*0.5)<0.25);
    let amp = spec_eased(clamp(0.5+cell.x/32.0,0.0,1.0));
    let tail = SL_ROWS+0.51+amp*(0.81+0.62*drive);
    let aa = clamp(fwidth(loom),vec2f(0.005),vec2f(0.11));
    let threads = 1.0-smoothstep(vec2f(SL_WIDTH)-aa*0.52,vec2f(SL_WIDTH)+aa*0.52,abs(loc));
    let snip = tail-abs(loom.y)-0.19*abs(loc.x)+0.028*sin(45.0*loc.x);
    let ends = smoothstep(-aa.y,aa.y,snip);
    let warp = threads.x*ends;
    let weft = threads.y*select(0.0,1.0,abs(cell.y)<=SL_ROWS);

    let roll = 0.18*cos(x*2.76-mid)+0.39*ridge*front*3.0;
    let dye = palette(0.53+0.26*sin(0.27*cell.x+mid)+0.095*amp);
    let cool = palette(0.21+0.12*cos(cell.y*0.87-high));
    let fringe = smoothstep(SL_ROWS-0.4,SL_ROWS+0.35,abs(loom.y));
    let gold = vec3f(1.0,0.58,0.18);
    let vertical = mix(dye*dye,gold,0.66*fringe);
    let horizontal = cool*cool*0.49+vec3f(0.016,0.037,0.106);
    let a = sl_satin(loc,cell.x,parity,vertical,mid,roll,aa.x);
    let b = sl_satin(loc.yx,cell.y,-parity,horizontal,high,-roll,aa.y);
    let floor_col = vec3f(0.005,0.009,0.021)+dye*dye*0.088*sl_shine((abs(y)-width)*5.3);
    let across = mix(mix(floor_col,a,warp),b,weft);
    let down = mix(mix(floor_col,b,weft),a,warp);
    // Past the last cross-thread the free ends catch a narrow rim.
    var col = select(across,down,parity>0.0);
    col += gold*warp*sl_shine(snip*11.0);
    col *= (0.69+0.41*ridge+0.21*cos(3.8*x+mid))*(1.0-0.55*smoothstep(1.12,2.0,length(p)));
    return vec4f(col,1.0);
}
