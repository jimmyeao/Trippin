// @title Mercury Cadence
// @bloom 0.19
// Five polished weights trade a swing over black lacquer. Enamel bands
// open at the impact and the reflected neighbours move across the steel.

fn mc_bell(x:f32) -> f32 { return exp(-x*x); }

// Only the ends leave the rank. Travel follows the beat grid and the
// outgoing pendulum starts at the bottom of the incoming arc.
fn mc_angle(j:f32, swing:f32) -> f32 {
    return sign(j)*max(0.,sign(j)*swing)*step(1.5,abs(j));
}
fn mc_centre(j:f32, swing:f32) -> vec3f {
    let a = mc_angle(j,swing);
    return vec3f(j+4.*sin(a),4.*(1.-cos(a)),0.);
}

struct McHit { dist:f32, id:f32, centre:vec3f }
fn mc_trace(o:vec3f,r:vec3f,swing:f32) -> McHit {
    var h = McHit(100.,0.,vec3f(0.));
    for(var j=-2;j<=2;j++) {
        let c = mc_centre(f32(j),swing);
        let d = c-o;
        let b = dot(d,r);
        let lateral = d-r*b;
        let disc = 0.2499-dot(lateral,lateral);
        let z = b-sqrt(max(0.,disc));
        if disc>0. && z>0.0001 && z<h.dist { h=McHit(z,f32(j),c); }
    }
    return h;
}

// Closest point on the projected wire segment to the ray, in world units.
fn mc_wire(o:vec3f,r:vec3f,c:vec3f,pivot:vec3f) -> vec2f {
    let a = c-o;
    let v = pivot-c;
    let w = v-r*dot(v,r);
    let p = a+v*clamp(-dot(a,w)/max(0.00001,dot(w,w)),0.,1.);
    return vec2f(length(p-r*dot(p,r)),dot(p,r));
}

// A black studio with broad soft boxes, a blue horizon and amber strip lights.
fn mc_room(r:vec3f,t:f32,dye:vec3f) -> vec3f {
    let a = rot(0.27*sin(t)+0.41*rx_kick())*r.xy;
    let key = mc_bell((a.y+0.23*a.x-0.54)*8.)*smoothstep(-0.05,0.48,-a.x);
    let panel = smoothstep(0.16,0.19,a.y)*smoothstep(0.12,0.14,a.x)
        * (1.-smoothstep(0.42,0.45,a.x))*(1.-smoothstep(0.68,0.74,a.y))*max(0.,-r.z);
    let fill = mc_bell((r.y+0.34)*9.);
    let rim = mc_bell((a.y-0.58*r.z-0.72)*28.)*smoothstep(-0.29,0.53,a.x)
        +mc_bell((a.x-0.83)*32.)*max(0.,a.y);
    let soft = mc_bell((a.x+0.78)*4.)*mc_bell(1.5*a.y);
    var light = vec3f(0.007,0.011,0.023)+vec3f(0.12,0.19,0.31)*soft;
    let window = smoothstep(0.81,0.97,a.y)*(0.22+0.44*smoothstep(0.01,0.075,abs(r.z)));
    light += vec3f(0.79,0.93,1.)*(1.52*key+0.76*panel+0.135*fill+window);
    light += vec3f(1.,0.56,0.2)*(1.24*rim+0.17*max(0.,a.x));
    light += dye*(0.49*mc_bell((r.y+0.67)*11.)+0.27*mc_bell((r.x+0.91)*8.));
    return light;
}

fn mc_band(j:f32) -> f32 {
    let lo = mix(u.spec_e[0].z,u.spec_e[2].x,clamp(2.+j,0.,1.));
    let hi = mix(u.spec_e[5].y,u.spec_e[7].x,clamp(j-1.,0.,1.));
    return mix(mix(lo,u.spec_e[3].w,clamp(j+1.,0.,1.)),hi,clamp(j,0.,1.));
}

// Two exact sphere intersections give a second weight in the reflection.
// The inlaid band follows each weight's local equator.
fn mc_metal(o:vec3f,r:vec3f,hit:McHit,swing:f32,t:f32) -> vec3f {
    var h = hit;
    var pos = o;
    var ray = r;
    var col = vec3f(0.);
    var gain = vec3f(1.);
    for(var layer=0;layer<2;layer++) {
        let p = pos+ray*h.dist;
        let n = normalize(p-h.centre);
        let j = h.id;
        let dye = palette(0.53+0.18*j+0.064*sin(t));
        // Alternating counter-rotation makes each strike visible even
        // when all five weights are touching at the bottom of the arc.
        let torque = cos(PI*j)*(rx_kick()-0.28);
        let a = mc_angle(j,swing)+0.12*sin(t+1.69*j)+1.22*torque;
        let axis = vec3f(-sin(a),cos(a),0.);
        let v = dot(n,axis);
        let w = 0.095+0.45*rx_kick()+0.05*mc_band(j)+0.038*rx_bass();
        let edge = abs(v)-w;
        let bezel = 1.-smoothstep(0.016,0.037,abs(edge-0.047));
        let split = abs(v)-0.46*max(0.,w-0.14);
        let enamel = (1.-smoothstep(-0.012,0.011,edge))*smoothstep(-0.04,0.,split);
        let reflection = reflect(ray,n);
        let room = mc_room(reflection,t,dye);
        let nv = clamp(-dot(n,ray),0.,1.);
        let grazing = pow(1.-nv,4.);
        let brass = vec3f(1.,0.51,0.12);
        let steel = mix(vec3f(0.71,0.84,0.98),brass,bezel);
        let band = dye*dye*(0.17+0.78*nv+0.063*cos(90.*edge))
            +dye*(0.74*mc_bell(62.*edge)+0.82*mc_bell(split*44.));
        let taper = 0.38+0.62*smoothstep(0.,0.25,n.y+1.);
        let gold = (0.16+0.68*max(0.,n.y))*brass*bezel;
        let albedo = mix(steel,vec3f(0.14+0.65*grazing),enamel);
        let glint = mc_bell(29.*(reflection.y-0.46))*max(0.,-reflection.x);
        col += gain*(mix(gold,band,enamel)+vec3f(0.22,0.39,0.58)*grazing
            +vec3f(1.,0.92,0.79)*glint*1.36)*taper;
        gain *= albedo*taper;
        if layer==1 { col+=gain*room; break; }
        pos = p+n*0.0002;
        ray = reflection;
        h = mc_trace(pos,ray,swing);
        if h.dist>50. { col+=gain*room; break; }
        gain *= 0.65;
    }
    return col;
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let uv = centred(in.uv)*vec2f(1.,-1.);
    let t = TAU*u.clock4.y/64.;
    let phase = sin(TAU*rx_beat()/8.);
    let swing = phase*(0.22+0.048*rx_bass()+0.135*rx_kick());
    let fit = min(1.,aspect()/1.68);
    let o = vec3f(2.8*sin(t),1.05+0.47*cos(t),-9.8);
    let forward = normalize(vec3f(0.31*phase,0.22+0.74*(1.-fit),0.)-o);
    let right = normalize(cross(vec3f(0.,1.,0.),forward));
    let up = cross(forward,right);
    let ray = normalize(forward*(4.51*fit)+right*uv.x+up*uv.y);
    let h = mc_trace(o,ray,swing);
    let dye = palette(0.58+0.21*cos(t+uv.x));
    let b = uv-vec2f(0.31*sin(t),0.14);
    var col = vec3f(0.002,0.003,0.011)+vec3f(0.021,0.048,0.109)*mc_bell(length(b)*1.15)
        +dye*dye*0.081*mc_bell(length(b+vec2f(1.,0.))*1.4);
    let ground = (-0.64-o.y)/min(-0.001,ray.y);
    if h.dist<50. {
        col = mc_metal(o,ray,h,swing,t);
    } else if ground<24. {
        let p = o+ray*ground;
        var floor_col = vec3f(0.003,0.005,0.012);
        for(var j=-2;j<=2;j++) {
            let c = mc_centre(f32(j),swing);
            let dist = length(p.xz-c.xz);
            let bounce = mc_bell(dist*1.51)/(1.+4.*c.y);
            let light = palette(0.53+0.18*f32(j)+0.064*sin(t));
            floor_col += light*light*0.19*bounce*(1.-0.91*mc_bell(4.*dist));
        }
        // Brushed lacquer spreads the reflected image along the grain.
        // Keep the footprint narrow at the contact shadows.
        if p.z<1. {
            let blur = 0.001+0.004*smoothstep(0.,3.,-p.z);
            for(var tap=-2;tap<=2;tap++) {
                let offset = f32(tap);
                let bounced = normalize(vec3f(ray.x,-ray.y+offset*blur,ray.z));
                let image = mc_trace(p,bounced,swing);
                if image.dist<50. {
                    let weight = (3.-abs(offset))/9.;
                    floor_col += mc_metal(p,bounced,image,swing,t)*weight*0.38*exp(-0.54*image.dist);
                }
            }
        }
        col=mix(floor_col,col,smoothstep(1.,7.,p.z));
    }
    let px = 4.4/(fit*u.res_y);
    var nearest = min(h.dist,ground);
    // Twin horizontal rails and knurled collars enter the shot in portrait.
    if ray.y>0.12 {
        for(var k=-1;k<=1;k+=2) {
            let pivot = vec3f(0.,4.,1.32*f32(k));
            let d = mc_wire(o,ray,pivot-vec3f(5.,0.,0.),pivot+vec3f(5.,0.,0.));
            let coord = (o+d.y*ray).x;
            let collar = 1.-smoothstep(0.064,0.083,abs(coord-clamp(round(coord),-2.,2.)));
            let radius = 0.061+0.038*collar;
            if d.x<radius && d.y<nearest {
                let y = (o+ray*d.y).y-4.;
                let brass = mix(vec3f(0.21,0.25,0.32),vec3f(1.,0.53,0.16),collar);
                col = brass*(0.12+0.68*mc_bell((y/radius-0.2)*4.))+0.03*dye;
                nearest = d.y;
            }
        }
    }
    for(var j=-2;j<=2;j++) {
        let c = mc_centre(f32(j),swing);
        for(var k=-1;k<=1;k+=2) {
            let wire = mc_wire(o,ray,c,vec3f(f32(j),4.,1.32*f32(k)));
            if wire.y<nearest {
                let thread = 1.-smoothstep(0.006-px,0.006+px,wire.x);
                let pin = mc_bell(4.*(uv.y-0.83+0.18*sin(t+f32(j))));
                let metal = vec3f(0.65,0.42,0.19)*(0.34+0.62*pin)+0.24*dye;
                col = mix(col,metal,thread*min(1.,0.012/px));
            }
        }
    }
    return vec4f(col,1.);
}
