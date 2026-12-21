// @title Quicksilver
// @bloom 0.24
// A school of chrome drops rolls across rippling metal, gathering and splitting on kicks.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=travel_frame(in.uv,vec2f(.34*sin(t),.21*cos(m)));
    var h=0.;
    for(var j=0;j<13;j++){
        let f=f32(j);
        let a=t*2.+f*2.4;
        let r=.104+.279*bell(f*.39)+.047*sin(m+f);
        let q=p-(.096*f+.18*rx_kick())*vec2f(cos(a),.69*sin(a+m))-.17*vec2f(sin(m+f),cos(2.*m+f));
        h+=exp(-dot(q,q)/(r*r));
    }
    let z=sqrt(max(.0,h-.34));
    let n=normalize(vec3f(-dpdx(z),dpdy(z),5./u.res_y));
    let r=reflect(vec3f(0.,0.,-1.),n);
    let steel=show_tint(vec3f(.057,.34,.77),.63);
    let plate=centred(in.uv)+.19*vec2f(cos(t),sin(t));
    let grain=tnoise(vec3f(plate*vec2f(.4,4.),.18)).b;
    let base=steel*(.019+.072*grain)*bell(plate.y+.35);
    let chrome=studio(r,steel)*(.53+.47*(1.-n.z));
    var col=mix(base,chrome,smoothstep(.34,.36,h));
    col+=steel*.26*bell((h-.33)*15.);
    return vec4f(max(col, vec3f(0.)), 1.);
}
