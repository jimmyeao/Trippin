// @title Vermilion Lock
// @bloom 0.18
// A copper zip parts a midnight coat to let a current of silk through.

const VL_COPPER = vec3f(1.,0.42,0.15);
const VL_STEEL = vec3f(0.53,0.74,1.);
fn vl_bell(x:f32) -> f32 {return exp(-x*x);}
fn vl_box(p:vec2f,r:vec2f,b:f32) -> f32 {
    let q = abs(p)-r+b;
    return length(max(q,vec2f(0.)))+min(0.,max(q.x,q.y))-b;
}
fn vl_mask(d:f32,aa:f32) -> f32 {return 1.-smoothstep(-aa,aa,d);}

// The bevel normal is taken from the screen gradient of each machined
// contour, including the reverse bevel inside the handle.
fn vl_alloy(p:vec2f,d:f32,rad:f32,t:f32,tint:vec3f,aa:f32) -> vec3f {
    let g = vec2f(dpdx(d),dpdy(d));
    let slope = smoothstep(-rad,0.004,d);
    let n = g*inverseSqrt(max(0.00000001,dot(g,g)))*slope;
    let v = p.x+0.34*p.y+0.26*sin(t)+n.x*0.58+n.y*0.27;
    let brush = tnoise(vec3f(0.23*p.x,5.6*p.y,0.2)).r;
    let gloss = 0.86+0.24*brush;
    let key = vl_bell(5.*sin(4.*v))+0.41*vl_bell(2.*sin(4.*v+0.46));
    let cool = vl_bell((n.y+0.68+0.14*sin(4.*p.x+t))*6.);
    let warm = vl_bell((n.x-0.64)*5.);
    let rim = vl_bell((d+rad*0.24)/max(aa,rad*0.135));
    let body = (0.065+0.9*key+0.24*vl_bell(2.5*(v-0.22)))*gloss;
    return tint*(body*(1.-0.85*slope)+rim*(0.18+0.42*key)+1.22*warm)
        +VL_STEEL*(0.77*cool+0.45*key*key+0.06*rim)+vec3f(0.014,0.008,0.013);
}

fn vl_teeth(base:vec3f,p:vec2f,side:f32,t:f32,aa:f32) -> vec3f {
    // Stagger the opposing rows by half a pitch. Wide roots clamp the
    // braid while the narrow heads interleave behind the slider.
    let x = (fract(p.x/0.164+0.25*side)-0.5)*0.164;
    let y = p.y*side;
    let root = vl_box(vec2f(x,y-0.159),vec2f(0.072,0.085),0.024);
    let head = vl_box(vec2f(x,y-0.031),vec2f(0.035+0.004*cos(47.*(y+0.019)),0.09),0.025);
    let d = min(root,head);
    let tooth = vl_alloy(p+vec2f(0.69*x,0.),d,0.028,t,VL_COPPER,aa);
    let nick = vl_bell((y-0.194)*106.)*vl_mask(abs(x)-0.039,aa);
    let shadow = 1.-0.88*vl_mask(d-0.018,0.037);
    let flank = vec3f(0.07,0.016,0.003)+VL_COPPER*0.26*vl_bell((x+0.046)*87.);
    let under = mix(base*shadow,flank,vl_mask(d-0.016,aa));
    return mix(under,tooth*(1.-0.77*nick),vl_mask(d,aa));
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = u.clock4.y*TAU/32.;
    let m = u.clock4.z*TAU/32.;
    let k = rx_kick();
    let portrait = aspect()<1.;
    let fit = select(min(1.,aspect()/1.42),min(0.76,aspect()/0.97),portrait);
    let aa = 1.45/(u.res_y*fit);
    let uv = centred(in.uv)/fit;
    let p = rot(select(0.29,-1.37,portrait)+0.059*sin(t))*uv+vec2f(0.08*sin(t),0.);
    let lock = -0.29+0.225*sin(t)+0.31*k+0.073*rx_bass();
    let q = p-vec2f(lock,0.);
    let run = max(0.,0.11-q.x);
    let spread = run*run/(run+0.35)*(0.46+0.13*k+0.08*rx_mids());
    let y = abs(p.y)-spread;
    // Taut twill, two welts and a recessed row of lock stitches.
    let grain = tnoise(vec3f(vec2f(p.x,y)*5.,0.52));
    let fold = sin(6.*y-1.7*p.x+0.68*cos(4.*p.x+t));
    let twill = sin(p.x*199.+abs(fract(y*10.)-0.5)*12.);
    let nap = 0.85+0.32*grain.b+0.17*twill*vl_bell(107.*aa);
    let dye = palette(0.32+0.21*sin(t-1.4*p.x));
    let edge = vl_bell(12.*(y-0.25));
    var fabric = vec3f(0.008,0.025,0.066)*(0.28+pow(0.5+0.5*fold,3.)*1.9);
    fabric += VL_STEEL*0.09*vl_bell(32.*(y-0.451));
    fabric *= 1.-0.85*vl_bell(54.*(y-0.412));
    fabric += edge*(dye*dye*0.27+0.067*VL_COPPER);
    let stitch = vl_box(vec2f((fract(p.x/0.142)-0.5)*0.142,y-0.355),vec2f(0.057,0.009),0.009);
    let end = abs(fract(p.x/0.142)-0.5);
    let sink = vl_bell(13.*(end-0.39))*vl_bell(41.*(y-0.355));
    let thread = vl_bell((y-0.351+0.002*sin(p.x*400.))*154.);
    fabric = mix(fabric*nap*(1.-0.82*vl_mask(stitch-0.006,aa*2.)),
        VL_COPPER*(0.19+0.79*thread+0.24*grain.r),vl_mask(stitch,aa))*(1.-0.87*sink);
    // Light runs down a second layer of gathered silk behind the opening.
    let band = mix(u.spec_e[1].z,u.spec_e[5].y,smoothstep(-1.8,0.,p.x));
    let z = p.y+0.16*sin(3.*p.x+m)+0.042*sin(8.*p.x-2.*m)*(1.+band);
    let flute = 9.*z+1.4*sin(6.*z+4.*p.x-t)+m;
    let velvet = palette(0.49+0.41*sin(4.*z+1.9*p.x-t));
    let crest = vl_bell(3.*sin(flute));
    // Follow the warp across the folds, filtering the strands where
    // they bunch up. Let the blue thread catch light on the reverse.
    let warp = 209.*z+3.*sin(flute);
    let silk = 1.+0.23*cos(warp)*vl_bell(0.51*fwidth(warp));
    let lining = (velvet*velvet*(0.21+1.4*crest+0.18*cos(flute))+0.22*crest*crest
        +VL_STEEL*0.102*vl_bell(6.*cos(flute+0.53)))*silk;
    var col = mix(lining*(0.21+0.79*smoothstep(0.,0.26,-y)),fabric,smoothstep(0.115,0.13,y));
    col = vl_teeth(col,p+vec2f(0.,spread),-1.,t,aa);
    col = vl_teeth(col,p-vec2f(0.,spread),1.,t,aa);

    let shell = vl_box(q,vec2f(0.279,0.248-0.32*q.x),0.088);
    let frame = vl_alloy(q,shell,0.062,t,VL_STEEL,aa);
    let inset = vl_mask(shell+0.063,aa);
    col *= 1.-0.93*vl_mask(shell-0.047,0.081);
    col = mix(col,frame*(1.-0.83*inset)+VL_COPPER*vl_bell(92.*(shell+0.077)),vl_mask(shell,aa));
    // Free end trails the carriage, pivot stays pinned.
    let arm = rot(-0.15-0.23*sin(m)+0.18*k)*(q+vec2f(0.097,0.));
    let tab = vl_box(arm-vec2f(0.47,0.),vec2f(0.57,0.149+0.048*arm.x),0.084);
    let hole = vl_box(arm-vec2f(0.735,0.),vec2f(0.211,0.093),0.053);
    let rim = max(tab,-hole);
    let grip = vl_alloy(arm,rim,0.048,t,VL_COPPER,aa);
    let slot = vl_box(arm-vec2f(0.298,0.),vec2f(0.153,0.075),0.042);
    let enamel = dye*dye*(0.11+0.64*vl_bell(16.*(arm.y-0.045)))+0.16*vl_bell(46.*(arm.y+0.049));
    col *= 1.-0.9*vl_mask(rim-0.046,0.07);
    col = mix(col,VL_COPPER*(0.07+0.14*vl_bell(6.*sin(12.*arm.x+t))),vl_mask(rim-0.019,aa));
    col = mix(col,mix(grip,enamel,vl_mask(slot,aa)),vl_mask(rim,aa));
    let pin = length(arm)-0.096;
    let stud = vl_alloy(arm,pin,0.088,t,VL_STEEL,aa);
    col = mix(col,stud*(1.-0.89*vl_bell(204.*(pin+0.029))),vl_mask(pin,aa));
    return vec4f(col*(0.34+0.66*vl_bell(0.59*length(uv))),1.);
}
