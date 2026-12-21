// @title Velour
// @bloom 0.24
// A velvet sculpture rolls through the frame while its folds breathe with the drums.
// @heavy
fn surface(p:vec3f, t:f32, k:f32) -> f32 {
    let q=vec3f(rot(t)*p.xy,p.z);
    let w=vec3f(rot(2.*t)*q.yz,q.x)*9.;
    let folds=sin(w.x)*cos(w.y)+sin(w.y)*cos(w.z)+sin(w.z)*cos(w.x);
    return length(q)-.694-.052*k+(.081+.024*k)*folds;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let k=rx_kick();
    let uv=1.07*travel_frame(in.uv,vec2f(.37*cos(t),.044*sin(2.*t)));
    let key=show_tint(vec3f(.38,.002,.135),.93);
    let ro=vec3f(0.,0.,-3.35);
    let rd=normalize(vec3f(uv,3.6));
    let b=dot(ro,rd);
    let disc=b*b-dot(ro,ro)+1.12;
    var col=vec3f(.005,.001,.006)+key*.071*bell(uv.y+.41);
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
                let pile=pow(1.-clamp(dot(n,-rd),0.,1.),1.38);
                let light=max(0.,dot(n,normalize(vec3f(-.46,.75,-.3))));
                let thread=.4+.6*tnoise(p*6.).a;
                col=key*(.12+.72*light)*ao*ao+vec3f(.74,.13,.23)*pile*thread*(.15+.93*light);
                col+=key*rim*1.24;
                break;
            }
            travel+=.49*d;
            if travel> -b+span {break;}
        }
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
