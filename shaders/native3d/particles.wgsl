const ACES_MATCH: f32 = 0.6;
const TAU: f32 = 6.283185307;
struct Frame {
    vp: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;


struct Particle {
    pos: vec4<f32>, // remaining life
    vel: vec4<f32>, // initial life
    col: vec4<f32>, // radius
    data: vec4<f32>, // drag, gravity, seed, delay
};
struct Burst {
    origin: vec4<f32>, motion: vec4<f32>, colour: vec4<f32>,
    inherit_v: vec4<f32>, axis: vec4<f32>, trail: vec4<f32>,
};
struct Control {
    batch: vec4<f32>, // write head, emission count, burst count, live window length
    gravity: vec4<f32>, style: vec4<f32>, water: vec4<f32>,
    bursts: array<Burst,64>,
};
@group(1) @binding(0) var<storage,read_write> pool: array<Particle>;
@group(1) @binding(1) var<uniform> ctl: Control;
@group(1) @binding(2) var<storage,read> stars: array<Particle>;
fn corner(i:u32) -> vec2<f32> {
    return array<vec2<f32>,6>(vec2<f32>(-1,-1),vec2<f32>(1,-1),vec2<f32>(-1,1),
        vec2<f32>(-1,1),vec2<f32>(1,-1),vec2<f32>(1,1))[i];
}
fn hash(x:u32) -> u32 {
    var h=(x^(x>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    return h^(h>>16u);
}
fn rnd(i:u32,salt:u32) -> f32 {
    return f32(hash(i*9781u+salt*6271u+u32(ctl.batch.x)*19997u)&0xffffffu)/16777216.0;
}
fn sphere(z:f32,a:f32) -> vec3<f32> {
    let s=sqrt(saturate(1.0-z*z));
    return vec3<f32>(s*cos(a),z,s*sin(a));
}
@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x>=u32(ctl.batch.y) {return;}
    var index=0u;
    for(var j=1u;j<u32(ctl.batch.z);j++){
        if f32(id.x)<ctl.bursts[j].origin.w {break;}
        index=j;
    }
    let b=ctl.bursts[index];
    let local=id.x-u32(b.origin.w);
    let copies=u32(b.trail.x)+1u;
    let star=local/copies;
    let ghost=local%copies;
    let k=u32(b.origin.w)+star;
    let u=rnd(k,1u);
    let a=rnd(k,2u)*TAU;
    var dir=sphere(u*2.0-1.0,a);
    var pos=b.origin.xyz;
    let axis=b.axis.xyz;
    switch u32(b.motion.y) {
        case 1u: {
            let ax=normalize(axis);
            let t=normalize(cross(ax,select(vec3<f32>(0,1,0),vec3<f32>(1,0,0),abs(ax.y)>0.9)));
            dir=normalize(t*cos(a)+cross(ax,t)*sin(a)+ax*(u-0.5)*0.12);
        }
        case 2u: { dir=normalize(-normalize(axis)+dir*b.trail.z); }
        case 3u: {
            var end=ctl.batch.y;
            if index+1u<u32(ctl.batch.z) {end=ctl.bursts[index+1u].origin.w;}
            let z=f32(star)+0.5;
            dir=sphere(1.0-2.0*z*f32(copies)/(end-b.origin.w),z*2.39996323);
        }
        case 4u: { pos+=(vec3<f32>(rnd(k,7u),rnd(k,8u),rnd(k,9u))*2.0-1.0)*axis; }
        default: {}
    }
    // All ghosts use the parent's randoms. Delay is the only change
    // to their trajectory, so even the curved trails stay continuous.
    let g=f32(ghost)/max(b.trail.x,1.0);
    let life=b.motion.w*(0.75+0.5*rnd(k,4u));
    let vel=b.inherit_v.xyz+dir*b.motion.x*(1.0-b.axis.w*rnd(k,3u));
    let fall=select(0.7*(1.0-g*g),1.0,ghost==0u);
    let size=b.motion.z*(0.7+0.6*rnd(k,5u))*select(0.5-0.25*g,1.0,ghost==0u);
    pool[(u32(ctl.batch.x)+id.x)%arrayLength(&pool)]=Particle(
        vec4<f32>(pos,life),vec4<f32>(vel,life),vec4<f32>(b.colour.rgb*fall,size),
        vec4<f32>(b.colour.w,b.inherit_v.w,rnd(k,6u),b.trail.w+g*b.trail.y));
}
@compute @workgroup_size(128)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x>=u32(ctl.batch.w) {return;}
    let capacity=arrayLength(&pool);
    let slot=(u32(ctl.batch.x+ctl.batch.y)+capacity-u32(ctl.batch.w)+id.x)%capacity;
    var p=pool[slot];
    if p.pos.w<=0.0 {return;}
    let dt=ctl.gravity.w;
    let step_dt=max(0.0,dt-p.data.w);
    p.data.w=max(0.0,p.data.w-dt);
    var v=(p.vel.xyz+ctl.gravity.xyz*p.data.y*step_dt)*exp(-p.data.x*step_dt);
    var x=p.pos.xyz+v*step_dt;
    if x.y<ctl.water.z && v.y<0.0 {
        x.y=ctl.water.z;
        v*=vec3<f32>(0.75,-ctl.water.w*(0.6+0.8*fract(p.data.z*7.13+p.pos.w)),0.75);
    }
    p.pos=vec4<f32>(x,p.pos.w-step_dt);
    p.vel=vec4<f32>(v,p.vel.w);
    pool[slot]=p;
}

struct V {
    @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>,
    @location(1) colour: vec3<f32>, @location(2) factors: vec2<f32>,
};
@vertex
fn vs_spark(@builtin(vertex_index) vertex:u32,@builtin(instance_index) id:u32) -> V {
    let p=stars[id];
    var o:V;
    o.pos=vec4<f32>(0,0,-1,1);
    if p.pos.w<=0.0 || p.data.w>0.0 {return o;}
    let q=corner(vertex%6u);
    o.q=q;
    let mirror=vertex>=6u;
    var x=p.pos.xyz;
    var v=p.vel.xyz;
    let age=saturate(1.0-p.pos.w/p.vel.w);
    let seed=p.data.z;
    if mirror {
        if x.y<=ctl.water.x {return o;}
        x.y=2.0*ctl.water.x-x.y;
        v.y=-v.y;
        x.x+=sin(x.y*0.9+f.cam.w*2.3+seed*6.0)*(ctl.water.x-x.y)*0.035*ctl.water.y;
    }
    let m=transpose(f.vp);
    let depth=dot(m[3].xyz,x-f.cam.xyz);
    if depth<=2.5 {return o;}
    let right=normalize(m[0].xyz);
    var gain=ctl.style.x*smoothstep(2.5,5.0,depth);
    // Lake photograph only. Let both streaks die behind the same
    // mountain silhouette, even as the camera slides sideways.
    if f.g[28].x>0.5 {
        let u=clamp((x.x-f.cam.x)/depth+1.0,0.0,2.0)*5.5;
        let j=min(i32(u),10);
        let a=f.g[29+j/4][j%4];
        let b=f.g[29+(j+1)/4][(j+1)%4];
        let ridge=mix(a,b,u-f32(j));
        gain*=smoothstep(ridge,ridge+0.035,(p.pos.y-ctl.water.x)/depth);
    }
    if ctl.style.w>0.5 {
        let size=p.col.w*(0.5+1.6*sqrt(age));
        let a=seed*TAU+age*(seed-0.5)*2.0;
        let r=vec2<f32>(q.x*cos(a)-q.y*sin(a),q.x*sin(a)+q.y*cos(a));
        o.pos=f.vp*vec4<f32>(x+(right*r.x+normalize(m[1].xyz)*r.y)*size,1.0);
        var light=vec3<f32>(0.02,0.018,0.022);
        // The fire show reserves g[20..28] for four pairs of lamps.
        for(var i=0;i<4;i++){
            let lamp=f.g[20+i];
            let d=(x-lamp.xyz)/max(lamp.w,1.0);
            light+=f.g[24+i].rgb/(1.0+4.0*dot(d,d));
        }
        o.colour=light*gain*saturate(age*12.0)*(1.0-age)*(1.0-age);
        o.factors=vec2<f32>(0.0,seed);
        return o;
    }
    let eye=normalize(f.cam.xyz-x);
    let along=v-eye*dot(v,eye);
    let speed=length(along);
    let dir=select(right,along/max(speed,1e-5),speed>1e-4);
    let size=p.col.w*(1.0-0.45*age);
    let len=size+speed*ctl.style.y;
    let world=x+dir*(q.y*len-(len-size))+normalize(cross(dir,eye))*q.x*size;
    o.pos=f.vp*vec4<f32>(world,1.0);
    let fade=saturate((1.0-age)/0.35);
    let time=floor(f.cam.w*(14.0+10.0*seed)+seed*40.0);
    let twinkle=step(0.45,fract(sin(time*12.9898+seed*78.233)*43758.5453))*1.8;
    let hot=saturate(1.0-age*6.0);
    o.colour=mix(p.col.rgb,vec3<f32>(1.4,1.3,1.15),hot*0.7)*fade*gain*size/len
        *mix(1.0,twinkle,ctl.style.z*saturate((age-0.55)*4.0))*select(1.0,0.35,mirror);
    o.factors=vec2<f32>(hot,seed);
    return o;
}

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


@fragment
fn fs_spark(i:V) -> @location(0) vec4<f32> {
    let r=saturate(1.0-dot(i.q,i.q));
    var weight=r*r+0.6*pow(r,8.0)*i.factors.x;
    if ctl.style.w>0.5 {
        let x=i.q*2.2+i.factors.y*17.0;
        let n=noise(x)*0.5+noise(x*2.1+3.1)*0.3+noise(x*4.3-1.7)*0.2;
        weight=saturate(r*(1.9*n-0.55))*r;
    }
    return vec4<f32>(i.colour*weight*ACES_MATCH,0.0);
}
