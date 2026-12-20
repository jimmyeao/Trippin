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

fn glass(u: f32) -> f32 {
    return 0.2+0.3*sin(TAU*(0.4*saturate(u)+0.05));
}

fn wax(p: vec3<f32>, lamp: i32, height: f32) -> f32 {
    let melt = f.g[0].x;
    let k = 0.12+melt*0.1;
    var d = max(p.y-0.46-melt*0.12,length(p.xz)-0.45);
    for (var j=0; j<7; j++) {
        let b = f.g[26+7*lamp+j];
        let e = length((p-b.xyz)*vec3<f32>(1.0,0.85,1.0))-b.w;
        let h = max(0.0,k-abs(d-e));
        d = min(d,e)-h*h*(0.25/k);
    }
    return max(d,length(p.xz)-glass((p.y-0.38)/height)+0.03);
}

// The radial profile is continuous over each of the three parts.
fn shell(p: vec3<f32>, h: f32) -> f32 {
    let r = length(p.xz);
    let y = p.y-0.38;
    let base = max(r-mix(0.46,0.3,saturate(p.y/0.38)),max(-p.y,y));
    let cap = max(r-mix(0.29,0.12,saturate((y-h)/0.42)),max(h-y,y-h-0.42));
    return min(min(base,cap),max((r-glass(y/h))*0.8,max(-y,y-h)));
}
fn room(v: vec3<f32>) -> vec3<f32> {
    return mix(vec3<f32>(0.004,0.003,0.006),vec3<f32>(0.03,0.018,0.02),saturate(v.y*0.5+0.6));
}
fn lamps(ro: vec3<f32>, rd: vec3<f32>) -> vec4<f32> {
    // Each lamp has its own tight cylinder. Skip the wax entirely for
    // the metal parts, the gaps, and rays above the tops.
    var nearest = 30.0;
    var lamp = -1;
    let a = max(dot(rd.xz,rd.xz),1e-6);
    for (var j=0; j<3; j++) {
        let b = f.g[20+j];
        let q = ro-b.xyz;
        let proj = dot(q.xz,rd.xz);
        let disc = proj*proj-a*(dot(q.xz,q.xz)-0.255);
        if (disc<0.0) { continue; }
        var t = max(0.0,(-proj-sqrt(disc))/a);
        let end_t = min(nearest,(-proj+sqrt(disc))/a);
        for (var s=0; s<36 && t<end_t; s++) {
            let d = shell(q+rd*t,b.w);
            if (d<0.001) { nearest=t; lamp=j; break; }
            t += d*0.92;
        }
    }
    if (lamp<0) { return vec4<f32>(0.0); }
    let b = f.g[20+lamp];
    let p = ro+rd*nearest-b.xyz;
    let h = b.w;
    let e = vec2<f32>(0.002,0.0);
    let n = normalize(vec3<f32>(shell(p+e.xyy,h)-shell(p-e.xyy,h),
        shell(p+e.yxy,h)-shell(p-e.yxy,h),shell(p+e.yyx,h)-shell(p-e.yyx,h))+1e-7);
    let fres = 0.04+0.96*pow(1.0-saturate(dot(-rd,n)),5.0);
    let c = f.g[23+lamp].rgb;
    let glow = f.g[0].y;
    let r = reflect(rd,n);
    if (p.y<0.38 || p.y>0.38+h) {
        let spec = pow(saturate(dot(r,normalize(vec3<f32>(-0.4,0.7,-0.6)))),40.0);
        let metal = room(r)*2.0+c*0.12*saturate(r.y*2.0+0.5)*glow+spec*0.6;
        return vec4<f32>(metal*(0.55+0.45*fres),1.0);
    }
    let ray = normalize(rd-n*0.15);
    var q = p+ray*0.004;
    var light = vec3<f32>(0.0);
    for (var j=0; j<36; j++) {
        let u = (q.y-0.38)/h;
        if (u<0.0 || u>1.0 || length(q.xz)>glass(u)+0.01) { break; }
        let d = wax(q,lamp,h);
        if (d<0.003) {
            let v = vec2<f32>(0.004,-0.004);
            let wn = normalize(v.xyy*wax(q+v.xyy,lamp,h)+v.yyx*wax(q+v.yyx,lamp,h)
                +v.yxy*wax(q+v.yxy,lamp,h)+v.xxx*wax(q+v.xxx,lamp,h)+1e-8);
            let edge = 1.0-saturate(dot(-ray,wn));
            light = c*(0.55+0.9*edge*edge)*(1.0-u*0.55)*1.6;
            break;
        }
        q += ray*max(d*0.9,0.012);
    }
    let liquid = (1.0-c*0.7)*0.15*length(q-p);
    let spec = pow(saturate(dot(r,normalize(vec3<f32>(-0.55,0.15,-0.8)))),60.0);
    return vec4<f32>((light+liquid)*glow*(1.0-fres)+room(r)*fres*3.0+spec*1.4,1.0);
}
@fragment
fn fs_sky(i: Full) -> @location(0) vec4<f32> {
    let ro = f.cam.xyz;
    let rd = normalize(i.ray);
    let hit = lamps(ro,rd);
    var c = hit.rgb;
    if (hit.a==0.0) {
        if (rd.y< -1e-5) {
            let t = -ro.y/rd.y;
            let p = ro+rd*t;
            let r = normalize(vec3<f32>(rd.x+sin(p.x*9.0)*0.004,-rd.y,rd.z));
            c = vec3<f32>(0.006,0.005,0.006)+lamps(p+r*0.01,r).rgb*0.35;
            for (var j=0; j<3; j++) {
                let d = p.xz-f.g[20+j].xz;
                c += f.g[23+j].rgb*exp(-dot(d,d)*1.6)*0.18*f.g[0].y;
            }
            c *= exp(-t*0.03);
        } else {
            c = room(rd);
            for (var j=0; j<3; j++) {
                let dir = normalize(f.g[20+j].xyz+vec3<f32>(0.0,1.2,0.0)-ro);
                c += f.g[23+j].rgb*pow(saturate(dot(rd,dir)),30.0)*0.08*f.g[0].y;
            }
        }
    }
    return vec4<f32>(c*f.g[0].z*ACES_MATCH,1.0);
}
