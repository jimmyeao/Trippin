// @title Cathode Orchard
// @bloom 0.38
// A row of sealed glass valves. The hot end of each winding follows a different band.

fn co_lobe(x:f32) -> f32 { return exp(-x*x); }
fn co_window(x:f32,lo:f32,hi:f32,aa:f32) -> f32 {
    return smoothstep(lo-aa,lo+aa,x)*(1.-smoothstep(hi-aa,hi+aa,x));
}
fn co_lamps(p:vec2f, t:f32) -> vec3f {
    let cell = floor(p);
    let seed = hash22(cell);
    let q = fract(p)-0.22-0.56*seed;
    let d = length(q)/(0.07+seed.y*0.138);
    let bokeh = 0.65*(1.-smoothstep(0.75,1.1,d))+0.32*co_lobe((d-0.93)*7.)+0.24*co_lobe(d*0.42);
    return mix(vec3f(0.06,0.24,0.64),vec3f(1.,0.33,0.074),seed.x)*bokeh*(0.18+0.14*sin(t+seed.y*6.));
}

// Reflection of the overhead softbox, its divider and a warm adjacent valve.
fn co_room(x:f32,y:f32,s:f32) -> vec3f {
    let cool = vec3f(0.44,0.69,1.);
    let gold = vec3f(1.,0.37,0.083);
    let u = x-0.11*s;
    let bar = co_lobe((u+0.66)*9.)+0.58*co_lobe((u+0.47)*44.);
    let spill = co_lobe((u-0.69)*17.)+0.13*co_lobe((x-0.37)*4.);
    return cool*bar*(0.37+0.63*co_lobe((y-0.92)*1.9))+gold*spill+0.086*cool*co_lobe(u*3.);
}

fn co_valve(p:vec2f,id:f32,t:f32,m:f32,px:f32,back:vec3f) -> vec3f {
    // Local width is two units. Curve the horizontal hardware with depth.
    let x = p.x;
    let ax = abs(x);
    let z = sqrt(max(0.,1.-x*x));
    let y = p.y+0.117*z;
    let cool = vec3f(0.31,0.56,1.);
    let copper = vec3f(0.91,0.27,0.054);
    let a = 0.5+0.196*id;
    let hz = 0.05+0.84*abs(id)*0.5+0.056*sign(id);
    let band = 0.5*spec_eased(hz)+0.3*spec_eased(hz+0.054)+0.2*spec_eased(hz-0.043);
    let phase = sin(m+id*1.37);
    let heat = clamp(0.08+0.42*band+0.38*rx_kick()+0.09*rx_bass()+0.12*phase,0.08,0.99);
    let top = -1.46+2.99*heat;
    let tint = palette(0.1+0.76*a+0.056*sin(t+id));
    let fire = mix(tint*tint,copper,0.30);
    let light = co_window(y,-1.56,top,0.136);
    let s = sin(t+0.4*id);
    let neck = max(0.,p.y-1.58);
    let dome = length(vec2f(x,neck*1.24));
    let glass = (1.-smoothstep(1.-px,1.+px,dome))*smoothstep(-2.08,-1.93,p.y);
    let shine = co_room(x,y,s);
    let halo = co_lobe(x*1.18)*co_window(y,-1.97,top+0.39,0.82);
    var col = back+fire*(0.079*halo+0.026*co_lobe((y-top)*1.8))*(1.-smoothstep(0.83,1.08,ax));
    if glass>0. {
        // The inner assembly shifts less than the reflections. Magnify
        // the centre through the jacket, compress the edges near grazing.
        let u = x*(0.94+0.22*x*x)-0.054*s;
        let w = abs(u);
        let v = y-0.058*z;
        let plate = co_window(v,-1.73,1.73,px);
        let rail = co_window(w,0.57,0.736,px)*plate;
        let knurl = 0.6+0.4*cos(81.*v);
        let slits = co_window(abs(fract(5.7*v)-0.5),0.,0.23,0.065);
        var inside = 0.28*back+0.006*cool+shine*0.019;
        inside += plate*fire*(0.016+0.29*light)*co_lobe(u*1.42);
        let flank = (w-0.65)*12.;
        let ni = 0.059*cool+cool*co_lobe((flank+0.51)*6.)*0.47;
        inside = mix(inside,ni*(1.-0.72*slits)+fire*(0.047+0.41*light)*co_lobe((flank+0.87)*7.),rail);
        // Split heater and two nickel supports, with a hairline contact.
        let leads = co_window(v,-2.14,2.07,px);
        let rod = co_lobe((w-0.462)*38.);
        inside += leads*(rod*(0.29*cool+fire*(0.19+1.23*light))+0.21*cool*co_lobe((w-0.116)*45.));
        let element = co_lobe(u*6.)*plate;
        inside += element*(0.044*cool+fire*(0.09+light*0.68));
        // Front and back halves of the same helical wire, joined at
        // the tangent. Attenuate turns below the projected pixel pitch.
        let radius = 0.394;
        let angle = asin(clamp(u/radius,-1.,1.))/TAU;
        let depth = sqrt(max(0.,1.-u*u/(radius*radius)));
        // The back is higher in the image. At both tangents the
        // projections coincide and exposed copper rounds the bend.
        let pitch = 5.6;
        let tilt = 0.104;
        let offset = tilt*depth;
        let wind = abs(fract((v+offset)*pitch-angle)-0.5);
        let rear = abs(fract((v-offset)*pitch+angle+0.5)-0.5);
        let aa = clamp(0.57*px*pitch,0.006,0.35);
        let coil = co_window(v,-1.58,1.58,px);
        let span = 1.-smoothstep(radius-px,radius+px,w);
        // Height alone undersamples the near-vertical part of each
        // turn. Complete the two silhouettes with round wire ends.
        let endY = abs(fract(pitch*v-0.25*sign(u))-0.5)/pitch;
        let bend = 1.-smoothstep(0.019-px,0.023+px,length(vec2f(w-radius,endY)));
        let slope = (1./TAU+tilt*pitch*u/radius)/(max(depth,0.08)*radius*pitch);
        let normalScale = max(0.61,inverseSqrt(1.+slope*slope));
        let wire = 1.-smoothstep(0.10-aa,0.14+aa,wind*normalScale);
        let returnWire = 1.-smoothstep(0.09-aa,0.13+aa,rear*normalScale);
        let fade = smoothstep(0.44,0.91,px*pitch);
        let flux = light*(0.68+0.32*co_lobe(u*4.))+0.64*co_lobe((v-top)*10.);
        let returnHeat = fire*(2.24-1.51*depth)*light*(1.-0.85*element);
        let frontHeat = flux*(5.8*fire+vec3f(0.93,0.38,0.125));
        inside += coil*(span*mix(returnWire,0.22,fade)*(0.041*copper+returnHeat)
            +max(span*mix(wire,0.24,fade),bend)*(0.18*shine+0.035*cool+frontHeat));
        inside += fire*(halo*0.17+co_lobe((v-top)*4.2)*co_lobe(u*1.93)*0.68);
        // Upper and lower mica discs and black getter cap.
        let disc = abs(v)-1.64;
        let lip = co_window(disc,-0.08,0.08,px)*co_window(u,-0.81,0.81,px);
        inside = mix(inside,(0.053*cool+0.16*shine+fire*0.14)*(0.38+0.36*knurl)
            +co_lobe((disc+0.058)*65.)*(0.26*cool+shine),lip);
        let capY = v-1.96-0.23*u*u;
        let cap = co_window(capY,0.,0.11,px)*co_window(u,-0.57,0.57,px);
        let nickel = 0.075*cool+0.87*shine+0.22*copper*co_lobe((capY-0.02)*44.);
        inside = mix(inside,nickel,cap);

        let nv = sqrt(max(0.,1.-dome*dome));
        let fres = 0.042+0.96*pow(1.-nv,4.);
        let stripe = x+0.27*neck-0.088*s;
        let strip = co_window(stripe,-0.82,-0.718,0.022)+0.91*co_lobe((stripe+0.68)*94.);
        let shoulder = co_lobe((dome-0.923)*44.)*smoothstep(0.03,0.49,neck);
        let edge = co_lobe((dome-0.975)*86.)+0.36*co_lobe((dome-0.934)*94.);
        let refl = (0.027+fres)*shine+cool*strip*(0.042+0.48*co_lobe((y-1.62)*1.45))
            +shoulder*(0.23*cool+shine)+edge*(0.09*cool+0.27*shine+0.18*fire*light);
        let glint = co_lobe((stripe+0.69)*22.)*co_lobe((y-2.09)*13.);
        let bounce = fire*co_lobe((ax-0.88)*38.)*co_lobe((y-top)*1.4);
        col = mix(col,inside*(1.-0.74*fres)+refl+cool*0.23*fres+glint*1.94+bounce*0.45,glass);
    }
    // Machined socket and threaded retaining rings.
    let h = y+2.24;
    let shell = co_window(h,-0.28,0.38,px)*(1.-smoothstep(1.-px,1.+px,ax));
    let edge = co_lobe((h-0.36)*44.)+co_lobe((h+0.21)*57.)+0.36*co_lobe((h+0.06)*57.);
    let thread = 0.41+0.59*pow(0.5+0.5*cos(h*57.),2.);
    let rim = (0.048*cool+0.55*shine+0.041*fire)*thread;
    let detail = exp(-0.12*pow(112.*px/max(z,0.02),2.));
    let score = co_window(h,-0.21,-0.06,px)*(0.72+0.28*detail*cos(112.*asin(min(ax,1.))));
    col = mix(col,(rim+edge*(shine+0.34*cool+0.26*copper))*(1.-0.77*score),shell);
    return col;
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let m = TAU*u.clock4.z/16.;
    let q = centred(in.uv)*vec2f(1.,-1.);
    let count = select(1.,2.,aspect()>1.32);
    let zoom = min(1.,aspect()/(0.665*count+0.36));
    let p = q/zoom;
    let px = 2./(u.res_y*zoom);
    let drift = vec2f(0.18*sin(t),0.11*cos(t));
    var back = vec3f(0.002,0.004,0.012)+0.12*co_lamps(q*2.3+drift,t)+0.082*co_lamps(q*4.7+2.*drift,t);
    back += vec3f(0.005,0.012,0.037)*co_lobe((q.y-0.35)*2.);
    let pitch = 0.665;
    let x = p.x-0.052*sin(t);
    let id = round(x/pitch);
    let size = 0.296-0.027*abs(id)+0.009*cos(t+id);
    let origin = -0.71+0.061*abs(id)+0.019*sin(t);
    let floorY = p.y-origin;
    let local = vec2f(x-id*pitch,abs(floorY))/size-vec2f(0.,2.61);
    back = mix(vec3f(0.002,0.004,0.009),back,smoothstep(-0.64,-0.3,p.y));
    var col = back;
    if abs(id)<=count && local.y<2.95 {
        col = co_valve(local,id,t,m,px/size,back);
    }
    if floorY<0. {
        col = mix(back,col,0.18*exp(7.*floorY));
    }
    return vec4f(col,1.);
}
