// @title Vermilion Moon
// @bloom 0.24
// A full moon crosses layered hills as leaves bend to the drum.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let moon=p-vec2f(.51*aspect()*cos(t),.24+.14*sin(t));
    let r=length(moon);
    let red=show_tint(vec3f(1.,.085,.027),.12);
    let paper=vec3f(.97,.66,.37);
    let mist=fbm(p*1.5+vec2f(sin(t),cos(t)));
    var col=red*(.028+.16*mist+.74*bell(r*1.9))+paper*(.048*mist+.026);
    let disk=.365+.036*rx_bass();
    col=mix(col,paper*(.64+.35*mist),1.-smoothstep(disk,disk+.005,r));
    for(var j=0;j<5;j++){
        let f=f32(j);
        let q=p+vec2f(.19*(f+1.)*sin(t),0.);
        let ridge=.51*fbm(vec2f(q.x*1.6,f*7.))-.33-.148*f;
        col=mix(col,red*.058*(4.-f)+.004,smoothstep(-.008,.008,ridge-p.y));
    }
    for(var j=0;j<9;j++){
        let f=f32(j);
        let s=select(1.,-1.,j%2==0);
        let x=.05+.52*hash21(vec2f(f,7.));
        let q=rot(s*(x-.28+.048*sin(t+f)))*vec2f(p.x-s*(.81*aspect()+x-.17)+.23*sin(t+f*.23),p.y);
        let y=q.y*2.1+f;
        let z=fract(y)-.5;
        let stem=abs(q.x)-.022-.017*x-.01*bell(z*23.);
        let leaf=rot(.71*s+.13*sin(m+f)+.14*rx_kick())*vec2f(q.x,z*.47);
        let ink=min(stem,length(leaf*vec2f(.13,1.))-.023);
        col=mix(col,vec3f(.003,.001,.002),1.-smoothstep(0.,.005,ink));
    }
    for(var j=0;j<4;j++){
        let f=f32(j);
        let g=p*(2.3+f)+vec2f(-u.clock4.x*.25,sin(m+f)*.31+u.clock4.z*.125);
        let h=hash22(floor(g));
        let leaf=rot(3.*m+h.x*6.)*(fract(g)-.24-.52*h);
        col+=red*bell(length(leaf*vec2f(.42,1.))*29.)*smoothstep(.54,.89,h.x);
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
