// @title After Hours
// @bloom 0.34
// Street light through venetian blinds washes a quiet loft in moving colour.

// Coordinates in this room have y up. Keep the city and the physical
// slats locked to the window, even as headlights pass below the sill.
fn ah_soft(x: f32) -> f32 { return exp(-x*x); }

fn ah_city(p: vec2f, lamp: vec3f) -> vec3f {
    let blue = vec3f(0.093,0.24,0.64);
    var col = blue*(0.32+0.84*ah_soft(3.0*(p.y-0.14)));
    for (var j=0; j<3; j++) {
        let k = f32(j);
        let u0 = p.x*(7.0-1.72*k)+k*14.0;
        let id = floor(u0);
        let height = 0.06 + 0.35*hash21(vec2f(id,k))-0.19*k;
        let roof = 1.0-smoothstep(height-0.008,height+0.008,p.y);
        let panes = vec2f(fract(u0)*5.0,(p.y-height)*24.0/(1.0+0.21*k));
        let contact = fract(panes)-0.5;
        let light = hash21(floor(panes)+vec2f(id*31.0,k*82.0));
        let bulb = exp(-10.0*dot(contact,contact))*smoothstep(0.49,0.99,light);
        let hue = mix(blue,lamp,hash21(vec2f(id,k+30.0)));
        let lit = smoothstep(0.05,0.12,fract(u0))*(1.0-smoothstep(0.87,0.95,fract(u0)));
        col = mix(col,blue*0.052+lit*hue*(0.098+2.45*bulb),roof*0.96);
        let beacon = vec2f(fract(u0)-0.61,(p.y-height)*5.7);
        col += lamp*exp(-89.0*dot(beacon,beacon))*1.74;
    }
    return col;
}

// Broad leaves occlude the stripes. The crease and grazing side of
// each leaf pick up a little of the same window light.
fn ah_foliage(p: vec2f, lamp: vec3f, base: vec3f) -> vec3f {
    var col = base;
    for (var j=0; j<11; j++) {
        let k = f32(j);
        let f0 = k/10.0;
        let q = rot(-1.58+2.56*f0)*(p-vec2f(1.43,-1.13));
        let reach = 1.2+0.37*sin(2.3*k)+0.21*sin(0.31*k);
        let t = clamp(q.y/reach,0.0,1.0);
        let arc = -0.22*sin(1.82*k)*t*t;
        let x = q.x-arc;
        let w = 0.008+0.097*pow(max(0.0,sin(PI*t)),0.68)*smoothstep(0.32,0.60,t);
        let leaf = max(abs(x)-w,abs(q.y-0.5*reach)-0.5*reach);
        let rim = ah_soft((x+w)*159.0)*0.28+0.067*ah_soft(x*210.0);
        let surface = vec3f(0.004,0.009,0.013)+lamp*(rim+0.015*smoothstep(-0.004,0.006,x));
        col = mix(col,surface,1.0-smoothstep(-0.003,0.004,leaf));
    }
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
    let p = centred(in.uv)*vec2f(1.0,-1.0);
    let x = p.x+0.43;
    let floor_y = -0.64-0.14*abs(x);
    let ceiling = 0.61+0.115*abs(x);
    let drive = sin(TAU*u.clock4.y/32.0);
    let turn = TAU*u.clock4.z/64.0;
    let kick = rx_kick();
    let neon = palette(0.50+0.24*drive);
    let lamp = mix(vec3f(1.0,0.44,0.15),neon*neon,0.69);
    let moon = vec3f(0.066,0.17,0.49);
    let grain = hash21(in.pos.xy)-0.5;
    let plaster = 0.95+0.098*grain+0.13*(noise(p*78.0)-0.5);
    var col = vec3f(0.0);
    if x < 0.0 {
        let q = vec2f(x+0.71,p.y/(1.0-0.184*x));
        let opening = max(abs(q.x)-0.556,abs(q.y)-0.485);
        let sky = ah_city(q,lamp);
        let slat = fract((q.y+0.484)*11.34);
        let cord = abs(abs(q.x)-0.418);
        let timber = vec3f(0.016,0.017,0.038)+moon*0.59*ah_soft(opening*33.0);
        let base = timber+lamp*0.11*ah_soft((opening-0.046)*167.0);
        let lip = 0.64*ah_soft((slat-0.382)*19.0);
        let blind = moon*(0.065+0.58*slat)+lamp*lip;
        let covered = mix(blind,sky,smoothstep(0.40,0.46,slat)*(1.0-smoothstep(0.94,1.0,slat)));
        let frame = min(cord+0.008,abs(q.x));
        let pane = covered*smoothstep(0.011,0.016,frame);
        col = mix(pane,base,smoothstep(-0.003,0.004,opening));
        col += lamp*0.11*exp(-abs(opening)*8.0);
    } else {
        let depth = 1.0+0.21*x;
        let spot = 0.94+0.61*drive;
        let wash = ah_soft((x-spot)*0.99);
        let sky = ah_soft((x-1.72+0.45*drive)*1.48);
        let wall = vec3f(0.018,0.017,0.041)+0.17*lamp*wash+moon*0.25*sky;
        // Only the light moves. The kick widens the projected caustic
        // and sends its edge across the wall, folding onto the ceiling.
        let y = min(p.y,ceiling)+0.43*max(0.0,p.y-ceiling);
        let r = length(vec2f((x-0.6)*0.69,(y-0.68)*1.18));
        let front = r-0.38-0.44*kick-0.07*rx_bass();
        let ripple = sin(20.0*front+turn)*ah_soft(front*3.25);
        let refract_y = (y-0.145*x-0.109*drive)/depth + (0.009+0.044*kick)*ripple;
        let penumbra = 0.048+0.036*x;
        let spread = 0.113+0.112*rx_mids()+0.082*kick;
        let slat = abs(fract(8.87*refract_y)-0.5);
        let stripe = 1.0-smoothstep(spread-penumbra,spread+penumbra,slat);
        let bound = 1.0-smoothstep(0.43,0.59,abs(refract_y));
        let curtain = 1.0-0.73*ah_soft((x-1.40-0.22*drive)*15.0);
        col = wall + (lamp*(0.45+0.86*wash)+moon*sky)*bound*stripe*curtain;
        col += (0.23*moon+0.18*lamp)*(0.5+0.5*ripple)*ah_soft((p.y-ceiling)*3.8);
        let caustic = sin(28.0*r+turn*2.0-6.0*kick+1.2*sin(9.8*x+turn));
        let overhead = col*0.32+(moon+lamp*0.28)*(0.17+0.34*caustic*caustic)*wash;
        col = mix(col,overhead,smoothstep(ceiling-0.004,ceiling+0.004,p.y));
        col *= 1.0-0.45*ah_soft((p.y-ceiling)*48.0);
        col *= (0.48+0.52*smoothstep(0.0,0.24,x))*plaster;
    }
    // A polished floor catches the window low in frame.
    let board = fract((p.x+0.23*p.y)*5.8);
    let polished = 0.4+0.6*smoothstep(0.0,0.03,board);
    let shine = ah_soft((x+0.52-0.43*drive)*1.86);
    let floor_col = polished*(vec3f(0.009,0.013,0.029)+shine*(0.4*moon+lamp*0.24))
                  *(0.88+0.23*noise(p*vec2f(19.0,290.0)));
    col = mix(floor_col,col,smoothstep(floor_y,floor_y+0.008,p.y));
    col *= 1.0-0.74*ah_soft((p.y-floor_y-0.023)*38.0);
    // Suspended dust follows a closed drift so a clock wrap is invisible.
    let dust = p*vec2f(10.0,8.0)+vec2f(1.0*sin(turn),cos(turn));
    let seed = hash22(floor(dust));
    let delta = fract(dust)-mix(vec2f(0.17),vec2f(0.83),seed);
    col += (lamp+0.2)*exp(-650.0*dot(delta,delta))*seed.x*seed.x*0.32;
    if p.x > -0.52 {
        col = ah_foliage(p,lamp,col);
    }
    return vec4f(col*(1.0-0.48*smoothstep(0.84,2.0,length(p))),1.0);
}
