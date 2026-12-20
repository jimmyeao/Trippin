// @title Opal Narrows
// @bloom 0.17
// A backlit slice of agate. The strata part around a deep pocket of quartz.

fn on_bell(v:f32) -> f32 { return exp(-v*v); }

// Find the nearest crystal tip and its boundary. Each grain has a
// different cut. A second, smaller generation grows on the cavity lip.
fn on_quartz(uv:vec2f, key:vec3f, tint:vec3f, px:f32) -> vec3f {
    let cell = floor(uv);
    let p = fract(uv);
    var first = 8.;
    var second = 8.;
    var slope = vec2f(0.);
    var seed = 0.;
    for(var j=-1; j<=1; j++) {
        for(var i=-1; i<=1; i++) {
            let offset = vec2f(f32(i),f32(j));
            let id = cell+offset;
            let rnd = vec2f(hash21(id),hash21(id+73.));
            let q = p-(offset+0.14+0.72*rnd);
            let d = dot(q,q);
            let wins = d<first;
            second = min(second,max(first,d));
            first = min(first,d);
            slope = select(slope,q,wins);
            seed = select(seed,rnd.x,wins);
        }
    }
    let a = atan2(slope.y,slope.x+0.00001);
    let face = (floor((a/TAU+seed)*6.+0.5)/6.-seed)*TAU;
    let n = normalize(vec3f(cos(face),sin(face),0.48+seed));
    let bevel = sqrt(second)-sqrt(first);
    let shadow = smoothstep(0.,0.32,bevel);
    let h = normalize(key+vec3f(0.,0.,1.));
    let glint = ggx(clamp(dot(n,h),0.,1.),1.,0.24);
    let body = (0.12+0.95*max(0.,dot(key,n)))*(0.28+0.72*shadow);
    let top = on_bell(6.2*sqrt(first));
    let edge = on_bell(bevel/(0.035+px))*0.035/(0.035+px);
    return tint*(body*(0.44+seed)+0.28*top)+vec3f(1.,0.84,0.62)*(0.13*edge+0.63*glint);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let m = TAU*u.clock4.z/32.;
    let k = rx_kick();
    let bass = rx_bass();
    let portrait = aspect()<1.;
    let fit = select(min(0.91,aspect()/1.73),min(0.59,aspect()*1.01),portrait);
    let angle = select(0.19,1.68,portrait)+0.117*sin(t)+0.048*rx_mids();
    let p = rot(angle)*centred(in.uv)/fit;
    let px = 2./(u.res_y*fit);
    let lean = 0.23*sin(t)+0.088*bass;
    let q = p*vec2f(0.714,1.39+0.09*cos(t)) / max(0.55,1.+lean*0.21*p.x);
    // A bent basin and a displaced centre keep the strata asymmetric.
    let bend = vec2f(q.x+0.084*cos(4.1*q.y),q.y+0.18*sin(3.4*q.x+0.6));
    let rock = tnoise(vec3f(q*0.45,0.66));
    let relief = tnoise(vec3f(q*1.15+0.13*rock.gb,0.43));
    let fleck = tnoise(vec3f(q*6.8,0.72));
    let sand = tnoise(vec3f(p*17.,0.39));
    let r = length(bend);
    let shell = length(q)+0.076*sin(5.*q.y+2.*q.x)+0.28*(rock.b-0.5)+0.095*(relief.b-0.5);
    let edge = 1.-shell+0.031*(fleck.b-0.5)+0.018*(sand.g-0.5);
    let mineral = r+0.31*(rock.g-0.5)+0.095*(relief.a-0.5);
    let along = clamp(0.5+0.43*bend.x,0.,1.);
    let sustain = mix(u.spec_e[1].x,u.spec_e[3].y,smoothstep(0.,0.53,along));
    let band = mix(sustain,u.spec_e[6].z,smoothstep(0.45,1.,along));
    let mouth = 0.296+0.12*k+0.056*bass+0.062*band+0.04*cos(6.*q.x+m);
    let pocket = mineral-mouth;
    let v = pocket/max(0.26,1.-shell+pocket);
    // Nested bands of translucent chalcedony. Resolve the smallest
    // seams over the local pixel footprint as they bunch together.
    let w = v+0.018*sin(v*19.+4.*rock.g)+0.012*(relief.b-0.5);
    let grad = vec2f(dpdx(w),dpdy(w));
    let fw = max(0.0001,length(grad));
    let phase = 54.*w+2.3*sin(10.*w+3.*rock.b);
    let fine = 0.5+0.5*cos(phase*3.3+4.*relief.b)*exp(-86.*fw);
    let silk = 0.5+0.5*cos(phase)*exp(-21.*fw);
    let strata = 0.5+0.5*cos(w*21.+0.7*sin(phase)+1.4*rock.g);
    let frost = smoothstep(0.48,0.79,relief.g+0.16*fleck.r);
    let deep = vec3f(0.002,0.014,0.033);
    let aqua = mix(vec3f(0.012,0.10,0.36),vec3f(0.015,0.82,0.76),strata);
    let dye = palette(0.47+0.34*cos(5.*w+0.66*sin(t))+0.07*rock.g);
    let hue = mix(aqua,dye*dye,0.94*(1.-smoothstep(0.12,0.47,v)));
    let clouds = tnoise(vec3f(0.52*p+0.25*rock.ba,0.5+0.14*sin(t)));
    let density = (0.15+0.66*silk+0.24*fine)*(0.24+0.93*strata);
    var col = deep+hue*density*(0.58+0.65*clouds.g);
    let milk = on_bell((w-0.43)*22.)+0.36*on_bell((w-0.81)*33.);
    col += vec3f(0.58,0.82,0.93)*milk*(0.41+0.64*frost+0.21*fine);
    // Gold inclusions catch a narrow moving strip light.
    let seam = min(abs(w-0.476),min(abs(w-0.103),abs(w-0.84)));
    let foil = on_bell(seam/(0.009+fw))*0.009/(0.009+fw);
    let gilding = vec3f(1.,0.49,0.117);
    let key = normalize(vec3f(-0.82+0.5*sin(t),-0.68,0.39+0.23*cos(m)));
    let foil_n = normalize(vec3f(grad/fw,0.84));
    let spec = pow(max(0.,dot(foil_n,normalize(key+vec3f(0.,0.,1.)))),14.);
    col += gilding*(foil*(0.39+2.3*spec+1.36*sand.g)+1.23*on_bell(seam*27.)*smoothstep(0.61,0.82,fleck.g));
    let halo = on_bell(pocket*8.);
    let lit = palette(0.56+0.18*cos(m+2.*q.x));
    col += halo*lit*0.45;
    let lip = pocket+0.047*(fleck.a-0.5);
    if lip<0.07 {
        let shift = vec2f(lean,0.17*cos(t))*0.14;
        let crystal = (p+shift+0.026*rock.gb)/(1.+0.14*k);
        let colour = mix(lit*lit,vec3f(1.,0.64,0.27),0.48+0.44*sin(6.*p.x+2.*clouds.b));
        let outer = on_quartz(crystal*48.,key,colour,48.*px);
        let inner = on_quartz((crystal+shift)*18.,key,colour,18.*px);
        let bed = mix(inner,outer,smoothstep(-0.22,0.04,pocket));
        let falloff = smoothstep(-0.33,0.06,lip);
        let facets = bed*(0.095+1.79*falloff*falloff)+0.09*halo*colour;
        col = mix(facets,col,smoothstep(-0.036,0.062,lip));
    }
    // A rough rind and a thin polished bevel over a dark velvet surface.
    let rind = (0.12+0.94*fleck.r+0.59*sand.a)*mix(vec3f(0.035,0.018,0.014),gilding,0.27*frost);
    col = mix(rind,col,smoothstep(0.022,0.074,edge+0.025*relief.b));
    let side = q/max(0.001,length(q));
    let edge_light = max(0.,dot(key.xy,side));
    let rim = on_bell((edge-0.014)*102.);
    col += gilding*rim*(0.13+1.72*edge_light);
    let pane = 0.66*q.x+0.38*q.y-0.91*sin(t)+0.11*rock.b;
    col += vec3f(0.56,0.83,1.)*(0.076*on_bell(pane*7.)+0.17*on_bell((pane-0.12)*40.))*smoothstep(0.06,0.38,pocket);
    // Back edge of the same cut. Keep the grain continuous down the
    // thickness of the slice as the face tilts past the light.
    let back = q-vec2f(0.048+0.12*lean,0.085+0.026*cos(t));
    let grain = tnoise(vec3f(back*0.45,0.66));
    let chips = tnoise(vec3f(back*1.15+0.13*grain.gb,0.43));
    let rear = 1.-length(back)-0.076*sin(5.*back.y+2.*back.x)
        -0.28*(grain.b-0.5)-0.095*(chips.b-0.5)+0.027*(fleck.b-0.5);
    let banding = 0.5+0.5*cos(171.*edge+4.*fleck.b);
    let wall = mix(vec3f(0.014,0.021,0.041),rind,0.23+0.46*banding)
        +gilding*(0.067+0.54*frost)*on_bell((rear-0.009)*92.);
    let bg = vec3f(0.002,0.004,0.012)+vec3f(0.007,0.028,0.061)*on_bell(length(back-vec2f(-0.36,-0.23))*0.92);
    let base = mix(bg,wall,smoothstep(-px,px,rear));
    return vec4f(mix(base,col,smoothstep(-px,px,edge)),1.);
}
