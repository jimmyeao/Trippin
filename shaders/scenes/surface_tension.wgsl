// @title Surface Tension
// @bloom 0.22
// Two pools of iridescent oil draw together and fuse on the kick.
// The meniscus bends a softbox reflection. Inside it a much thinner
// moving film splits that same light into colours.

const st_spacing = 0.644;
const st_push = 0.081;
const st_swell = 0.109;
const st_bass = 0.052;
const st_left = 0.562;
const st_right = 0.445;
const st_join_width = 0.24;
// The smooth join can bridge half its width. At rest even full bass
// leaves a gap. A full kick joins the pools even at maximum y offset.
const_assert 2.0*st_spacing > st_left+st_right+2.0*st_bass+0.5*st_join_width;
const st_dx = 2.0*(st_spacing-st_push);
const st_reach = st_left+st_right+2.0*st_swell;
const_assert st_dx*st_dx + 0.229*0.229 < st_reach*st_reach;

fn st_join(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5+0.5*(b-a)/k,0.0,1.0);
    return mix(b,a,h)-k*h*(1.0-h);
}

fn st_pool(p: vec2f, t: f32, pulse: f32) -> f32 {
    let separation = st_spacing-st_push*pulse;
    let swell = st_swell*pulse+st_bass*rx_bass();
    let left = length(p+vec2f(separation,0.104*sin(t)))-st_left-swell;
    let right = length(p-vec2f(separation,0.125*cos(t)))-st_right-swell;
    var d = st_join(left,right,st_join_width);
    // A few small beads are drawn through the same capillary join.
    // Keep their orbits independent of the flow across the oil.
    for (var i=0; i<9; i++) {
        let h = hash22(vec2f(f32(i),23.0));
        let a = f32(i)*TAU/9.0+0.32*sin(t+h.y*TAU);
        let pos = vec2f(1.36,0.78)*vec2f(cos(a),sin(a))*(0.84+0.17*cos(t*2.0+h.x*TAU));
        d = st_join(d,length(p-pos)-0.046-0.124*h.y,0.087);
    }
    return d;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let px = 2.0/u.res_y;
    let t = TAU*u.clock4.x/64.0;
    let tide = TAU*u.clock4.z/32.0;
    let p = rot(0.22*sin(t)-0.12)*centred(in.uv);
    let roll = vec2f(cos(tide),sin(tide));
    // An incompressible-looking shear makes the contact line swim.
    let shift = vec2f(sin(4.2*p.y+t),sin(3.8*p.x-2.0*t));
    let q = p+0.043*shift;
    let d = st_pool(q,t,rx_kick());
    let depth = max(-d,0.0);
    let meniscus = exp(-depth*13.0);
    let mask = 1.0-smoothstep(-px,px,d);

    // Advect the colour in broad folds first. Finer folds track that
    // distorted domain so the striations curl back on themselves.
    let uv = q*0.22+0.052*roll;
    let bend = tnoise(vec3f(uv,0.40+0.09*sin(t))).gb-0.5;
    let uv2 = uv+vec2f(bend.y,-bend.x)*(0.26+0.11*rx_mids());
    let fold = tnoise(vec3f(uv2*1.53,0.65+0.058*cos(tide))).b-0.5;
    let vein = tnoise(vec3f(uv2*3.2+vec2f(0.42,-0.26)*fold,0.3+0.07*sin(tide))).b-0.5;
    let film = 1.8*bend.y+1.25*fold+0.245*vein+0.19*dot(q,roll)+0.22*meniscus;
    let optical = 20.0*film+1.8*sin(t);
    let fringe = 0.5+0.5*cos(optical*vec3f(0.82,1.0,1.24)+vec3f(0.1,2.2,4.0));
    let tint = palette(0.52+0.31*sin(5.0*film+t));
    let dye = tint*tint;
    let interference = mix(vec3f(0.45),fringe,1.0-smoothstep(0.8,3.0,fwidth(optical)));
    let pigment = mix(dye,interference*interference,0.57);
    let thickness = 0.5+0.5*cos(9.5*film-0.75);
    var oil = pigment*(0.084+0.67*thickness*thickness);

    // Recover the surface normal before compositing. A rim picks up
    // the entire studio, the flat centre only a narrow strip of it.
    let height = 0.068*(1.0-meniscus)+0.054*depth+0.003*film;
    let n = normalize(vec3f(-dpdx(height),-dpdy(height),px));
    let v = reflect(vec3f(0.0,0.0,-1.0),n);
    let softbox = exp(-70.0*(v.y+0.57)*(v.y+0.57))*smoothstep(-0.35,0.7,-v.x);
    let strip = exp(-150.0*(v.x-0.81)*(v.x-0.81))*smoothstep(-0.3,0.5,v.y);
    oil *= 1.0-0.78*meniscus;
    oil += vec3f(0.86,0.94,1.0)*(1.45*softbox+0.74*strip);
    oil += (0.15+dye)*meniscus*(0.17+0.56*max(0.0,-v.y));
    let paper = vec3f(0.006,0.009,0.017)*(1.0+0.4*bend.y+0.35*shift.y);
    let caustic = exp(-abs(d-0.013)*83.0)*max(0.0,p.y+0.25);
    let base = paper + (0.09+0.33*dye)*caustic;
    let col = mix(base,oil,mask)+(0.17+dye)*0.47*exp(-abs(d)*285.0);
    return vec4f(col,1.0);
}
