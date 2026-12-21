// @title Opal Eye
// @bloom 0.24
// A glass eye scans the frame with a dilating pupil.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=travel_frame(in.uv,vec2f(.39*sin(t+.28*sin(m)),.18*cos(m)));
    let a=angle(p);
    let d=length(p);
    let pupil=.174+.105*rx_kick()+.086*rx_bass();
    let iris=.723+.027*rx_mids();
    let x=(d-pupil)/(iris-pupil);
    let fibre=vec2f(cos(a),sin(a));
    let strand=noise(fibre*91.+x*1.86);
    let thread=noise(fibre*187.+strand*2.);
    let cell=fbm(fibre*24.+x*3.+.83*cos(m));
    let inner=show_tint(vec3f(1.,.38,.036),.15);
    let outer=show_tint(vec3f(.018,.49,.57),.59);
    let ring=x+.19*(cell-.5)+.055*strand;
    let texture=.061+1.23*cell*cell*(.39+strand)+.21*thread;
    let shade=mix(inner,outer,smoothstep(.09,.49,ring))*texture;
    var col=shade*smoothstep(.0,.059,x)*(1.-smoothstep(.72,1.,x));
    col+=outer*(bell((x-.96)*44.)*.43+bell((d-iris-.023)*119.)*.23);
    col+=inner*bell((ring-.19)*28.)*.31;
    let reflection=length((p-vec2f(.24+.07*cos(t),-.28))*vec2f(1.,2.));
    col+=vec3f(.87,.94,1.)*(.89*bell(reflection*11.)+.27*bell(reflection*4.));
    col+=vec3f(.067,.125,.17)*bell(length(p+vec2f(.22,-.2))*2.5);
    col+=outer*.06*bell((d-.77)*6.)*(.1+strand);
    return vec4f(max(col, vec3f(0.)), 1.);
}
