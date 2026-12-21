// @title Thin Film
// @bloom 0.24
// Oil currents carry thin rainbow fringes across the frame and the kick changes their depth.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=centred(in.uv);
    let current=vec2f(.51*sin(t),.31*cos(t));
    var q=rot(.3*sin(t))*p*.59+current;
    for(var j=1;j<=6;j++){
        let f=f32(j);
        let a=f*1.42;
        q+=vec2f(sin(q.y*a+m),cos(q.x*a-t))/(f*3.8);
    }
    let flow=tnoise(vec3f(q*.32,.3+.12*sin(m)));
    let wave=flow.b+.097*sin(5.*q.x+q.y+m)+.064*rx_kick()*sin(6.*q.y+t);
    let thickness=wave*46.+.51*flow.r;
    let fringe=.5+.5*cos(thickness*vec3f(1.,1.26,1.52)+vec3f(.3,1.,2.));
    let n=normalize(vec3f(-dpdx(wave),dpdy(wave),2./u.res_y));
    let reflectance=studio(reflect(vec3f(0.,0.,-1.),n),show_tint(vec3f(.25,.38,.99),.32));
    let lacquer=.24+.76*bell((wave-.57)*7.);
    var col=(.009+fringe*fringe)*(.052+.83*reflectance)*lacquer;
    col+=.048*reflectance*bell(sin(thickness*2.7)*8.);
    return vec4f(max(col, vec3f(0.)), 1.);
}
