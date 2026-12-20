const ACES_MATCH: f32 = 0.6;
const TAU: f32 = 6.283185307;
struct Frame {
    vp: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;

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
    let m = transpose(f.vp);
    let x = m[0].xyz;
    let y = m[1].xyz;
    let ray = m[3].xyz + x * (xy.x/dot(x,x)) + y * (xy.y/dot(y,y));
    return Full(vec4<f32>(xy,1.0-f32(layer),1.0),ray,xy);
}

fn pal(t: f32) -> vec3<f32> {
    let x = fract(t)*7.0;
    let k = min(i32(x),6);
    return mix(f.g[4+k].rgb,f.g[5+k].rgb,x-f32(k));
}

struct Draw {
    m: array<vec4<f32>,3>,
    nm: array<vec4<f32>,3>,
    p: vec4<f32>,
    e: vec4<f32>,
};
@group(0) @binding(1) var<uniform> d: Draw;
fn world(p: vec3<f32>) -> vec3<f32> {
    let a = vec4<f32>(p,1.0);
    return vec3<f32>(dot(d.m[0],a),dot(d.m[1],a),dot(d.m[2],a));
}
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) k: f32,
};

fn hash2(p: vec2<f32>) -> f32 {
    let v = bitcast<vec2<u32>>(vec2<i32>(p))*vec2<u32>(1597334673u,3812015801u);
    var n = (v.x ^ v.y)*1597334673u;
    n = (n ^ (n >> 16u))*2246822519u;
    return f32((n ^ (n >> 13u)) & 0xffffffu)/16777216.0;
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = smoothstep(vec2<f32>(0.0),vec2<f32>(1.0),fract(p));
    return mix(mix(hash2(i),hash2(i+vec2<f32>(1.0,0.0)),t.x),
               mix(hash2(i+vec2<f32>(0.0,1.0)),hash2(i+1.0),t.x),t.y);
}

@group(1) @binding(0) var samp: sampler;
@group(1) @binding(2) var sunset: texture_2d<f32>;
fn haze() -> vec3<f32> {
    return vec3<f32>(0.45,0.1,0.32)*(0.7+0.3*f.g[1].y);
}

// Stretch the painted gap about its centre. The sampling offset goes
// back to zero at the next bright stripe, keeping the pitch constant.
fn gap(y: f32, centre: f32, span: f32) -> f32 {
    let d = y-centre;
    return sign(d)*max(0.0,min(abs(d),span-abs(d)));
}
fn sun_uv(uv: vec2<f32>) -> vec2<f32> {
    // Pixel coordinates in HqSynthSky. Ease the zoom out in the halo
    // and at the mountain line, so neither the stars nor the land pulse.
    let size = vec2<f32>(896.0,512.0);
    let centre = vec2<f32>(448.0,307.0);
    let p = uv*size-centre;
    let mask = (1.0-smoothstep(157.0,198.0,length(p)))*(1.0-smoothstep(78.0,109.0,p.y));
    let q = mix(p,p/f.g[1].w,mask);
    let y = q.y+centre.y;
    let warp = gap(y,303.0,5.4)+gap(y,314.0,5.5)+gap(y,326.0,6.5)+gap(y,340.5,7.2)
             + gap(y,356.5,8.0)+gap(y,373.0,8.4)+gap(y,390.0,8.5)+gap(y,407.0,8.0);
    let inside = 1.0-smoothstep(144.0,154.0,length(q));
    return (centre+q-vec2<f32>(0.0,0.64*f.g[2].x*inside*warp))/size;
}
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let p = f.cam.xyz+i.ray*((860.0-f.cam.z)/max(i.ray.z,0.01));
    // The PNG starts at the top. Its mountain horizon is at row
    // 416 of 512, so the stripes sit just above the end of the road.
    let uv = vec2<f32>(p.x,218.0-p.y)/vec2<f32>(1250.0,714.286)+0.5;
    let fade = smoothstep(0.0,0.20,0.5-max(abs(uv.x-0.5),abs(uv.y-0.5)));
    let sky = textureSample(sunset,samp,sun_uv(uv)).rgb*f.g[1].y;
    let bg = mix(haze(),vec3<f32>(0.035,0.004,0.09),smoothstep(0.0,0.39,normalize(i.ray).y));
    return vec4<f32>(mix(bg,sky,fade)*ACES_MATCH,1.0);
}
@vertex
fn vs_main(@location(2) uv: vec2<f32>) -> V {
    let x = (uv.x-0.5)*600.0;
    let z = pow(uv.y,1.6)*700.0-20.0;
    let coord = vec2<f32>(x,z+f.g[0].x);
    var q = coord*0.012;
    var amp = 1.0;
    var ridge = 0.0;
    for (var j=0; j<4; j++) {
        let h = 1.0-abs(noise(q)*2.0-1.0);
        ridge += h*h*amp;
        q = q*2.03+3.1;
        amp *= 0.48;
    }
    // Space the spectrum by viewing angle. Near the car the grid keeps
    // its original profile even as each peak rolls into the foreground.
    let angle = abs(x)/max(80.0,z);
    let bin = saturate((angle-0.10)/0.78)*15.0;
    let k = min(14,i32(bin));
    let low = f.g[21+k/4][k%4];
    let high = f.g[21+(k+1)/4][(k+1)%4];
    let level = mix(low,high,smoothstep(0.0,1.0,bin-f32(k)));
    let far_ridge = smoothstep(80.0,205.0,z)*smoothstep(0.08,0.24,angle);
    let profile = mix(38.0*ridge,29.0*ridge+(7.0+56.0*level)*(0.55+0.45*ridge),far_ridge);
    let h = smoothstep(16.0,70.0,abs(x))*profile*(1.0+smoothstep(120.0,300.0,abs(x))*1.5)*f.g[0].y;
    let wp = vec3<f32>(x,h,z);
    return V(f.vp*vec4<f32>(wp,1.0),wp,vec3<f32>(0.0),coord,h);
}
@fragment
fn fs_main(i: V) -> @location(0) vec4<f32> {
    let raw = normalize(cross(dpdy(i.wp),dpdx(i.wp)));
    let n = select(-raw,raw,raw.y>0.0);
    let v = normalize(f.cam.xyz-i.wp);
    let fres = 0.04+0.96*pow(1.0-saturate(dot(n,v)),5.0);
    let sun = pow(saturate(dot(reflect(-v,n),normalize(vec3<f32>(0.0,0.17,1.0)))),40.0);
    let pink = pal(0.0)*1.4;
    let blue = pal(0.55)*1.2;
    let cell = f.g[0].w;
    let fw = max(fwidth(i.uv),vec2<f32>(0.0001));
    let distance_to_grid = abs(fract(i.uv/cell+0.5)-0.5)*cell;
    let lines = (1.0-smoothstep(vec2<f32>(0.05),0.05+fw*1.2,distance_to_grid))*(1.0-smoothstep(cell*0.3,cell*1.3,max(fw.x,fw.y)));
    let delta = (vec4<f32>(i.wp.z)-f.g[20])/8.0;
    let pulse = dot(exp(-delta*delta),vec4<f32>(1.0))*f.g[1].x*smoothstep(0.0,45.0,i.wp.z)
              * (1.0-smoothstep(195.0,240.0,i.wp.z));
    var c = vec3<f32>(0.012,0.004,0.025)+vec3<f32>(1.3,0.55,0.3)*sun*fres*1.5*f.g[1].y;
    let x = abs(i.uv.x);
    if (x<14.0) {
        let edge = 1.0-smoothstep(0.15,0.15+fw.x*1.5,abs(x-13.0));
        let dash = step(0.5,fract(i.uv.y/9.0))*(1.0-smoothstep(0.12,0.12+fw.x*1.5,x));
        c += (pink*edge*2.2+blue*dash*1.4)*f.g[0].z;
    } else {
        let col = mix(pink,blue,saturate(i.k/40.0+0.45*pulse));
        c += col*max(lines.x,lines.y)*(1.3+0.8*pulse)*f.g[0].z;
    }
    let fog = 1.0-exp(-max(distance(i.wp,f.cam.xyz)-60.0,0.0)*0.0045);
    return vec4<f32>(mix(c,haze(),fog)*f.g[1].z*ACES_MATCH,1.0);
}
