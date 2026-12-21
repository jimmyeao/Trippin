// @title Pulse Jet
// @bloom 0.24
// A pulsar sweeps twin plasma jets across space while the bass opens their cones.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/8.;
    let p=travel_frame(in.uv,vec2f(.36*sin(t),.16*cos(2.*t)));
    let q=rot(.46*sin(t*2.)+.23)*p;
    let a=show_tint(vec3f(.04,.59,1.),.66);
    let b=show_tint(vec3f(.46,.028,1.),.82);
    let d=length(q);
    var col=vec3f(.002,.003,.013)+deep_dust(p*18.+sin(t))*.68;
    let disk=vec2f(q.x,q.y*4.);
    let r=length(disk);
    let arms=sin(5.*angle(disk)+13.*r-3.*m);
    col+=b*(.067+.68*bell(arms*2.))*bell((r-.57)*3.);
    for(var i=0;i<7;i++){
        let f=f32(i)/6.;
        let y=abs(q.y);
        let width=.022+y*(.045+.15*rx_kick());
        let x=q.x+q.y*(.15*sin(m-y*6.+6.*f)+.19*sin(m));
        let dust=tnoise(vec3f(q*vec2f(1.8,.59),f+.15*sin(m))).g;
        col+=mix(a,b,f)*bell(x/width)*(.16+.69*dust)*exp(-y*1.39);
    }
    let rad=.162+.036*rx_bass();
    if d<rad {
        let n=vec3f(q,sqrt(rad*rad-d*d))/rad;
        col=studio(reflect(vec3f(0.,0.,-1.),n),a)*.64;
    }
    col+=a*(2.2*soft_line(d-rad,.013)+bell(d*3.)*.13);
    return vec4f(max(col, vec3f(0.)), 1.);
}
