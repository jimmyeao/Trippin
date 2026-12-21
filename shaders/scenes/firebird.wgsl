// @title Firebird
// @bloom 0.15
// A phoenix banks across a field of embers as the kick raises its wings.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/8.;
    let screen=centred(in.uv);
    let p=mix(1.68,1.24,smoothstep(.78,1.6,aspect()))*rot(.13*cos(t))*travel_frame(in.uv,vec2f(.26*sin(t),-.06+.044*sin(m)));
    let a=show_tint(vec3f(1.,.087,.006),.04);
    let b=show_tint(vec3f(1.,.64,.042),.19);
    let dust=tnoise(vec3f(screen*.28+vec2f(.16*sin(t),u.clock4.y*.03125),.32)).r;
    var col=a*bell(length(p)*1.34)*dust*.37+a*deep_dust(screen*13.+vec2f(sin(t),u.clock4.z*.25));
    let q=vec2f(abs(p.x),p.y);
    let span=.18*sin(m)+.16*rx_kick();
    for(var j=0;j<19;j++){
        let u0=f32(j)/18.;
        let lift=.95-.94*u0+span;
        let tip=vec2f(1.45-.76*u0,lift-.34*u0);
        let root=vec2f(.037,.046-.21*u0);
        let axis=tip-root;
        let v=clamp(dot(q-root,axis)/dot(axis,axis),0.,1.);
        let d=q-mix(root,tip,v);
        let offset=(.16-.32*u0)*sin(PI*v)+.033*sin(6.*v+m)*v*(1.-v);
        let side=abs(dot(d,normalize(vec2f(-axis.y,axis.x)))-offset);
        let w=.003+.012*sin(v*PI)+.006*rx_bass();
        let filament=soft_line(side,w*.47)+.36*soft_line(side,w*1.8);
        let shaft=filament*smoothstep(0.,.21,v)*(1.-smoothstep(.79,1.,v));
        let hue=mix(b,a,u0);
        col+=hue*shaft*(.44+.79*v);
    }
    for(var j=0;j<9;j++){
        let f=f32(j)-4.;
        let y=-p.y-.12;
        let x=f*(.013+.035*y)+.087*y*sin(m+4.*y);
        let h=.84-.087*abs(f);
        col+=mix(a,b,.53)*soft_line(p.x-x,.012)*(1.-smoothstep(.0,h,y))*smoothstep(-.14,.04,y);
    }
    let head=p-vec2f(.028,.212);
    let beak=length((p-vec2f(.096,.216))*vec2f(.47,1.));
    col+=b*bell(beak*46.);
    for(var j=0;j<5;j++){
        let f=f32(j);
        let u0=clamp((p.y-.22)/(.21+.046*f),0.,1.);
        let crest=p.x+.043*f*u0*u0+.044*sin(PI*u0);
        col+=a*soft_line(crest,.011)*sin(PI*u0);
    }
    col+=b*(bell(length(head*vec2f(1.,.54))*16.)+.45*bell(length(p)*6.));
    col+=a*bell(length(p*vec2f(1.,.39))*9.);
    col*=1.-.92*bell(length((p-vec2f(.046,.231))*vec2f(.55,1.))*83.);
    return vec4f(max(col, vec3f(0.)), 1.);
}
