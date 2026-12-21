// @title Golden Recursion
// @bloom 0.24
// Triangular clusters separate and regroup as a wave of light climbs their faces.
// @heavy
fn surface(p:vec3f, t:f32, k:f32) -> f32 {
    let v=vec3f(p.y,rot(t)*p.xz);
    var q=vec3f(rot(.38*sin(2.*t))*v.xy,v.z);
    var size=.52;
    for(var i=0;i<4;i++){
        if q.x+q.y<0. {q=vec3f(-q.yx,q.z);}
        if q.x+q.z<0. {q=vec3f(-q.z,q.y,-q.x);}
        if q.y+q.z<0. {q=vec3f(q.x,-q.zy);}
        q-=vec3f(size*(.48+.086*k));
        size*=.5;
    }
    return (abs(q.x)+abs(q.y)+abs(q.z)-size*1.48)*.577-.009;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let k=rx_kick();
    let uv=travel_frame(in.uv,vec2f(.295*sin(2.*t),.04*cos(t)));
    let key=show_tint(vec3f(1.,.47,.052),.19);
    let ro=vec3f(0.,0.,-3.35);
    let rd=normalize(vec3f(uv,3.6));
    let b=dot(ro,rd);
    let disc=b*b-dot(ro,ro)+1.12;
    var col=vec3f(.008,.003,.001)+key*.079*bell(length(uv)*1.38);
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
                let face=.37+.63*max(0.,dot(n,normalize(vec3f(.53,.78,-.87))));
                let wave=bell((p.y-.61*sin(m))*11.);
                col=key*(.17*face+.8*wave)*ao+studio(rf,key)*(.48+.36*rim)*ao;
                break;
            }
            travel+=.84*d;
            if travel> -b+span {break;}
        }
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
