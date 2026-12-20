// GearKit's textured DJ hardware. Instance modes are local to this shader.
// Keep gear.wgsl's installation lights and material packing independent.
const ACES_MATCH: f32 = 0.6;
struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;

// The vertex stream is followed by one DrawU per instance.
struct Instance {
    @location(3) x: vec4<f32>, @location(4) y: vec4<f32>, @location(5) z: vec4<f32>,
    @location(6) nx: vec4<f32>, @location(7) ny: vec4<f32>, @location(8) nz: vec4<f32>,
    @location(9) p: vec4<f32>, @location(10) e: vec4<f32>,
};
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) p: vec4<f32>,
    @location(4) @interpolate(flat) e: vec4<f32>,
    @location(5) local: vec3<f32>,
    @location(6) radial: vec3<f32>,
    @location(7) @interpolate(flat) axis: vec3<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, d: Instance) -> V {
    let a = vec4<f32>(pos, 1.0);
    let wp = vec3<f32>(dot(d.x, a), dot(d.y, a), dot(d.z, a));
    let normal = vec3<f32>(dot(d.nx.xyz, n), dot(d.ny.xyz, n), dot(d.nz.xyz, n));
    let axis = normalize(vec3<f32>(d.x.y,d.y.y,d.z.y));
    let delta = wp - vec3<f32>(d.x.w,d.y.w,d.z.w);
    return V(f.view_proj * vec4<f32>(wp, 1.0), wp, normal, uv, d.p, d.e,
             pos, delta-axis*dot(axis,delta), axis);
}


const TAU: f32 = 6.283185307;
@group(1) @binding(0) var samp: sampler;
@group(1) @binding(2) var plate: texture_2d<f32>;
@group(1) @binding(3) var mixer: texture_2d<f32>;
@group(1) @binding(4) var fx: texture_2d<f32>;
// The two players use these slots for their respective LCD artwork.
// The turntables use the same slots for START and the slipmat.
@group(1) @binding(5) var detail_a: texture_2d<f32>;
@group(1) @binding(6) var detail_b: texture_2d<f32>;
@group(1) @binding(7) var label0: texture_2d<f32>;
@group(1) @binding(8) var label1: texture_2d<f32>;
@group(1) @binding(9) var label2: texture_2d<f32>;
@group(1) @binding(10) var label3: texture_2d<f32>;

// Gradients are computed before the material branches. Preserve the fine
// scales at grazing angles and flip the print once for top-first images.
fn ink(id: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let flip = vec2<f32>(1.0,-1.0);
    let p = uv*flip+vec2<f32>(0.0,1.0);
    let x = dx*flip;
    let y = dy*flip;
    switch id {
        case 1: { return textureSampleGrad(plate,samp,p,x,y).rgb; }
        case 2: { return textureSampleGrad(mixer,samp,p,x,y).rgb; }
        case 3: { return textureSampleGrad(detail_a,samp,p,x,y).rgb; }
        case 4: { return textureSampleGrad(detail_b,samp,p,x,y).rgb; }
        case 5: { return textureSampleGrad(fx,samp,p,x,y).rgb; }
        case 6: { return textureSampleGrad(label0,samp,p,x,y).rgb; }
        case 7: { return textureSampleGrad(label1,samp,p,x,y).rgb; }
        case 8: { return textureSampleGrad(label2,samp,p,x,y).rgb; }
        default: { return textureSampleGrad(label3,samp,p,x,y).rgb; }
    }
}
fn env(r: vec3<f32>) -> vec3<f32> {
    let h = normalize(r.xz + 0.0001);
    var c = vec3<f32>(0.006, 0.006, 0.008) + f.g[20].rgb * pow(saturate(r.y), 6.0);
    for (var k = 21; k <= 22; k++) {
        let lamp = f.g[k];
        let a = saturate(dot(h, vec2<f32>(sin(lamp.w), cos(lamp.w))));
        c += lamp.rgb * pow(a, 8.0) * exp(-18.0 * r.y * r.y);
    }
    return c * select(1.0, 0.3, r.y < -0.1);
}


// A circular tangent spreads highlights across the grooves and the
// brushed jog top. Rebuild an orthonormal frame on the bevels too.
fn shade(i: V, n: vec3<f32>, tangent: vec3<f32>, base: vec3<f32>, metal: f32, rough: f32, aniso: f32) -> vec3<f32> {
    let v = normalize(f.cam.xyz-i.wp);
    let nv = saturate(dot(n,v));
    let f0 = mix(vec3<f32>(0.04),base,metal);
    let diff = base*(1.0-metal);
    let a = max(0.002,rough*rough);
    let ax = max(a*(1.0-0.95*aniso),0.001);
    let ay = min(a*(1.0+4.0*aniso),1.0);
    let side = cross(n,tangent);
    let fallback = select(vec3<f32>(0.0,1.0,0.0),vec3<f32>(1.0,0.0,0.0),abs(n.y)>0.9);
    let b = normalize(select(cross(n,fallback),side,dot(side,side)>1e-6));
    let t = cross(b,n);
    var col = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let lamp = f.g[12+k];
        let lv = lamp.xyz-i.wp;
        let d2 = max(dot(lv,lv),1e-5);
        let l = lv*inverseSqrt(d2);
        let nl = saturate(dot(n,l));
        let att = lamp.w*lamp.w/(d2+lamp.w*lamp.w*0.05);
        let h = normalize(l+v+1e-6);
        let q = vec3<f32>(dot(h,t)/ax,dot(h,b)/ay,dot(h,n));
        let dd = dot(q,q);
        let ggx = 1.0/max(0.001,3.14159*ax*ay*dd*dd);
        let fres = f0+(1.0-f0)*pow(1.0-saturate(dot(h,v)),5.0);
        let vis = 0.25/max(max(nl,nv),0.1);
        col += f.g[16+k].rgb*att*nl*(diff/3.14159+ggx*fres*vis);
    }
    let refl = mix(env(reflect(-v,n)),f.g[20].rgb*0.3+0.012,saturate(rough*1.3));
    let fres = f0+(1.0-f0)*pow(1.0-nv,5.0)*(1.0-rough);
    // Two club lights sweep across the booth through a split shutter.
    // The kick separates the reflections, the mids turn the shutter.
    // Use world coordinates so the same stripe crosses the record, its
    // rim and the mixer without rotating with the vinyl or the camera.
    let clock = f.g[0].x;
    let audio = f.g[1];
    let angle = 0.52 + 0.23*sin(TAU*clock/32.0) + 0.12*audio.y;
    let ray = dot(i.wp.xz, vec2<f32>(cos(angle),sin(angle))) - 0.34*i.wp.y;
    let pitch = 2.9;
    let path = ray + 1.55*sin(TAU*clock/16.0);
    let gap = 0.23 + 0.52*audio.w + 0.15*audio.x;
    let pair = fract((path+vec2<f32>(gap,-gap))/pitch+0.5)-0.5;
    let stripes = exp(-pair*pair*(240.0-100.0*rough));
    let tint = vec3<f32>(0.35,0.62,1.0)*stripes.x + vec3<f32>(1.0,0.34,0.16)*stripes.y;
    let spill = tint*f.g[0].z*saturate(0.35+0.65*n.y)
        * (diff*0.29+fres*(0.55+0.78*aniso));
    // A moving light stretches radially on a circular brushed finish.
    // Sweep two soft highlights apart at constant power. i.radial is in
    // the booth frame, so the label spins independently under the light.
    var sheen = vec3f(0.0);
    if i.p.x == 1.0 || i.p.x == 10.0 {
        let vinyl = i.p.x == 1.0;
        let r = length(i.radial);
        let grooves = smoothstep(0.50,0.55,r)*(1.0-smoothstep(1.47,1.51,r));
        let metal_disc = smoothstep(0.35,0.39,r)*(1.0-smoothstep(0.76,0.81,r));
        let brush = select(metal_disc,grooves,vinyl);
        let radial = i.radial.xz/max(0.001,r);
        let axis = angle + 0.37 + 0.18*v.x;
        let spread = 0.18+0.65*audio.w+0.14*audio.x;
        let axes = axis + vec2f(-spread,spread);
        let slope = radial.x*cos(axes) + radial.y*sin(axes);
        let lobes = exp(-slope*slope*48.0)+0.16*exp(-slope*slope*9.0);
        let rays = vec3f(0.24,0.54,1.0)*lobes.x+vec3f(1.0,0.50,0.23)*lobes.y;
        sheen = rays*brush*f.g[0].z*(0.17+0.16*aniso)*saturate(n.y);
    }
    return col+refl*fres+diff*0.02+spill+sheen;
}

fn hash1(x: f32) -> f32 {
    return fract(sin(x*12.9898)*43758.5453);
}
fn jog(q: vec2<f32>, turn: f32, progress: f32) -> vec3<f32> {
    let r = length(q)/0.36;
    let a = fract(atan2(q.x,q.y+1e-7)/TAU+1.0);
    let seg = fract(a*60.0);
    let rim = step(0.8,r)*step(r,0.95)*step(0.15,seg)*step(seg,0.85);
    var c = vec3<f32>(0.004,0.01,0.03);
    c += rim*mix(vec3<f32>(0.05,0.08,0.16),vec3<f32>(0.75,0.88,1.2),step(a,progress));
    let phase = abs(fract(a-turn+0.5)-0.5);
    c += vec3<f32>(1.6,1.7,1.9)*(1.0-smoothstep(0.006,0.014,phase))*step(0.3,r)*step(r,0.76);
    c += vec3<f32>(2.2,0.9,0.1)*(1.0-smoothstep(0.01,0.02,min(a,1.0-a)))*step(0.96,r);
    return c+vec3<f32>(0.2,0.35,0.8)*(1.0-smoothstep(0.0,0.015,abs(r-0.28)));
}

fn lcd_bin(j: i32) -> f32 {
    return f.g[2+j/4][j%4];
}

// The virtual tracks have a repeatable overview. Live drums and bands
// articulate the zoomed track near the playhead only while it plays.
fn waveform(uv: vec2<f32>, pos: f32, looping: f32, playing: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    if (uv.y>0.36 && uv.y<0.88) {
        let b = pos+(uv.x-0.5)*16.0;
        let sec = floor(b/64.0);
        let quiet = step(hash1(sec*3.7+1.0),0.25)*step(1.0,sec);
        let k = exp(-fract(b)*7.0);
        let hat = exp(-fract(b*2.0+0.5)*9.0)*0.25;
        // Keep detail tied to the track. Interpolate adjacent samples
        // so a slow pan doesn't change every fine edge at once.
        let sample_x = b*18.0;
        let nz = mix(hash1(floor(sample_x)),hash1(floor(sample_x)+1.0),fract(sample_x))*0.16;
        let audio = f.g[1];
        let live = playing*exp(-abs(b-pos)*0.07);
        let bin = clamp(uv.x*31.0,0.0,31.0);
        let j = min(30,i32(bin));
        let band = mix(lcd_bin(j),lcd_bin(j+1),bin-f32(j));
        let shape = mix(0.08+0.28*k+0.60*hat+nz,0.07+nz*0.4,quiet);
        // Keep room for the transient even through a sustained bassline.
        // The attack broadens each downbeat and pushes the mid/high trace
        // out from the bass. Both traces freeze on a paused player.
        let body = 0.15*audio.x+0.13*band;
        let shoulder = exp(-fract(b)*1.8);
        let punch = audio.w*(0.30+0.32*shoulder);
        let bass = shape*0.54 + live*(body+punch);
        let peak = bass+0.46*shape+live*(0.12*audio.y+hat*audio.z*0.25);
        // Compress only the tallest tips to avoid flat tops on loud tracks.
        let excess = max(0.0,peak-0.82);
        let amp = (min(peak,0.82)+0.17*excess/(0.17+excess))*step(0.0,b);
        let y = abs(uv.y-0.62)/0.26;
        let wc = mix(vec3f(0.04,0.22,1.22),vec3f(0.21,0.85,1.55),smoothstep(bass-0.04,bass+0.04,y));
        let tip = smoothstep(amp-0.085,amp,y);
        c += mix(wc,vec3f(1.25,1.55,1.75),tip)*step(y,amp)*select(0.75,1.0,uv.x>=0.5);
        let grid = (1.0-smoothstep(0.0,0.02,abs(fract(b+0.5)-0.5)))*step(0.775,y);
        let bar = step(abs(fract(b*0.25+0.5)-0.5),0.0625);
        c += grid*mix(vec3<f32>(0.5,0.5,0.55),vec3<f32>(1.0,0.15,0.1),bar);
        let start = floor(pos/4.0)*4.0;
        c += looping*step(start,b)*step(b,start+4.0)*vec3<f32>(0.22,0.12,0.0);
        c += 2.0*(1.0-smoothstep(0.0,0.0018,abs(uv.x-0.5)));
    }
    if (uv.y>0.21 && uv.y<0.33) {
        let b = uv.x*1024.0;
        let sec = floor(b/64.0);
        let quiet = step(hash1(sec*3.7+1.0),0.25)*step(1.0,sec);
        let amp = mix(0.45+0.4*hash1(floor(b/2.0)),0.18,quiet);
        let colour = select(vec3<f32>(0.15,0.45,1.0),vec3<f32>(0.25,0.27,0.32),b<pos);
        c += colour*step(abs(uv.y-0.27)/0.06,amp);
        c += 2.0*(1.0-smoothstep(0.0,0.002,abs(uv.x-pos/1024.0)));
    }
    return c;
}

fn hdr(c: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(c*ACES_MATCH,1.0);
}

// The six 92 mm strips cast a narrow pool onto the printed panel.
// Use the same centres as Mixer::perform, in panel-local coordinates.
fn meter_spill(q: vec2f) -> vec3f {
    let master = q.x > 0.98;
    let channel = clamp(i32(round((q.x+0.54)/0.45)),0,3);
    let side = select(0,1,q.x > 1.255);
    let level = select(f.g[10][channel],f.g[11][side],master);
    let x = select(-0.54+0.45*f32(channel),1.175+0.16*f32(side),master);
    let y = (q.y-select(1.0,0.89,master))/0.92+0.5;
    let d = vec2f(q.x-x,y-clamp(y,0.0,level));
    let tint = mix(vec3f(0.08,1.0,0.28),vec3f(1.0,0.55,0.08),smoothstep(0.52,0.66,y));
    let c = mix(tint,vec3f(1.0,0.09,0.03),smoothstep(0.83,0.9,y));
    return c*exp(-dot(d,d)*260.0)*0.32*f.g[11].z*smoothstep(0.0,0.08,level);
}

@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let q = i.local.xz;
    let qx = dpdx(q);
    let qy = dpdy(q);
    let r = length(q);
    let width = fwidth(r);
    let mode = i32(i.p.x);
    if (mode==4) {
        let strip = i.uv.y*15.0;
        let seg = floor(strip);
        let on = step(seg+0.5,i.p.y*15.0)*step(0.12,fract(strip))*step(fract(strip),0.88);
        var c = vec3<f32>(0.15,1.0,0.25);
        if (seg>=9.0) { c = vec3<f32>(1.0,0.6,0.05); }
        if (seg>=13.0) { c = vec3<f32>(1.0,0.1,0.06); }
        let peak = step(0.5,i.p.w*15.0)*step(abs(seg-min(14.0,floor(i.p.w*15.0))),0.4);
        let lens = 1.0-smoothstep(0.26,0.51,abs(i.uv.x-0.5));
        let level = max(on,peak*0.88);
        return hdr(c*(0.012+level*(1.45+2.65*lens)*i.p.z));
    }
    if (mode==5) { return hdr(ink(5,i.uv,dx,dy)*i.p.y+0.004); }
    if (mode==6) { return hdr(jog(q,i.p.z,saturate(i.p.w/1024.0))*i.p.y+0.002); }
    if (mode==7) {
        let lcd = ink(3+i32(i.p.z),i.uv,dx,dy);
        return hdr(max(lcd,waveform(i.uv,i.p.w,i.e.x,i.e.y))*i.p.y+0.003);
    }

    var n = normalize(i.n);
    let tangent = normalize(cross(i.axis,i.radial)+1e-7);
    let top = dot(n,i.axis);
    var base = i.e.rgb;
    var metal = i.p.y;
    var rough = i.p.z;
    var aniso = i.e.w;
    var emit = vec3<f32>(0.0);
    var shadow = 1.0;
    if (mode==0 && i.p.w>0.0 && top>0.5) {
        base = ink(i32(i.p.w),i.uv,dx,dy);
        if i.p.w == 2.0 { emit = meter_spill(q); }
        metal = 0.0;
        rough = 0.55;
        aniso = 0.0;
    } else if (mode==1) {
        metal = 0.0;
        if (r<0.5) {
            base = ink(6+i32(i.p.y),q+0.5,qx,qy);
            rough = 0.6;
        } else {
            base = vec3<f32>(0.012,0.012,0.013);
            let track = (r-0.62)/0.84;
            var gap = 0.0;
            for (var j=1; j<5; j++) {
                let x = f32(j);
                gap = max(gap,1.0-smoothstep(0.0,0.006,abs(track-x*0.2+0.03*sin(x*7.0))));
            }
            // Let unresolved grooves converge to their mean roughness.
            let micro = mix(0.5+0.5*hash1(floor(r*900.0)),0.75,smoothstep(0.0006,0.003,width));
            rough = mix(0.32,0.12,gap)*micro;
            aniso = mix(0.92,0.2,gap);
            if (r<0.62) { rough = 0.18; aniso = 0.3; }
            if (r>1.48) { rough = 0.3; aniso = 0.2; }
        }
        let arm = 26+2*i32(i.p.z);
        let a = f.g[arm].xyz;
        let ab = f.g[arm+1].xyz-a;
        let l = f.g[12].xyz-i.wp;
        let p = i.wp+l*((a.y-i.wp.y)/max(l.y,0.001));
        let h = saturate(dot(p-a,ab)/dot(ab,ab));
        shadow = 0.25+0.75*smoothstep(0.02,0.09,length(p.xz-a.xz-ab.xz*h));
    } else if (mode==2) {
        // Only the upper 7.5 mm of the rim clears the plate. Place all
        // four rows there. World angle locks them to the strobe lamp.
        let row = saturate(i.local.y/0.075)*3.999;
        let j = i32(row);
        let counts = vec4<f32>(180.0,216.0,133.0,160.0);
        let radial = normalize(i.radial.xz+1e-7);
        let angle = atan2(radial.y,radial.x)/TAU+0.5;
        let lit = smoothstep(0.75,0.97,dot(radial,normalize(vec2<f32>(-150.0,-112.0))));
        let phase = fract(angle*counts[j]+f.g[24+i32(i.p.y)][j]);
        let v = (fract(row)-0.5)*2.0;
        let dot_shape = 1.0-smoothstep(0.55,0.7,length(vec2<f32>((phase-0.5)*1.6,v)));
        let smear = 0.45*(1.0-smoothstep(0.45,0.7,abs(v)));
        let dots = mix(smear,dot_shape,lit*saturate(i.p.z));
        base = mix(vec3<f32>(0.015,0.015,0.016),vec3<f32>(0.55,0.56,0.58),dots);
        metal = mix(0.2,0.9,dots);
        rough = 0.35;
        emit = vec3<f32>(1.0,0.16,0.04)*lit*i.p.z*(0.05+1.3*dots);
    } else if (mode==3) {
        let angle = atan2(q.x,q.y+1e-7);
        if (top<0.5) { n = normalize(n+tangent*sin(angle*40.0)*0.35); }
        let mark = (1.0-smoothstep(0.035,0.06,abs(angle)))*smoothstep(0.15,0.4,r/i.p.w);
        base = mix(base,vec3<f32>(0.85),mark);
        rough = mix(rough,0.4,mark);
    } else if (mode==8) {
        let angle = atan2(q.x,q.y+1e-7);
        let arc = (fract(angle/TAU*30.0)-0.5)*TAU/30.0*r;
        let hollow = vec2<f32>(arc,r-0.915)/0.07;
        if (length(hollow)<1.0 && top>0.3) {
            n = normalize(n-(tangent*hollow.x+normalize(i.radial)*hollow.y)*0.55);
            base = vec3<f32>(0.05,0.05,0.055);
            rough = 0.25;
            metal = 0.6;
        }
    } else if (mode==9) {
        emit = i.e.rgb;
        base = select(vec3<f32>(0.03),i.p.yzw,top>0.5);
        metal = 0.0;
        rough = i.e.w;
        aniso = 0.0;
    }
    return hdr(shade(i,n,tangent,base,metal,rough,aniso)*shadow+emit);
}

struct Full {
    @builtin(position) pos: vec4<f32>,
    @location(0) ray: vec3<f32>,
    @location(1) ndc: vec2<f32>,
};

// Clip Y points up. The rows already carry aspect, roll and FOV.
// Leave the ray unnormalised until after interpolation.
@vertex
fn vs_full(@builtin(vertex_index) id: u32, @builtin(instance_index) layer: u32) -> Full {
    let xy = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 4.0 - 1.0;
    let m = transpose(f.view_proj);
    let x = m[0].xyz;
    let y = m[1].xyz;
    let ray = m[3].xyz + x * (xy.x/dot(x,x)) + y * (xy.y/dot(y,y));
    return Full(vec4<f32>(xy,1.0-f32(layer),1.0),ray,xy);
}

// HqClub sits several metres beyond the booth. The gear occludes the
// distant lamps in the depth pre-pass, including on the low stylus shot.
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let ray = normalize(i.ray);
    let q = vec2<f32>(atan2(ray.x,ray.z+1e-7),asin(clamp(ray.y,-1.0,1.0)));
    let time = f.g[0].x;
    var c = vec3<f32>(0.004,0.004,0.007)+vec3<f32>(0.01,0.006,0.014)*saturate(1.0-abs(q.y)*2.0);
    if (q.y< -0.6) { return hdr(c*0.25); }
    var beams = vec3<f32>(0.0);
    for (var k=0; k<8; k++) {
        let j = f32(k);
        let a = vec2<f32>((j-3.5)*0.32,0.55);
        let sw = sin(time*0.08+j*0.9)*0.35*select(1.0,-1.0,k%2==1);
        let ab = vec2<f32>(sw,-0.8);
        let h = saturate(dot(q-a,ab)/dot(ab,ab));
        let d = q-a-ab*h;
        let w = 0.02+0.09*h;
        let smoke = 0.75+0.25*sin(h*9.0+time*0.7+j*2.0);
        let colour = f.g[21+k%2].rgb;
        beams += 2.0*colour*smoke*exp(-dot(d,d)/(w*w))*(0.35+0.65*h)*(1.0-0.6*h);
        beams += (colour+0.5*f.g[0].z)*2.0*exp(-dot(q-a,q-a)/0.0009);
    }
    c += beams*0.16*(0.6+0.4*f.g[0].w);
    if (q.y> -0.15 && q.y<0.57) {
        for (var j=0; j<36; j++) {
            let l = f.g[32+j];
            let d = distance(q,l.xy)/l.z;
            let disc = (1.0-smoothstep(0.82,1.0,d))*(0.75+0.25*smoothstep(0.3,1.0,d));
            c += f.g[21+j%2].rgb*disc*l.w*0.18;
        }
    }
    return hdr(mix(c*0.25+beams*0.02,c,smoothstep(-0.24,0.0,q.y)));
}
