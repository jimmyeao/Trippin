// Lighting and materials for the instanced Impact shows.
// Globals 0 mix and mid angles, kick, bass. 1 tension, eased drop, mids,
// hats. 2 scene, aspect, bass angle, calm. 3 and 4 palette endpoints.
// 5 point light (xyz, power). 6 ages of the last four kick waves.
// 7 through 17 hold the lamp half-heights for Neon Downpour.
struct Frame { vp:mat4x4f, cam:vec4f, g:array<vec4f,128> }
@group(0) @binding(0) var<uniform> f:Frame;
struct Instance {
    @location(3) x:vec4f, @location(4) y:vec4f, @location(5) z:vec4f,
    @location(6) nx:vec4f, @location(7) ny:vec4f, @location(8) nz:vec4f,
    @location(9) p:vec4f, @location(10) e:vec4f,
}
struct V {
    @builtin(position) pos:vec4f,
    @location(0) wp:vec3f,
    @location(1) n:vec3f,
    @location(2) uv:vec2f,
    @location(3) @interpolate(flat) mat:vec4f,
    @location(4) @interpolate(flat) tint:vec3f,
    @location(5) local:vec3f,
}
// Scene discriminants and material selectors in native3d/impact/mod.rs.
const ENGINE=0.;
const LIQUID_GOD=1.;
const REACTOR=2.;
const SHARD_STORM=3.;
const CATHEDRAL=4.;
const SERPENT=5.;
const SINGULARITY=6.;
const DOWNPOUR=7.;
const GRAVITY=9.;

const SKY=0.;
const STEEL=1.;
const BRASS=2.;
const DARK=3.;
const LIGHT=4.;
const SUN=5.;
const FACE=6.;
const GLASS=7.;
const TILE=8.;
const BASALT=9.;
const WATER=10.;
const DROP=11.;
const LAVA=12.;
const DISK=13.;
const SCALE=14.;
const PLASMA=15.;
const HAZE=16.;
const ENAMEL=17.;
const VINYL=18.;
const OPTIC=19.;

const TAU = 6.28318530718;
const ICE = vec3f(0.19,0.51,1.);
const FIRE = vec3f(1.,0.279,0.04);
fn bell(x:f32)->f32 { return exp(-x*x); }
fn hash(p:vec2f)->f32 {
    var h = fract(p.xyx*vec3f(0.1031,0.11369,0.13787));
    h += dot(h,h.yzx+19.19);
    return fract((h.x+h.y)*h.z);
}
fn noise(p:vec2f)->f32 {
    let b=floor(p);
    let u=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(b),hash(b+vec2f(1.,0.)),u.x),
               mix(hash(b+vec2f(0.,1.)),hash(b+1.),u.x),u.y);
}
fn cloud(p:vec2f)->f32 {
    let q=mat2x2f(.8,.6,-.6,.8)*p;
    return .52*noise(p)+.26*noise(q*2.18)+.145*noise(p*4.61)+.075*noise(q*9.36);
}
fn rotate(p:vec2f,t:f32)->vec2f {
    return p*cos(t)+vec2f(-p.y,p.x)*sin(t);
}

@vertex fn vs_main(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) uv:vec2f,d:Instance)->V{
    let mat=d.p.x;
    if mat==SKY {
        return V(vec4f(p.xy,.999999,1.),p,n,uv,d.p,d.e.rgb,p);
    }
    var q=p;
    var normal=n;
    let t=f.g[0].x;
    let m=f.g[0].y;
    let k=f.g[0].z;
    if mat==FACE {
        // Differentiate both travelling wave trains for a rolling
        // reflection even as they cross the features of the face.
        let a=12.*p.y+3.*sin(p.x*4.+t)-2.*m;
        let b=24.*length(p.xy-vec2f(0.,-.37))-4.*f.g[2].z;
        let amp=.002+.009*f.g[1].z+.006*f.g[0].w;
        let grad=amp*cos(a)*vec2f(12.*cos(4.*p.x+t),12.)+
            .19*k*cos(b)*normalize(p.xy+vec2f(1e-6,.37));
        q+=n*(amp*sin(a)+.00792*k*sin(b));
        normal=normalize(n-vec3f(grad,0.)+n*dot(n.xy,grad));
    }
    if mat==SUN || mat==PLASMA {
        let fire=sin(7.*p.y+m+2.*sin(p.z*4.+t))*sin(p.x*9.+2.*t+p.z*6.);
        q*=1.+fire*(.032+.057*f.g[1].z);
        if f.g[2].x==REACTOR {
            let pinch=.81+.34*cos(10.*p.y-m)+.29*k;
            q=vec3f(q.x*pinch+.14*sin(p.y*7.+m),q.y,q.z*pinch+.18*cos(p.y*6.+m));
        }
    }
    let a=vec4f(q,1.);
    let wp=vec3f(dot(d.x,a),dot(d.y,a),dot(d.z,a));
    let wn=vec3f(dot(d.nx.xyz,normal),dot(d.ny.xyz,normal),dot(d.nz.xyz,normal));
    return V(f.vp*vec4f(wp,1.),wp,wn,uv,d.p,d.e.rgb,p);
}

fn sky(p:vec2f)->vec3f {
    let scene=f.g[2].x;
    let t=f.g[0].x;
    let m=f.g[0].y;
    let drift=vec2f(sin(t),cos(t));
    let pan=select(vec2f(0.),f.g[7].xy,scene>=10. && (scene<20. || scene>=25.));
    let q=p*vec2f(f.g[2].y,1.)-.28*pan;
    let smoke=cloud(2.15*q+.61*drift);
    let pool=bell(length(q*vec2f(.8,1.)-vec2f(.16,.18)));
    let shaft=pow(noise(vec2f(6.*q.x-3.*q.y+.95*smoke,1.+drift.x)),4.);
    let light=mix(ICE,f.g[4].rgb,.54);
    let fill=mix(FIRE,f.g[3].rgb,.64);
    var col=vec3f(.001,.002,.006)+light*(.01+.17*pool)*smoke*smoke;
    // A backlit dust field behind the five reliquaries.
    if scene>=10. && scene<=14. {
        let ray=noise(vec2f(q.x*9.+q.y*3.+drift.x,drift.y));
        let mist=select(f.g[4].rgb,vec3f(.08,.23,.61),scene==11.);
        var air=mist*pool*(.023+.24*smoke*smoke+pow(ray,6.)*.076);
        for(var layer=1.;layer<=2.;layer+=1.){
            let st=q*9.*layer+vec2f(2.*cos(t),-sin(m)*layer);
            let cell=hash(floor(st));
            let r=length(fract(st)-.25-.5*vec2f(cell,hash(floor(st)+13.)));
            air+=f.g[3].rgb*bell(14.*r)*smoothstep(.89,1.,cell)*.35;
        }
        return air+vec3f(.001,.002,.004);
    }
    if scene>=20. && scene<25. {
        let fog=cloud(q*vec2f(1.5,3.)+.9*drift+.5*smoke);
        let row=bell((q.y+.38)*2.9);
        let tone=mix(f.g[3].rgb,f.g[4].rgb,.5+.49*sin(t+2.4*q.x));
        return vec3f(.001,.002,.004)+tone*(.013+.23*row)*fog*fog;
    }
    if scene==CATHEDRAL {
        return light*(.031+.07*smoke)+fill*.032;
    }
    if scene==DOWNPOUR {
        return light*smoke*(.031+.037*pool);
    }
    if scene==LIQUID_GOD {
        let haze=bell(1.62*length(q+vec2f(.07,.18)));
        return vec3f(.001,.003,.008)+light*haze*(.056+smoke*.071);
    }
    if scene==REACTOR {
        let rib=abs(fract((q.x+.028*drift.x)*4.2)-.5);
        let rig=bell(rib*13.)*(.72+.22*cos(30.*q.y));
        let smokeLight=cloud(q*3.+drift)*(.17+.21*shaft);
        return light*(.015+smokeLight*pool+rig*.069)+fill*bell(q.y*6.-1.)*.02;
    }
    if scene==SINGULARITY {
        let line=abs(q.y+.31+.06*drift.x);
        return ICE*(.005+.118*smoke*bell(line*3.))+.014*light*pool;
    }
    if scene==SERPENT {
        let lights=pow(noise(vec2f(6.*q.x-1.28*q.y+.3*smoke,.54*drift.x)),5.);
        return vec3f(.016,.12,.089)*(.14+pool)*smoke*(.37+lights*2.);
    }
    col+=light*shaft*.093*pool*(1.+q.y);
    col+=fill*.24*bell(length(q-vec2f(-.72,-.34))*1.37)*smoke*smoke;
    if scene==GRAVITY || scene==SHARD_STORM || scene==ENGINE {
        let cell=q*34.+.83*drift;
        let star=hash(floor(cell));
        let r=length(fract(cell)-.22-.56*vec2f(star,hash(floor(cell)+7.)));
        col+=(.46+light)*smoothstep(.91,.995,star)*bell(r*24.)*.17;
        col+=fill*pow(smoke,4.)*pool*.19;
    }
    return col*.53*(1.-.64*smoothstep(.61,1.58,length(p)));
}

// Reflections in the rain. Intersect a reflected camera ray with the
// lamp bank. Derive the wave slope from the same fronts as the ejecta.
fn wet(p:vec3f,v:vec3f)->vec3f {
    let q=p.xz;
    let m=f.g[0].y;
    let b=f.g[2].z;
    let drift=vec2f(cos(m),sin(m));
    let offset=q+vec2f(0.,.62);
    let r=length(offset);
    var slope=vec2f(0.);
    var foam=0.;
    for(var j=0u;j<4u;j++){
        let age=f.g[6][j];
        let d=r-.08-age*1.65;
        let falloff=select(0.,(1.-age/1.8)*smoothstep(0.,.06,age),age>=0.);
        slope+=offset/(r+.002)*.089*cos(d*21.)*bell(d*3.4)*falloff;
        foam+=bell(d*37.)*falloff;
    }
    // The initial impact bows a broad area before narrow rings radiate.
    slope+=offset/(r+.002)*.076*f.g[0].z*bell((r-1.15)*.73);
    // Small capillary rings at random phases, anchored to the surface.
    let u=q*1.94;
    let h=hash(floor(u));
    let xy=fract(u)-.36-.28*vec2f(h,hash(floor(u)+8.));
    let a=fract(b*5./TAU+h);
    let d=length(xy)-.32*a;
    slope+=xy*.23*bell(d*19.)*sin(72.*d)*(1.-a);
    let grain=noise(q*vec2f(17.,63.)+drift);
    slope+=vec2f(grain-.5,noise(q*22.-drift)-.5)*.042;
    let ray=reflect(-v,normalize(vec3f(slope.x,1.,slope.y)));
    let contact=p+ray*((5.-p.z)/max(ray.z,.08));
    let x=(contact.x-.48*sin(b))/(1.18+.17*f.g[0].z);
    let index=clamp(round(x),-5.,5.);
    let tint=mix(f.g[3].rgb,f.g[4].rgb,.5+.5*sin(m+1.74*index));
    let dx=abs(x-index);
    let spec=1.13*bell(dx*11.)+.25*bell(dx*3.3)+.026;
    let height=.48+2.*f.g[7u+u32(index+5.)].x;
    let beam=smoothstep(.18,.53,contact.y)*(1.-smoothstep(height-.14,height+.28,contact.y));
    return vec3f(.002,.007,.015)+tint*(spec*beam*(.4+.68*grain)+.23*foam)
           + ICE*.021*grain;
}

fn disk(p:vec2f)->vec3f {
    let r=length(p);
    let m=f.g[0].y;
    let b=f.g[2].z;
    let q=rotate(p,-b-r*3.38);
    let k=f.g[0].z;
    let spiral=cos(5.*atan2(q.y,q.x+1e-8));
    let flame=cloud(q*5.6+.54*sin(m));
    var shock=0.;
    for(var j=0u;j<4u;j++){
        let age=f.g[6][j];
        let d=r-.48-1.57*age;
        shock+=bell(d*13.)*max(0.,1.-age/1.8)*smoothstep(0.,.09,age);
    }
    let grain=noise(vec2f(r*113.+4.*flame,3.*flame));
    let arms=(.32+.24*spiral)*pow(flame,2.)*(.29+grain);
    let heat=exp(-1.47*max(0.,r-.48));
    let hot=mix(FIRE,f.g[3].rgb,.22);
    let accent=mix(hot,f.g[4].rgb,smoothstep(.73,2.6,r)*.81);
    var col=accent*heat*(.035+arms*4.+shock*(.16+flame));
    col+=vec3f(3.8,1.46,.42)*bell((r-.56-.09*k)*15.)*(.36+flame);
    return col*(1.-smoothstep(2.51,3.68,r));
}

// Studio reflections. Broad softboxes carry the form, narrow strips
// pick out moving bevels. Rough surfaces catch a wider reflection.
fn studio(r:vec3f,rough:f32)->vec3f {
    let t=f.g[0].x;
    let u=rotate(r.xy,.28+.21*sin(t));
    let warm=mix(FIRE,f.g[3].rgb,.57);
    let cool=mix(ICE,f.g[4].rgb,.47);
    let key=bell((u.y-.52)/(.12+rough))*smoothstep(-.72,.45,-u.x);
    let strip=bell((u.x-.62)/(.042+rough));
    let horizon=bell((r.y+.32)/(.038+rough));
    let rim=bell((u.x+.73)/(.086+rough));
    let card=bell((u.y-.71)/(.03+rough))*smoothstep(-.23,.47,-r.z);
    return (.017+.076*max(0.,r.y))*vec3f(.51,.66,1.)
          +(key*1.38+card*1.52)*vec3f(.81,.91,1.)
          +cool*(strip*2.21+rim*.92)+warm*(horizon*1.5+.23*bell((r.y+.54)*6.));
}
fn plasma(p:vec3f,view:f32,tint:vec3f,solar:bool)->vec3f {
    let m=f.g[0].y;
    let q=p.xy+vec2f(.28,-.42)*p.z;
    let t=vec2f(cos(m),sin(m));
    let f1=cloud(q*2.72+t*.96);
    let f2=cloud(p.yz*3.4+.73*q-t*.84+1.1*f1);
    let l=cloud(q*6.+2.45*vec2f(f1,f2));
    let vein=pow(1.-abs(l*2.-1.),7.);
    let rim=pow(1.-view,2.);
    if solar {
        let crust=cloud(q*19.+4.*vec2f(f1,f2));
        let spots=pow(1.-abs(2.*crust-1.),4.);
        let lava=vec3f(1.,.155,.008)*(.31+1.42*f1*f1+.66*spots);
        return lava+vec3f(1.76,.81,.073)*(rim*1.43+vein*.71)+tint*.22*l;
    }
    let heat=.16;
    let base=tint*(heat*(.16+3.1*f1*f1)+.26*l+1.3*rim);
    return tint*tint*(.17+base+rim)+(.09+tint)*vein*(.96+1.3*f2);
}

@fragment fn fs_main(i:V)->@location(0) vec4f {
    let mat=i.mat.x;
    let id=f.g[2].x;
    let t=f.g[0].x;
    let m=f.g[0].y;
    let p=i.wp;
    let local=i.local;
    if mat==SKY {return vec4f(sky(local.xy),1.);}
    let v=normalize(f.cam.xyz-p);
    let n=normalize(i.n);
    let nv=clamp(dot(n,v),0.,1.);
    let fres=pow(1.-nv,4.);
    let r=reflect(-v,n);
    let tint=i.tint;
    let dist=length(p-f.cam.xyz);
    if mat==HAZE {
        let q=local.xy*3.1+vec2f(.52*sin(t),.46*cos(m));
        let dust=cloud(q+.65*noise(q*2.4));
        let fade=1.-smoothstep(.67,1.,max(abs(local.x),abs(local.y)));
        return vec4f((ICE+tint)*.074*dust*dust*fade,0.);
    }
    if mat==WATER { return vec4f(wet(p,v),1.); }
    if mat==DISK {
        let q=local.xy*3.75;
        let clip=f.vp*vec4f(p,1.);
        let skyMix=smoothstep(2.09,3.6,length(q));
        return vec4f(disk(q)+sky(clip.xy/clip.w)*skyMix,1.);
    }
    if mat==PLASMA || mat==SUN {return vec4f(plasma(local,nv,tint,mat==SUN),1.);}
    if mat==LIGHT {
        let decay=select(1.,exp(-max(dist-9.,0.)*.052),id==CATHEDRAL);
        return vec4f(tint*(.51+.59*nv)*decay,1.);
    }
    if mat==DROP {
        let caustic=bell(4.*(r.y+.51));
        let col=mix(tint,ICE,.28)*(.06+fres*.86+caustic*2.)+vec3f(1.7)*bell((r.x-.49)*5.);
        return vec4f(col,1.);
    }
    if mat==LAVA {
        let ember=.05+.84*i.mat.y*i.mat.y;
        let lava=tint*tint*ember*(.38+.76*fres)+FIRE*.51*bell((r.x+.21)*6.);
        return vec4f(lava,1.);
    }
    if mat==FACE {
        let st=local.xy+vec2f(.31,.42)*local.z;
        let ripple=noise(st*11.+.34*vec2f(cos(m),sin(m)));
        let rf=normalize(r+.045*(ripple-.5));
        let mask=studio(rf,.067);
        let bronze=mix(tint,vec3f(.61,.88,1.),.72);
        let glint=bell(19.*(rf.x+rf.y*.28-.18));
        let base=bronze*(mask*(.187+.32*fres)+.006)+tint*.14*glint;
        let cheek=vec3f(.56,.72,.97)*.048*max(0.,dot(n,normalize(vec3f(-.49,.72,-.48))));
        let rim=mix(ICE,f.g[3].rgb,.66)*fres*1.73;
        return vec4f(base+rim+cheek,1.);
    }
    let l=f.g[5].xyz-p;
    let irrad=f.g[5].w/(.32+dot(l,l));
    let lamp=l*inverseSqrt(.0001+dot(l,l));
    let diffuse=max(0.,dot(n,lamp));
    let spec=pow(max(0.,dot(r,lamp)),19.);
    let top=max(0.,dot(n,vec3f(-.38,.8,-.46)));
    let warm=mix(FIRE,f.g[3].rgb,.31);
    let cool=mix(ICE,f.g[4].rgb,.51);
    let key=select(warm,cool,id==REACTOR || id==SHARD_STORM);
    let bounce=key*irrad*(.26*diffuse+1.8*spec);
    if mat==VINYL {
        let radius=length(local.xy);
        let a=atan2(local.y,local.x+.00001);
        let groove=.5+.5*cos(1512.*radius+2.*a);
        let bands=.4+.6*smoothstep(.03,.12,abs(fract(6.*radius)-.5));
        let comb=bell(6.*sin(a+1.11+f.g[0].x*6.));
        let film=.5+.5*sin(radius*134.+vec3f(0.,2.,4.));
        return vec4f(vec3f(.009,.012,.017)+bands*(.023+.27*comb)*(.18+.82*groove)*(.41+film),1.);
    }
    if mat==OPTIC {
        let lens=studio(r,.07);
        let streak=bell((r.x+.17*r.y-.34)*12.);
        let iris=bell((nv-.79)*49.);
        return vec4f(tint*(.017+.35*iris+.48*fres)+lens*.24+vec3f(.09,.56,.75)*streak*.36,1.);
    }
    if mat==ENAMEL {
        let facing=1.-nv;
        let pearl=.5+.5*cos(10.*facing+vec3f(0.,2.1,4.2)+i.mat.y);
        let lacquer=studio(r,.038);
        let glaze=tint*(.048+.21*top+.24*pearl+.5*fres);
        return vec4f(glaze+lacquer*(.16+.53*fres)+bounce*.09,1.);
    }
    if mat==GLASS {
        let rim=min(min(i.uv.x,i.uv.y),1.-i.uv.x-i.uv.y);
        let foil=studio(r,.02);
        let slope=bell((r.x-.27)*6.);
        let edge=bell(24.*rim);
        var col=foil*(.096+.39*fres)+bounce*.22;
        col+=tint*(.006+.36*edge+.94*slope*fres)*(.25+i.mat.y);
        return vec4f(col,1.);
    }
    if mat==TILE {
        // Each block has a recessed panel and illuminated contact.
        let q=abs(local);
        let edge=min(max(q.x,q.y),min(max(q.y,q.z),max(q.z,q.x)));
        let panel=smoothstep(.31,.364,edge);
        let trace=bell((edge-.358)*39.);
        let contact=bell((edge-.126)*24.);
        let steel=studio(r,.059)*(.052+.11*panel)+(.002+.024*top);
        let ring=smoothstep(.41,1.28,i.mat.y);
        let neon=(.18*trace+.88*contact+.084*panel)*ring+.36*bell(edge*6.)*ring;
        return vec4f(steel+neon*tint+bounce*.17,1.);
    }
    if mat==BASALT || id==CATHEDRAL {
        let st=p.xy+vec2f(.7,.15)*p.z;
        let grain=noise(st*23.);
        let grit=cloud(st*.98);
        let depth=exp(-.047*max(0.,dist-6.));
        let seams=1.-.56*bell(47.*(fract(.35*p.y+.5)-.5));
        let wash=mix(f.g[3].rgb,f.g[4].rgb,.5+.5*sin(m-p.z*.14));
        let stone=(.016+.069*grit+.022*grain)*(.19+.57*top)*seams;
        let col=vec3f(stone)+wash*.052*bell((abs(p.x)-4.)*.72)+studio(r,.12)*.024;
        return vec4f(mix(cool*.042,col,depth),1.);
    }
    if mat==SCALE {
        let edge=min(i.uv.x,1.-i.uv.x);
        let crest=bell((i.uv.x-.5)*12.);
        let seam=bell(12.*(i.uv.y-.87));
        let dark=smoothstep(.0,.33,i.uv.y);
        let chrome=studio(r,.035)*(.26+.46*crest)*dark+vec3f(.042*top);
        return vec4f(chrome+tint*(seam*.68+bell(edge*16.)*.16)*(.29+i.mat.y),1.);
    }
    if id==GRAVITY {
        let streak=bell(9.*(r.y+.44));
        return vec4f(tint*(.002+fres*1.3+.048*streak),1.);
    }
    let metal=select(vec3f(.44,.57,.75),vec3f(.94,.51,.16),mat==BRASS);
    let dark=select(1.,.16,mat==DARK);
    let brush=.9+.1*noise(local.xy*vec2f(155.,14.)+local.z*47.);
    let coat=studio(r,.054)*(.44+fres*.41)*brush;
    let shade=metal*(coat+.107*top+.009)*dark;
    // The wrist and coils keep their specular strips as they turn.
    return vec4f(shade+bounce*(.083+.28*dark),1.);
}
