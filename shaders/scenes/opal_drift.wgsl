// @title Opal Drift
// @bloom 0.18
// Iridescent glass ribbons roll through a pool of coloured light.
// Kick twists the folds, the spectrum separates the glass fibres, and
// the bass and mid clocks carry the ribbons past one another.

fn od_peak(x:f32) -> f32 { return exp(-x*x); }

fn od_glass(behind:vec3f, p:vec2f, layer:f32, t:f32, m:f32, b:f32) -> vec3f {
    let phase = layer*2.21;
    let k = rx_kick();
    let x = p.x;
    let bend = 1.54*x + phase + 0.78*sin(t+phase);
    let roll = 2.22*x - m + phase + 0.46*sin(bend+ b) + 0.37*k;
    let axis = (layer-1.)*0.26 + (0.34+0.127*k)*sin(bend)
             + 0.16*cos(roll+0.44*rx_bass()) + 0.08*sin(3.*x+t);
    let twist = sin(roll+0.62*sin(bend));
    let width = (0.35+0.04*rx_mids()+0.038*layer)*sqrt(0.055+twist*twist);
    let y = (p.y-axis)/width;
    let dist = abs(y)-1.;
    let pixel = max(0.0001,fwidth(y));
    let u0 = clamp(y,-1.,1.);
    let rim = sqrt(max(0.,1.-u0*u0));
    let arc = asin(u0);
    let tilt = 0.77*sin(bend+0.5*b)+0.7*twist;
    let phi = arc+tilt;
    let h = 0.5+0.5*sin(0.91*x+phase+t);
    let note = spec_eased(0.09+0.81*h);
    let comb = y + 0.11*sin(bend+phi*2.) + 0.055*sin(roll-3.*phi);
    let freq = 28.*comb;
    let filterWidth = fwidth(freq);
    let shadow = 1.-0.57*od_peak(3.2*max(0.,dist));
    var base = behind*shadow;
    if dist > pixel { return base; }

    // Thin-film reflection. Two broad light cards at different angles
    // give the face a dark side and a much narrower white reflection.
    let film = 4.7*sin(phi-0.35) + 3.6*sin(roll*0.75+arc+0.27*cos(t)) + 2.*h;
    let irid = 0.51+0.49*cos(film*vec3f(1.,1.17,1.39)+vec3f(0.,2.,4.));
    let pal = palette(0.12+0.62*h);
    let tint = mix(vec3f(0.13,0.68,1.),pal*pal,0.64);
    let opal = vec3f(0.14,0.52,0.84)*irid.b + vec3f(0.54,0.08,0.32)*irid.r;
    let face = mix(opal*opal,tint,0.41);
    let card = phi+0.42*sin(roll+0.5*t);
    let key = od_peak(3.9*(card-0.63));
    let fill = od_peak(2.8*(card+0.91));
    var col = behind*(0.065+0.26*rim)+face*(0.01+0.76*key+0.34*fill);
    let lamp = 0.53+0.47*sin(2.72*x+phase+0.82*sin(b));
    let ridge = card-0.48+0.23*sin(1.75*roll);
    col += (0.09+irid*irid)*od_peak(ridge*8.)*(0.06+1.34*lamp);
    col += vec3f(0.6,0.84,1.)*od_peak((ridge+0.089)*36.)*lamp*lamp;
    col += vec3f(0.81,0.9,1.)*od_peak(18.*(card-0.72))*(0.14+1.95*h);
    col += vec3f(1.,0.52,0.25)*od_peak(21.*(card+0.74))*0.24;

    // Light caught in pulled threads. Attenuate the comb before a
    // period becomes smaller than two pixels at the pinched folds.
    let strand = pow(0.5+0.5*cos(TAU*freq),5.);
    let bundle = od_peak((comb+0.51-0.23*note)*6.)+0.58*od_peak((comb-0.68)*8.);
    let fine = mix(strand,0.246,smoothstep(0.18,0.5,filterWidth));
    col += (face+0.12)*bundle*(0.072+1.38*fine)*(0.26+0.74*h);

    // Disperse an internal reflection near the edge. Clamp the optical
    // footprint as the ribbon turns edge-on.
    let caustic = (abs(y)-0.88+0.056*sin(bend+phi)+0.092*note);
    let blur = max(0.019,pixel);
    let c = (vec3f(caustic)+vec3f(-0.034,0.,0.034))/blur;
    col += (0.21+tint)*exp(-c*c)*(0.019/blur)*(0.32+1.12*key);
    col += (vec3f(0.36,0.53,0.74)+face)*od_peak(dist/max(0.016,pixel))
         * min(1.,0.017/pixel)*(0.27+1.75*lamp);
    col += (face+0.08)*pow(1.-rim,3.);
    col *= 0.47+0.56*layer/2.+0.24*lamp;
    return mix(col,base,smoothstep(-pixel,pixel,dist));
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let m = TAU*u.clock4.z/32.;
    let b = TAU*u.clock4.y/32.;
    let portrait = smoothstep(0.72,1.25,aspect());
    let frame = centred(in.uv)/min(1.,aspect());
    let p = rot(-0.26+0.24*sin(t)+1.57*(1.-portrait))*frame;
    let drift = vec2f(sin(t),cos(t));
    let haze = tnoise(vec3f(0.19*p+0.12*drift,0.21*sin(b))).b;
    var col = vec3f(0.001,0.003,0.009)+vec3f(0.024,0.073,0.11)*haze
            *od_peak(length(p+0.61*drift));
    // Curl both the image and its highlights along the same streamlines.
    let centre = vec2f(0.41*sin(t),0.26*cos(m));
    let q = p-centre;
    let curl = (0.66+0.42*sin(t)+0.23*rx_kick())*exp(-1.31*dot(q,q));
    let st = rot(curl)*q+centre;
    for (var j=0; j<3; j++) {
        col = od_glass(col,st,f32(j),t,m,b);
    }
    return vec4f(col*exp(-0.155*dot(frame,frame)),1.);
}
