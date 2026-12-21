// @title Ice Shepherd
// @bloom 0.24
// A ringed planet rolls across the stars and its ice bands lift on bass hits.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=travel_frame(in.uv,vec2f(.34*sin(t),.092*cos(2.*t)));
    let q=rot(.32+.29*sin(t*.5))*p;
    let light=normalize(vec3f(cos(t),.41,sin(t)));
    let r=.537+.044*rx_bass();
    let a=show_tint(vec3f(1.,.53,.17),.23);
    let b=show_tint(vec3f(.13,.29,.86),.78);
    let d=length(q);
    var col=b*(.007+.052*bell(d))+.79*deep_dust(centred(in.uv)*16.+vec2f(sin(t),cos(t)));
    let lift=.24+.13*sin(t)+.054*rx_kick();
    let ring=vec3f(q.x,q.y,-q.y/lift);
    let radius=length(ring);
    if d<r {
        let n=vec3f(q,sqrt(r*r-d*d))/r;
        let swirl=tnoise(n*.32+vec3f(cos(t),0.,sin(t))*.11);
        let h=n.y+.097*swirl.g+.013*sin(n.x*13.+m);
        let gas=tnoise(vec3f(h*1.43,h*.34,.42)).b;
        let bands=.63+.21*sin(h*72.)+.106*sin(h*151.);
        let surface=mix(b,a,smoothstep(.42,.63,gas))*bands;
        col=surface*(.036+.9*max(0.,dot(n,light)))+b*.41*pow(1.-n.z,3.);
    }
    if radius>.69 && radius<1.23 && (d>=r || ring.z>0.) {
        let ice=.27+.73*noise(vec2f(radius*147.,.37));
        let gap=smoothstep(.013,.026,abs(radius-.957-.027*rx_kick()));
        let shadow=smoothstep(-.03,.04,length(cross(ring,light))-r);
        let shade=select(.08+.92*shadow,1.,dot(ring,light)>0.);
        let fade=smoothstep(.69,.77,radius)*(1.-smoothstep(1.11,1.23,radius));
        col=mix(col,(a+.24)*shade*ice,fade*gap);
    }
    col+=a*.126*bell((d-r)*16.)*max(0.,dot(q,light.xy)/r);
    return vec4f(max(col, vec3f(0.)), 1.);
}
