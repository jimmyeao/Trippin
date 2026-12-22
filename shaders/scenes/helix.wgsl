// @title Helix
// @bloom 0.34
// A double helix of light. Bass opens the coils, snares wind them tighter
// and each rung spans a pair of beads driven by its own frequency band.

struct HxRow {
    ends: vec2f,
    depth: f32,
    level: f32,
}

fn hx_row(y: f32, axis: f32, twist: f32, spin: f32, reach: f32) -> HxRow {
    let band = clamp(0.49-0.44*y,0.02,0.96);
    let level = spec_eased(band);
    // Ease the loudest hits into the available space at the edge.
    let raw = reach + 0.32*level;
    let peak = max(0.0,raw-0.95);
    let radius = min(raw,0.95)+peak/(1.0+3.4*peak);
    let centre = axis + 0.16*sin(2.15*y + TAU*u.clock4.z/16.0);
    let angle = twist*y + spin;
    let span = sin(angle)*radius;
    return HxRow(centre + vec2f(span,-span),cos(angle),level);
}

// Interpolate *through* the beads, keeping the wire and the ends of every
// rung together when adjacent spectrum bands pull in different directions.
fn hx_strands(p: vec2f, a: vec2f, b: HxRow, c: HxRow, d: vec2f, t: f32, step_y: f32, width: f32) -> vec3f {
    let m = 0.5*(c.ends-a);
    let n = 0.5*(d-b.ends);
    let q = 3.0*(c.ends-b.ends)-2.0*m-n;
    let r = m+n+2.0*(b.ends-c.ends);
    let x = b.ends+t*(m+t*(q+t*r));
    let slope = (m+t*(2.0*q+3.0*t*r))/step_y;
    let dist = abs(p.x-x)*width*inverseSqrt(1.0+width*width*slope*slope);
    let z = mix(b.depth,c.depth,t);
    let h = 0.25-0.19*p.y;
    return palette(h)*(0.54+0.32*z)*soft_line(dist.x,0.006)
         + palette(h+0.46)*(0.54-0.32*z)*soft_line(dist.y,0.006);
}

fn hx_bead(offset: vec2f, z: f32, level: f32, tint: vec3f, step_y: f32) -> vec3f {
    let radius = step_y*(0.23+0.26*level)*(1.0+0.25*z);
    let p = offset/radius;
    let d = length(p);
    let normal = vec3f(p,sqrt(max(0.0,1.0-d*d)));
    let rim = bell((d-0.9)*12.0);
    let glint = pow(clamp(dot(normal,vec3f(-0.42,-0.55,0.72)),0.0,1.0),34.0);
    let aa = 1.35/(u.res_y*radius);
    let body = tint*(0.10+0.74*bell((d-0.72)*3.0)+1.9*rim)+3.0*glint;
    // Fade before a bead leaves the four-row neighbourhood.
    let halo = 0.17*bell(0.54*d)*(1.0-smoothstep(1.25,2.0,abs(offset.y)/step_y));
    return (0.74+0.33*z)*(body*(1.0-smoothstep(1.0-aa,1.0+aa,d))+tint*halo);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let width = min(1.0,aspect()/1.53);
    let phrase = TAU*u.flow/32.0;
    let axis = (aspect()/width-1.46)*0.95*sin(phrase);
    let drive = rx_kick()*rx_kick();
    let reach = 0.26+0.14*rx_bass()+0.76*drive+0.22*kick_swell()+0.19*rx_impact();
    let twist = 3.18+1.24*rx_snare()+0.42*rx_tension();
    let spin = TAU*u.clock4.y/16.0+1.85*sin(2.0*phrase);
    let step_y = 0.16*sqrt(width);
    let row = p.y/step_y+u.clock4.x*0.5;
    let t = fract(row);
    let y = p.y-t*step_y;
    let a = hx_row(y-step_y,axis,twist,spin,reach);
    let b = hx_row(y,axis,twist,spin,reach);
    let c = hx_row(y+step_y,axis,twist,spin,reach);
    let d = hx_row(y+2.0*step_y,axis,twist,spin,reach);
    let point = vec2f(p.x/width,p.y);
    var col = palette(0.58)*0.042*bell((point.x-axis)*1.7);
    col += hx_strands(point,a.ends,b,c,d.ends,t,step_y,width);
    for (var i=0; i<4; i++) {
        let row_data = array<HxRow,4>(a,b,c,d)[i];
        let dy = (t+1.0-f32(i))*step_y;
        let x = row_data.ends;
        let level = row_data.level;
        let z = row_data.depth;
        let h = 0.25-0.19*(p.y-dy);
        let left = palette(h);
        let right = palette(h+0.46);
        let delta = point.x-x;
        let coord = delta.x*sign(x.y-x.x)/max(0.001,abs(x.y-x.x));
        let wire = soft_line(dy,0.003+0.006*level)*step(delta.x*delta.y,0.0);
        col += mix(left,right,smoothstep(0.43,0.57,coord))*wire*(0.18+0.62*level);
        col += hx_bead(vec2f(width*delta.x,dy), z,level,left,step_y);
        col += hx_bead(vec2f(width*delta.y,dy),-z,level,right,step_y);
    }
    return vec4f(finite(col),1.0);
}
