// @title Skyway Traffic
// @bloom 0.24
// A sideways flight passes towers whose neon signs fill to the music.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let p=centred(in.uv)*vec2f(1.,-1.);
    let lights=show_tint(vec3f(1.,.021,.18),.91);
    let glass=show_tint(vec3f(.034,.23,.86),.63);
    var col=glass*(.048+.27*bell((p.y-.13)*1.62));
    let sky=tnoise(vec3f(p*.14,.19+.1*sin(t))).g;
    col+=lights*sky*.26*bell(p.y-.14);
    for(var j=0;j<6;j++){
        let f=f32(j);
        let z=.21+.14*f;
        let x=(p.x+.33*sin(t))/z+u.clock4.x*(.0625+.03125*f);
        let id=fract(floor(x)/128.)*128.;
        let h=hash21(vec2f(id,f));
        let height=1.17*h-.147*f+.08;
        let v=(p.y-height)/z;
        let q=vec2f(fract(x)-.5,v);
        let grid=q*vec2f(12.,18.);
        let panes=fract(grid)-.5;
        let section=floor(grid);
        let lamp=hash21(section+vec2f(id*18.,f));
        let tint=mix(glass,lights,step(.47,h));
        let pane=1.-smoothstep(.19,.32,max(abs(panes.x),1.1*abs(panes.y)));
        let window=step(.69,lamp)*pane*(.22+.75*lamp);
        let signbar=soft_line(q.x-.19,.013)*(1.-smoothstep(.0,.08,-q.y-.19-.87*rx_bass()-.38*rx_kick()));
        let wall=vec3f(.002,.003,.012)+glass*.07*(1.-z)+tint*(.41*window+signbar);
        let mask=step(abs(q.x),.21+.22*h)*step(q.y,0.);
        col=mix(col,wall,mask);
    }
    for(var i=0;i<7;i++){
        let f=f32(i);
        let track=p.y+.11*f+.12-.1*sin(t+f);
        let q=fract(p.x*.21+u.clock4.x*.125+f*.37)-.5;
        let speed=.41+.41*rx_mids();
        col+=mix(lights,glass,f/7.)*bell(track*137.)*bell(q*9./speed)*1.3;
    }
    return vec4f(max(col, vec3f(0.)), 1.);
}
