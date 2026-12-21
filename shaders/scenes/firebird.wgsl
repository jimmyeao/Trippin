// @title Firebird
// @bloom 0.22
// A firebird looks into each bank. Its shoulders lead the wingbeat and the tips trail behind.

// A feather has a curved shaft, a tapered vane and fine oblique barbs.
// Keep both ends attached even when the wings cross the horizontal.
fn feather(p:vec2f, base:vec2f, tip:vec2f, curl:f32, width:f32) -> vec2f {
    let axis=tip-base;
    let d=p-base;
    let len2=max(.0001,dot(axis,axis));
    let v=clamp(dot(d,axis)/len2,0.,1.);
    let arc=4.*v*(1.-v);
    let x=dot(d,vec2f(-axis.y,axis.x))*inverseSqrt(len2)-curl*arc;
    let vane=width*arc*(1.27-.77*v)+.001;
    let rib=.67+.33*cos(104.*v-67.*abs(x));
    let spread=bell(x/vane);
    let core=soft_line(x,.004+.002*arc);
    return vec2f(spread*(rib+.17)+.22*bell(x/(2.*vane)),core)*smoothstep(.0,.11,arc);
}

@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let path=u.clock4.x*TAU/32.;
    let flap=u.clock4.z*TAU/4.;
    let steer=cos(path+.32);
    let bob=-.079*sin(flap-.61);
    let glide=.65+.35*cos(2.*path);
    let sweep=vec2f(.264*sin(path),-.02+.079*sin(path*2.)+bob*.54);
    let zoom=mix(1.99,1.48,smoothstep(1.,1.76,aspect()));
    let p=rot(.233*steer)*travel_frame(in.uv,sweep)*(zoom+.064*cos(path*2.));
    let fire=show_tint(vec3f(1.,.063,.002),.04);
    let gold=show_tint(vec3f(1.,.48,.019),.19);
    let sky=centred(in.uv);
    let drift=vec2f(.113*sin(path),u.clock4.x/32.);
    let haze=tnoise(vec3f(.19*sky-drift,.31));
    var col=fire*(.004+bell(length(p)*1.04)*haze.r*.51);
    col+=fire*deep_dust(sky*12.+vec2f(sin(path),-u.clock4.z*.5))*.89;
    col+=gold*deep_dust(sky*5.-drift*7.)*.27;

    // The wrist rises first. The outer flight feathers flex a fraction
    // of a stroke later. Hits fan the trailing edge without changing phase.
    let side=select(-1.,1.,p.x>0.);
    let q=vec2f(abs(p.x),p.y);
    let beat=flap+.18*steer*side;
    let wrist=vec2f(.56+.081*cos(beat),.23+.262*glide*sin(beat));
    let shoulder=vec2f(.043,.079);
    let tipLift=.95*glide*sin(beat-.83)-.245;
    let fan=.062*rx_kick()+.081*rx_bass();
    for(var j=0;j<22;j++){
        let u0=f32(j)/21.;
        let root=mix(shoulder,wrist,u0)+vec2f(0.,.049*sin(PI*u0));
        let spread=.92+.092*cos(beat-.53)-.074*side*steer;
        let tip=vec2f(.16+1.52*spread*pow(u0,.79),
            -.32+(.76+tipLift)*u0*u0-.11*sin(PI*u0)-fan*(1.-u0));
        let plumage=feather(q,root,tip,.077*sin(PI*u0)-.083*u0,.035+.032*u0);
        let hue=mix(fire,gold,u0*u0);
        col+=hue*(plumage.x*.32+.87*plumage.y);
        let cover=feather(q,root,mix(root,tip,.50),.035,.038);
        col+=fire*.23*cover.x+gold*.48*cover.y;
    }
    col+=gold*feather(q,shoulder,wrist,.052,.056).x;
    for(var j=0;j<11;j++){
        let f=f32(j)*.2-1.;
        let y=clamp(-p.y,0.,1.2);
        let x=p.x-f*(.042+.24*y*y)+.16*y*cos(path-2.*y)+.05*y*sin(flap-5.*y);
        let len=1.14-.43*abs(f)+.07*rx_mids();
        col+=mix(gold,fire,abs(f))*soft_line(x,.021-.012*y)*smoothstep(.02,.19,y)*(1.-smoothstep(.26,len,y));
    }
    // Neck bends ahead of the bank. Beak, eye and swept crest share
    // the skull frame, with a small pitch correction on the downstroke.
    let gaze=sin(2.*path+.61)*.45+.53*steer;
    let skull=vec2f(.128*gaze,.246+.033*cos(flap-.43));
    let h=rot(.28*gaze+.124*cos(flap))* (p-skull);
    col+=gold*.78*feather(p,vec2f(0.,-.17),skull,-.045*gaze,.087).x;
    col+=fire*.93*bell(length(p*vec2f(1.,.43))*8.);
    for(var j=0;j<6;j++){
        let f=f32(j)*.2;
        let tip=vec2f((f-.5)*.21-.18*gaze,.14+.1*sin(PI*f));
        col+=fire*.62*feather(h,vec2f(0.,.017),tip,.069*gaze,.013).x;
    }
    let head=length(h*vec2f(.88,1.08));
    col=mix(col,gold*(.64+.62*bell(head*14.)),1.-smoothstep(.071,.096,head));
    let beak=vec2f(.127*gaze,.0);
    let bill=feather(h,vec2f(.026*gaze,-.02),beak+vec2f(.09*gaze,-.083),.031*gaze,.033);
    col+=vec3f(1.,.35,.027)*bill.x+gold*bill.y;
    col=mix(col,fire*.21,clamp(.81*bill.x*step(h.y,-.026),0.,1.));
    for(var j=0;j<2;j++){
        let s=f32(j)*2.-1.;
        let eye=rot(.27*s)*(h-vec2f(.032*gaze+s*.039,.014));
        let slit=length(eye*vec2f(.58,1.));
        col=mix(col,vec3f(.019,.002,.001),bell(slit*66.)*smoothstep(-.82,-.23,s*gaze));
    }
    return vec4f(col,1.);
}
