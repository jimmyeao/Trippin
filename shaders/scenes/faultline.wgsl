// @title Faultline
// @bloom 0.45
// The waveform fractures black glass, revealing a deep vein of light.
// Each side of the break moves as one piece. Sample its facets in
// material coordinates so the grain travels with it on a kick.

const fl_rest = 0.063;
const fl_bass = 0.064;
const fl_kick = 0.155;
const fl_drop = 0.043;
const fl_relief = 0.105;
const fl_wave = 0.173;
// At screen centre both lips must fit even at the waveform clamp
// (+/-1.5), with both long waves and all three chip scales aligned.
const_assert 1.5*fl_wave + 0.082 + 0.054 + fl_rest + fl_bass + fl_kick + fl_drop + fl_relief + 0.087 < 0.96;

fn fl_ridge(x: f32) -> f32 {
    // Linear cuts between independent chips at three scales.
    let i = floor(x);
    return mix(hash21(vec2f(i,17.0)),hash21(vec2f(i+1.0,17.0)),fract(x))-0.5;
}

fn fl_chips(x: f32) -> f32 {
    return 0.106*fl_ridge(x*5.0)+0.051*fl_ridge(x*16.0)+0.018*fl_ridge(x*47.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let phase = TAU*u.clock4.z/64.0;
    let p = rot(0.135+0.055*sin(phase))*centred(in.uv);
    let x = p.x;
    let px = 2.0/u.res_y;
    let s = x/(2.0*aspect())+0.5;
    // Smooth one sample either side. This keeps the crack open on a
    // sharp transient without losing the track's characteristic shape.
    let w = (wave_eased(s-0.015625)+2.0*wave_eased(s)+wave_eased(s+0.015625))*0.25;
    let centre = fl_wave*w+0.082*sin(3.6*x+phase)+0.054*sin(1.8*x-2.0*phase);
    let y = p.y-centre;
    let side = select(-1.0,1.0,y>0.0);
    let amp = spec_eased(clamp(abs(x)/aspect(),0.0,1.0));
    let gap = fl_rest+fl_bass*rx_bass()+fl_kick*rx_kick()+fl_drop*rx_impact();
    // Even two protruding chips must leave room for the pilot light.
    let tip = max(0.035,gap + fl_relief*amp + fl_chips(x+side*8.0));
    let d = abs(y)-tip;
    let aa = clamp(fwidth(d),px,0.009);
    let travel = 1.57*sin(phase);
    let sweep = exp(-2.6*(x-travel)*(x-travel));
    let tint = palette(0.48+0.18*cos(1.85*x-phase)+0.18*amp);
    let hot = tint*tint+vec3f(0.044,0.009,0.014);
    let refract_col = palette(0.83+0.12*sin(2.3*x+phase));
    let ice = refract_col*refract_col;

    // At depth the two banks share a quieter, continuous light source.
    // Fine loose fragments are visible through the gap on either side.
    let q = vec2f(x,abs(y)-gap-fl_relief*amp);
    let bed = tnoise(vec3f(p*0.39,0.5+0.19*cos(phase))).b;
    var deep = hot*((0.085+0.12*sweep)*bed+0.21*exp(-17.0*abs(y)));
    deep += (ice+0.19)*0.42*exp(-118.0*abs(y));
    for (var j=0; j<3; j++) {
        let k = f32(j);
        let u0 = (x+side*(8.0+k*3.1))*(12.0+8.0*k);
        let shard = hash22(vec2f(floor(u0),side*k+5.0));
        let facet = fract(u0);
        let ledge = tip*(0.34+0.21*k+0.22*shard.x);
        let depth = abs(y)-ledge+0.046*(facet-0.5)*(shard.y-0.5);
        let bevel = exp(-160.0*abs(depth));
        let exposed = smoothstep(-aa,aa,depth);
        let surface = hot*(0.07+0.69*shard.y)*(0.34+0.66*facet);
        deep = mix(deep,surface,exposed*0.79);
        deep += (ice+hot)*bevel*(0.07+0.26*shard.x);
    }

    // Cleavage planes in the stone. The reflection walks across the
    // faces, while narrow broken edges keep their own internal light.
    let cut = (q.x+side*0.36*q.y)*8.0+0.22*fl_ridge(q.y*9.0);
    let id = floor(cut);
    let rand = hash22(vec2f(id,side));
    let facet = fract(cut);
    let crease = min(facet,1.0-facet);
    let vein = tnoise(vec3f(q*vec2f(0.68,1.6),0.5+0.2*side)).b;
    let stria = 0.50+0.50*cos(51.0*vein+21.0*q.y+rand.x*4.0);
    let plane = abs(facet-0.5+(d-0.1)*(rand.x-0.5)*5.0);
    let glimmer = (0.08+0.92*sweep)*rand.y*exp(-5.0*plane);
    let rock = vec3f(0.32,0.43,0.62);
    var slab = rock*(0.011+0.039*vein+glimmer*0.39)*(0.72+0.28*stria);
    slab += hot*(0.13+0.41*rand.x+0.21*stria)*exp(-max(d,0.0)*8.1);
    slab += ice*exp(-crease*34.0)*exp(-max(d,0.0)*5.1)*(0.18+0.64*rand.y);
    slab *= 1.0-0.87*smoothstep(0.06,0.85,d);
    var col = mix(deep,slab,smoothstep(-aa,aa,d));
    col += (hot+0.20*ice+0.15)*exp(-abs(d)/(aa+0.005))*(0.9+0.4*sweep);
    col += hot*0.19*exp(-20.0*abs(d));
    col *= 1.0-0.65*smoothstep(0.65,1.17,abs(x)/aspect());
    return vec4f(col,1.0);
}
