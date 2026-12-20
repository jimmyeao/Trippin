// @title Ember Meridian
// @bloom 0.31
// A grazing view over a star. The kick lifts magnetic loops of plasma above its boiling surface.

fn em_bell(x:f32) -> f32 { return exp(-x*x); }

// Sample across and along a family of arched field lines. Concentrate the
// strands at the footpoints, let them splay and curl near the apex.
fn em_flux(p:vec2f, span:f32, lift:f32, lean:f32, phase:f32, drift:f32) -> vec2f {
    let v = p.y/lift;
    let q = vec2f((p.x-lean*p.y)/span,v);
    let phi = atan2(q.x,max(q.y,0.001));
    let crown = smoothstep(0.,1.,v);
    let stream = phi*0.38;
    let fray = tnoise(vec3f(q*0.84,phase+drift));
    let shell = length(q)+0.13*sin(3.*phi+phase*TAU)*crown
              + (fray.b-0.5)*(0.14+0.13*crown);
    let slice = shell-1.;
    let warp = tnoise(vec3f(stream-drift,slice*2.4,phase));
    let layer = slice+0.12*(warp.b-0.5);
    let threads = tnoise(vec3f(stream*1.4-drift,layer*12.,phase+drift));
    let knots = tnoise(vec3f(stream*4.-drift,layer*3.,phase+drift));
    let tendril = em_bell(layer*6.)*(0.096+1.87*threads.r)*smoothstep(0.32,0.66,warp.g);
    let core = em_bell(42.*(layer+0.046*sin(7.*phi+phase*TAU)+0.052*(knots.b-0.5)));
    let wisps = em_bell(3.15*layer)*fray.r;
    return vec2f(tendril*(0.24+2.5*knots.r)+core*(0.32+1.4*threads.g)+0.21*wisps,wisps);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.x/64.;
    let m = u.clock4.z/64.;
    let flow = u.clock4.y/32.;
    let k = rx_kick();
    let p = rot(0.13*sin(t)-0.07)*centred(in.uv);
    let R = 3.28;
    let eye = vec2f(p.x,R+0.26-p.y);
    let h = length(eye)-R;
    let s = R*atan2(eye.x,eye.y);
    let x = s-0.31*sin(t);
    let lat = vec2f(x,h);
    // Differential motion as the stellar surface curves away from us.
    let z = sqrt(max(0.,R*R-dot(eye,eye)));
    let globe = vec3f(eye,z);
    let roll = rot(0.24*sin(0.5*t));
    let coord = vec3f(roll*globe.xz,globe.y);
    let large = tnoise(coord*0.36+vec3f(0.,0.,flow));
    let medium = tnoise(coord*1.13+0.16*large.bga+vec3f(m,0.,0.));
    let cells = tnoise(coord*4.78+0.31*medium.bga);
    let fine = tnoise(coord*11.+0.42*cells.bga);
    let turbulence = tnoise(vec3f(1.3*lat,m));
    let flames = tnoise(vec3f(x*5.4+0.28*turbulence.b,h*0.92-flow,m));
    let spicule = tnoise(vec3f(x*15.+0.37*flames.b,h*2.4-flow,m));
    let amp = spec_eased(abs(s)*0.54);
    let brush = (0.019+0.14*amp+0.08*k)*(0.41*flames.r+spicule.r+0.11*spicule.a);
    let ray = max(0.,h-brush);
    let hue = palette(0.42+0.23*sin(x*2.2+t));
    let fire = mix(vec3f(0.98,0.078,0.007),hue*hue,0.46);
    let gold = vec3f(1.48,0.39,0.048);
    let gap = 0.67+0.062*sin(2.*t)+0.064*rx_bass();
    let height = 0.61+0.31*k+0.075*sin(t)+0.052*rx_bass();
    let lean = 0.24*sin(2.*t);
    let major = em_flux(lat,gap,height,lean,0.14,flow);
    let secondary = em_flux(lat+vec2f(0.19,0.03),gap*0.72,height*0.8,-0.32-lean,0.51,-flow);
    // Independent footpoints and travel directions break the symmetry
    // of the main arch. The smaller loop can slip behind it.
    let west = em_flux(lat+vec2f(1.07,0.026),0.32,0.24+0.22*rx_bass()+0.11*k,-0.27+lean,0.79,flow);
    let east = em_flux(lat-vec2f(1.26,0.),0.43,0.29+0.24*k+0.085*sin(2.*t),-0.24-lean,0.41,-flow);
    let strands = major.x+0.61*secondary.x+0.52*west.x+0.48*east.x;
    let base = em_bell((abs(x)-gap)*6.);
    let corona = exp(-4.8*ray)*(0.12+0.56*turbulence.r+0.54*base);
    var sky = vec3f(0.001,0.002,0.009)+fire*(0.45*corona+0.31*major.y);
    sky += (0.74*fire+0.55*gold*strands)*strands;
    sky += vec3f(1.,0.76,0.41)*pow(max(0.,strands-0.72),2.);
    sky += mix(fire,gold,flames.g)*(0.36+base)*exp(-32.*ray)*(flames.r+spicule.r);
    // The surface is opaque. Flare footprints light its convection cells.
    // The last few degrees of the sphere compress hundreds of cells per
    // pixel. Fade high frequencies to their mean there and in thumbnails.
    let resolve = 1.-smoothstep(0.004,0.027,length(fwidth(coord)));
    let density = 0.54*large.r+0.51*medium.r+mix(0.405,0.53*cells.a+0.28*fine.g,resolve);
    let heat = smoothstep(0.33,0.99,density);
    let ridge = em_bell((medium.b+0.32*cells.b-0.68)*19.);
    let hot = heat*heat*(0.54+0.85*ridge+0.45*mix(0.5,fine.a,resolve));
    let furnace = mix(fire*0.076,gold,0.70*hot);
    let penumbra = smoothstep(0.17,0.36,large.b+0.11*medium.g);
    let spots = (0.18+0.68*large.g)*mix(0.18,1.,penumbra)+0.89*base*exp(-z);
    let crust = furnace*spots+fire*0.18*heat+gold*(0.41+base)*exp(-16.*abs(h));
    let col = mix(crust,sky,smoothstep(-0.01,0.006,h));
    return vec4f(col*(1.-0.43*smoothstep(0.96,2.1,length(p))),1.);
}
