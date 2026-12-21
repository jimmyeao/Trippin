// @title Freight Lift
// @bloom 0.24
// A rolling flight down a freight shaft passes rows of bass-driven meters.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=centred(in.uv);
    let ro=vec3f(.39*cos(t),.37*sin(2.*t),0.);
    let rd=cam_ray(p,ro,vec3f(.2*sin(t),.37*cos(t),1.97),t,1.37);
    let a=show_tint(vec3f(.044,.76,.96),.49);
    let b=show_tint(vec3f(1.,.09,.034),.92);
    let side=(vec2f(1.)-sign(rd.xy)*ro.xy)/max(abs(rd.xy),vec2f(.0001));
    let z=min(side.x,side.y);
    let hit=ro+rd*z;
    let x=select(hit.x,hit.y,side.x<side.y);
    let y=hit.z+u.clock4.x*.5;
    let s=fract(y)-.5;
    let tile=vec2f(x*3.,2.*y);
    let uv=fract(tile)-.5;
    let bevel=max(abs(uv.x),abs(uv.y));
    let rand=hash21(fract(floor(tile)/128.)*128.);
    let steel=.029+.043*rand+.18*bell((bevel-.444)*51.);
    let lights=mix(a,b,.5+.5*sin(1.57*floor(2.*y)));
    let ring=bell((abs(s)-.44)*63.);
    let centre=abs(x);
    let panel=smoothstep(.031,.083,.5-bevel);
    let streak=bell((centre-.83)*19.);
    let display=(1.-smoothstep(.071,.079,abs(uv.y)))*step(.31,rand);
    let meter=1.-smoothstep(.0,.024,abs(uv.x)-.056-.27*rx_bass()-.093*rx_kick());
    let fog=exp(-max(0.,z-1.)*.25);
    var col=mix(a*.028,vec3f(.47,.62,.74)*steel*panel+lights*(ring*.79+.34*streak+display*meter),fog);
    col+=a*.77*soft_line(centre-.93,.017)*fog;
    col*=.89+.11*cos(uv.x*42.);
    return vec4f(max(col, vec3f(0.)), 1.);
}
