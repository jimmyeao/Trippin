// @title Twin Suns
// @bloom 0.24
// Two spinning stars tug at a shifting plasma bridge.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/16.;
    let m=u.clock4.z*TAU/32.;
    let p=1.16*travel_frame(in.uv,vec2f(.24*sin(m),.13*cos(2.*m)));
    let q=rot(-t)*p;
    let hot=show_tint(vec3f(1.,.104,.009),.07);
    let cold=show_tint(vec3f(.04,.46,1.),.71);
    let spread=.496+.129*sin(m)+.165*rx_kick();
    let axis=vec2f(cos(m),sin(m));
    var col=vec3f(.003,.002,.011)+deep_dust(p*19.+axis)*.8;
    for(var i=0;i<2;i++){
        let s=f32(i)*2.-1.;
        let x=q*s-vec2f(spread,0.);
        let d=length(x);
        let r=.23+.04*s+.039*rx_bass();
        let tint=mix(hot,cold,f32(i));
        let uv=rot(.85/(d+.19)+m)*x;
        let gas=tnoise(vec3f(uv*.48+.14*axis,.51));
        let plasma=.32+.92*gas.g+.38*gas.a;
        let tail=length(uv-vec2f(.06,.18));
        col+=tint*(.169*plasma*bell(tail*2.6)+.46*bell((d-r-.097*gas.r)*9.)+.12*bell(x.y*38.)*bell(x.x));
        if d<r {
            let n=vec3f(x,sqrt(r*r-d*d))/r;
            let granule=tnoise(n*.72+vec3f(axis*.24,0.));
            col=(tint+.19)*(.18+1.41*granule.g+1.32*granule.r)*(.72+n.z);
        }
        let arc=abs(length(q-vec2f(0.,.66*s))-sqrt(.4356+spread*spread));
        col+=tint*soft_line(arc+.017*(gas.b-.5),.006+.013*rx_snare())*(1.-smoothstep(.27,spread,abs(q.x)))*(1.-smoothstep(.31,.52,abs(q.y)));
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
