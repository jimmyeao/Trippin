// @title Oxide Waltz
// @bloom 0.16
// A pair of open reels running past a spring-loaded guide. Two needles
// read the low and middle registers under warm instrument glass.

const OW_STEEL = vec3f(0.63,0.78,1.);
const OW_BRASS = vec3f(1.,0.51,0.14);
const OW_BLACK = vec3f(0.004,0.007,0.015);

fn ow_bell(x:f32) -> f32 {return exp(-x*x);}
fn ow_inside(d:f32,aa:f32) -> f32 {return 1.-smoothstep(-aa,aa,d);}
fn ow_box(p:vec2f,w:vec2f,r:f32) -> f32 {
    let q = abs(p)-w+r;
    return length(max(q,vec2f(0.)))+min(0.,max(q.x,q.y))-r;
}
fn ow_seg(p:vec2f,a:vec2f,b:vec2f) -> f32 {
    let d = b-a;
    return length(p-a-clamp(dot(p-a,d)/dot(d,d),0.,1.)*d);
}
fn ow_polish(a:f32,t:f32) -> vec3f {
    let cut = cos(a+0.84+0.37*sin(t));
    let rim = cos(a-0.33-0.37*cos(t));
    return OW_STEEL*(0.061+0.31*ow_bell(cut*2.8)+1.14*ow_bell(cut*19.))
        +vec3f(1.,0.72,0.39)*(0.19*ow_bell(rim*3.4)+0.64*ow_bell(rim*14.));
}
fn ow_cap(p:vec2f,t:f32,aa:f32) -> vec3f {
    let r = length(p);
    let a = atan2(p.y,p.x+0.00001);
    let body = ow_polish(a,t);
    let rim = ow_bell(41.*(r-0.92))+ow_bell(54.*(r-0.68));
    let seat = ow_inside(r-0.55,aa);
    let screw = ow_inside(ow_box(rot(t)*p,vec2f(0.29,0.049),0.024),aa);
    return mix(body*(0.23+0.76*rim),mix(0.38*body+0.13*OW_STEEL,OW_BLACK,screw),seat)
        +OW_BRASS*rim*0.14;
}

// Illuminated moving-coil instrument. Tick marks and needle share a
// pivot below the window. The shadow falls onto the dial behind it.
fn ow_meter(p:vec2f,t:f32,v:f32,aa:f32) -> vec3f {
    let d = ow_box(p,vec2f(0.288,0.119),0.026);
    let q = p-vec2f(0.,0.191);
    let a = atan2(q.x,-q.y);
    let r = length(q);
    let scale = abs(a)*1.42;
    let face = vec3f(1.,0.53,0.162)*(0.79-1.1*p.y)*(0.36+0.64*smoothstep(0.,0.047,-d));
    let red = smoothstep(0.43,0.46,a);
    let arc = ow_inside(abs(r-0.221)-0.003-0.006*red,aa);
    let major = ow_inside(abs(sin(a*PI/0.21))*0.016-0.0016,aa);
    let minor = ow_inside(abs(sin(a*PI/0.07))*0.0054-0.0016,aa);
    let tooth = max(major*ow_inside(abs(r-0.248)-0.026,aa),
                    minor*ow_inside(abs(r-0.237)-0.012,aa));
    let print = max(arc,tooth)*ow_inside(scale-0.98,aa);
    var col = mix(face,vec3f(0.018+0.59*red,0.009,0.004),print);
    col *= 1.-0.55*ow_inside(abs(r-0.198)-0.002,aa)*ow_inside(scale-0.98,aa);
    let angle = -0.71+1.42*clamp(v,0.,1.);
    let hand = rot(-angle)*q;
    col *= 1.-0.48*ow_bell((hand.x-0.013)*91.);
    col = mix(col,OW_BLACK,ow_inside(abs(hand.x)-0.0046,aa));
    let stripe = p.x-0.47*p.y+0.19*sin(t);
    let glass = ow_bell(stripe*33.)+0.8*ow_bell((stripe-0.048)*151.)
        +1.8*ow_bell((p.y+0.098)*145.);
    return mix(OW_STEEL*(0.029+0.21*ow_bell((d-0.014)*146.)),col+glass*0.095,ow_inside(d,aa));
}

// Rounded arcuate cutout, repeated three times on each aluminium flange.
fn ow_port(p:vec2f,spin:f32) -> f32 {
    let q = rot(spin)*p;
    let a = atan2(q.y,q.x+0.00001);
    let angle = a-round(a*(3./TAU))*(TAU/3.);
    let r = length(q);
    let edge = vec2f(abs(r-0.446)-0.102,r*sin(abs(angle)-0.62));
    return length(max(edge,vec2f(0.)))+min(0.,max(edge.x,edge.y))-0.052;
}

// The front flange casts a shadow on the tape pack behind each port.
// A stationary light guide on the backplate is visible through the holes.
fn ow_reel(colour:vec3f,p:vec2f,slip:vec2f,side:f32,t:f32,aa:f32,tape:f32) -> vec3f {
    let q = p-slip;
    let r = length(q);
    let a = atan2(q.y,q.x+0.00001);
    let spin = -u.clock4.y*TAU*select(3./64.,1./16.,side>0.)+side;
    let dye = palette(0.48+0.31*side+0.12*cos(a+t));
    let pack = select(0.516,0.387,side>0.);
    let light = ow_polish(a,t);
    let under = length(p-0.48*slip);
    let port = ow_port(q,spin);
    let wall = ow_port(q+0.24*slip,spin);
    let wind = 0.46+0.23*cos(841.*under+0.62*sin(3.*(a+spin)))*ow_bell(475.*aa)
        +0.31*cos(419.*under)*ow_bell(218.*aa);
    let copper = vec3f(0.26,0.074,0.018)*wind*(0.24+1.54*light.r);
    let shadow = smoothstep(0.,0.076,-wall);
    var base = mix(OW_BLACK+0.108*light,copper,ow_inside(under-pack,aa));
    base += OW_BRASS*0.74*ow_bell((under-pack)*179.);
    let band = select(u.spec_e[1].z,u.spec_e[5].x,side>0.);
    let extent = 0.074+0.09*rx_kick()+0.038*band;
    let track = ow_inside(abs(under-0.553)-0.41*extent,aa)*smoothstep(pack,pack+0.009,under);
    let aperture = 0.42+0.58*pow(0.5+0.5*cos(6.*a+2.*t),2.);
    base += dye*dye*track*aperture*1.72;
    base = mix(base,colour,ow_inside(tape-0.015,aa)*smoothstep(pack-0.003,pack+0.015,under));
    base *= 0.18+0.82*shadow;
    base = mix(light*0.39+0.052*OW_BRASS,base,ow_inside(wall,aa));

    // Brushed metal, inset ridges, and three screws in the spokes.
    let brush = 0.94+0.06*sin(r*615.+2.*sin(a+spin));
    let bevel = ow_bell(port*116.)+ow_bell((r-0.664)*122.);
    let edge = ow_bell((r-0.633)*181.)+ow_bell((r-0.26)*145.);
    var face = (light*0.72+vec3f(0.044,0.067,0.105))*brush;
    face += vec3f(0.18,0.081,0.029)*ow_bell((q.x+0.35*sin(t)+0.4*q.y)*4.);
    face += (0.11+light*1.64)*bevel+0.19*dye*bevel;
    face *= 1.-0.71*edge;
    let v = rot(spin+PI/3.)*q;
    let phi = atan2(v.y,v.x+0.00001);
    let screw = rot(-round(phi*(3./TAU))*(TAU/3.))*v-vec2f(0.324,0.);
    if abs(r-0.324)<0.042 {
        face = mix(face,ow_cap(screw/0.028,t,aa/0.028),ow_inside(length(screw)-0.028,aa));
    }
    let ring = abs(r-0.209);
    let width = 0.011+0.037*rx_kick()+0.011*band;
    let hub = ow_cap(q/0.165,t,aa/0.165);
    face = mix(face,OW_BLACK+0.094*light,ow_inside(r-0.251,aa));
    face += (0.038+1.46*dye*dye)*ow_inside(ring-width,aa)*(0.67+0.33*cos(72.*a));
    face = mix(face,hub,ow_inside(r-0.165,aa));
    let shell = mix(face,base,ow_inside(port,aa));
    let drop = 1.-0.91*ow_inside(length(p+0.019)-0.718,0.054);
    return mix(colour*drop,shell,ow_inside(r-0.676,aa));
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.y/64.;
    let fit = min(0.95,aspect()/1.72);
    let aa = 1.6/(u.res_y*fit);
    let uv = centred(in.uv)/fit;
    let look = vec2f(0.19*sin(t),0.08*cos(t));
    let p = uv/max(0.72,1.+0.15*dot(uv,look));
    let slip = 0.114*look-0.017*p;
    let side = select(-1.,1.,p.x>0.);
    let q = vec2f(abs(p.x),p.y);
    let dye = palette(mix(0.23,0.81,smoothstep(-0.67,0.67,p.x)));
    let grain = hash21(floor(p*vec2f(74.,1250.)));
    let distance = ow_box(p,vec2f(1.578,0.964),0.048);
    var col = vec3f(0.016,0.027,0.043)*(0.76+0.3*grain);
    col += vec3f(0.104,0.071,0.048)*ow_bell(2.5*(p.x+0.47*p.y-0.66*cos(t)));
    col += dye*0.039*ow_bell(3.*(q.x-1.46));
    let trim = ow_bell((distance+0.017)*181.);
    col += OW_STEEL*0.25*trim;
    let timber = tnoise(vec3f(q.x*3.1,q.y*0.21,0.54));
    let wood = vec3f(0.21,0.053,0.011)*(0.17+0.9*timber.b+0.42*timber.r);
    col = mix(col,wood+0.14*ow_bell((q.x-1.527)*134.),ow_inside(abs(q.x-1.535)-0.033,aa));
    let centre = vec2f(0.732,-0.208);
    let spindle = centre*vec2f(side,1.);
    let spring = 0.83-0.64*rx_kick()-0.16*rx_bass();
    let pivot = vec2f(1.349,0.762);
    let pulley = pivot-0.263*vec2f(cos(spring),sin(spring));
    let guide = vec2f(0.762,0.541);
    // Common external tangent between the wound tape and tension roller.
    // Project the take-off point at winding depth, behind the flange.
    let winding = centre+0.48*slip*vec2f(side,1.);
    let delta = pulley-winding;
    let pack = select(0.516,0.387,side>0.);
    let tangent = atan2(delta.y,delta.x)-acos((pack-0.095)/length(delta));
    let normal = vec2f(cos(tangent),sin(tangent));
    let tape = min(ow_seg(q,winding+pack*normal,pulley+0.095*normal),
        min(ow_seg(q,pulley+vec2f(0.,0.093),guide),ow_seg(q,guide,vec2f(0.56,0.636))));
    col *= 1.-0.55*ow_bell((tape-0.02)*57.);
    col = mix(col,vec3f(0.19,0.051,0.024)+OW_BRASS*0.42*ow_bell((tape-0.008)*480.),ow_inside(tape-0.015,aa));
    col = ow_reel(col,p-spindle,slip,side,t,aa,tape);
    // Tension arms, polished capstans, recessed head block.
    let arm = ow_seg(q,pivot,pulley);
    col = mix(col,OW_STEEL*(0.12+0.34*ow_bell(101.*arm)),ow_inside(arm-0.044,aa));
    col = mix(col,ow_cap((q-pivot)/0.062,t,aa/0.062),ow_inside(length(q-pivot)-0.062,aa));
    let wheel = q-pulley;
    col = mix(col,ow_cap(wheel/0.109,t,aa/0.109),ow_inside(length(wheel)-0.109,aa));
    let roller = q-guide;
    col = mix(col,ow_cap(roller/0.054,t,aa/0.054),ow_inside(length(roller)-0.054,aa));
    let fascia = ow_box(p-vec2f(0.,0.713),vec2f(0.683,0.198),0.051);
    col = mix(col,OW_BLACK+OW_STEEL*(0.16*ow_bell((fascia+0.011)*149.)+0.019*grain),ow_inside(fascia,aa));
    let dial = p-vec2f(side*0.319,0.717);
    let level = select(0.51*rx_bass()+0.53*rx_kick(),0.54*rx_mids()+0.31*rx_kick()+0.18*rx_hats(),side>0.);
    let d = ow_box(dial,vec2f(0.303,0.136),0.041);
    col = mix(col,ow_meter(dial,t,level,aa),ow_inside(d,aa));
    let bolt = vec2f(q.x-1.438,abs(q.y)-0.857);
    col = mix(col,ow_cap(bolt/0.027,t,aa/0.027),ow_inside(length(bolt)-0.027,aa));
    let bg = OW_BLACK+0.029*dye*dye*ow_bell(length(p)*0.72)
        +0.046*OW_BRASS*ow_bell(2.9*(p.y-1.))*ow_bell(1.28*p.x);
    return vec4f(mix(bg,col,ow_inside(distance,aa)),1.);
}
