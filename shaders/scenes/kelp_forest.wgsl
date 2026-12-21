// @title Kelp Forest
// @bloom 0.24
// Drifting blades bend with the kick as sunbeams sweep the seabed.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let jade=show_tint(vec3f(.025,.54,.57),.53);
    let blue=vec3f(.002,.021,.066);
    let q=(p.x-.57*aspect()*cos(t))/(2.-p.y);
    let sun=bell(q*2.);
    let shafts=tnoise(vec3f(q*2.,.15*sin(t),.1)).g;
    var col=blue+jade*(.046+sun*(.15+1.23*shafts*shafts))*exp(p.y*1.4);
    for(var j=0;j<5;j++){
        let f=f32(j);
        let z=1.+f*.35;
        let x=(p.x+sin(t)*.13*z*z+.088*sin(m+3.*p.y+f)+.05*rx_kick()*p.y)*4./z;
        let seed=hash21(vec2f(floor(x),f));
        let y=p.y+1.;
        let h=.13+1.44*seed;
        let l=y/h;
        let d=abs(fract(x)-.5);
        let curl=cos(l*9.+seed*17.+m);
        let blade=.18*(.18+abs(curl))*sin(PI*clamp(l,0.,1.));
        let mask=(1.-smoothstep(blade,blade+.008,d))*step(l,1.);
        let edge=bell((d-blade)*63.);
        col=mix(col,jade*(.19*edge+.06*curl*curl+.02)*(1.-f*.18),mask);
        col+=deep_dust(p*(7.-f)+vec2f(.48*z*sin(t),-u.clock4.z*.125*z))*(jade+.23)*.28;
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
