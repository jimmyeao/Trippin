// @title Wake Print
// @no-dancer
// @bloom 0.27
// The live DJ cuts a stack of enamel portraits into a moving colour print.
// Only the copies fan out. The top portrait stays sharp and still.

fn wake_mask(uv: vec2f) -> f32 {
    // The shared sampler mirrors at the edges. Don't give the paper
    // copies another half a face when they leave the frame.
    let inside = all(uv>=vec2f(0.0)) && all(uv<=vec2f(1.0));
    return select(0.0,textureSampleLevel(cam_tex,samp,uv,0.0).a,inside);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv);
    let t = TAU*u.clock4.x/64.0;
    let sweep = sin(t);
    let lean = 0.20*sweep + 0.095*rx_snare();
    let reach = 0.154 + 0.084*rx_bass() + 0.168*rx_kick();
    let p0 = palette(0.32+0.1*sweep);
    let p1 = palette(0.79-0.08*sweep);
    let ink = p0*p0;
    let glaze = p1*p1;
    let live_uv = vec2f(1.0-in.uv.x,in.uv.y);
    let live = textureSampleLevel(cam_tex,samp,live_uv,0.0);
    let mask = smoothstep(0.16,0.62,live.a);
    var subject = vec3f(0.0);
    if mask > 0.0 {
        let bevel = vec2f(0.004/aspect(),0.005);
        let edge = max(0.0,mask-wake_mask(live_uv+bevel));
        subject = untonemap(live.rgb)+(glaze+0.19)*edge*0.77;
        // No backing texture or extra camera fetches under the live DJ.
        if mask >= 1.0 { return vec4f(finite(subject),1.0); }
    }

    // Raked light on the backing sheet keeps the print moving even
    // when the performer steps out of view. Quiet behind the face.
    let grain = hash21(floor(in.pos.xy));
    let q = rot(lean)*p;
    let cut = abs(q.x+0.18*sin(3.1*q.y+t))-0.35*q.y*q.y;
    let flute = 0.5+0.5*cos(23.0*(cut-1.5*reach)+2.0*t);
    let bank = exp(-3.4*abs(cut-2.6*reach));
    var col = vec3f(0.009,0.012,0.022)+ink*(0.051+0.25*bank);
    col += glaze*(0.07+0.19*flute*flute)*bank;

    // A repaired shirt can have steps in confidence inside the silhouette.
    // Polish only the transition to paper, so those steps don't catch light.
    let pivot = vec2f(0.0,1.0);
    for (var layer=3; layer>0; layer--) {
        let k = f32(layer);
        let scale = 1.0-0.035*k;
        let tilt = 0.042*k*sin(2.0*t)+0.045*rx_snare();
        let paint = palette(0.94-0.246*k+0.052*sweep);
        let dye = paint*paint;
        let depth = (1.0-0.16*k)*(1.0-u.calm*0.18*k);
        let sheen = 0.29*cos(2.0*t+1.2*k);
        for (var j=0; j<2; j++) {
            let side = select(-1.0,1.0,j==1);
            let shift = vec2f(side*k*reach,0.0);
            let local = rot(-side*tilt-lean*0.31)*(p-pivot-shift)/scale+pivot;
            let uv = vec2f(0.5)+local*vec2f(-0.5/aspect(),0.5);
            if any(uv<vec2f(0.0)) || any(uv>vec2f(1.0)) { continue; }
            let m = textureSampleLevel(cam_tex,samp,uv,0.0).a;
            // Most of the frame is bare paper, even for a nearby DJ.
            if m <= 0.20 { continue; }
            let a = smoothstep(0.20,0.62,m);
            let shine = exp(-16.0*abs(local.y+0.38*local.x+sheen));
            let body = (dye+0.021)*(0.62+0.18*side+0.28*local.y+0.51*shine);
            let lip = (0.13+0.31*glaze)*4.0*a*(1.0-a);
            col = mix(col,body*depth+lip, a);
        }
    }
    col *= 0.93+0.14*grain;
    return vec4f(finite(mix(col,subject,mask)),1.0);
}
