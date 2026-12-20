// @title Inner Weather
// @bloom 0.14
// A macro view of an iris under glass. Its pupil dilates and pulls the coloured fibres into folds.

fn iw_peak(x:f32) -> f32 { return exp(-x*x); }

// A radial bundle of fibres. Integer turns on the tileable volume join at
// the polar seam. Sample the pigment in tissue space so dilation moves it.
fn iw_stroma(a:f32, u:f32, pupil:f32, t:f32) -> vec3f {
    let arc = tnoise(vec3f(5.*a,0.43*u,0.35));
    let fold = 0.32+(arc.g-0.5)*0.27+(arc.b-0.5)*0.22;
    let pits = tnoise(vec3f(11.*a+0.072*arc.a,1.82*u,0.34));
    let ridge = u-fold-0.14*(pits.g-0.5);
    let crypt = smoothstep(0.48,0.76,pits.a+0.06*arc.g)*iw_peak(5.4*ridge);
    let root = 0.13+0.41*arc.b;
    let v = a+0.006*sin(7.*u+TAU*13.*a+5.*arc.g)*iw_peak((u-root)*2.1)
        +0.006*(pits.b-0.5)+0.004*crypt+0.018*pupil*sin(u*PI);
    let bundle = tnoise(vec3f(24.*v,0.89*u,arc.b*0.32));
    let branch = v+0.006*(bundle.b-0.5)+0.0014*sin(14.*u+8.*pits.g);
    let thread = tnoise(vec3f(71.*branch,1.67*u,0.31*bundle.a));
    // Filter unresolved strands in tissue space. Remove the integer turn
    // from the derivatives so the left seam gets the same filter width.
    let phase = 134.*branch+0.23*thread.b;
    let slope = vec2f(dpdx(phase),dpdy(phase));
    let blur = length(slope-134.*round(slope/134.));
    let hair = mix(vec4f(0.48),tnoise(vec3f(phase,3.21*u,0.31)),1.-smoothstep(0.076,0.34,blur));
    let rough = tnoise(vec3f(22.*a,9.5*u,0.87));
    let shade = 0.38*bundle.g+0.27*thread.a+0.22*hair.g+0.13*rough.b;
    let relief = smoothstep(0.24,0.75,shade+0.07*arc.r);
    let glint = iw_peak((shade-0.64)*18.);
    let tuft = iw_peak(19.*ridge)*(0.13+2.1*thread.r);
    let depth = (0.06+1.46*relief*relief)*(1.-0.92*crypt);
    // Contraction furrows encircle the outer iris, crossing the radial silk.
    let ring = u+0.046*pits.g+0.06*bundle.b;
    let crease = iw_peak(4.8*sin(ring*43.))*smoothstep(0.63,0.94,u);
    let green = mix(vec3f(0.012,0.074,0.24),vec3f(0.04,0.83,0.84),smoothstep(0.25,0.72,arc.a+0.21*thread.g));
    let dye = palette(0.52+0.25*cos(TAU*3.*a+t)+0.15*arc.b);
    let pigment = mix(green,dye*dye,1.-smoothstep(-0.02,0.24,ridge+0.18*(arc.a-0.5)));
    let copper = vec3f(1.,0.53,0.115);
    let flakes = smoothstep(0.58,0.76,rough.a+0.12*pits.r);
    let tint = mix(pigment,copper,0.64*flakes+0.28*iw_peak((u-0.18)*6.));
    let scatter = (tint*depth+tuft*vec3f(0.68,0.36,0.08)+0.15*glint)*(1.-0.63*crease);
    let inner = smoothstep(0.,0.14,u+0.029*thread.b);
    let fringe = 1.-smoothstep(0.76,1.,u+0.084*bundle.g);
    return scatter*inner*fringe+vec3f(0.09,0.029,0.016)*iw_peak((u-0.027)*91.);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let drift = TAU*u.clock4.z/32.;
    let k = rx_kick();
    let gaze = vec2f(0.23*sin(t)+0.046*sin(3.*t),0.078*cos(drift));
    let p = centred(in.uv)/min(0.909,0.79*aspect());
    let q = rot(0.094*sin(drift)+0.074*rx_bass())*(p-gaze);
    let iris = q+0.39*dot(q,gaze)*gaze;
    let r = length(iris);
    let a = atan2(iris.y,iris.x+0.000001)/TAU;
    let amp = spec_eased(0.5+0.49*cos(TAU*a));
    let pupil = 0.30+0.15*k+0.078*rx_bass()+0.037*sin(2.*t)+0.005*amp;
    let outer = 0.899+0.017*sin(t);
    let u0 = clamp((r-pupil)/(outer-pupil),0.,1.);
    let tissue = u0+0.073*(amp-0.5)*sin(u0*PI);
    let stroma = iw_stroma(a,tissue,pupil,t);
    let base = vec3f(0.001,0.002,0.007);
    let access = smoothstep(-0.84,0.23,q.y+0.25*q.x);
    let rim = smoothstep(pupil-0.001,pupil+0.005,r);
    let irisLight = (0.16+0.91*access)*(0.68+0.29*sin(2.*TAU*a+t));
    var col = base+stroma*rim*irisLight;

    // A smooth cornea rides above the iris. Its highlights have a smaller
    // excursion than the pupil and look into separate parts of the studio.
    let uv = (p-0.65*gaze)*0.989;
    let z = sqrt(max(0.,1.-dot(uv,uv)));
    let n = vec3f(uv,z);
    let ray = reflect(vec3f(0.,0.,-1.),n);
    let card = rot(0.44)*(ray.xy+vec2f(0.48,0.57));
    let key = iw_peak(card.x*3.8)*iw_peak((card.y+0.11*ray.z)*22.);
    let panes = smoothstep(0.01,0.024,abs(card.x+0.045));
    let fres = fresnel(0.028,z);
    let cover = smoothstep(0.,0.39,z);
    let strip = iw_peak((ray.y+ray.x*0.42+0.39)*19.)*smoothstep(0.35,0.77,ray.x);
    let glint = ggx(clamp(dot(n,normalize(vec3f(-0.36,-0.31,0.86))),0.,1.),z,0.21);
    let fill = vec3f(0.025,0.18,0.43)*iw_peak((ray.y+0.6)*2.6);
    let bounce = iw_peak((ray.y+0.42*ray.x+0.13)*10.)*smoothstep(0.54,0.95,-ray.x);
    col += vec3f(0.18,0.43,0.71)*bounce*cover*fres;
    let pin = iw_peak(61.*length(card-vec2f(0.175,-0.018)));
    col += vec3f(1.22,0.97,0.78)*pin*smoothstep(0.62,0.8,z);
    col += cover*(fill*(fres+0.055)+vec3f(0.46,0.72,1.)*(0.14*strip+key*panes*0.83+0.052*glint)*smoothstep(0.62,0.8,z));
    return vec4f(col,1.);
}
