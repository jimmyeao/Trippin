// @title Dust Nursery
// @bloom 0.24
// An infant star cuts through a bank of dust and pushes out its inner rim.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=centred(in.uv);
    let v=vec2f(sin(t),cos(t));
    let star=p-vec2f(.54*aspect()*cos(t),.27*sin(2.*t));
    let r=length(star);
    let a=show_tint(vec3f(1.,.17,.068),.09);
    let b=show_tint(vec3f(.018,.43,.69),.65);
    var col=vec3f(.001,.003,.011)+.55*deep_dust(p*26.+v);
    col+=a*(bell(r*21.)*3.+bell(r*3.)*.82+bell(star.y*120.)*bell(star.x*2.));
    for(var j=0;j<9;j++){
        let f=f32(j)*.125;
        let q=rot(.43)*p*(.38-.16*f)+v*(.055+.14*f);
        let w=tnoise(vec3f(q*.67,f*.29));
        let warp=.17*w.gb+vec2f(.22,.035*sin(m+q.x*7.));
        let dust=tnoise(vec3f(q+warp,f*.27));
        let silk=tnoise(vec3f(q*3.+.21*dust.gb,f*.31));
        let cavity=r-.274-.137*rx_kick()-.31*silk.r-.59*(w.g-.35);
        let density=smoothstep(.31,.61,dust.b+.23*silk.r)*smoothstep(-.12,.24,cavity);
        let light=bell(cavity*3.8)+bell((q.y+.11)*7.)*.42;
        let colour=mix(b,a,light*.85);
        col=col*(1.-.41*density)+colour*density*(.025+.53*light)*silk.g;
    }
    col+=.54*deep_dust(p*9.+3.*v);
    return vec4f(max(col, vec3f(0.)), 1.);
}
