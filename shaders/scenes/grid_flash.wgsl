// The LED dancefloor, seen flat on: dark glass tiles in two colours. Each
// kick sends a lit outline rolling out across the floor (a square, a
// diamond or a circle, changing every 4 bars with a one-beat morph), the
// snare a diagonal sweep, and the bass a soft glow in the middle tiles.
// Dark floor between events (it was a full screen of random squares).

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = rot(0.25 * sin(rx_beat() * PI / 32.0)) * centred(in.uv);
    let n = 9.0;                     // tiles per screen height, fixed
    let cell = floor(p * n);
    let local = fract(p * n) - 0.5;
    let cc = cell + 0.5;             // the tile's centre, in tiles

    // The kick's outline: three shapes by formation, morphing on the bar.
    let f = rx_formation(4.0, 3.0);
    let dq = max(abs(cc.x), abs(cc.y));
    let dd = (abs(cc.x) + abs(cc.y)) * 0.75;
    let dc = length(cc) * 0.9;
    let shapes = array<f32, 3>(dq, dd, dc);
    let i0 = u32(f.x);
    let i1 = (i0 + 2u) % 3u;         // the one before
    var d = shapes[i0];
    if f.y < 1.0 {
        d = mix(select(select(dc, dd, i1 == 1u), dq, i1 == 0u), d, f.y);
    }
    let kick = rx_kick();
    let front = 0.5 + 8.0 * (1.0 - kick);
    let k_on = exp(-abs(d - front) * 1.6) * kick;

    // The snare: a diagonal band sweeping across as the hit decays.
    let sn = rx_snare();
    let s_pos = -14.0 + 28.0 * (1.0 - sn);
    let s_on = exp(-abs(cc.x + cc.y - s_pos) * 1.2) * sn;

    // The bass: middle tiles glow up to the level.
    let b_on = smoothstep(1.0, 0.0, dc / (0.5 + 5.0 * rx_bass())) * 0.35;

    let tile = smoothstep(0.47, 0.40, max(abs(local.x), abs(local.y)));
    let glass = 0.6 + 0.4 * smoothstep(0.5, 0.0, length(local));
    let ca = palette(0.15 + u.hue);
    let cb = palette(0.65 + u.hue);
    var col = vec3<f32>(0.005, 0.005, 0.012);
    col += vec3<f32>(0.012, 0.012, 0.02) * tile;               // dark glass
    col += (ca * (k_on * 1.4 + b_on) + cb * s_on * 1.1) * tile * glass;
    return vec4<f32>(finite(col), 1.0);
}
