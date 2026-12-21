// @title Prism Lance
// @bloom 0.24
// A floating cut crystal twists in the bass and rocks through the light.
// @heavy
fn surface(p:vec3f, t:f32, k:f32) -> f32 {
    let q=vec3f(rot(.49*sin(t))*p.xy,p.z);
    let pitch=.97+.25*sin(t*2.)+.39*k;
    let f=rot(3.*t+pitch*q.y)*q.xz;
    let cut=max(abs(f.x)*.866+.5*abs(f.y),abs(f.y));
    let sides=cut+.31*abs(q.y)-.363;
    let ends=abs(q.y)-.743;
    return max(sides,ends)-.014;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let k=rx_kick();
    let uv=travel_frame(in.uv,vec2f(.42*sin(t),.08*cos(2.*t)));
    let key=show_tint(vec3f(.032,.28,.9),.61);
    let ro=vec3f(0.,0.,-3.35);
    let rd=normalize(vec3f(uv,3.6));
    let b=dot(ro,rd);
    let disc=b*b-dot(ro,ro)+1.12;
    var col=vec3f(.004,.011,.037)+key*.14*bell(uv.x*2.)+.25*deep_dust(uv*18.);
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
                let rays=refract(rd,n,.68);
                // Reflected strips on the back facets split slightly by wavelength.
            let back=p+rays*(.91-.73*abs(p.y));
            let f=rot(3.*t+back.y)*back.xz;
            let face=abs(f.x*.866+.5*f.y)-abs(f.y);
            let edge=face+vec3f(.011,0.,-.011);
            let dispersion=exp(-740.*edge*edge);
                let core=bell((f.x-.13*sin(m))*7.);
                let shine=studio(rf,key);
                col=shine*(.19+.73*rim)+dispersion*.87+key*(rim+.061+.49*core);
                col+=vec3f(.12,.61,1.)*bell(16.*(p.y-.55*sin(m)))*(.1+rim);
                break;
            }
            travel+=.62*d;
            if travel> -b+span {break;}
        }
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
