// @title Molten Seam
// @bloom 0.24
// A river of gold cuts diagonally through dark crust and widens with the bass.
@fragment fn fs_main(in: VsOut) -> @location(0) vec4f {
    let t=u.clock4.x*TAU/32.;
    let m=u.clock4.z*TAU/16.;
    let p=rot(.63+.41*cos(t))*centred(in.uv);
    let drift=vec2f(.28*cos(t),.19*sin(t));
    let q=p*.39+drift;
    let cells=tnoise(vec3f(q*.56,.28)).gba;
    let rock=tnoise(vec3f(q+.069*cells.xy,.42));
    let crack=p.x+.71*sin(t)+.23*sin(4.*p.y+m)+.58*(rock.g-.5);
    let fissure=abs(crack)-.056-.065*rx_kick()-.11*rock.r;
    let veins=tnoise(vec3f(q*3.+.31*rock.gb,.37));
    let height=smoothstep(-.09,.19,fissure)*(.42+.28*rock.g+.13*veins.a);
    let n=normalize(vec3f(-dpdx(height),dpdy(height),2.6/u.res_y));
    let r=reflect(vec3f(0.,0.,-1.),n);
    let gold=show_tint(vec3f(1.,.213,.008),.14);
    let base=studio(r,vec3f(.19,.24,.35))*(.017+.122*veins.g);
    let glow=exp(-max(fissure,0.)*9.);
    let heat=gold*(.3+1.4*rock.g+.38*veins.r)+vec3f(.85,.39,.026)*bell(fissure*56.);
    var col=mix(heat,base,smoothstep(-.015,.018,fissure));
    col+=gold*(glow*(.16+.42*veins.b)+glow*bell(r.y*4.));
    col+=gold*deep_dust(centred(in.uv)*13.+vec2f(sin(t),u.clock4.z*.5))*.94;
    return vec4f(max(col, vec3f(0.)), 1.);
}
