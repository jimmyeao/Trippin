// @title Through Bore
// @bloom 0.24
// A drilled chrome ball rolls on two axes as its openings flex to the kick.
// @heavy
fn surface(p:vec3f, t:f32, k:f32) -> f32 {
    let a=rot(.51*sin(t))*p.xy;
    let st=rot(2.*t)*vec2f(a.x,p.z);
    let q=vec3f(st.x,a.y,st.y);
    let pos=abs(q);
    let corner=length(pos)-.798;
    let holes=length(pos.xy)-.301-.066*k;
    let tunnel=min(length(pos.yz),length(pos.xz))-.299-.064*k;
    let cut=max(corner,-min(holes,tunnel));
    return length(vec2f(max(0.,corner+.05),max(0.,.05-min(holes,tunnel))))+min(0.,cut+.05)-.05;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let k=rx_kick();
    let uv=1.06*travel_frame(in.uv,vec2f(.31*cos(t),.063*sin(2.*t)));
    let key=show_tint(vec3f(.009,.81,.55),.49);
    let ro=vec3f(0.,0.,-3.35);
    let rd=normalize(vec3f(uv,3.6));
    let b=dot(ro,rd);
    let disc=b*b-dot(ro,ro)+1.12;
    var col=vec3f(.002,.009,.013)+key*.1*bell(length(uv)*1.87);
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
                let coat=studio(rf,key);
                let inner=1.-smoothstep(.66,.788,length(p));
                let bands=soft_line(fract(9.*length(p)-u.clock4.y*.25)-.5,.068);
                col=coat*(.21+.66*rim)*ao+key*inner*(.13+.96*bands)+key*rim*.47;
                break;
            }
            travel+=.89*d;
            if travel> -b+span {break;}
        }
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
