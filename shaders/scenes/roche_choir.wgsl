// @title Roche Choir
// @bloom 0.23
// A ringed giant in side light. Pressure waves spread through belts of orbiting ice as a little moon passes by.

fn rc_peak(x:f32) -> f32 { return exp(-x*x); }
fn rc_belt(x:f32, a:f32, b:f32, w:f32) -> f32 {
    return smoothstep(a-w,a+w,x)*(1.-smoothstep(b-w,b+w,x));
}

// Radial density in the equatorial plane, reused for the shadow on the
// cloud deck. Filter the tightly spaced grooves as the plane foreshortens.
fn rc_rings(p:vec2f, t:f32, k:f32, aa:f32) -> vec3f {
    let r = length(p);
    let dir = p/max(r,0.001);
    let wave = dot(dir,vec2f(cos(t),sin(t)));
    let amp = spec_eased(clamp(0.82*(r-1.16),0.,1.));
    let shift = 0.094*k*(1.+0.31*wave);
    let x = r-shift*(0.45+0.72*sin(9.*r-2.*t+wave))+0.019*amp;
    let a = rc_belt(x,1.17,1.49,0.023+aa);
    let b = rc_belt(x,1.51,1.86,0.008+aa);
    let c = rc_belt(x,1.91+0.048*k,2.23,0.012+aa);
    // Preserve the integrated light of unresolved hairlines at grazing angles.
    let w = sqrt(vec2f(0.005,0.009)*vec2f(0.005,0.009)+aa*aa);
    let lace = 0.007*rc_peak((x-2.31)/w.x)/w.x+0.005*rc_peak((x-2.37)/w.y)/w.y;
    let gaps = 1.-0.68*rc_peak((x-2.128)/(0.013+aa))-0.71*rc_peak((x-1.58)/(0.009+aa));
    let grain = tnoise(vec3f(x*4.8,dir*0.11));
    let striae = tnoise(vec3f(x*17.,dir*0.23));
    let coarse = mix(striae.a,0.48,smoothstep(0.003,0.016,aa));
    let fine = cos(x*996.+2.*grain.b)*exp(-240000.*aa*aa);
    let density = (0.32*a+0.92*b+0.64*c+0.61*lace)*gaps;
    let lines = 0.24+0.8*grain.g+0.71*coarse+0.18*fine+0.11*cos(x*164.);
    let edge = rc_peak((x-1.822)*52.)+rc_peak((x-2.19)*74.);
    return vec3f(clamp(density*lines,0.,1.),lines+edge*0.78,grain.b+0.33*c);
}

// Latitude-dependent flow bends the narrow weather fronts. Advect in
// Cartesian space to keep both poles and the back meridian continuous.
fn rc_cloud(n:vec3f, drift:f32, k:f32) -> vec3f {
    let spin = rot(drift+0.19*sin(13.*n.y+drift)+0.14*k*sin(n.y*16.));
    let p = vec3f(spin*n.xz,n.y);
    let mass = tnoise(p*0.58);
    let eddy = tnoise(p*1.61+0.25*mass.bag);
    let h = n.y+0.115*(mass.b-0.5)+0.034*(eddy.a-0.5);
    let veil = tnoise(vec3f(p.xy*0.72,h*5.3)+0.14*eddy.bga);
    let fine = tnoise(vec3f(p.xy*4.9,h*16.)+0.19*veil.bga);
    let front = sin(21.*h+3.7*mass.b)+0.65*cos(47.*h)+0.57*sin(83.*h);
    let lane = smoothstep(-0.88,1.46,front+1.45*veil.g-0.73);
    let chalk = smoothstep(0.48,0.87,veil.a+0.36*fine.r);
    let warm = palette(0.48+0.16*sin(h*8.+0.37)+0.07*front);
    let clay = mix(vec3f(0.59,0.127,0.03),warm*warm,0.44);
    let band = mix(vec3f(0.021,0.066,0.21),clay,lane);
    let ivory = vec3f(1.22,0.73,0.32);
    return mix(band,ivory,0.62*chalk)*(0.24+0.71*veil.b+0.49*fine.a);
}

fn rc_stars(p:vec2f, scale:f32) -> vec3f {
    let g = p*scale;
    let h = hash22(floor(g));
    let d = length(fract(g)-0.16-0.68*h);
    let size = 0.032+0.047*h.x;
    return mix(vec3f(0.27,0.48,1.),vec3f(1.,0.8,0.58),h.y)*rc_peak(d/size)*smoothstep(0.934,1.,hash21(g+43.));
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let drift = TAU*u.clock4.y/64.;
    let k = rx_kick();
    let tilt = 0.36+0.13*sin(t);
    let eye = vec3f(0.,sin(tilt),-cos(tilt));
    let up = vec3f(0.,cos(tilt),sin(tilt));
    // Bank the orbit in portrait so both ansae still read as arcs.
    let portrait = 1.-smoothstep(0.64,1.45,aspect());
    let scale = (0.66+0.034*cos(t))*min(1.,0.91*aspect());
    let view = centred(in.uv);
    let q = rot(0.27+0.115*sin(t)+0.87*portrait)*vec2f(view.x,-view.y)/scale;
    let base = vec3f(q.x,0.,0.)+q.y*up;
    let sun = normalize(vec3f(-0.89,0.39,-0.33+0.19*cos(t)));
    let r = length(q);
    let px = 2./(u.res_y*scale);
    let sky = view+vec2f(0.086*sin(t),0.034*cos(t));
    let neb = tnoise(vec3f(sky*0.37,0.35));
    let lane = rc_peak((sky.y+0.47*sky.x+0.36*neb.g)*2.9);
    var col = vec3f(0.001,0.002,0.008)+vec3f(0.031,0.057,0.17)*lane*neb.r;
    col += 0.73*rc_stars(sky,14.)+0.28*rc_stars(sky,31.);
    let limb = dot(base,sun)/max(0.1,r);
    let air = mix(vec3f(0.044,0.26,0.95),vec3f(1.2,0.59,0.19),smoothstep(-0.19,0.66,limb));
    let height = max(0.,r-1.);
    col += air*(0.16+0.84*smoothstep(-0.39,0.7,limb))*(0.47*exp(-height*99.)+0.094*exp(-height*12.));

    // The visible surface lies z towards the eye from the sky plane.
    let z = sqrt(max(0.,1.-r*r));
    let n = base+eye*z;
    if r<1.+px {
        let clouds = rc_cloud(n,drift,k);
        let intersection = n.xz-n.y*sun.xz/sun.y;
        let shadow = rc_rings(intersection,t,k,0.012).x*select(0.,1.,n.y<0.);
        let incidence = max(0.,dot(n,sun));
        let direct = pow(incidence,0.9)*(1.-0.95*shadow);
        let bounce = vec3f(0.018,0.047,0.12)*(0.36+0.64*rc_peak(n.y*4.));
        let milky = air*pow(1.-z,3.)*(0.12+0.71*incidence);
        let planet = clouds*(direct*1.42+bounce)+milky;
        col = mix(col,planet,1.-smoothstep(1.-px,1.+px,r));
    }

    // Intersect the ray with y=0. Ice on the far side disappears behind
    // the limb. On the near side the belts transmit the clouds beneath.
    let plane = -base.y/eye.y;
    let p = base+eye*plane;
    let rr = length(p.xz);
    let aa = min(0.04,0.48*fwidth(rr));
    var ringLight = vec4f(0.);
    if rr>0.99 && rr<2.65 && (r>=1.-px || plane>z) {
        let rings = rc_rings(p.xz,t,k,aa);
        let nearest = p-sun*min(0.,dot(p,sun));
        let lit = smoothstep(0.96,1.055,length(nearest));
        let frost = mix(vec3f(0.45,0.19,0.072),vec3f(1.,0.78,0.49),rings.z);
        let glint = tnoise(vec3f(rot(drift)*p.xz*8.,0.41)).g;
        let sparkle = smoothstep(0.65,0.87,glint);
        let ice = frost*lit*(0.31*rings.y+0.51*sparkle)+vec3f(0.014,0.033,0.086);
        let visible = select(smoothstep(1.-px,1.+px,r),1.,plane>z);
        ringLight = vec4f(ice,rings.x*visible);
    }
    // A small shepherd satellite at a different angular speed.
    let angle = drift*2.+0.48;
    let moon = vec3f(2.52*cos(angle),0.19*sin(angle),2.52*sin(angle));
    let off = base-moon+eye*dot(moon,eye);
    let d = length(off);
    let size = 0.093;
    if d<size+px && (r>1. || dot(moon,eye)>z) {
        let normal = (off+eye*sqrt(max(0.,size*size-d*d)))/size;
        let rock = tnoise(normal*0.91).g;
        let foot = moon-sun*min(0.,dot(moon,sun));
        let eclipse = smoothstep(0.89,1.11,length(foot));
        let satellite = vec3f(0.014,0.025,0.064)+vec3f(0.98,0.75,0.47)*rock*max(0.,dot(sun,normal))*eclipse;
        if dot(moon,eye)>plane { ringLight.a *= smoothstep(size-px,size+px,d); }
        col = mix(col,satellite,1.-smoothstep(size-px,size+px,d));
    }
    return vec4f(mix(col,ringLight.rgb,ringLight.a),1.);
}
