// @title Breakwater
// @bloom 0.31
// A lighthouse sweeps the spray over a moonlit sea as the kick lifts the breakers.

const BW_SEA = 0.255;
const BW_LAMP = vec2f(-0.72,-0.455);
const BW_MOON = vec2f(0.88,-0.48);
const BW_ICE = vec3f(0.22,0.55,0.87);
const_assert BW_LAMP.y+0.59 < BW_SEA;

fn bw_soft(x: f32) -> f32 { return exp(-x*x); }

fn bw_tower(sky: vec3f, q: vec2f, beam: vec3f, px: f32) -> vec3f {
    let x = abs(q.x);
    let y = q.y;
    let dark = vec3f(0.007,0.012,0.027);
    let red = vec3f(0.41,0.043,0.025);
    var col = sky;
    // Cut the balcony, rail and lamp out of the same silhouette as the
    // tapering stonework. Only the light beyond the lens moves.
    let radius = 0.074+0.063*y;
    let v = clamp(q.x/max(0.02,radius),-1.0,1.0);
    let shaft = max(x-radius,max(0.076-y,y-0.65));
    let band = smoothstep(0.091,0.096,abs(y-0.327));
    let wall = mix(red,vec3f(0.56,0.63,0.77),band);
    let moon = 0.061+0.65*smoothstep(-0.24,0.91,v);
    let panes = max(abs(q.x-0.031)-0.012,abs(fract(y*6.3+0.31)-0.5)*0.159-0.023);
    var paint = wall*moon+dark+beam*0.18*bw_soft((y-0.09)*13.0);
    paint = mix(paint,beam*0.85,1.0-smoothstep(-px,px,panes));
    col = mix(col,paint,1.0-smoothstep(-px,px,shaft));
    let deck = max(x-0.124,abs(y-0.077)-0.012);
    let rail = max(x-0.116,min(abs(y-0.025)-0.003,
        max(abs(y-0.05)-0.026,abs(fract(q.x*27.0+0.5)-0.5)/27.0-0.0025)));
    let roof = max(x-0.098,max(y+0.068,-y-0.136+0.59*x));
    let mast = max(x-0.005,abs(y+0.147)-0.035);
    let trim = min(min(deck,rail),min(roof,mast));
    col = mix(col,dark+red*0.34*smoothstep(0.0,0.085,q.x),1.0-smoothstep(-px,px,trim));
    let frame = max(x-0.068,abs(y)-0.067);
    let pane = 0.18+0.95*bw_soft(22.0*x);
    col = mix(col,beam*pane,1.0-smoothstep(-px,px,frame));
    let post = max(abs(x-0.063)-0.005,abs(y)-0.068);
    return mix(col,dark,1.0-smoothstep(-px,px,post));
}

fn bw_water(p: vec2f, t: f32, beam: vec3f, px: f32) -> vec3f {
    let depth = p.y-BW_SEA;
    let ripples = tnoise(vec3f(0.09*p.x,2.3*depth,t*0.25));
    let reflection = p.x+(0.64+depth)*(ripples.b-0.5);
    let silver = BW_ICE*bw_soft((reflection-BW_MOON.x)*3.8);
    let amber = beam*bw_soft((reflection-BW_LAMP.x)*5.1);
    let light = silver+amber;
    var col = vec3f(0.01,0.029,0.068)+light*(0.13+0.9*ripples.r);
    // The swells overlap from back to front. Preserve a quiet strip
    // at the horizon and let spray move faster than the wave carrying it.
    for (var i=0; i<6; i++) {
        let k = f32(i);
        let s = (k+1.0)/6.0;
        let travel = 4.9*p.x-TAU*t+2.18*k;
        let swell = 0.5+0.5*sin(travel+0.66*sin(1.72*p.x-TAU*t*0.5+k));
        let chop = tnoise(vec3f(0.37*p.x-t*0.25,k*0.14,0.25*t));
        let note = spec_eased(0.5+0.5*sin(1.62*p.x+k));
        let crest = s*(0.057+0.076*rx_bass()+0.18*rx_kick())*(0.24+0.76*swell*swell);
        let top = max(0.017,0.043+0.73*s*s-crest-s*(0.057*note+0.17*(chop.b-0.5)));
        let d = depth-top;
        if d < -0.045*s { continue; }
        let spray = tnoise(vec3f(1.57*p.x-t,4.8*d,k*0.15+t*0.25));
        let foam = smoothstep(0.33,0.66,spray.b+0.16*chop.r);
        let whitecap = bw_soft(d/(0.004+0.023*s))*(0.23+foam)*(0.28+0.72*swell);
        let slope = exp(-max(d,0.0)/(0.022+0.078*s));
        let blue = vec3f(0.012,0.129,0.171)*(0.31+chop.r+swell);
        let face = vec3f(0.003,0.012,0.032)+(blue+0.46*light)*slope
            + light*smoothstep(0.19,0.54,ripples.r)*(0.65+0.58*spray.r);
        col = mix(col,face,smoothstep(-px,px,d));
        col += (vec3f(0.36,0.74,0.99)+light)*whitecap;
    }
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let px = 2.0/u.res_y;
    let t = u.clock4.x/8.0;
    let swing = sin(TAU*u.clock4.z/32.0);
    let hue = palette(0.76+0.08*swing);
    let beam = 0.58*hue*hue+vec3f(0.62,0.36,0.14);
    let q = p-BW_LAMP;
    let dist = length(p-BW_MOON);
    let cloud = tnoise(vec3f(p*vec2f(0.072,0.17)-vec2f(t/32.0,0.0),0.024*swing));
    let haze = smoothstep(0.31,0.73,cloud.b+0.18*cloud.r);
    let night = vec3f(0.005,0.012,0.041);
    let horizon = exp(-3.1*abs(p.y-BW_SEA));
    var col = night+(BW_ICE*0.15+beam*0.13)*horizon;
    col += BW_ICE*0.42*bw_soft(dist*2.08);
    let maria = tnoise(vec3f(p*0.29,0.12));
    col += vec3f(0.84,1.13,1.42)*(1.0-smoothstep(0.19-px,0.19+px,dist))*(0.6+maria.r);
    col = mix(col,night+BW_ICE*(0.048+0.21*horizon+0.12*bw_soft(2.5*dist)),0.79*haze);

    let sweep = q.y-q.x*(0.19*swing+0.046);
    let width = 0.035+abs(q.x)*(0.055+0.095*rx_kick()+0.027*rx_mids());
    let mist = tnoise(vec3f(0.19*p.x-t/16.0,0.26*p.y,t/16.0));
    let fan = bw_soft(sweep/width)*(0.18+haze+0.49*mist.r);
    col += beam*fan*exp(-0.49*abs(q.x))*(1.0-smoothstep(0.0,BW_SEA,p.y));
    if abs(q.x)<0.16 { col = bw_tower(col,q,beam,px); }
    col += beam*(2.45*bw_soft(23.0*length(q))+0.21*bw_soft(5.5*length(q)));

    if p.y>BW_SEA { col = bw_water(p,t,beam,px); }
    // The rocky point reaches into the sea and covers the tower foot.
    let rock = tnoise(vec3f(0.48*p.x,0.52*p.y,0.75));
    let ledge = 0.084+0.33*abs(q.x)+0.068*(noise(vec2f(p.x*25.0,2.0))-0.5);
    let escarpment = max(ledge-p.y,p.y-0.423+0.13*abs(q.x))+0.13*(rock.b-0.5);
    let stone = night*0.59+BW_ICE*smoothstep(0.21,0.54,rock.r)
        *(0.045+0.33*bw_soft((p.y-ledge)*24.0));
    col = mix(col,stone,1.0-smoothstep(-px,px,escarpment));
    return vec4f(col,1.0);
}
