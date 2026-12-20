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


@group(1) @binding(0) var samp:sampler;
@group(1) @binding(2) var studio:texture_2d<f32>;
@group(1) @binding(3) var neon:texture_2d<f32>;

@fragment
fn fs_sky(i:Full) -> @location(0) vec4<f32> {
    let p=i.ndc*vec2<f32>(f.g[1].x,-1.0);
    var col=mix(vec3<f32>(0.006,0.006,0.01),vec3<f32>(0.02,0.018,0.03),p.y*0.5+0.5);
    for(var k=20;k<24;k++){
        let glow=f.g[k];
        let d=(p-glow.xy)/glow.z;
        let c=pal(glow.w);
        col+=c*c*exp(-dot(d,d))*0.22;
    }
    return vec4<f32>(col*f.g[1].y*ACES_MATCH,1);
}

struct Film {
    @builtin(position) pos:vec4<f32>, @location(0) ray:vec3<f32>,
    @location(1) @interpolate(flat) bubble:vec4<f32>,
    @location(2) @interpolate(flat) axes:vec3<f32>,
    @location(3) @interpolate(flat) state:vec2<f32>,
};
fn corner(i:u32) -> vec2<f32> {
    return array<vec2<f32>,6>(vec2<f32>(-1,-1),vec2<f32>(1,-1),vec2<f32>(-1,1),
        vec2<f32>(-1,1),vec2<f32>(1,-1),vec2<f32>(1,1))[i];
}

@vertex
fn vs_sprite(@builtin(vertex_index) vertex:u32,@builtin(instance_index) id:u32) -> Film {
    var o:Film;
    o.pos=vec4<f32>(0,0,-1,1);
    let b=f.g[32u+id];
    let pair=f.g[96u+id/2u];
    let state=select(pair.xy,pair.zw,id%2u==1u);
    if b.w<0.001 || state.y>=1.0 {return o;}
    let t=f.g[0].x;
    let wob=f.g[0].w*(0.6+0.8*state.x)*sin(t*7.0+state.x*40.0);
    // Keep the film's volume as it stretches along the rising current.
    let stretch=1.0+f.g[1].z;
    let shape=vec3<f32>((1.0+wob)/stretch,(1.0-0.8*wob)*stretch,1.0+0.6*wob);
    let axes=shape*b.w*(1.0+0.25*state.y);
    let eye=normalize(f.cam.xyz-b.xyz);
    let right=normalize(cross(vec3<f32>(0,1,0),eye));
    let q=corner(vertex);
    // The tangent cone's section at its nearest plane fits this quad.
    let radius=max(max(axes.x,axes.y),axes.z);
    let wp=b.xyz+radius*(eye+right*q.x+cross(eye,right)*q.y);
    o.pos=f.vp*vec4<f32>(wp,1);
    o.ray=wp-f.cam.xyz;
    o.bubble=b;
    o.axes=axes;
    o.state=state;
    return o;
}

fn env(r:vec3<f32>) -> vec3<f32> {
    let uv=vec2<f32>(atan2(r.x,r.z+1e-6)/TAU+0.5+f.g[0].x*0.004,clamp(acos(clamp(r.y,-1.0,1.0))*2.0/TAU,0.01,0.99));
    let c=mix(textureSampleLevel(studio,samp,uv,3.5).rgb,textureSampleLevel(neon,samp,uv,3.5).rgb,0.4);
    let l=dot(c,vec3<f32>(0.299,0.587,0.114));
    return c*(0.3+2.2*l*l);
}

fn shade(p:vec3<f32>,n:vec3<f32>,rd:vec3<f32>,seed:f32) -> vec3<f32> {
    let t=f.g[0].x;
    let ct=saturate(abs(dot(rd,n)));
    let fres=0.04+0.96*pow(1.0-ct,5.0);
    // The film drains toward the base. Interference at three wavelengths
    // uses the refracted angle inside the soap.
    let swirl=sin(p.x*5.0+t*0.7+seed*6.0)*cos(p.z*4.0-t*0.5+seed*3.0)
        +0.5*sin(p.y*9.0+atan2(p.z,p.x+1e-6)*2.0+t*1.1);
    let d=240.0+210.0*(1.0-p.y)+230.0*swirl;
    let ci=sqrt(1.0-(1.0-ct*ct)/(1.33*1.33));
    let s=sin(vec3<f32>(TAU*1.33*d*ci)/vec3<f32>(650,532,450));
    let tint=mix(vec3<f32>(fres),3.0*s*s*(0.18+0.82*fres),f.g[0].y);
    let h=normalize(normalize(vec3<f32>(-0.5,0.8,-0.4))-rd);
    return (env(reflect(rd,n))+0.06)*max(tint,vec3<f32>(0))+pow(saturate(dot(n,h)),300.0)*6.0;
}

@fragment
fn fs_sprite(i:Film) -> @location(0) vec4<f32> {
    let rd=normalize(i.ray);
    let oc=f.cam.xyz-i.bubble.xyz;
    let o=oc/i.axes;
    let v=rd/i.axes;
    let a=dot(v,v);
    let b=dot(o,v);
    let disc=b*b-a*(dot(o,o)-1.0);
    if disc<=0.0 {discard;}
    let near_p=oc+rd*((-b-sqrt(disc))/a);
    let far_p=oc+rd*((-b+sqrt(disc))/a);
    let pop=i.state.y;
    if pop>0.0 && dot(near_p.xy,vec2<f32>(-0.6,-0.8))<(pop*2.4-1.2)*i.bubble.w {discard;}
    let sq=i.axes*i.axes;
    let c=shade(near_p/i.bubble.w,normalize(near_p/sq),rd,i.state.x)
        +0.75*shade(far_p/i.bubble.w,-normalize(far_p/sq),rd,i.state.x);
    return vec4<f32>(c*f.g[0].z*(1.0-pop)*ACES_MATCH,0);
}
