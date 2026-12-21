// @title Ridge Runner
// @bloom 0.24
// The camera sweeps along distant ridges while the kick lifts valley fog.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/64.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let sun=p-vec2f(aspect()*.68*sin(2.*t),.39+.18*cos(2.*t));
    let a=show_tint(vec3f(1.,.24,.048),.1);
    let b=show_tint(vec3f(.078,.14,.43),.72);
    let ray=angle(sun);
    let haze=tnoise(vec3f(p*.27,.27)+vec3f(.32*sin(t),0.,0.)).gba;
    let shafts=.31+.69*noise(vec2f(19.*cos(ray),5.*sin(ray)+cos(t)));
    var col=mix(a*.46,b*.17,smoothstep(.09,1.,p.y));
    col+=a*bell(length(sun)*1.45)*(.77+shafts*.43)+vec3f(1.4,.82,.38)*bell(length(sun)*10.);
    col*=.44+1.05*haze.y;
    for(var j=0;j<8;j++){
        let f=f32(j)/7.;
        let x=p.x*(1.08-.38*f)+sin(t)*(.43+2.9*f*f);
        let base=vec2f(x,14.*f);
        let ridge=1.-abs(2.*fbm(base)-1.);
        let y=.31-.93*f+.88*(ridge-.61)+.16*noise(base*3.);
        let face=.05+.53*smoothstep(.41,.63,noise(base*3.+p.y*.24));
        let shadow=b*(.39-.37*f)*face+.003;
        let bank=bell((p.y-y+.14)*6.)*(.14+.48*haze.z+.16*rx_mids());
        let mist=mix(b,a,.73*bell(sun.x))*(.28+.23*shafts)*bank;
        col=mix(col,shadow+mist*(1.-f),1.-smoothstep(y,y+.006,p.y));
        col+=mist*(.17+.21*rx_kick())*bell((p.y-y+.15+.075*rx_kick())*7.);
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
