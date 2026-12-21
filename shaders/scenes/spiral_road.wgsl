// @title Spiral Road
// @bloom 0.24
// A twisting flight follows a suspended road while light travels down its rails.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let travel=u.clock4.x*.5;
    let bank=.68*sin(travel*PI/8.);
    let p=rot(-bank+.12*sin(t))*(centred(in.uv)*vec2f(1.,-1.));
    let a=show_tint(vec3f(1.,.48,.018),.14);
    let b=show_tint(vec3f(.23,.048,.89),.82);
    let drift=vec2f(cos(t),sin(t));
    var col=b*(.015+.086*bell(p.y*2.))+.75*deep_dust(p*17.+drift);
    let tangent=vec2f(.62*cos(travel*PI/8.),-.49*sin(travel*PI/4.)-.19*cos(travel*PI/4.));
    // Intersect successive bends of a track parametrised by depth.
    var prev=vec2f(0.);
    for(var j=0;j<90;j++){
        let z=1./(.032+.043*f32(j));
        let s=z+travel;
        let centre=vec2f(1.84*sin(s*PI/8.),.85*cos(s*PI/4.));
        let eye=vec2f(1.84*sin(travel*PI/8.),.85*cos(travel*PI/4.))+rot(-bank)*vec2f(0.,.72);
        let q=rot(.68*sin(s*PI/8.))*((p+tangent)*z+eye-centre);
        if j>0 && prev.y*q.y<=0. {
            let f=abs(prev.y)/(abs(prev.y)+abs(q.y)+.0001);
            let x=abs(mix(prev.x,q.x,f));
            let dist=1./(.032+.043*(f32(j)-1.+f));
            let u0=dist+travel;
            if x<.96 {
                let stripe=soft_line(x-.86,.021);
                let lane=soft_line(fract(4.*x)-.5,.032);
                let v=abs(fract(u0+.38*x)-.5);
                let chevron=1.-smoothstep(.01,.03,v-.039-.12*rx_bass()-.041*rx_kick());
                let road=b*(.083+.31*lane+.21*chevron)+a*(1.36*stripe+.62*chevron*step(.61,x));
                col=mix(col,road,exp(-.12*dist));
            }
        }
        prev=q;
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
