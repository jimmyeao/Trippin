// @title LED Wall
// @bloom 0.38
// A 48 by 27 wall of domed festival LEDs. The spectrum fills each
// column from the bottom and a wave lifts the tips across the wall.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let grid = vec2<f32>(48.0, 27.0);
    let p = vec2<f32>(in.uv.x, 1.0 - in.uv.y) * grid;
    let id = floor(p);
    let q = fract(p) - 0.5;
    let band = (id.x + 0.5) / grid.x;
    let row = (id.y + 0.5) / grid.y;

    // A crest runs out to each side. Its centre crosses the array on
    // the phrase. The envelope is zero at both ends of the beat.
    let origin = 0.5 + 0.32 * sin(u.clock4.x * TAU / 64.0);
    let phase = fract(rx_beat());
    let d = (abs(band - origin) - 0.94 * phase) * 5.8;
    let crest = exp(-d * d) * sin(phase * 3.14159265);
    let bin = spec_eased(band);
    let lift = rx_kick() * (0.14 + 0.23 * crest);
    let height = clamp(0.94 * pow(max(bin, 0.0), 0.68) + lift, 0.0, 1.0);
    let fill = smoothstep(-0.5, 0.5, height * grid.y - id.y - 0.5);
    let tip = exp(-abs(height - row) * grid.y * 0.85);

    // Even an unlit LED catches a crescent of room light. The recess
    // leaves enough black between hot neighbours to count the rows.
    let r = length(q);
    let aa = clamp(grid.y / u.res_y, 0.012, 0.12);
    let lens = 1.0 - smoothstep(0.39 - aa, 0.39 + aa, r);
    let spot = q - vec2<f32>(-0.115, 0.19);
    let glint = exp(-dot(spot, spot) * 74.0);
    let tint = palette(0.06 + 0.48 * band + 0.44 * row);
    let glass = vec3<f32>(0.012, 0.018, 0.029) * (0.55 + q.y + 1.9 * glint);
    let diode = tint * tint * (0.85 + 0.95 * tip) + vec3<f32>(0.34, 0.24, 0.16) * tip;
    let socket = vec3<f32>(0.004, 0.005, 0.009) * (1.0 + smoothstep(0.42, 0.48, r));
    let col = socket + glass * lens + diode * fill *
        (lens * (1.14 - 1.7 * r * r + 0.43 * glint) + 0.18 * exp(-r * r * 6.0));
    return vec4<f32>(finite(col), 1.0);
}
