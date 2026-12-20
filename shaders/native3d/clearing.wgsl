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


@group(1) @binding(0) var samp: sampler;
@group(1) @binding(2) var backdrop: texture_2d<f32>;

// The three photographs sit at z=75. Preserve parallax on the camera
// drift, but widen the card on ultrawide displays to avoid a hard edge.
@fragment
fn fs_sky(i:Full) -> @location(0) vec4<f32> {
    let lake=f.g[0].x>1.5;
    let width=select(200.0,154.0,lake);
    let bottom=select(select(-40.0,-38.0,f.g[0].x>0.5),-37.1,lake);
    let p=f.cam.xy+i.ray.xy*((75.0-f.cam.z)/max(0.01,i.ray.z));
    let fit=min(1.0,width/(155.0/length(transpose(f.vp)[0].xyz)+4.0));
    let uv=vec2<f32>(0.5+p.x*fit/width,1.0-(p.y-bottom)/(width*768.0/1344.0));
    let tex=textureSample(backdrop,samp,clamp(uv,vec2<f32>(0.002),vec2<f32>(0.998))).rgb;
    let l=dot(tex,vec3<f32>(0.299,0.587,0.114));
    let settings=f.g[27];
    let c=tex*(0.55+settings.y*3.2*smoothstep(0.45,0.95,l)*l);
    let edge=smoothstep(0.0,select(0.1,0.05,lake),min(uv.x,1.0-uv.x));
    let air=mix(c,vec3<f32>(0.013,0.006,0.012),settings.z);
    return vec4<f32>(air*edge*settings.x*(1.0-0.15*settings.w)*ACES_MATCH,1.0);
}
fn corner(i:u32) -> vec2<f32> {
    return array<vec2<f32>,6>(vec2<f32>(-1,-1),vec2<f32>(1,-1),vec2<f32>(-1,1),
        vec2<f32>(-1,1),vec2<f32>(1,-1),vec2<f32>(1,1))[i];
}
fn hash(x:u32) -> u32 {
    var h=(x^(x>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    return h^(h>>16u);
}
fn rnd(i:u32,s:u32) -> f32 {
    return f32(hash(i*9781u+s*6271u)&0xffffffu)/16777216.0;
}
struct Disc {
    @builtin(position) pos:vec4<f32>, @location(0) q:vec2<f32>, @location(1) colour:vec3<f32>,
};
@vertex
fn vs_sprite(@builtin(vertex_index) vertex:u32,@builtin(instance_index) id:u32) -> Disc {
    let q=corner(vertex);
    let t=f.g[0].y;
    let params=f.g[1];
    let u=rnd(id,1u);
    let v=rnd(id,2u);
    let w=rnd(id,3u);
    let a=rnd(id,4u);
    let b=rnd(id,5u);
    let c=rnd(id,6u);
    var p:vec3<f32>;
    var col:vec3<f32>;
    var size:f32;
    var coverage=1.0;
    if f.g[0].x<0.5 {
        let z=3.0+55.0*w*w;
        let home=vec3<f32>((u-0.5)*(6.0+z*1.3),0.4+8.0*v*v+params.y*(0.5+v),z);
        let phase=t*(0.35+0.3*a);
        let wander=vec3<f32>(sin(phase+b*40.0)+0.5*sin(phase*2.3+c*17.0),
            0.5*sin(phase*1.7+a*23.0),sin(phase*0.8+c*31.0))*(0.6+0.9*b);
        let scatter=(vec3<f32>(u,v,a)-0.5)*vec3<f32>(5,2.5,5);
        let swarm=f.g[20u+id%3u].xyz+scatter+wander*0.5;
        p=mix(home+wander,swarm,params.x*(0.4+0.6*c));
        let blink=pow(saturate(sin(t*(1.2+1.6*a)+b*60.0)),24.0);
        var push=vec3<f32>(0);
        for(var j=23;j<27;j++){
            let front=f.g[j];
            if front.w>0.0 && front.w<7.0 {
                let delta=p-front.xyz;
                let d=(length(delta)-front.w*9.0)/2.2;
                let weight=exp(-d*d-front.w*0.35)*smoothstep(0.0,0.14,front.w);
                push+=delta/max(length(delta),1.0)*weight;
            }
        }
        p+=push*0.42*params.w;
        // The same random vector that placed the fly points out of its swarm.
        // Apply the radius pulse even to distant discs at the pixel-size floor.
        p+=scatter/max(length(scatter),0.001)*f.g[28].x;
        coverage=f.g[28].y;
        let natural=mix(vec3<f32>(0.5,1,0.08),vec3<f32>(1,0.62,0.08),c*0.7);
        let tint=pal(c*0.6+t*0.01);
        col=mix(natural,tint*tint*1.4,params.z)*(0.035+0.45*blink)*16.0;
        size=0.045*f.g[0].z*(0.7+0.6*b);
    } else if id<u32(params.x) {
        let z=1.5+60.0*pow(w,1.4);
        let span=8.0+1.5*z;
        let y=19.0-fract(v+f.g[22].z*(0.7+0.7*a)/20.0)*20.0;
        let drift=params.y*(0.6+0.8*b)+sin(t*0.9+c*30.0)*0.35;
        p=vec3<f32>((fract(u+drift/span)-0.5)*span,y,z);
        for(var j=20;j<22;j++){
            let gust=f.g[j];
            let d=p-gust.xyz;
            let angle=2.2*gust.w*exp(-dot(d,d)/30.0);
            p=gust.xyz+vec3<f32>(d.x*cos(angle)-d.y*sin(angle),d.x*sin(angle)+d.y*cos(angle),d.z);
        }
        // Fade both ends of the fall so the wrap is invisible at depth.
        col=mix(vec3<f32>(0.75,0.85,1.05),vec3<f32>(1.1,0.85,0.6),saturate((4.0-p.y)/6.0))
            *(0.7+0.5*b);
        coverage=smoothstep(0.0,1.4,min(y+1.0,19.0-y));
        // Give each flake a permanent rank and ease its radius through the
        // density threshold. Changing the draw count would reindex the bulbs.
        coverage*=smoothstep(0.0,0.16,f.g[22].w-rnd(id,7u));
        size=0.022*f.g[0].z*(0.6+0.8*c);
    } else {
        let k=id-u32(params.x);
        let strand=f32(k/44u);
        let lamp=f32(k%44u);
        let s=(lamp+0.5)/44.0;
        let z=3.2+strand*1.7;
        let sag=sin(s*3.14159);
        let sway=f.g[22].y*sag*(1.0-0.15*strand);
        let y=4.0+strand*0.75-(0.95-strand*0.2)*sag+0.06*sin(t*0.8+strand*2.0+s*6.0);
        p=vec3<f32>((s-0.5)*2.0*(3.5+z*0.9)+sway,y+0.5*sway*sway,z);
        let hue=pal(params.w+strand*0.21+f32(k%4u)*0.25);
        let d=(fract(s-f.g[22].x-strand*0.17+0.5)-0.5)/0.06;
        col=hue*hue*14.4*params.z*(0.9+0.15*sin(t*3.0+lamp*1.7)+exp(-d*d));
        size=0.06;
    }
    let m=transpose(f.vp);
    let depth=dot(m[3].xyz,p-f.cam.xyz);
    let emphasis=1.0+0.24*f.g[27].w*(1.0-2.0*smoothstep(8.0,22.0,depth));
    size=max(size,depth*select(0.0018,0.0012,f.g[0].x>0.5))*smoothstep(2.5,4.0,depth)*coverage;
    let offset=normalize(m[0].xyz)*q.x+normalize(m[1].xyz)*q.y;
    return Disc(f.vp*vec4<f32>(p+offset*size,1),q,col*f.g[0].w*emphasis);
}
@fragment
fn fs_sprite(i:Disc) -> @location(0) vec4<f32> {
    let r=dot(i.q,i.q);
    if r>1.0 {discard;}
    return vec4<f32>(i.colour*(1.0-0.45*r)*ACES_MATCH,1);
}
