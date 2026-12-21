// @title Vein Stone
// @bloom 0.24
// The camera glides over an agate cross section and the bass flexes its bands.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=rot(.43*sin(t))*centred(in.uv)+vec2f(.87*cos(t),.62*sin(t));
    let a=show_tint(vec3f(.016,.52,.32),.51);
    let b=show_tint(vec3f(1.,.57,.125),.16);
    let n=tnoise(vec3f(p*.25,.34)).gba;
    let warp=tnoise(vec3f(.08*p+.19*n.xy,.57)).b;
    let distance=length(p*vec2f(.59,1.)+.46*(n.xy-.52));
    let phase=distance*18.+warp*24.+.41*sin(36.*distance)+1.67*rx_kick()*sin(3.*p.x+t);
    let veins=.5+.5*sin(phase);
    let layers=.5+.5*cos(phase*3.+.18*sin(phase*8.));
    let relief=veins*.13+layers*.047+.15*n.x;
    let normal=normalize(vec3f(dpdx(relief),dpdy(relief),2.5/u.res_y));
    let glare=studio(reflect(vec3f(0.,0.,-1.),normal),b);
    let gold=bell((veins-.93)*28.)+.29*bell((veins-.84)*64.);
    let crystal=tnoise(vec3f(p*4.,.69)).a;
    var col=a*(.032+.29*veins*layers+.1*n.y)*(.43+crystal)+glare*.058;
    col+=b*gold*(.25+glare+.4*crystal)+b*.36*bell((layers-.13)*33.)*veins;
    return vec4f(max(col, vec3f(0.)), 1.);
}
