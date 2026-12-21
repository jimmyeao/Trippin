// @title Rose Glass
// @bloom 0.24
// Sunlight travels over stained glass while a bright ring swells to the beat.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=travel_frame(in.uv,vec2f(.31*sin(t),.09*cos(2.*t)));
    let r=length(p);
    let st=rot(t)*p;
    let phi=angle(st);
    let a=show_tint(vec3f(.038,.19,.89),.69);
    let b=show_tint(vec3f(1.,.104,.013),.09);
    let env=tnoise(vec3f(st*.93,.29));
    var col=vec3f(.006,.004,.012)+a*.058*bell(r);
    let frame=abs(fract(phi*12./TAU+.5)-.5)*TAU/12.;
    let q=r*vec2f(cos(frame),sin(frame));
    let foil=length((q-vec2f(.514,.0))*vec2f(.51,1.));
    let outer=length(q-vec2f(.697,.0));
    let centre=length(q-vec2f(.234,0.));
    let light=.42+.31*cos(phi*6.+m)+.26*env.a;
    let grain=.28+.83*env.g;
    let edge=min(abs(foil-.113),min(abs(outer-.128),abs(centre-.082)));
    let border=min(abs(r-.843),abs(r-.886));
    let petal=select(b,a,foil<.113);
    let hull=min(edge,min(border,abs(r-.148)));
    let tiles=mix(petal,b,step(outer,.128)*.8);
    let window=tiles*(.17+light)*grain*(.27+.73*smoothstep(.003,.032,hull));
    col+=window*(1.-smoothstep(.843,.851,r));
    col+=vec3f(1.,.63,.24)*soft_line(hull,.0043)*.76;
    col+=a*bell((r-.65-.126*rx_kick())*22.)*(.24+light);
    col+=b*bell(r*6.)+.93*soft_line(r-.102-.059*rx_kick(),.012)*b;
    col+=a*pow(abs(cos(phi*12.+m)),12.)*bell((r-.88)*4.)*.32;
    return vec4f(max(col, vec3f(0.)), 1.);
}
