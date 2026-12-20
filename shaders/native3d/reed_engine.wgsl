// A strip of brass bends without stretching its engraved divisions.
const ACES_MATCH = 0.6;
struct Frame {
    view_proj: mat4x4f,
    cam: vec4f,
    g: array<vec4f,128>,
}
struct Draw {
    m: array<vec4f,3>,
    nm: array<vec4f,3>,
    p: vec4f,
    e: vec4f,
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<uniform> draw: Draw;
struct V {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) xy: vec2f,
}

@vertex
fn vs_main(@location(0) p: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f) -> V {
    var q = p;
    var n = normal;
    if draw.p.x == 0.0 {
        let theta = uv.y * draw.p.z;
        let r = draw.p.y / draw.p.z;
        let bend = mat2x2f(cos(theta), -sin(theta), sin(theta), cos(theta));
        q = vec3f(p.x, (r + p.z)*sin(theta), r*(cos(theta)-1.0) + p.z*cos(theta));
        n = vec3f(normal.x, bend*normal.yz);
    }
    let v = vec4f(q,1.0);
    let wp = vec3f(dot(draw.m[0],v),dot(draw.m[1],v),dot(draw.m[2],v));
    let wn = vec3f(dot(draw.nm[0].xyz,n),dot(draw.nm[1].xyz,n),dot(draw.nm[2].xyz,n));
    return V(f.view_proj*vec4f(wp,1.0),wp,normalize(wn),p.xy);
}

fn reed_strip(d: f32) -> f32 { return exp(-d*d); }

@fragment
fn fs_main(i: V) -> @location(0) vec4f {
    let p = i.wp;
    let n = normalize(i.n);
    let view = normalize(f.cam.xyz-p);
    let ray = reflect(-view,n);
    let pick = f.g[0].x;
    let light = f.g[1].rgb;
    let brass = vec3f(1.0,0.54,0.18);
    let cold = vec3f(0.29,0.48,0.93);
    let rim = pow(1.0-clamp(dot(n,view),0.0,1.0),3.0);
    let key = reed_strip((ray.y+0.57-0.022*p.x)*10.0);
    let glint = reed_strip((ray.y-0.38)*14.0);
    var col = vec3f(0.0);
    if draw.p.x == 0.0 {
        let x = abs(i.xy.x);
        let y = i.xy.y;
        let dye = draw.e.rgb;
        let tip = smoothstep(0.955,0.972,y);
        let grain = 0.96 + 0.04*sin(319.0*i.xy.x+sin(17.0*p.x));
        // Keep the reflected softbox narrow. A broad highlight made
        // adjacent tines read as one pale fluorescent panel.
        col = brass*grain*(0.16+0.91*key+glint+0.29*abs(n.x))
            + cold*(0.055+0.79*rim+0.44*reed_strip((ray.x+0.7)*10.0));
        // The enamel tips carry the moving reflection of the pick.
        // A recessed light pipe fills from the anchor to the reading.
        let groove = 1.0-smoothstep(0.036,0.062,x);
        let level = 0.10 + 0.76*draw.p.w;
        let ink = 1.0-smoothstep(level-0.012,level+0.012,y);
        let ticks = smoothstep(0.80,0.99,cos(y*100.53))*reed_strip((x-0.106)*32.0);
        col *= 1.0-0.74*ticks;
        col = mix(col, dye*(0.07+ink*2.6)+0.045*cold,groove*(1.0-tip));
        col += (dye+0.16*brass)*(tip*2.2 + 0.12*ink + 0.93*draw.e.a);
        col *= smoothstep(0.0,0.14,y);
    } else if draw.p.x == 1.0 {
        col = vec3f(0.023,0.031,0.058) + cold*(0.17*glint+0.21*rim)
            + brass*(0.35*key+0.22*max(n.y,0.0));
        col += light*0.24*reed_strip((p.y-0.49)*4.5);
    } else if draw.p.x == 2.0 {
        // Project the strip into the floor. Roughness spreads its
        // reflection down the screen and breaks it into short streaks.
        let hit = p + ray*(0.49/max(ray.y,0.015));
        let extent = 1.0-smoothstep(8.6,9.55,abs(hit.x));
        let streak = 0.80+0.13*sin(hit.x*11.22)+0.07*sin(160.0*p.z+2.0*sin(14.0*p.x));
        col = light*extent*streak*(0.69*reed_strip(2.6*(hit.z+1.05))
            + (0.17+0.42*reed_strip((hit.x-pick)*1.8))*reed_strip((hit.z+1.05)*0.52));
    } else if draw.p.x == 3.0 {
        col = (cold*0.116+light*0.046)*reed_strip(p.x*0.085)*reed_strip((p.y-6.0)*0.25)
            * smoothstep(0.0,4.0,p.y);
    } else {
        col = light*3.2 + 5.0*brass*reed_strip((p.x-pick)*2.1);
    }
    return vec4f(ACES_MATCH*col,1.0);
}
