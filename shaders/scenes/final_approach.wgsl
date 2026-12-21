// @title Final Approach
// @bloom 0.24
// A low flight banks over a runway as the bass draws longer reflections.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=rot(.095*sin(2.*t))*centred(in.uv)*vec2f(1.,-1.)+vec2f(.2*sin(t),.11);
    let blue=show_tint(vec3f(.013,.24,.99),.59);
    let amber=show_tint(vec3f(1.,.34,.03),.13);
    let haze=tnoise(vec3f(.24*p+.13*sin(t),.34));
    var col=blue*(.009+.19*bell(p.y*6.))*(.31+haze.b);
    col+=amber*.22*bell(p.y*12.)*bell((p.x-.32)*2.);
    if p.y < -.001 {
        let z=(.96+.26*cos(t))/-p.y;
        let x=p.x*z+.65*sin(2.*t);
        let dist=z+u.clock4.x*1.;
        let gravel=tnoise(vec3f(x*.39,dist*.25,.33)).b;
        let dash=1.-smoothstep(.21,.24,abs(fract(dist/4.)-.5));
        let edge=abs(x)-2.3;
        let fade=exp(-z*.045);
        let paint=soft_line(x,.035)*dash+soft_line(edge,.023);
        let paint2=bell((fract(dist*.0625)-.5)*13.)*step(abs(x),2.)*step(.23,abs(fract(x*1.7)-.5));
        col=mix(col,vec3f(.018,.022,.041)*gravel+(paint+paint2)*.33*gravel,fade);
        let lamp=abs(fract(dist*.5)-.5);
        let tail=.11+.21*rx_bass()+.11*rx_kick();
        let lights=blue*soft_line(edge,.047)+amber*soft_line(abs(x)-3.6,.072);
        col+=lights*fade*(2.4*bell(lamp*24.)+.43*bell(lamp/tail));
        col+=blue*bell(edge*1.36)*gravel*fade*.34;
        col+=amber*.76*soft_line(x,.016)*bell(lamp*14.)*fade;
    }
    col+=amber*.16*bell(p.y*42.)*noise(vec2f(p.x*191.,.4));
    return vec4f(max(col, vec3f(0.)), 1.);
}
