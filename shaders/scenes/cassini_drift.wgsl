// @title Cassini Drift
// @bloom 0.36
// Ice, amber dust and an ocean of storms. All intersections use planet radii.
// The ring plane and the globe cast shadows on one another.
fn ice_belt(r: f32, aa: f32) -> f32 {
    let body = smoothstep(1.17,1.31,r) * (1.-smoothstep(2.035,2.07,r));
    let gap = smoothstep(.038,.045+aa,abs(r-1.785));
    return body*gap*(.41+.59*smoothstep(1.41,1.46,r))
        + .44*bell((r-2.156)/(.009+aa)) + .16*bell((r-1.79)/(.004+aa));
}

fn gas_giant(n: vec3f, pole: vec3f, light: vec3f, cold: vec3f, gold: vec3f) -> vec3f {
    let lat = dot(n,pole);
    let lon = vec2f(n.x,dot(n,vec3f(0.,-pole.z,pole.y)));
    let wind = rot(u.clock4.z*TAU/32.+.42*sin(13.*lat))*lon;
    let weather = vec3f(wind*.23,lat*.62);
    let curl = tnoise(weather);
    let wisps = tnoise(weather*3.2+curl.yzw*.24);
    let eddy = tnoise(weather*7.5+wisps.wyz*.25);
    let y = lat + (curl.z-.5)*(.14+.09*u.pres4.y) + .049*(wisps.w-.5) + .014*eddy.x;
    let bands = .5+.5*sin(22.*y+2.1*sin(10.*y)+1.9*curl.r);
    let froth = .5+.5*sin(122.*y+3.*wisps.x);
    let pigment = mix(cold*.42,vec3f(.47,.84,.89),bands*bands);
    var clouds = mix(pigment,gold*1.45,smoothstep(.55,.85,curl.w)*(.46+.54*froth));
    clouds *= .43+.57*froth+.72*eddy.z;
    let t = -lat/dot(pole,light);
    let shadow = select(0.,ice_belt(length(n+t*light),.025),t>0.);
    let daylight = dot(n,light);
    let sun = pow(max(.0,daylight+.115),.81)*smoothstep(-.115,.18,daylight)*(1.-.84*shadow);
    let rim = pow(max(0.,1.-n.z),2.4);
    return clouds*(.021+1.42*sun)+cold*(.22+sun)*rim
        + vec3f(.12,.4,.68)*rim*rim + gold*.23*sun*sun;
}

@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let arc = u.clock4.x*TAU/64.;
    let phrase = rx_beat()*TAU/64.;
    let path = vec2f(.29*sin(arc),.081*cos(2.*arc));
    let portrait = 1.-smoothstep(.68,1.2,aspect());
    let radius = .52+.077*cos(phrase)+.04*sin(arc);
    let plane = travel_frame(in.uv,path);
    let p = rot(-.32-.19*sin(arc)-.81*portrait)*plane/radius;
    let aa = 2./(min(u.res_x,u.res_y)*radius);
    let tilt = .32+.16*sin(phrase+.3);
    let pole = vec3f(0.,sqrt(1.-tilt*tilt),tilt);
    let light = normalize(vec3f(-.9,.58,-.25+.42*cos(arc)));
    let gold = show_tint(vec3f(1.,.56,.22),.11);
    let cold = show_tint(vec3f(.045,.43,.68),.59);
    let r = length(p);
    let sky = centred(in.uv)*vec2f(1.,-1.)/min(aspect(),1.)-.08*path;
    let haze = tnoise(vec3f(sky*.16,.28));
    let nebula = tnoise(vec3f(sky*.41,.03)+.2*haze.zyx);
    let lane = bell((sky.y+.47*sky.x-.46+.72*(haze.z-.5))*1.68);
    var col = vec3f(.0015,.003,.011)+cold*lane*(.014+.14*nebula.x*haze.z);
    col += vec3f(.68,.85,1.)*(.71*deep_dust(12.*sky)+.28*deep_dust(24.*sky));
    let halo = exp(-max(0.,r-1.)*6.5)*(.55+.45*dot(p/max(r,.001),light.xy));
    col += halo*(cold*.58+vec3f(.47,.75,1.)*exp(-abs(r-1.)*52.));

    // A small travelling moon crosses the foreground and clears the limb.
    let orbit = u.clock4.y*TAU/32.+.65;
    let moon = vec3f(2.34*cos(orbit),-.83*sin(orbit)+.22*cos(orbit),2.34*sin(orbit));
    let q = (p-moon.xy)/.115;
    let moon_n = vec3f(q,sqrt(max(0.,1.-dot(q,q))));
    let rock = tnoise(moon_n*.34);
    let moon_col = (.26+.8*rock.x)*vec3f(.82,.73,.62)*(.012+max(0.,dot(moon_n,light)));
    let cover = 1.-smoothstep(1.-aa*9.,1.+aa*9.,length(q));
    if moon.z<0. { col=mix(col,moon_col,cover); }
    if r < 1.+aa {
        let n = normalize(vec3f(p,sqrt(max(0.,1.-r*r))));
        col = mix(gas_giant(n,pole,light,cold,gold),col,smoothstep(1.-aa,1.+aa,r));
    }
    let ring = vec3f(p,-p.y*pole.y/tilt);
    let dist = length(ring);
    if dist<2.25 && dist>1.1 && (ring.z>0. || r>1.-aa) {
        let theta = angle(vec2f(ring.x,ring.z/pole.y));
        let tide = 4.*theta-u.clock4.y*TAU/8.;
        let ripple = .013*sin(tide+11.*dist)*(.25+rx_bass()) + .017*sin(2.*theta+arc);
        let d = dist+ripple;
        let footprint = aa*max(1.,abs(sin(theta))/tilt);
        // Suppress frequencies above a pixel at grazing angles.
        let fine = cos(d*374.)*bell(footprint*132.);
        let dust = .64+.21*cos(77.*d)*bell(footprint*27.)
            +.28*cos(158.*d)*bell(footprint*56.)+.28*fine;
        let density = ice_belt(d,footprint)*clamp(dust,.12,1.);
        let proj = dot(light,ring);
        let shade = select(1.,smoothstep(.94,1.05,length(ring-light*proj)),proj<0.);
        let wake = bell((d-1.55-(.11+.115*rx_bass())*cos(u.clock4.y*TAU/4.+theta*2.))*27.);
        let ice = mix(gold,vec3f(.76,.86,1.),smoothstep(1.6,2.08,d));
        let lit = ice*(.085+1.02*shade)*(.48+.55*dust)+gold*wake*(.15+1.65*rx_bass())*shade;
        let visible = select(smoothstep(1.-aa,1.+aa,r),1.,ring.z>0.);
        col = mix(col,lit,visible*density);
    }
    if moon.z>=0. { col=mix(col,moon_col,cover); }
    return vec4f(max(col,vec3f(0.)),1.);
}
