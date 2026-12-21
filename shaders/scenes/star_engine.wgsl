// @title Star Engine
// @bloom 0.24
// A moving star sheds curved plasma streamers and sends a pulse down every ray.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/8.;
    let p=travel_frame(in.uv,vec2f(.46*cos(t),.24*sin(2.*t)));
    let r=length(p);
    let a=show_tint(vec3f(.054,.33,1.),.65);
    let b=show_tint(vec3f(.75,.016,.49),.97);
    let pulse=rx_kick();
    let r0=.141+.064*pulse;
    let phi=angle(p)+1.87*log(1.+r)+.27*sin(4.*r+m);
    let radial=vec2f(cos(phi),sin(phi));
    var col=vec3f(.003,.001,.009)+.31*deep_dust(centred(in.uv)*16.+sin(t));
    for(var j=1;j<=5;j++){
        let f=f32(j);
        let axis=rot(t*f)*radial;
        let arc=noise(axis*(12.+f*5.)+vec2f(.19*r,.08*r));
        let waves=.51+.49*sin(22.*r-2.*m+7.*arc);
        let filaments=pow(arc,7.)*exp(-r*(1.9-.8*pulse));
        let c=mix(a,b,.5+.5*cos(phi*3.+m+f));
        col+=c*filaments*(.76+2.31*waves);
        let particle=fract(r*.88-u.clock4.x*.25+f*.17);
        col+=c*bell((particle-.5)*32.)*filaments*1.84;
    }
    let pulseRing=bell((r-.19-.76*(1.-pulse))*26.);
    col+=a*(2.41*soft_line(r-r0,.014)+.54*bell(r*3.)+.31*pulseRing*pulse);
    col=mix(col,vec3f(.003,.001,.009)+b*.083*bell(r*8.),1.-smoothstep(r0-.014,r0,r));
    return vec4f(max(col, vec3f(0.)), 1.);
}
