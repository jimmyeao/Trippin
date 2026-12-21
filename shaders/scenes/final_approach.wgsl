// @title Final Approach
// @bloom 0.31
// A flight banks over wet approach lights at dusk. The bass draws out reflections on the runway.

fn airport(p:vec2f, sun:vec2f, t:f32, blue:vec3f, amber:vec3f)->vec3f{
    let sky=max(p.y,.016);
    let uv=vec2f(p.x,1.)/(sky+.14);
    let wind=vec2f(.32*cos(t),u.clock4.x/128.);
    let a=tnoise(vec3f(uv*.077+wind,.32));
    let b=tnoise(vec3f(uv*.23+wind+.24*a.gb,.27));
    let c=tnoise(vec3f(uv*.65+wind+.07*b.gb,.19));
    let cumulus=.61*a.b+.26*b.b+.13*c.g;
    let cover=smoothstep(.42,.615,cumulus+.1*sky);
    let fire=bell(length((p-sun)*vec2f(.65,2.7)));
    let dusk=vec3f(.12,.084,.23)*bell(p.y*2.7)+amber*(.56*fire+.24*bell(p.y*7.));
    let clouds=vec3f(.006,.011,.027)+blue*.064*(1.-cover)+amber*.23*fire*bell((cumulus-.464)*22.);
    var col=mix(dusk+blue*.085,clouds,cover*smoothstep(.0,.28,p.y));
    col+=amber*(.79*bell(length(p-sun)*5.)+1.62*(1.-smoothstep(.077,.082,length(p-sun))));
    let hill=.026+.23*fbm(vec2f(.89*p.x,7.))-.055*bell(p.x*1.6);
    col=mix(col,vec3f(.015,.021,.051)+vec3f(.059,.029,.041)*fire,1.-smoothstep(hill,hill+.003,p.y));
    // Rooflines and warm terminal lights beneath the distant ridge.
    let id=floor(p.x*14.);
    let height=.018+.042*hash21(vec2f(id,2.));
    let window=fract(p.x*93.);
    if p.y<height {
        col=vec3f(.007,.009,.021)+amber*.57*bell((p.y-.016)*294.)*step(.57,window)*noise(p*142.);
    }
    let q=p-vec2f(min(.84,aspect()*.63),0.);
    let wall=abs(q.x);
    let shaft=step(wall,.025+.012*bell(q.y*7.))*step(q.y,.269);
    let cab=step(wall,.068+.44*(q.y-.236))*step(.227,q.y)*step(q.y,.286);
    let roof=step(wall,.102)*step(abs(q.y-.286),.008);
    let mast=step(wall,.003)*step(q.y,.377);
    col=mix(col,vec3f(.004,.006,.014),max(max(cab,shaft),max(roof,mast)));
    col+=blue*cab*step(.21,fract(q.x*47.))*bell((q.y-.269)*91.)*1.12;
    col+=vec3f(1.,.018,.006)*soft_line(length(q-vec2f(0.,.376)),.006)*2.2;
    let sweep=sin(2.*t);
    col+=vec3f(.31,.51,.94)*bell((q.y-.301-.063*q.x*sweep)*36.)*bell(q.x*2.)*.14;
    col+=amber*.49*bell(p.y*62.)*(.16+noise(vec2f(p.x*193.,.2)));
    return col;
}

@fragment fn fs_main(in:VsOut)->@location(0) vec4f{
    let t=u.clock4.x*TAU/64.;
    let travel=u.clock4.x*2.;
    let bank=.071*sin(t*2.)+.029*sin(t*3.);
    let p=rot(bank)*(centred(in.uv)*vec2f(1.,-1.))+vec2f(.122*sin(t*2.),-.092);
    let blue=show_tint(vec3f(.032,.314,1.),.62);
    let amber=show_tint(vec3f(1.,.236,.034),.12);
    let sun=vec2f(-min(.43,aspect()*.54)+.094*sin(t),.154);
    let eye=2.81+1.19*cos(t);
    let lateral=.82*sin(2.*t+.42);
    let height=max(.001,-p.y);
    let z=eye/height;
    let x=p.x*z+lateral;
    let world=z+travel;
    let grain=tnoise(vec3f(x*.46,world*.25,.29)).gba;
    let shine=tnoise(vec3f(x*.22,world*.0625,.38)).g;
    let aa=min(.27,.0018*z);
    var col=airport(vec2f(p.x,abs(p.y)),sun,t,blue,amber);
    if p.y<0. {
        let wet=.14+.86*smoothstep(.31,.76,shine+.45*(grain.y-.5));
        let edge=abs(x)-3.25;
        let dash=1.-smoothstep(.219,.25,abs(fract(world*.125)-.5));
        let threshold=bell((fract(world/64.)-.5)*22.);
        let stripe=1.-smoothstep(.049,.064+aa,abs(fract(x*1.87)-.5)*.24);
        let paint=soft_line(x,.058+aa)*dash+soft_line(edge,.039+aa)
            +threshold*step(.48,abs(x))*step(abs(x),2.87)*stripe;
        let headlamp=bell(p.x*.89)*bell(p.y+.39);
        let asphalt=vec3f(.008,.014,.026)*(grain.b+.49)+vec3f(.13,.18,.26)*headlamp*(paint+.095)*grain.r;
        let streak=bell((p.x-sun.x+(grain.y-.5)*.22)*7.);
        let glint=amber*streak*wet*bell(height*3.)*(.14+.27*grain.g);
        col=mix(col*.33,asphalt+glint+col*.097*wet,smoothstep(.0,.125,height));
        col+=blue*bell((abs(x)-3.61)*1.44)*wet*.136;
    }

    // Project each fixture and its reflected image separately. Occlusion
    // and the distance fade stay fixed as the reflection length changes.
    let tail=.092+.122*rx_bass()+.094*rx_kick();
    let signX=select(-1.,1.,p.x>0.);
    let lampX=abs(p.x);
    for(var j=0;j<23;j++) {
        let depth=(f32(j)+1.-fract(travel/4.))*4.;
        let inv=1./max(.24,depth);
        let y=-eye*inv;
        let spacing=3.61-signX*lateral;
        let dx=lampX-spacing*inv;
        let dy=p.y-y;
        let fade=smoothstep(1.,3.,depth)*(1.-smoothstep(61.,92.,depth));
        let size=.0031+.082*inv;
        let light=mix(blue,vec3f(.74,.88,1.),.44);
        let beacon=length(vec2f(dx,dy-.19*inv));
        let bulb=bell(beacon/size)*2.9+.49*bell(beacon/(size*4.));
        let base=bell(dx/size)*bell((dy-.082*inv)/(inv*.11));
        col+=fade*(bulb*light+blue*.49*base);
        let outer=vec2f(dx-3.31*inv,dy-.49*inv);
        col+=amber*fade*(2.3*bell(length(outer)/size)+.27*bell(length(outer)/(size*4.)));
        if dy<0. {
            let rx=dx+(grain.y-.5)*size*4.;
            let reflected=bell(rx/(size*1.6))*bell(dy/(tail*.38+1.2*inv));
            col+=light*reflected*fade*(.041+.87*shine*grain.x);
            col+=amber*fade*bell((rx-3.31*inv)/(size*1.7))*bell(dy/(tail+.46*inv))*.28*grain.g;
        }
        let centre=length(vec2f(p.x+lateral*inv,dy));
        col+=vec3f(.19,.96,.76)*fade*soft_line(centre,size*.74)*.64;
    }
    return vec4f(col*(1.-.35*smoothstep(.65,1.96,length(p))),1.);
}
