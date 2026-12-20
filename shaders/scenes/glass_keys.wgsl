// @title Glass Keys
// @bloom 0.26
// Three octaves of smoked crystal keys carry columns of light cut to the spectrum.

const GK_COUNT = 21.0;
const GK_IVORY = 1.04;
const GK_EBONY = 0.64;
const GK_TRAVEL = 0.128;
const GK_FACE = 0.147;
// Adjacent keys may be at opposite ends of their travel. Keep the
// side of the key visible through that full stroke.
const_assert GK_TRAVEL < GK_FACE;
const_assert GK_EBONY+GK_TRAVEL+GK_FACE < GK_IVORY;

fn gk_shine(x: f32) -> f32 { return exp(-x*x); }

fn gk_sharp(boundary: f32) -> bool {
    // No accidental between E and F, or B and the next C.
    let n = boundary-7.0*floor(boundary/7.0);
    return n != 0.0 && n != 3.0;
}

fn gk_key(bg: vec3f, uv: vec2f, index: f32, black: bool, swing: f32, px: f32) -> vec3f {
    let x = uv.x;
    let band = index/GK_COUNT;
    let note = spec_eased(band);
    let hammer = rx_kick()*(1.0-smoothstep(0.09,0.58,band));
    let accent = select(hammer,rx_snare(),black);
    let press = clamp(0.91*note+0.66*accent,0.0,1.0);
    let tip = select(GK_IVORY,GK_EBONY,black)+press*GK_TRAVEL;
    let face = select(GK_FACE,0.105,black);
    let end = tip+face;
    let radius = select(0.477,0.304,black);
    let side = (radius-abs(x))*0.16;
    let d = min(side,end-uv.y);
    let shadow = smoothstep(-0.036,0.003,side+0.012)*smoothstep(-0.06,0.0,end-uv.y);
    let under = bg*(1.0-0.83*shadow);
    if d < -px { return under; }

    // The transparent front faces refract the strip inside each key.
    // Both the fill and bevel use distance along the moving top.
    let depth = uv.y/tip;
    let hue = palette(0.19+0.71*band+0.09*swing);
    let dye = hue*hue+vec3f(0.031,0.021,0.067);
    let edge = gk_shine(151.0*(side-0.005));
    let seam = gk_shine(194.0*(uv.y-tip));
    let window = gk_shine(10.4*(depth-0.18-0.44*band+0.14*swing+0.032*x));
    let clear = vec3f(0.54,0.76,1.0);
    let warm = vec3f(1.0,0.73,0.44);
    var col = vec3f(0.025,0.033,0.063)+clear*(0.083+0.21*window)+dye*(0.047+0.084*depth);
    // A bright meniscus runs up from the nose of each crystal. The
    // display is a filter bank, so the whole low register can strike.
    let level = 0.112+0.448*note+0.266*rx_kick()+0.085*rx_bass();
    let fill = depth-1.0+level;
    let tube = smoothstep(0.008,0.027,side);
    let bands = 0.76+0.24*cos(TAU*depth*32.0);
    let light = 0.14*exp(-10.0*abs(fill))+tube*(bands*smoothstep(-0.025,0.019,fill)+0.53*gk_shine(77.0*fill));
    col += dye*light*(0.61+0.5*depth);
    col += (0.18*warm+0.42*dye)*edge;
    if black {
        col = vec3f(0.007,0.009,0.016)+clear*(0.13*window+0.052*edge);
        col += dye*(0.25+0.63*note)*gk_shine(126.0*(uv.y-tip+0.048));
        col += warm*0.31*gk_shine(94.0*(side-0.004))*smoothstep(-0.24,0.22,x);
    }
    if uv.y > tip {
        let v = (uv.y-tip)/face;
        col = select(dye*(0.18+0.31*edge+0.23*gk_shine((v-0.76)*6.0)),
                     vec3f(0.011,0.009,0.018)+dye*edge*0.13,black);
        col *= 1.0-0.92*v*v;
    }
    col += mix(warm,clear,band)*seam*select(0.93,0.42,black);
    col *= smoothstep(0.0,0.115,uv.y);
    return mix(under,col,smoothstep(-px,px,d));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let px = 2.0/u.res_y;
    let swing = sin(TAU*u.clock4.x/32.0);
    let pan = 0.067*sin(TAU*u.clock4.z/64.0);
    // Leave clearance for the near corners of the lacquer rail at full pan.
    let q = rot(0.043+0.037*swing)*p*1.105;
    let y = q.y+0.616;
    // Foreshortening applies to the whole instrument, including its rails.
    let pitch = 0.136+0.021*y;
    let x = (q.x+pan)/pitch+0.5*GK_COUNT;
    let outside = max(-x,x-GK_COUNT)*pitch;
    let rim = max(outside,y-1.36);
    let gold = vec3f(1.0,0.46,0.17);
    let glass = vec3f(0.18,0.31,0.55);
    let wash = gk_shine(2.2*(q.x-0.96*swing+q.y*0.41));
    var col = vec3f(0.009,0.012,0.021)+glass*(0.028+0.13*wash);
    col += gold*(0.22+wash)*gk_shine(163.0*(rim-0.027));
    col += glass*0.19*gk_shine(28.0*(rim-0.06));
    if outside < 0.0 {
        if y < 0.0 {
            // Light leaking back into the polished fallboard.
            let tint = palette(0.19+0.71*x/GK_COUNT+0.09*swing);
            col += tint*tint*exp(8.0*y)*(0.18+0.19*sin(PI*fract(x)));
            col += gold*(0.38+0.22*wash)*gk_shine(139.0*(y+0.09));
            col += vec3f(0.18,0.009,0.012)*gk_shine(58.0*(y+0.026));
        } else if y < 1.36 {
            col = gk_key(vec3f(0.002),vec2f(fract(x)-0.5,y),floor(x)+0.5,false,swing,px);
            let boundary = floor(x+0.5);
            if gk_sharp(boundary) {
                col = gk_key(col,vec2f(x-boundary,y),boundary,true,swing,px);
            }
        }
    }
    return vec4f(col*(0.965+0.07*hash21(floor(in.pos.xy))),1.0);
}
