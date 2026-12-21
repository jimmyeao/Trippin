// @title Polar Sound
// @bloom 0.24
// Moving curtains rise over a dark inlet and stretch with the bass.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let y=p.y+.22;
    let tide=tnoise(vec3f(p*vec2f(1.2,9.),.5+.22*cos(t))).gb-.45;
    let q=vec2f(p.x+.38*sin(t),abs(y))+select(tide*vec2f(.21,.26)*min(1.,-3.*y),vec2f(0.),y>=0.);
    let a=show_tint(vec3f(.005,.93,.51),.43);
    let b=show_tint(vec3f(.28,.047,.88),.84);
    var col=vec3f(.003,.011,.033)+b*.17*bell(q.y*3.)+deep_dust(q*23.)*.7;
    for(var j=0;j<11;j++){
        let u0=f32(j)*.1;
        let x=q.x+.3*sin(2.*t+u0)+.09*q.y;
        let wave=.47+.15*sin(3.*x+t)+.13*sin(1.4*x-t)+.19*u0+.106*rx_kick()*(.64+.36*cos(3.*x+t));
        let h=q.y-wave;
        let curtain=noise(vec2f(36.*x+3.*u0,2.*sin(t)));
        let height=.21+.25*rx_bass()+.13*rx_kick();
        let light=exp(-abs(h)*select(31.,1./height,h>0.));
        col+=mix(a,b,smoothstep(.03,.29,h))*(.01+.102*curtain*curtain)*light;
    }
    let hill=.025+.57*pow(min(1.,abs(q.x)*.7),2.)*fbm(vec2f(3.*q.x,4.1));
    col=mix(vec3f(.002,.005,.012),col,smoothstep(hill,hill+.008,q.y));
    if y<0. {col=col*.62+a*(.009+.034*tide.y);}
    return vec4f(max(col, vec3f(0.)), 1.);
}
