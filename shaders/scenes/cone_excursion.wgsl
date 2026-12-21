// @title Cone Excursion
// @bloom 0.24
// A moving close-up follows the kick-driven excursion of a single woofer.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=1.22*travel_frame(in.uv,vec2f(.32*sin(t),.089*cos(2.*t)));
    let q=rot(.17*sin(m))*p*vec2f(1.+.138*sin(t),1.);
    let r=length(q);
    let d=angle(q);
    let copper=show_tint(vec3f(1.,.24,.032),.14);
    let blue=show_tint(vec3f(.032,.29,.74),.65);
    let k=rx_kick();
    let weave=tnoise(vec3f(q*4.,.42)).g;
    let cone=smoothstep(.312,.624,r);
    let surround=bell((r-.658)*24.);
    let cap=sqrt(max(.0,.091-r*r));
    let relief=1.02*cap+(.093+.28*k)*(1.-cone)+.083*surround+.007*bell((r-.744)*74.);
    let n=normalize(vec3f(dpdx(relief),-dpdy(relief),1.46/u.res_y));
    let rf=reflect(vec3f(0.,0.,-1.),n);
    let shell=studio(rf,blue);
    var col=vec3f(.004,.005,.012)+blue*.086*bell(r-.69);
    let bevel=bell((r-.736)*28.);
    let fabric=(.038+.104*weave)*(.72+.28*cos(r*244.));
    let face=shell*(.17+bevel*.67)*(.51+weave)+fabric*blue;
    col=mix(col,face,1.-smoothstep(.76,.773,r));
    col+=copper*(.56*soft_line(r-.307,.012)+.68*soft_line(r-.779,.007));
    let sector=fract((d+t)*64./TAU);
    let band=spec_eased(.5+.5*cos(d+t));
    let lit=smoothstep(.08,.18,sector)*(1.-smoothstep(.75,.85,sector));
    col+=mix(blue,copper,band)*lit*smoothstep(.815,.831,r)*(1.-smoothstep(.84+.18*band,.85+.18*band,r));
    let bolt=length(r*vec2f(cos(fract(d*8./TAU+.5)*PI/4.-PI/8.),sin(fract(d*8./TAU+.5)*PI/4.-PI/8.))-vec2f(.736,0.));
    col=mix(col,vec3f(.035,.046,.073)+.37*bell((bolt-.018)*445.),1.-smoothstep(.019,.024,bolt));
    return vec4f(max(col, vec3f(0.)), 1.);
}
