// RobotKit, Screen, Orb and the instanced club audience.
const ACES_MATCH: f32 = 0.6;
struct Frame {
    view_proj: mat4x4<f32>,
    cam: vec4<f32>,
    g: array<vec4<f32>, 128>,
};
@group(0) @binding(0) var<uniform> f: Frame;

fn pal(t: f32) -> vec3<f32> {
    let x = fract(t) * 7.0;
    let k = min(i32(x), 6);
    return mix(f.g[4 + k].rgb, f.g[5 + k].rgb, x - f32(k));
}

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
    @location(5) attr: vec4<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, d: Instance) -> V {
    var local = pos;
    var attr = vec4<f32>(0);
    if d.p.x == 16.0 {
        local.x += d.p.z * pos.y * pos.y;
    } else if d.p.x == 17.0 {
        let q = n*d.e.y + vec3<f32>(0.3,0.17,-0.23)*f.g[0].z*0.3;
        let disp = noise3(q*2.0)*0.65 + noise3(q*4.6+4.1)*0.35 - 0.5;
        local = n*3.6*max(0.2, 1.0+d.e.x*disp*0.5);
        attr.w = disp;
    }
    let a = vec4<f32>(local, 1.0);
    let wp = vec3<f32>(dot(d.x, a), dot(d.y, a), dot(d.z, a));
    let normal = vec3<f32>(dot(d.nx.xyz, n), dot(d.ny.xyz, n), dot(d.nz.xyz, n));
    return V(f.view_proj * vec4<f32>(wp, 1.0), wp, normal, uv, d.p, d.e, attr);
}

fn hash2(p: vec2<f32>) -> f32 {
    let v = bitcast<vec2<u32>>(vec2<i32>(p)) * vec2<u32>(1597334673u, 3812015801u);
    var n = (v.x ^ v.y) * 1597334673u;
    n = (n ^ (n >> 16u)) * 2246822519u;
    return f32((n ^ (n >> 13u)) & 0xffffffu) / 16777216.0;
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), t.x),
               mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + 1.0), t.x), t.y);
}

fn noise3(p: vec3<f32>) -> f32 {
    let q = p.xy + floor(p.z)*vec2<f32>(37,17);
    return mix(noise2(q), noise2(q+vec2<f32>(37,17)), smoothstep(0.0,1.0,fract(p.z)));
}
fn colour(h: f32) -> vec3<f32> {
    let c = pal(h);
    return c*c;
}
fn bin(k:i32) -> f32 { return f.g[12+k/4][k%4]; }
fn spectrum(u:f32) -> f32 {
    let x = saturate(u)*31.0;
    let k = min(30,i32(x));
    return mix(bin(k),bin(k+1),x-f32(k));
}

// The band has its own cyclorama. Leave a quiet field at head height,
// with the spectrum climbing above the act and down the outside wings.
fn band_screen(i:V) -> vec3f {
    let x = abs(i.wp.x);
    let h = i.p.y;
    let t = f.g[0].z;
    let kick = f.g[1].z;
    let cool = vec3f(0.17,0.32,0.95);
    if i.p.x == 15.0 {
        let q = i.wp.xz-vec2f(0.0,8.0);
        let d = length(q*vec2f(0.78,1.0));
        let pool = exp(-0.018*d*d);
        let ripple = pow(0.5+0.5*cos(d*1.3-t*0.47-1.7*kick),4.0);
        return mix(cool,colour(h+0.12),0.55)*pool*(0.046+0.09*ripple)*i.p.z;
    }
    let y = i.wp.y;
    let grid = i.uv*i.e.xy;
    let lvl = spectrum(abs((floor(grid.x)+0.5)*2.0/i.e.x-1.0));
    let top = 8.0+7.4*lvl+2.2*kick;
    let crests = exp(-1.3*abs(y-top));
    let lit = 1.0-smoothstep(top-0.35,top+0.35,y);
    let wing = max(smoothstep(14.0,22.0,x),smoothstep(8.5,13.5,y));
    let px = 1.0-smoothstep(0.26,0.43,length(fract(grid)-0.5));
    let leds = colour(h+0.22*lvl+0.012*x)*px*(0.22*lit+0.55*crests)*wing;
    let glow = (y-6.0)*0.15;
    let sweep = 0.6+0.4*cos(i.wp.x*0.36+sin(t*0.085)*2.0);
    return (cool*exp(-glow*glow)*(0.035+0.065*sweep)+leds)*i.p.z;
}

// Evaluate the pattern at the centre of a cell, even at grazing angles.
fn screen(i:V) -> vec3<f32> {
    if f.g[1].w > 0.5 { return band_screen(i); }
    let grid = i.uv*i.e.xy;
    let c = (floor(grid)+0.5)/i.e.xy;
    let mask = 1.0-smoothstep(0.30,0.46,length(fract(grid)-0.5));
    let h = i.p.y;
    let t = f.g[0].z;
    var col:vec3<f32>;
    if i.p.x == 14.0 {
        let lvl = spectrum(abs(c.x*2.0-1.0));
        let height = 0.12+0.85*lvl;
        let bar = step(c.y,height);
        let crest = 1.0-smoothstep(0.0,0.05,abs(c.y-height));
        let plasma = 0.5+0.5*sin(c.x*9.0+t*0.05+sin(c.y*7.0-t*0.04)*2.0);
        let sweep = pow(0.5+0.5*sin((c.x+c.y*0.4)*6.0-t*0.2),6.0);
        col = colour(h+c.y*0.3+lvl*0.2)*(bar*(0.25+0.9*lvl)+crest*1.4)
            + colour(h+0.5+c.x*0.2)*(plasma*0.05+sweep*0.08)*(0.5+f.g[2].w);
    } else {
        let p = 2.0*c-1.0;
        let r = length(p);
        let bass = f.g[2].x;
        let ring = 0.5+0.5*sin(r*14.0-t*0.35-bass*1.4);
        let edge = smoothstep(0.45,1.0,r)*spectrum(abs(atan2(p.y,p.x))/3.141593);
        col = colour(h+r*0.4)*(pow(ring,4.0)*(0.12+0.5*bass)*(1.0-r*0.6)+edge*1.1)
            + colour(h+0.5)*(1.0-smoothstep(0.0,0.1,r))*(0.3+1.4*bass);
    }
    let border = min(i.uv,1.0-i.uv);
    return col*i.p.z*mask*(1.0+0.8*f.g[0].w)*smoothstep(0.0,0.03,min(border.x,border.y));
}

fn club_light(h: f32) -> vec3f {
    let c = pal(h);
    // Even the dark end of a palette needs a visible source.
    return mix(c/max(0.01,max(c.r,max(c.g,c.b))), vec3f(1.0,0.52,0.23), 0.38);
}

// Integrate the low bank up to the visible surface. The last card
// catches rays that go between heads all the way to the stage.
fn club_air(p: vec3f) -> vec3f {
    let path = max(0.0,min(p.z,26.0)-2.0);
    let fog = 1.0-exp(-0.058*path);
    let wash = 0.80+0.20*sin(0.38*p.x+0.54*p.y+0.09*f.g[0].z);
    return club_light(f.g[0].x+0.18+0.005*p.x)*fog*wash*0.19;
}

fn audience(i:V,n:vec3<f32>,v:vec3<f32>)->vec3<f32>{
    // The wall spans the whole stage. A point light exactly opposite
    // the eye would reject most of the visible grazing normals.
    let wall = normalize(vec3f(-0.45*i.wp.x, 16.0-i.wp.y, 42.0-i.wp.z));
    let grazing = abs(dot(n,v));
    let rim = 1.0-smoothstep(0.17,0.51,grazing);
    let wall_wrap = 0.34+0.66*smoothstep(-0.48,0.32,dot(n,wall));
    let lamp = club_light(f.g[0].x+0.14*i.p.y+0.004*i.wp.x);
    // The same grazing light catches the complete meshes and the moving
    // shells. Let the floor reveal the bevels without front-lighting them.
    let metal = i.e.x;
    let finish = mix(lamp,vec3f(0.85,0.91,1.0),0.16+0.22*metal);
    let bounce = (0.024+0.083*saturate(0.25-n.y))*(1.0-smoothstep(1.8,5.5,i.wp.y));
    let r = reflect(-v,n);
    let strip = smoothstep(0.74,0.98,abs(r.x))*(1.0-smoothstep(0.12,0.65,abs(r.y)));
    let sheen = 0.055*saturate(n.y+0.18)*(1.0-0.65*metal)+strip*(0.055+0.19*metal);
    let strength = mix(0.51,1.08,i.p.w);
    return vec3f(0.003)+club_air(i.wp)+finish*(bounce+sheen+strength*rim*wall_wrap);
}

fn armour(i:V,n:vec3<f32>,v:vec3<f32>) -> vec3<f32> {
    let mode = i.p.x;
    var base = i.e.rgb;
    var metal = i.p.y;
    var rough = i.p.z;
    var emit = vec3<f32>(0);
    if mode == 10.0 {
        base=vec3<f32>(0.86,0.88,0.92); metal=0.08; rough=0.2;
    } else if mode == 11.0 {
        base=vec3<f32>(0.55,0.58,0.66); metal=0.95; rough=0.12;
    } else if mode == 12.0 {
        base=vec3<f32>(0.035,0.037,0.045); metal=0.75; rough=0.3;
    } else if mode == 13.0 {
        base=vec3<f32>(0.05,0.05,0.06); metal=0.5; rough=0.25;
        emit=colour(i.p.y)*i.p.z;
    } else if mode == 9.0 {
        base=i.p.yzw; metal=0.0; rough=i.e.w; emit=i.e.rgb;
    } else if mode == 1.0 {
        // The turntables are seen from the audience. Keep the radial cue
        // legible when the hand brakes the platter.
        let q=i.uv-0.5;
        base=vec3<f32>(0.018); metal=0.2; rough=0.28;
        let mark=step(abs(q.y),0.014)*step(0.05,q.x);
        emit=colour(f.g[0].x+0.2*i.p.z)*(mark*2.0+0.35*step(length(q),0.16));
    } else if mode == 2.0 {
        base=vec3<f32>(0.22); metal=0.9; rough=0.35;
        emit=colour(f.g[0].x+0.15*i.p.y)*(0.35+1.2*f.g[2].w);
    } else if mode == 4.0 {
        return mix(vec3<f32>(0.1,2.4,0.3),vec3<f32>(3,0.4,0.1),i.uv.y)
            *step(i.uv.y,i.p.y)*step(0.18,fract(i.uv.y*16.0))*i.p.z;
    } else if mode == 5.0 {
        return vec3<f32>(0.04,0.35,0.65)*i.p.y;
    }
    let h = f.g[0].x;
    let r = reflect(-v,n);
    let edge = 1.0-saturate(dot(n,v));
    let soft = 0.28*rough;
    let key = normalize(vec3<f32>(-0.7,0.5,-0.5));
    let side = normalize(vec3<f32>(0.8,0.2,0.3));
    let back = normalize(vec3<f32>(-0.6,0.3,0.7));
    let a = colour(h);
    let b = colour(h+0.4);
    var env = mix(vec3<f32>(0.008,0.01,0.018),vec3<f32>(0.05,0.055,0.07),r.y*0.5+0.5);
    env += vec3<f32>(2.4*smoothstep(0.86-soft,0.95,dot(r,key)));
    env += a*2.0*smoothstep(0.8-soft,0.93,dot(r,side))+b*1.8*smoothstep(0.8-soft,0.93,dot(r,back));
    env += vec3<f32>(0.9,0.95,1)*1.2*smoothstep(0.88-soft,1.0,r.y);
    env += colour(h+0.2)*0.35*(1.0-smoothstep(-0.6,0.2,r.y));
    let f0 = mix(vec3<f32>(0.04),base,metal);
    let spec = env*(f0+(1.0-f0)*pow(edge,4.0));
    let diff = base*(1.0-metal)*(0.05+0.6*saturate(dot(n,key))
        +0.7*a*saturate(dot(n,side))+0.6*b*saturate(dot(n,back)));
    // Black risers should not pick up the same bright gold as the instruments.
    if f.g[1].w > 0.5 && mode == 12.0 && n.y > 0.99 && i.wp.y < 0.3 {
        return vec3f(0.012,0.015,0.026)+0.16*spec;
    }
    return (diff+spec+colour(h+0.1)*pow(edge,3.0)*0.55)*f.g[0].y+emit;
}

@fragment
fn fs_main(i:V) -> @location(0) vec4<f32> {
    let n = normalize(i.n);
    let v = normalize(f.cam.xyz-i.wp);
    var col:vec3<f32>;
    if i.p.x==14.0 || i.p.x==15.0 {
        col=screen(i);
    } else if i.p.x==16.0 {
        col=audience(i,n,v);
    } else if i.p.x==17.0 {
        let rim=pow(1.0-saturate(abs(dot(n,v))),2.5);
        let hot=smoothstep(0.05,0.45,i.attr.w);
        col=colour(i.p.y+i.attr.w*0.8+n.y*0.15)*(0.18+1.4*rim+1.2*hot*hot)*i.p.z;
    } else if i.p.x==20.0 {
        // The floor ends at the haze card. The depth test clips both
        // at the silhouette, so the closest bodies stay black.
        let edge = min(i.uv,1.0-i.uv);
        let falloff = smoothstep(0.0,0.10,edge.x)*(1.0-smoothstep(5.0,10.0,i.wp.y));
        let centre = mix(3.4,10.0,i.p.w);
        let d = (mix(i.wp.y,i.wp.z,i.p.w)-centre)*mix(0.28,0.12,i.p.w);
        let seam_fade = mix(smoothstep(0.0,1.5,i.wp.y),1.0-smoothstep(21.0,26.0,i.wp.z),i.p.w);
        let spill = club_light(i.p.y+0.20*i.uv.x)*exp(-d*d)*i.p.z*seam_fade;
        col = (club_air(i.wp)+spill)*falloff;
    } else if i.p.x==19.0 {
        let q = i.uv-0.5;
        col = colour(i.p.y)*i.p.z*exp(-24.0*dot(q,q));
    } else if i.p.x==18.0 {
        let q=i.wp.xy*0.012+f.g[0].z*vec2<f32>(0.03,0.015);
        let edge=min(i.uv,1.0-i.uv);
        col=pal(i.p.y+i.uv.x*0.3)*(noise2(q)*0.6+noise2(q*2.1)*0.4)
            *smoothstep(0.0,0.25,min(edge.x,edge.y))*i.p.z*f.g[3].y*0.4;
    } else {
        col=armour(i,n,v);
    }
    return vec4<f32>(col*ACES_MATCH,select(1.0,0.0,i.p.x>=14.0 && i.p.x!=16.0));
}
