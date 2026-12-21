// @title Rosewood Hush
// @bloom 0.18
// Six strings over a rosewood soundboard. Bands of colour
// move through a mosaic of abalone around the sound hole.

const RH_GOLD = vec3f(1.,0.55,0.214);
const RH_SILVER = vec3f(0.58,0.78,1.);
const RH_BLACK = vec3f(0.004,0.003,0.007);
fn rh_bell(x:f32) -> f32 {return exp(-x*x);}
fn rh_mask(d:f32,w:f32) -> f32 {return 1.-smoothstep(-w,w,d);}
fn rh_box(p:vec2f,b:vec2f,r:f32) -> f32 {
    let d = abs(p)-b+r;
    return length(max(d,vec2f(0.)))+min(0.,max(d.x,d.y))-r;
}

// Long open pores over broader, slowly bending growth rings.
fn rh_wood(p:vec2f) -> vec3f {
    let figure = tnoise(vec3f(p*vec2f(0.19,0.37),0.016));
    let y = p.y+0.089*figure.b+0.026*sin(3.*p.x+5.*p.y);
    let pores = tnoise(vec3f(0.28*p.x,6.7*y,0.35));
    let fibres = tnoise(vec3f(0.129*p.x,2.07*y,0.97));
    let burl = sin(61.*y+7.*fibres.b+3.*sin(13.*p.y+0.6*p.x));
    let dark = vec3f(0.037,0.004,0.005);
    let flame = vec3f(0.52,0.134,0.028);
    let base = mix(dark,flame,smoothstep(0.12,0.93,0.61*figure.g+0.35*fibres.g+0.11*burl));
    return base*(0.21+1.02*pores.a)*(0.31+0.88*fibres.b);
}

fn rh_rosette(p:vec2f,r:f32,t:f32,aa:f32) -> vec3f {
    let a = atan2(p.y,p.x+0.000001);
    let sector = a*72./TAU;
    let id = floor(sector);
    let x = fract(sector);
    let seed = hash22(vec2f(id,4.));
    let layer = tnoise(vec3f(p*2.4,0.69));
    let glint = sin(4.*a+11.*r+t+0.82*seed.x+layer.b);
    let dye = palette(0.55+0.36*sin(a*3.+t+layer.g));
    let pearl = mix(vec3f(0.024,0.61,0.56),dye*dye,smoothstep(-0.57,0.25,glint));
    let joint = smoothstep(0.,aa*21.+0.036,min(x,1.-x));
    let flake = 0.51+0.34*glint+0.73*layer.r*seed.y;
    let inlay = pearl*flake+RH_SILVER*rh_bell(4.*(glint+0.64))*layer.b;
    let band = abs(r-0.746);
    let key = 0.51+0.36*cos(2.*a+t)+0.31*rh_bell(4.*sin(a-0.45));
    let border = rh_mask(abs(band-0.065)-0.005,aa)+rh_mask(abs(band-0.108)-0.006,aa);
    let chevron = abs(fract(sector*2.+abs(band-0.086)*39.)-0.5);
    let braid = rh_mask(abs(band-0.086)-0.011,aa)*rh_mask(chevron-0.22,aa*30.);
    return mix(RH_BLACK,inlay*(0.18+0.82*joint),rh_mask(band-0.053,aa))
        +RH_GOLD*key*(border+0.65*braid);
}

fn rh_frets(p:vec2f,wood:vec3f,t:f32,aa:f32) -> vec3f {
    let x = -p.x-0.47;
    let neck = rh_box(vec2f(x-1.2,p.y),vec2f(1.2,0.483-0.032*x),0.034);
    let fret = log(max(0.87,1.+0.21*(x-0.073)))*17.2;
    let dx = abs(fract(fret+0.5)-0.5);
    let steel = RH_SILVER*(0.12+0.72*rh_bell(dx*27.)+0.98*rh_bell(6.*(p.y+0.22*sin(t+x))));
    var board = vec3f(0.018,0.011,0.013)+wood*0.17;
    board *= 1.-0.88*rh_bell(6.*dx);
    board = mix(board,steel,rh_mask(dx-0.054,3.6*aa));
    let pearl = length(vec2f((fract(fret)-0.5)*0.33,p.y));
    let marker = rh_mask(pearl-0.05,aa)*rh_mask(abs(fret-2.5)-0.5,aa);
    board += (0.34+0.48*wood)*RH_SILVER*marker;
    return board+vec3f(0.52,0.28,0.12)*rh_bell(98.*(neck+0.019));
}

fn rh_bridge(p:vec2f,wood:vec3f,t:f32,aa:f32) -> vec3f {
    let v = abs(p.y);
    let wing = rh_box(vec2f(p.x-1.36,p.y),vec2f(0.221+0.089*rh_bell(v*2.),0.816),0.073);
    let ridge = p.x-1.224-0.056*p.y;
    let saddle = rh_box(vec2f(ridge,p.y),vec2f(0.035,0.49),0.023);
    let grain = tnoise(vec3f(p.y*0.53,p.x*3.61,0.33));
    let ebony = vec3f(0.034,0.016,0.014)*(0.39+grain.r);
    var block = ebony+RH_SILVER*0.13*rh_bell(58.*(wing+0.022))*(1.+0.82*sin(9.*p.y+t));
    // The saddle has a rounded crown and sits in a narrow milled groove.
    let bone = (RH_GOLD*0.52+0.43*RH_SILVER)*(0.41+0.49*rh_bell(39.*(ridge+0.008))
        +0.26*rh_bell(185.*(ridge+0.016))+0.11*grain.g);
    block *= 1.-0.86*rh_mask(saddle-0.012,0.008);
    block = mix(block,bone,rh_mask(saddle,aa));
    return mix(wood*(1.-0.89*rh_mask(wing-0.046,0.065)),block,rh_mask(wing,aa));
}

fn rh_level(j:f32) -> f32 {
    let low = select(u.spec_e[0].z,u.spec_e[1].y,j>0.5);
    let mid = select(u.spec_e[2].x,u.spec_e[3].x,j>2.5);
    let high = select(u.spec_e[4].z,u.spec_e[6].x,j>4.5);
    return select(select(low,mid,j>1.5),high,j>3.5);
}

@fragment fn fs_main(in:VsOut) -> @location(0) vec4f {
    let t = u.clock4.y*TAU/64.;
    let m = u.clock4.z*TAU/32.;
    let portrait = aspect()<1.;
    let fit = select(min(1.,aspect()/1.49),min(0.67,aspect()/1.01),portrait);
    let aa = 1.54/(u.res_y*fit);
    let view = centred(in.uv)/fit;
    let roll = select(0.24,-1.43,portrait)+0.061*sin(t);
    let q = rot(roll)*view;
    let tilt = vec2f(0.37*sin(t),0.21*cos(t)-0.11);
    let p = q/max(0.68,1.+dot(q,tilt)*0.14)+vec2f(0.093*cos(t),0.041*sin(t));
    let r = length(p);
    let k = rx_kick();
    let wood = rh_wood(p);
    let gloss = rh_bell(5.*(p.x+0.51*p.y+1.38*cos(t)));
    let lacquer = wood*(0.71+0.62*cos(2.6*p.y+t))+0.13*gloss*RH_SILVER;
    var col = mix(lacquer,rh_rosette(p,r,t,aa),rh_mask(r-0.864,aa));
    let a = atan2(p.y,p.x+0.00001);
    let dye = palette(0.51+0.36*cos(a*2.+m));
    let reflection = dye*dye*rh_bell(14.*(r-0.583-0.068*k))*(0.51+0.34*cos(3.*a+t));
    let inner = length(p+0.08*tilt);
    let lip = rh_mask(r-0.614,aa)*(1.-rh_mask(inner-0.579,aa));
    let bore = RH_BLACK+reflection*(0.47+0.52*rh_bell((r-0.52)*13.))
        +lip*(wood*0.54+RH_GOLD*0.39*rh_bell((inner-0.593)*104.));
    col = mix(col,bore,rh_mask(r-0.616,aa));
    let fretPos = p-0.039*tilt;
    let neck = rh_box(fretPos+vec2f(1.67,0.),vec2f(1.2,0.483+0.032*(fretPos.x+0.47)),0.034);
    col = mix(col*(1.-0.85*rh_mask(neck-0.032,0.041)),rh_frets(fretPos,wood,t,aa),rh_mask(neck,aa));
    let bridgePos = p-0.052*tilt;
    col = rh_bridge(bridgePos,col,t,aa);

    // Independent transverse modes share a fixed termination on the
    // bone saddle. At each span draw the contact shadow first.
    // The strings rise above the bridge at the saddle and return to
    // the level of the pin heads behind it, even at an oblique view.
    let s = bridgePos-0.036*tilt*(1.-smoothstep(1.26,1.45,bridgePos.x));
    for (var idx=0;idx<6;idx++) {
        let j = f32(idx);
        let y = (j-2.5)*0.156;
        let along = 1.224+0.056*y-s.x;
        let level = rh_level(j);
        let amp = 0.008+0.066*k+0.037*level+0.012*rx_bass();
        let mode = sin(1.39*along)*cos((3.+j)*m+1.9*j)+0.26*sin(4.17*along)*sin(j-5.*m);
        // Limit excursion below half the string spacing, including
        // the winding radius, even on two simultaneous opposite plucks.
        let envelope = 0.054*clamp(1.-0.011*max(0.,along),0.,1.);
        let off = smoothstep(0.,0.11,along)*envelope*tanh(amp*mode/0.054);
        let d = s.y-y-off+0.011*y*max(0.,along);
        let radius = 0.0194-0.00242*j;
        let gap = smoothstep(0.013,0.172,abs(along));
        let shadow = rh_bell((d-0.046*gap)/(radius+0.003+0.011*gap))
            *(0.36+0.56*smoothstep(0.56,0.75,r));
        let end = rh_mask(s.x-1.462,aa);
        col *= 1.-shadow*end;
        let normal = clamp(d/radius,-1.,1.);
        let wound = 0.5+0.5*cos(409.*s.x+1.71*normal)*rh_bell(175.*aa);
        let wire = mix(RH_GOLD*(0.57+0.55*wound),RH_SILVER,smoothstep(2.,4.,j));
        // Integrate the softbox across the projected pixel on thin steel.
        let blur = aa*0.67/radius;
        let width = sqrt(0.0625+blur*blur);
        let card = rh_bell((normal+0.42)/width)*0.25/width;
        let shine = rh_bell(4.*sin(1.85*s.x+t+j*0.28));
        let glint = wire*(0.088+0.33*(1.-normal*normal)+card*(0.85+2.*shine))
            +palette(0.15+0.14*j)*rh_bell((normal-0.69)/width)*0.2/width;
        col = mix(col,glint,end*rh_mask(abs(d)-radius,aa));
        let pin = bridgePos-vec2f(1.459,y);
        let dist = length(pin);
        let highlight = length(pin+vec2f(0.022+0.009*sin(t),0.028));
        let stud = RH_GOLD*(0.32+0.84*rh_bell(75.*(pin.x+0.006)));
        let cap = RH_BLACK+RH_SILVER*(0.89*rh_bell(109.*highlight)+0.18*rh_bell(215.*(dist-0.047)))
            +stud*rh_mask(dist-0.016,aa);
        col = mix(col,cap,rh_mask(dist-0.059,aa));
    }
    return vec4f(col*(0.27+0.73*rh_bell(0.67*length(view))),1.);
}
