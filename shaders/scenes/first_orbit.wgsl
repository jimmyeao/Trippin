// @title First Orbit
// @bloom 0.24
// A satellite crosses the sun above an atmosphere that swells with bass.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let uv=centred(in.uv)*vec2f(1.,-1.);
    let p=rot(.19*sin(t))*uv;
    let d=length(p-vec2f(.38*sin(t),-3.3));
    let h=d-3.36;
    let x=vec2f(p.x+.4*cos(t),h);
    let blue=show_tint(vec3f(.025,.25,1.),.63);
    let fire=show_tint(vec3f(1.,.24,.027),.16);
    let sun=p-vec2f(aspect()*.67*cos(t),.13+.17*sin(m)+.052*rx_kick());
    var col=vec3f(.001,.003,.012)+deep_dust((uv+.084*vec2f(sin(t),cos(t)))*22.)*.77;
    col+=blue*(.39*exp(-abs(h)*11.)+.072*exp(-abs(h)*3.));
    col+=fire*(1.9*bell(length(sun)*16.)+.97*bell(length(sun)*4.)+.43*bell(sun.y*84.)*bell(sun.x));
    if h<0. {
        let uvw=vec3f(x.x*.31,sqrt(-h)*.81,.24);
        let body=tnoise(uvw).gba;
        let clouds=tnoise(uvw*3.+.15*body).b;
        let storm=smoothstep(.46,.65,.49*clouds+.51*body.y);
        let night=vec3f(.001,.006,.021)+blue*storm*.144;
        let cities=smoothstep(.34,.53,tnoise(uvw*8.).r)*smoothstep(.39,.57,body.x);
        col=mix(night+fire*cities*(.31+.64*rx_mids()),col,smoothstep(-.14,0.,h));
    }
    col+=blue*soft_line(h,.009+.016*rx_kick())*(.3+.59*bell(sun.x));
    // A near satellite crosses the terminator faster than the stars.
    let sat=rot(.26+.24*sin(t))*travel_frame(in.uv,vec2f(.79*sin(t+.8),.41*cos(2.*t)));
    let st=abs(sat);
    let panel=abs(vec2f(st.x-.204,sat.y))-vec2f(.127,.065);
    let sunward=vec3f(.008,.043,.12)+fire*.17*bell((sat.x+.24*cos(t))*14.);
    let grid=abs(fract(sat*vec2f(32.,44.))-.5);
    if max(panel.x,panel.y)<0. {
        col=sunward+vec3f(.069,.107,.22)*smoothstep(.41,.5,max(grid.x,grid.y));
    }
    if (st.x<.048 && st.y<.103) || (st.x<.094 && st.y<.008) {
        col=vec3f(.008,.011,.021)+fire*.45*bell((sat.y+.098)*131.);
    }
    col+=fire*soft_line(length(sat-vec2f(0.,.106)),.009+.008*rx_kick());
    return vec4f(max(col, vec3f(0.)), 1.);
}
