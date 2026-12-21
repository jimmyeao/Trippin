// @title Phase Stack
// @bloom 0.24
// Interleaved plates turn and separate against a travelling stripe of LEDs.
// @heavy
fn surface(p:vec3f, t:f32, k:f32) -> f32 {
    let q=vec3f(rot(.34*sin(t))*p.xy,p.z);
    let spacing=.139+.029*k;
    let layer=clamp(round(q.y/spacing),-4.,4.);
    let st=rot(t*2.+layer*(.24+.136*sin(t)))*q.xz;
    let b=abs(vec3f(st,q.y-layer*spacing))-vec3f(.465,.465,.036);
    return length(max(b,vec3f(0.)))+min(max(b.x,max(b.y,b.z)),0.)-.017;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let k=rx_kick();
    let uv=1.12*travel_frame(in.uv,vec2f(.32*sin(t),.065*sin(2.*t)));
    let key=show_tint(vec3f(1.,.086,.018),.04);
    let ro=vec3f(0.,0.,-3.35);
    let rd=normalize(vec3f(uv,3.6));
    let b=dot(ro,rd);
    let disc=b*b-dot(ro,ro)+1.12;
    var col=vec3f(.004,.001,.003)+key*.13*bell(length(uv)*1.6);
    if disc>0. {
        let span=sqrt(disc);
        var travel=-b-span;
        for(var j=0;j<62;j++){
            let p=ro+rd*travel;
            let d=surface(p,t,k);
            if d<.0013 {
                let e=vec2f(.0019,0.);
                let g=vec3f(surface(p+e.xyy,t,k),surface(p+e.yxy,t,k),surface(p+e.yyx,t,k))-d;
                let n=g*inverseSqrt(max(dot(g,g),1e-14));
                let rf=reflect(rd,n);
                let rim=pow(1.-clamp(dot(-rd,n),0.,1.),3.);
                let ao=clamp(surface(p+n*.112,t,k)*8.93,.19,1.);
                let y=(rot(.34*sin(t))*p.xy).y;
                let mask=bell(9.*(fract(y/(.139+.029*k)+.5)-.5));
                let leds=.5+.5*cos(y*16.+m*3.+p.x*3.);
                col=studio(rf,key)*(.082+.43*rim)+key*mask*(.17+.93*leds);
                col*=.24+.76*ao;
                break;
            }
            travel+=.74*d;
            if travel> -b+span {break;}
        }
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
