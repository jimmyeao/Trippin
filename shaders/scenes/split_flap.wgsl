// @title Split Flap
// @bloom 0.24
// A diagonal ripple flips a wall of illuminated tiles in the wake of a travelling spot.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=rot(.27*sin(t))*centred(in.uv)*6.8;
    let focus=vec2f(6.*aspect()*sin(t),2.8*cos(m));
    let cell=floor(p);
    let q=fract(p)-.5;
    let d=length(cell-focus);
    let phase=.44*d+.33*cell.x+.21*cell.y-m*2.;
    let flip=1.39*sin(phase)+.36*rx_kick();
    let face=vec2f(q.x,q.y/max(.036,abs(cos(flip))));
    let uv=abs(face);
    let tile=length(max(uv-.409,vec2f(0.)))-.058;
    let a=show_tint(vec3f(.006,.62,.81),.55);
    let b=show_tint(vec3f(1.,.056,.062),.93);
    let glass=mix(a,b,.5+.5*cos(d*.67+m));
    let line=bell((d-2.4-2.2*rx_kick())*.81);
    let edge=bell((tile+.023)*47.);
    let shine=bell((sin(flip)-.38)*5.);
    let ceramic=glass*(.06+.24*line+.19*edge+.26*shine)+vec3f(.025,.054,.11)*shine;
    let quarter=select(1.,-1.,hash21(cell)>.5);
    let arc=abs(length(face-vec2f(.46,.46*quarter))-.61);
    let mark=1.-smoothstep(.083,.099,arc);
    var col=vec3f(.004,.006,.011)+glass*.067*line;
    col=mix(col,ceramic+glass*mark*(.23+.76*line),1.-smoothstep(-.02,.008,tile));
    col+=.17*glass*bell(q.y*37.)*bell(tile*19.);
    return vec4f(max(col, vec3f(0.)), 1.);
}
