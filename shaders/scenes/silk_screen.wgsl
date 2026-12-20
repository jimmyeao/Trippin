// @title Silk Screen
// @bloom 0.12
// Three misregistered inks sweep across a sheet of dark cotton paper.

// The four stencils share a polar coordinate, including the inner cut.
// Blend the *profiles* before cutting, so there is always one clean edge.
fn ss_profile(k: f32, a: f32) -> vec2f {
    if k < 0.5 { return vec2f(0.102*cos(3.0*a),0.070*cos(2.0*a)); }
    if k < 1.5 { return vec2f(0.133*cos(2.0*a),0.043*sin(3.0*a)); }
    if k < 2.5 { return vec2f(0.083*sin(5.0*a),0.065*sin(2.0*a)); }
    return vec2f(0.071*cos(4.0*a)+0.036*cos(2.0*a),0.044*cos(4.0*a));
}
const ss_base = 0.62;
const ss_cut = 0.26;
const_assert ss_base - 0.133 > ss_cut + 0.070 + 0.086 + 0.047;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let px = 2.0/u.res_y;
    let p = centred(in.uv);
    let phase = TAU*u.clock4.z/16.0;
    let swing = sin(TAU*u.clock4.x/64.0);
    let form = rx_formation(4.0,4.0);
    let prev_id = select(form.x-1.0,3.0,form.x < 0.5);
    let grain = hash21(floor(in.pos.xy))-0.5;
    let fibre = noise(rot(-0.36)*p*vec2f(55.0,420.0))-0.5;
    let paper = vec3f(0.87,0.74,0.54);
    let ground = vec3f(0.012,0.016,0.033);
    var col = ground;
    let edge = p.x+0.23*p.y-2.24*sin(phase);
    let spread = 0.53+0.21*rx_kick()+0.048*rx_bass();
    for (var j=0; j<3; j++) {
        let layer = f32(j)-1.0;
        let off = vec2f(layer*spread, (1.0-2.0*abs(layer))*(0.04+0.087*rx_kick())+0.075*layer*swing);
        let tilt = layer*0.49 + swing*0.34 + 0.19*sin(phase + layer);
        let q = rot(tilt)*(p-off)*vec2f(0.92,1.08);
        let r = length(q);
        let a = angle(q);
        let phi = a+0.68*layer;
        let curve = mix(ss_profile(prev_id,phi),ss_profile(form.x,phi),form.y);
        let amp = spec_eased(abs(a)/PI);
        let d = r - (ss_base+curve.x+0.123*amp);
        let hole = ss_cut+curve.y+0.086*cos(phi+0.4)+0.047*rx_kick()-r;
        let sdf = max(d,hole) + (grain+fibre)*0.004;
        let aa = max(px,0.59*fwidth(sdf));
        let stencil = 1.0-smoothstep(-aa,aa,sdf);

        // The flood bar leaves a fresh satin finish and half-tone dots
        // in the thin end of each pool. Fade the dots below print resolution.
        let blade = edge + 0.086*layer;
        let wet = 1.0-smoothstep(-0.055,0.055,blade);
        let pigment = palette(0.56+0.335*layer+0.047*swing);
        let tint = mix(pigment*pigment,paper,select(0.018,0.34,j==2));
        let cell = fract(rot(layer*0.58+0.23)*p*58.0)-0.5;
        let dots = smoothstep(0.20,0.39,length(cell));
        let rake = clamp(0.47+q.y-0.36*q.x,0.0,1.0);
        let screen = mix(0.66,dots,smoothstep(380.0,950.0,u.res_y));
        let coat = tint*(0.59+0.46*wet+0.62*rake)*(1.0-0.69*screen*rake);
        let lip = 1.0-smoothstep(0.003,0.003+aa,abs(sdf+0.010));
        let etch = 0.5+0.5*cos(166.0*(r-0.59*curve.x)+3.0*phi);
        let hatch = smoothstep(0.79,0.98,etch)*smoothstep(0.0,0.15,-hole);
        let overlap = col/(col+0.19);
        let overprint = coat*(1.0-0.53*overlap)+0.27*col+paper*(0.29*lip+0.12*hatch);
        col = mix(col* (1.0-0.53*exp(-max(sdf,0.0)*33.0)),overprint,stencil);
        col += stencil*paper*(0.31*exp(-abs(blade)*41.0));
    }
    let border = min(aspect()-abs(p.x),1.0-abs(p.y));
    col = mix(col,paper,1.0-smoothstep(0.026,0.026+px,border));
    return vec4f(col*(0.98+0.14*grain+0.18*fibre),1.0);
}
