// @title Borrowed Noon
// @bloom 0.22
// Star-fine sand pours through a blown glass waist. Each beat lifts
// another ridge from the impact point and hollows out the upper bed.
const BN_GOLD = vec3f(1.,0.51,0.153);
const BN_BLUE = vec3f(0.37,0.68,1.);
fn bn_bell(x:f32) -> f32 {return exp(-x*x);}
fn bn_mask(x:f32,aa:f32) -> f32 {return 1.-smoothstep(-aa,aa,x);}

fn bn_radius(h:f32) -> f32 {
    let v = smoothstep(0.,0.592,h);
    return 0.041+0.451*v-1.55*pow(max(0.,h-0.564),2.);
}

// Turned brass collars. Project the front half of each bead around
// the curved seat and carry the same strip lights through the steps.
fn bn_collar(c:vec3f,p:vec2f,t:f32,aa:f32) -> vec3f {
    let x = p.x/0.548;
    let front = sqrt(max(0.,1.-x*x));
    let h = abs(p.y-0.044*front);
    let d = max(abs(p.x)-0.548,abs(h-0.824)-0.064);
    let seat = max(abs(p.x)-0.469,abs(h-0.754)-0.027);
    let profile = min(d,seat);
    // Rear half of the elliptical lid and its inset circular recess.
    let lid = length(vec2f(x,(p.y+0.888)/0.044));
    let top = BN_GOLD*(0.065+0.043*cos(44.*lid)*bn_bell(362.*aa)+0.34*bn_bell(66.*(lid-0.91))
        +0.13*bn_bell(6.*(x+0.38*cos(t))))+BN_BLUE*0.036;
    let foot = length(vec2f(x,(p.y-0.76)/0.044));
    let ledge = bn_mask(foot-1.,aa*19.)*smoothstep(0.414,0.439,abs(p.x));
    let behind = mix(mix(c,0.17*top,ledge),top,bn_mask(lid-1.,aa*21.));
    let a = asin(clamp(x,-1.,1.));
    let polish = bn_bell(7.*sin(3.6*a+0.49*sin(t)+0.6))
        +0.48*bn_bell(2.*sin(3.6*a+0.62*sin(t)+0.94));
    let lathe = 0.78+0.22*cos(560.*h)*bn_bell(220.*aa);
    let bead = bn_bell(183.*(h-0.767))+bn_bell(153.*(h-0.875))+bn_bell(264.*(h-0.817));
    var gold = (BN_GOLD*(0.048+0.96*polish)+BN_BLUE*0.25*polish*polish)*lathe;
    gold *= 1.-0.85*bn_bell(147.*(h-0.79));
    gold += BN_GOLD*bead*(0.22+1.01*polish);
    gold *= 1.-0.49*bn_bell(48.*(h-0.848))*(0.5+0.5*cos(a*187.))*smoothstep(0.14,0.56,front);
    return mix(behind,gold,bn_mask(profile,aa));
}

// Two depth planes of soft, out-of-focus dust, with periodic drift.
fn bn_dust(p:vec2f,t:f32,blur:f32) -> vec3f {
    let id = floor(p);
    let local = fract(p)-0.5;
    let seed = hash22(id);
    let pos = local-0.26*(seed-0.5)-0.18*sin(vec2f(t,2.*t)+seed*TAU);
    let d = length(pos);
    let r = 0.012+blur*seed.x;
    let weight = smoothstep(0.58,1.,seed.y)*bn_bell(0.98*d/r);
    return mix(BN_BLUE,BN_GOLD,seed.x)*weight*(0.058+0.32*bn_bell(42.*r));
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.y/64.;
    let m = TAU*u.clock4.z/32.;
    let b = TAU*u.clock4.x/32.;
    let k = rx_kick();
    let fit = min(1.,aspect()/0.66);
    let aa = 1.6/(u.res_y*fit);
    let p = centred(in.uv)/fit+vec2f(0.066*sin(t),0.013*cos(t));
    let h = abs(p.y);
    // Keep the projected radius well defined beyond the end caps, even
    // when a tall crop leaves a large amount of backdrop in view.
    let rad = bn_radius(min(h,0.84));
    let d = abs(p.x)-rad;
    let x = clamp(p.x/rad,-1.,1.);
    let z = sqrt(max(0.,1.-x*x));
    let slope = (bn_radius(h+0.002)-bn_radius(h-0.002))*250.*sign(p.y);
    let n = normalize(vec3f(x,-slope,z));
    let rd = vec3f(0.,0.,-1.);
    let ray = refract(rd,n,0.6667);
    let refl = reflect(rd,n);
    let fres = 0.039+0.961*pow(1.-n.z,4.);
    let aperture = bn_mask(d,aa)*bn_mask(h-0.8,aa);
    // The sand sits against the inner wall. Use a much shorter
    // refraction path than the one across the empty glass chamber.
    let q = p+ray.xy*rad*vec2f(0.45,0.103);
    let backdrop = p+ray.xy*rad*0.76*aperture;
    let dye = palette(0.29+0.17*cos(t));
    var col = vec3f(0.002,0.004,0.013)+BN_BLUE*vec3f(0.025,0.097,0.18)*
        bn_bell(1.87*length(backdrop-vec2f(0.39*cos(t),-0.3)));
    col += 0.17*dye*dye*bn_bell(1.63*length(backdrop+vec2f(0.44,0.44)));
    col += bn_dust(backdrop*5.,t,0.087)+bn_dust(backdrop*8.,m,0.014);

    // View into the bowl. At the top a conical depression, below it a
    // growing heap. The ripple moves outwards on the smooth bass clock.
    let ucap = p.y<0.;
    let xz = vec2f(q.x,z*rad);
    let a = atan2(xz.x,xz.y+0.0001);
    let depth = 0.083*z*rad;
    let r = abs(q.x)+0.032*cos(a*4.+t)*u.spec_e[4].w;
    let flow = 0.052*sin(b);
    let ring = sin(34.*r-4.*b+0.46*cos(3.*a+t));
    let crater = (0.056+0.138*k+0.03*rx_bass())*bn_bell(7.*r);
    let top = -0.51+flow+crater+depth+0.017*ring;
    let bottom = 0.426+flow+0.59*abs(q.x)-0.155*k-0.044*rx_bass()+depth+
        (0.011+0.015*u.spec_e[1].z)*ring;
    let surface = select(bottom,top,ucap);
    let height = p.y-surface;
    let inside = abs(x)*(1.+0.052/rad);
    let sn = tnoise(vec3f(q*3.2,0.1+0.081*sin(m)));
    let stratum = q.y+0.18*q.x+0.051*sin(6.*q.x+m)+0.024*sn.g-0.065*k;
    let bands = palette(0.49+0.38*cos(12.*stratum-b*2.));
    let grains = mix(vec2f(0.5),hash22(floor(q*404.)),1.-smoothstep(0.0024,0.008,aa));
    let glint = pow(grains.x,18.)*bn_bell(3.*sin(a*3.+t+grains.y*4.));
    let dune = 0.56+0.24*sin(77.*stratum+sn.r*2.)+0.2*sn.b;
    let bed = bn_mask(-height,aa)*bn_mask(inside-1.,aa/rad);
    let sand = mix(BN_GOLD,bands*bands,0.95);
    let key = 0.33+0.66*z+0.34*bn_bell(4.*(x+0.57));
    let bank = sand*(dune+0.56*grains.y)*key+BN_GOLD*glint*1.88;
    let crest = bn_bell(height*16.);
    let surfaceLight = (0.19+1.04*grains.x)*crest*(0.86+0.27*ring);
    col = mix(col,bank+BN_GOLD*surfaceLight,bed*aperture);

    // A narrow pour with separate grain speeds. Integer travel in the
    // periodic noise volume keeps the stream continuous at clock wrap.
    let fall = max(0.,p.y);
    let noise = tnoise(vec3f(2.6*p.x,0.83*p.y-4.*u.clock4.y/32.,0.48));
    let axis = p.x+fall*(0.038+0.16*rx_mids())*sin(12.*p.y-5.*m);
    let throat = 0.006+0.013*k+0.007*noise.r+0.041*pow(max(0.,-p.y*3.9),2.);
    let stream = bn_bell(axis/throat)*smoothstep(-0.35,-0.17,p.y)*bn_mask(p.y-bottom,0.021);
    let pour = aperture*bn_mask(d+0.012,aa);
    let flecks = tnoise(vec3f(p.x*11.,p.y*3.7-0.5*u.clock4.y,0.64)).r;
    col += pour*BN_GOLD*(0.64+2.72*noise.b+1.64*flecks*flecks)*stream;
    let impact = length(vec2f(axis,1.25*(p.y-bottom)));
    col += pour*BN_GOLD*bn_bell(12.*impact)*(0.58+0.62*grains.x);
    col += pour*BN_GOLD*smoothstep(0.81,0.98,noise.g)*bn_bell(axis*13.)*smoothstep(0.,0.21,fall)*bn_mask(height,0.022);

    // Curved glass picks up long softboxes on both sides. Fade their
    // backs so a silhouette reads as glass instead of an opaque mirror.
    let card = rot(0.11*sin(t))*refl.xy;
    let strip = bn_bell((card.x+0.69)*10.)+0.53*bn_bell((card.x+0.52)*32.);
    let gold = bn_bell((card.x-0.76)*17.);
    let light = (BN_BLUE*strip*bn_bell(1.37*card.y)+BN_GOLD*gold*bn_bell(1.81*card.y))
        *smoothstep(-0.12,0.48,refl.z);
    let edge = bn_bell(99.*(d+0.017));
    let rim = bn_bell(143.*(d+0.005))*bn_bell(8.*(h-0.57));
    let gleam = bn_bell((x+0.878+0.048*cos(t))*51.)*bn_bell((h-0.58)*9.);
    let glass = light*(0.45+3.1*fres)+BN_BLUE*(0.12*edge+0.14*fres+0.83*rim+0.71*gleam)
        +dye*dye*0.32*fres;
    col = mix(col,col*(1.-0.67*fres)+glass,aperture);
    col = bn_collar(col,p,t,aa);
    return vec4f(col*(0.41+0.59*bn_bell(0.68*length(p))),1.);
}
