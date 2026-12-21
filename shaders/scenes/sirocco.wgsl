// @title Sirocco
// @bloom 0.24
// The view sweeps across dunes while bass lifts sand from each crest.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let orb=p-vec2f(.56*aspect()*sin(t),.21+.14*cos(t));
    let amber=show_tint(vec3f(1.,.34,.046),.13);
    let rust=show_tint(vec3f(.52,.04,.017),.94);
    let clouds=tnoise(vec3f(p*vec2f(.23,1.),.5)+vec3f(.23*sin(t),0.,0.)).b;
    var col=mix(amber*.7,rust*.13,smoothstep(.05,1.,p.y))*(.43+.93*clouds);
    col+=amber*.75*bell(length(orb)*2.6)+vec3f(1.,.65,.27)*(1.-smoothstep(.219,.225,length(orb)));
    for(var j=0;j<8;j++){
        let f=f32(j)*.125;
        let x=p.x+(.32+1.61*f*f)*cos(t);
        let wind=vec2f(x*.76,f*31.);
        let y=.12-1.13*f+.24*sin(x*2.+f*13.)+.04*noise(wind*3.);
        let h=y-p.y;
        let light=.5+.5*cos(2.*x+f*13.);
        let ridge=exp(-max(h,0.)*12.);
        let ripple=.5+.5*sin(92.*h+7.*sin(7.*x+f));
        let sand=rust*(.058+.26*light+.046*ripple)+amber*ridge*(.043+.34*light);
        col=mix(col,sand*(1.-.54*f),smoothstep(-.006,.002,h));
        let dust=tnoise(vec3f(x*.74,h*3.,.29*f)).r;
        col+=amber*dust*bell((h+.053*rx_kick())/(.053+.14*rx_bass()))*(.24+.65*light);
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
