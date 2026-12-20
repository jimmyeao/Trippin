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


@group(1) @binding(0) var samp:sampler;
@group(1) @binding(1) var volume:texture_3d<f32>;

fn ramp(temp:f32) -> vec3<f32> {
    let t=saturate(temp);
    let red=vec3<f32>(1,0.18,0.02)*smoothstep(0.0,0.35,t);
    let orange=mix(red,vec3<f32>(1,0.55,0.1),smoothstep(0.3,0.65,t));
    return mix(orange,vec3<f32>(1,0.92,0.6),smoothstep(0.6,1.0,t))*(0.3+2.8*t*t);
}

// Intersect the ray with each column before fetching noise. March
// only the part between its nozzle and tip, including on the wet floor.
fn march(ro:vec3<f32>,rd:vec3<f32>,jitter:f32,mirror:bool) -> vec3<f32> {
    let inv=1.0/max(dot(rd.xz,rd.xz),0.001);
    let slope=select(-1.0,1.0,rd.y>=0.0)/max(abs(rd.y),1e-5);
    let floor_t=-ro.y*slope;
    var col=vec3<f32>(0);
    for(var j=0;j<i32(f.g[0].w);j++){
        let jet=f.g[4+j];
        let d=jet.xy-ro.xz;
        let centre=dot(d,rd.xz)*inv;
        let miss=d-rd.xz*centre;
        let radius=jet.w*1.95;
        let chord=radius*radius-dot(miss,miss);
        if chord<=0.0 {continue;}
        let span=sqrt(chord*inv);
        let tip=(1.35*jet.z-ro.y)*slope;
        let a=max(max(centre-span,0.0),min(floor_t,tip));
        let b=min(centre+span,max(floor_t,tip));
        if b<=a {continue;}
        let steps=clamp(ceil((b-a)*select(2.3,1.1,mirror)),4.0,select(22.0,10.0,mirror));
        let dt=(b-a)/steps;
        var trans=1.0;
        var lum=vec3<f32>(0);
        for(var k=0;k<i32(steps);k++){
            let p=ro+rd*(a+dt*(f32(k)+jitter));
            let y=p.y/max(jet.z,0.01);
            let delta=p.xz-jet.xy;
            let width=jet.w*(0.45+0.8*y);
            let reach=1.46*width+0.9*y;
            if dot(delta,delta)>reach*reach {continue;}
            // The B channel is already a three-octave, tileable Perlin field.
            let uv=(p-vec3<f32>(0,f.g[0].x*7.0,0))*0.1375*f.g[0].y;
            let tex=textureSampleLevel(volume,samp,uv,0.0);
            let n=clamp((tex.b-0.5)*1.65+(tex.a-0.5)*0.22,-0.5,0.5);
            let core=1.0-length(delta+vec2<f32>(n*1.8*y,0))/width;
            let temp=saturate(core*1.3+n*1.2)*(1.0-smoothstep(0.8,1.3,y+n*0.5))*smoothstep(0.0,0.05,y);
            lum+=ramp(temp)*temp*trans*dt*1.5;
            trans*=exp(-temp*dt*0.35);
        }
        // Overlapping fringes share the same turbulent field.
        col=max(col,lum);
    }
    return col;
}

@fragment
fn fs_sky(i:Full) -> @location(0) vec4<f32> {
    let ro=f.cam.xyz;
    let rd=normalize(i.ray);
    let jitter=fract(52.982*fract(dot(i.pos.xy,vec2<f32>(0.06711,0.005837))));
    var col=march(ro,rd,jitter,false);
    if rd.y< -0.001 {
        let t=-ro.y/rd.y;
        let p=ro+rd*t;
        if p.z<23.0 {
            let n=normalize(vec3<f32>(sin(p.x*3.1)*0.02,1,sin(p.z*2.3)*0.02));
            let rr=reflect(rd,n);
            if rr.y>0.0 {col+=march(p,rr,jitter,true)*0.4*exp(-t*0.01);}
        }
    }
    // A pool of low haze tracks each pair of jets without a horizon line.
    let plane=ro+rd*((14.0-ro.z)/max(rd.z,0.01));
    for(var k=0;k<4;k++){
        let d=plane.xy-f.g[20+k].xy;
        col+=f.g[24+k].rgb*0.07*exp(-dot(d,d)*0.03);
    }
    return vec4<f32>(col*f.g[0].z*ACES_MATCH,1);
}
