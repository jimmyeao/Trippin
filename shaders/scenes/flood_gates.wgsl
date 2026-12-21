// @title Flood Gates
// @bloom 0.24
// A flight skims the water through fixed gates whose inner lights reach higher on the bass.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let uv=centred(in.uv)*vec2f(1.,-1.);
    let a=show_tint(vec3f(.039,.29,.74),.6);
    let ice=vec3f(.53,.85,1.);
    let y=uv.y+.21+.096*cos(t);
    let noiseUV=vec2f(uv.x*.78,y*9.)+vec2f(.41*sin(t),.18*cos(t));
    let ripple=tnoise(vec3f(noiseUV,.16)).gb-.44;
    let p=vec2f(uv.x+.17*sin(t),abs(y))+select(ripple*.16*min(-y*4.,1.),vec2f(0.),y>0.);
    let fog=tnoise(vec3f(p*.46,.22*cos(t))).g;
    var col=a*(.11+.28*fog)+ice*.29*bell(length(p)*6.);
    for(var i=19;i>=0;i--){
        let z=(f32(i)+1.-fract(u.clock4.x*.25))*1.7;
        let q=vec2f(p.x*z+.48*sin(t),p.y*z);
        let edge=max(abs(q.x)-1.54,q.y-2.36);
        let fade=exp(-z*.111);
        let concrete=vec3f(.021,.039,.077)*(.37+fog);
        let side=smoothstep(-.02,.014,edge)*(1.-smoothstep(.31,.35,edge));
        col=mix(col,concrete,side*fade);
        let meter=smoothstep(-.09,.08,.54+1.65*rx_bass()+.45*rx_kick()-q.y);
        col+=ice*soft_line(edge,.025+.004*z)*fade*(.11+meter);
        col+=a*soft_line(edge-.27,.02+.005*z)*fade*.46;
        col+=a*.25*bell(edge*3.)*fog*fade;
    }
    if y<0. {col*=.44+.36*ripple.y;}
    return vec4f(max(col, vec3f(0.)), 1.);
}
