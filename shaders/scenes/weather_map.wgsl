// @title Weather Map
// @bloom 0.24
// A sea of clouds winds around a deep blue eye, sculpted by the track at first light.

// The eye has to remain open even at the trough of the waveform.
// Use a mirrored index so the last and first samples meet at the seam.
const WM_EYE = 0.154;
const WM_SCALLOP = 0.029;
const_assert WM_EYE - 1.5*WM_SCALLOP > 0.10;

fn wm_cloud(p: vec2f, spin: vec2f, pressure: f32) -> vec3f {
    let r = length(p);
    let a = angle(p);
    let eye = WM_EYE + pressure + WM_SCALLOP*wave_eased(abs(angle(rot(-spin.x)*p))/PI);
    // Compress the innermost rain bands together on the outward stroke.
    let d = r-eye;
    let radius = r - pressure*exp(-1.8*r);
    let turn = 3.55*log(1.0 + 1.64*radius);
    let q = rot(turn-spin.x)*p;
    let cirrus = rot(turn*0.81-spin.y)*p;
    let broad = tnoise(vec3f(q*0.62,u.clock4.y/128.0));
    let cloud = tnoise(vec3f(cirrus*1.25,0.38+u.clock4.z/64.0));
    let warp = vec2f(broad.b,cloud.b)-vec2f(0.5);
    // Only the large bands wind tightly. Shearing the little cloud
    // tops by the same amount turned them into long brush strokes.
    let local = rot(-spin.x)*p;
    let billow = tnoise(vec3f(local*2.3+0.21*warp,u.clock4.y/64.0));
    let cotton = tnoise(vec3f(local*5.6+0.37*billow.ba,u.clock4.z/32.0));
    let bands = a+turn-spin.x+warp.x*1.44;
    let arms = 0.22*cos(3.0*bands)+0.14*cos(5.0*bands+3.1*warp.y);
    let wall = exp(-19.0*max(d,0.0));
    let coast = smoothstep(-0.028,0.08,d+0.08*warp.y+0.04*(billow.r-0.22));
    let mass = 0.53 + arms + 0.76*warp.x + 0.54*warp.y + 0.66*(billow.r-0.22) + 0.23*(cotton.g-0.50)
             + 0.51*wall - 0.60*smoothstep(0.44,1.89,r);
    let h = coast*smoothstep(-0.08,1.06,mass);
    return vec3f(h,wall*coast,cotton.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let track = TAU*u.clock4.x/64.0;
    let p = centred(in.uv)*vec2f(0.86,1.0) - vec2f(0.17*sin(track),0.06*cos(track));
    let spin = TAU*vec2f(u.clock4.y/64.0,u.clock4.z/32.0);
    let pressure = 0.174*rx_kick()+0.047*rx_bass();
    let air = wm_cloud(p,spin,pressure);
    let sun = normalize(vec2f(-1.0,-0.55));
    let upstream = wm_cloud(p+sun*0.048,spin,pressure).x;
    let shadow = wm_cloud(p+sun*0.127,spin,pressure).x;
    let h = air.x;
    let slope = (h-upstream)*3.1;
    // A fixed footprint for the raking light avoids 2x2 derivative
    // blocks sparkling around the eye as it opens.
    let relief = wm_cloud(p-sun*0.008,spin,pressure).x-wm_cloud(p+sun*0.008,spin,pressure).x;
    let diffuse = clamp(0.40+2.4*relief+0.33*slope,0.0,1.0);
    let lit = diffuse*(1.0-0.9*smoothstep(0.035,0.45,shadow-h));
    let ocean = vec3f(0.002,0.009,0.029)*(0.73+air.z);
    let dawn = mix(vec3f(1.0,0.41,0.12),palette(0.74),0.56);
    let vapour = mix(vec3f(0.019,0.052,0.126),vec3f(0.28,0.46,0.68),h*h);
    let sunlight = mix(dawn,vec3f(1.0,0.925,0.81),smoothstep(0.34,0.96,h));
    let cloud = vapour*(0.40+0.60*air.z)+sunlight*lit*(0.23+0.91*h)
              + dawn*(0.47*air.y+0.21*max(slope,0.0));
    let col = mix(ocean,cloud,smoothstep(0.0,0.29,h));
    return vec4f(col*(1.0-0.56*smoothstep(0.68,1.95,length(p))),1.0);
}
