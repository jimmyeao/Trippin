// @title Amber Draw
// @bloom 0.22
// Air trapped in clear honey. A strong kick draws the centre thread out
// of the comb and the lighter drops rock in the wake of the big one.

fn ad_glow(x:f32) -> f32 { return exp(-x*x); }
fn ad_join(a:f32,b:f32,k:f32) -> f32 {
    let v = max(0.,k-abs(a-b));
    return min(a,b)-v*v*(0.25/k);
}

// Two interleaved grids of wax cells. The bottom lip transmits the light
// from the cell behind it, with a dark occlusion line on the inside.
fn ad_wax(p:vec2f,t:f32) -> vec3f {
    let wax = tnoise(vec3f(p*1.36,0.55));
    let grit = tnoise(vec3f(p*7.8,0.22));
    let uv = (p+0.039*(wax.gb-0.5)+0.013*(grit.rg-0.5))*vec2f(2.98,3.43);
    let grid = vec2f(1.,1.73205);
    let a = (fract(uv/grid+0.5)-0.5)*grid;
    let b = (fract(uv/grid)-0.5)*grid;
    let q = select(b,a,dot(a,a)<dot(b,b));
    let seed = hash22(round((uv-q)*2.));
    let h = abs(q);
    let wall = 0.5-max(h.x,dot(h,vec2f(0.5,0.866025)));
    let edge = wall+0.011*(grit.b-0.5);
    let shine = ad_glow(56.*(edge-0.023));
    let slope = smoothstep(-0.37,0.37,q.y+0.24*q.x);
    let inside = smoothstep(0.05,0.32,edge);
    let light = 0.11+0.79*seed.x+0.46*wax.r;
    var col = vec3f(0.98,0.203,0.008)*light*light*(0.08+0.62*slope)*(1.-0.72*inside);
    col += vec3f(1.,0.46,0.055)*ad_glow(18.*(wall-0.106))*slope*light;
    // A curved meniscus clings to the walls of partially filled cells.
    // Catch the travelling softbox on the near lip of each pool.
    let pool = q.y + 0.72*q.x*q.x + 0.5*seed.y-0.44 + 0.024*(wax.b-0.5);
    let fill = smoothstep(0.22,0.57,seed.x)*smoothstep(0.062,0.142,edge);
    let spot = ad_glow(8.*(q.x+0.16+0.09*sin(t+seed.x*5.)));
    col += fill*(vec3f(0.39,0.081,0.002)*smoothstep(-0.02,0.07,pool)
        +vec3f(1.,0.65,0.17)*ad_glow(43.*pool)*(0.18+1.7*spot));
    let resin = vec3f(1.,0.50,0.106)*(0.31+0.84*wax.g+0.62*grit.g);
    col = mix(resin,col,smoothstep(0.009,0.068,edge));
    let glint = ad_glow(6.*(q.x+0.17+0.22*sin(t+seed.y*TAU)));
    col += vec3f(1.,0.89,0.58)*shine*(0.15+1.37*glint)*(1.-slope);
    return col;
}

fn ad_drop(p:vec2f, end:f32, radius:f32, sway:f32) -> f32 {
    let u = clamp((p.y+0.63)/(end+0.63),0.,1.);
    let x = p.x-sway*u*u*(3.-2.*u);
    let neck = radius*(0.26+0.55*ad_glow(4.*u)+0.44*smoothstep(0.56,1.,u));
    // Regularise the centre of the neck as well as its join to the bulb.
    // abs(x) at the axis would split the refraction down the middle.
    let soft = neck*0.87;
    let string = length(vec3f(x,max(0.,p.y-end),soft))-length(vec2f(neck,soft));
    let bulb = length(vec3f(x,p.y-end,0.23*radius))-radius*1.02611;
    return ad_join(string,bulb,radius*0.68);
}

// Bubbles at two depths. The dark rim, lower internal reflection and
// pin light stay attached to the same bubble as it sinks in the syrup.
fn ad_air(p:vec2f,px:f32) -> vec3f {
    let id = floor(p);
    let seed = hash22(vec2f(id.x,id.y-64.*floor(id.y/64.)));
    let r = 0.022+0.165*seed.y*seed.y*seed.y;
    let q = (fract(p)-0.23-0.54*seed)/r;
    let d = length(q);
    let aa = px/r;
    let ring = ad_glow((d-0.86)/(0.15+aa));
    let pin = ad_glow(length(q+vec2f(0.32,0.46))/(0.26+aa));
    let spot = pin+ring*max(0.,q.y)*0.63;
    return (vec3f(1.,0.79,0.39)*spot-vec3f(0.27,0.074,0.009)*ring)/(1.+3.*aa);
}

fn ad_shape(p:vec2f,t:f32,m:f32) -> vec2f {
    let k = rx_kick();
    let bass = rx_bass();
    let wave = 0.057*sin(4.2*p.x+0.56*sin(t))+0.032*cos(10.*p.x+m);
    let lip = -0.506+wave+0.035*rx_mids()*sin(6.*p.x-m);
    let big = 0.247+0.267*k+0.081*bass+0.058*sin(m);
    let r = 0.209+0.062*k+0.018*bass;
    let tilt = 0.137*sin(t)+0.052*rx_mids();
    var d = p.y-lip;
    d = ad_join(d,ad_drop(p,big,r,tilt),0.257);
    d = ad_join(d,ad_drop(p+vec2f(0.78,0.),0.01+0.23*u.spec_e[1].y+0.13*k,0.139+0.04*bass,0.081*cos(m)),0.21);
    d = ad_join(d,ad_drop(p-vec2f(0.64,0.),-0.20+0.26*u.spec_e[4].x,0.097,0.055*sin(m)),0.17);
    d = ad_join(d,ad_drop(p-vec2f(1.25,0.),0.063+0.211*bass+0.096*cos(m),0.164+0.039*k,0.09*sin(t)),0.24);
    d = ad_join(d,ad_drop(p+vec2f(1.4,0.),-0.154+0.17*u.spec_e[6].z,0.11,0.047*cos(t)),0.16);
    return vec2f(d,lip);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = TAU*u.clock4.y/64.;
    let m = TAU*u.clock4.z/32.;
    let px = 2./u.res_y;
    let p = centred(in.uv)+vec2f(0.095*sin(t),0.014*cos(t));
    let shape = ad_shape(p,t,m);
    let d = shape.x;
    let lip = shape.y;
    // Central differences of the silhouette avoid quad-stepped highlights.
    let e = vec2f(max(px,0.0016),0.);
    let grad = vec2f(ad_shape(p+e,t,m).x-ad_shape(p-e,t,m).x,
                     ad_shape(p+e.yx,t,m).x-ad_shape(p-e.yx,t,m).x)/(2.*e.x);
    let radius = 0.13+0.16*ad_glow(2.28*p.x)+0.07*smoothstep(0.7,1.37,p.x);
    let z = sqrt(max(0.,radius*radius-pow(max(0.,radius+d),2.)));
    let noise = tnoise(vec3f(p*0.98,0.35+0.063*sin(m)));
    let n = normalize(vec3f(grad*max(0.,radius+d)+0.006*(noise.bg-0.5),max(0.0001,z)));
    let view = vec3f(0.,0.,-1.);
    let refl = reflect(view,n);
    let through = refract(view,n,0.67);
    let fres = 0.039+0.961*pow(1.-n.z,4.);
    let dye = palette(0.52+0.32*cos(t+1.7*p.x));
    let bg = vec3f(0.002,0.004,0.014)+vec3f(0.014,0.081,0.14)*ad_glow(1.2*length(p-vec2f(0.46*cos(t),0.24)))
        +0.079*dye*dye*ad_glow(1.6*length(p+vec2f(0.69,0.29)));
    let caustic = ad_glow((refl.y-0.48+0.24*refl.x)*5.5)+0.56*ad_glow((refl.x-0.72)*8.);
    let focus = ad_glow(6.*(through.x-0.12+0.18*sin(t)+0.092*sin(p.y*5.)));
    let gold = vec3f(1.,0.41,0.061);
    let absorb = exp(-vec3f(3.2,10.1,24.)*z);
    let seam = smoothstep(-0.24,-0.049,p.y-lip);
    let shade = smoothstep(-0.13,0.11,through.x+0.06*noise.r);
    var col = absorb*gold*(0.051+0.38*focus+2.31*caustic+0.63*noise.b*shade);
    col += gold*0.095*ad_glow(d*9.)+0.26*dye*dye*ad_glow((refl.x+0.81)*5.);
    let wax = ad_wax(p+0.15*through.xy,t);
    col = mix(wax,col,seam);
    let air = p+0.082*through.xy-vec2f(0.017*sin(t),2.*m/TAU);
    col += seam*(ad_air(air*6.,6.*px)+0.57*ad_air((air+0.09*through.xy)*14.,14.*px));
    let card = rot(0.16*sin(t))*refl.xy;
    // Integrate the pair of narrow strip lights across the pixel at the
    // steeply curved edges of the threads.
    let blur = 0.42*fwidth(card.x);
    let width = sqrt(vec3f(0.00277,0.00043,0.00119)+blur*blur);
    let strip = ad_glow((card.x+0.71)/width.x)*0.0526/width.x
        +ad_glow((card.x+0.55)/width.y)*0.0102/width.y;
    let bar = ad_glow((card.x-0.76)/width.z)*0.0345/width.z*ad_glow(card.y*2.1);
    let crown = ad_glow((card.y+0.68)*21.)*ad_glow((card.x-0.17)*2.8);
    let cover = smoothstep(-0.20,-0.045,p.y-lip);
    let room = vec3f(0.73,0.88,1.)*(strip*ad_glow(3.*(card.y+0.14))+0.65*crown)
        +vec3f(1.,0.75,0.32)*bar;
    let resolved = smoothstep(0.,3.*px,-d);
    col += cover*(room*resolved*(0.64+11.*fres)+fres*(0.61*dye+vec3f(0.51,0.21,0.03)));
    col *= 0.47+0.53*ad_glow(0.66*p.x);
    return vec4f(mix(bg,max(col,vec3f(0.)),1.-smoothstep(-px,px,d)),1.);
}
