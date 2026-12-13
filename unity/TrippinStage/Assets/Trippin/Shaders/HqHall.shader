// unity_neon_hall: every surface of the hall, picked by _Mode, lit by the
// neon portals themselves. Each portal is a rounded rectangle of tube across
// the hall (x = ±_NHall.x, y = _NHall.y.._NHall.z, z = _NHall.w + i*_NStep.x);
// the part of it that is lit (from the top centre down both sides, a share
// _NLv[i].y of the loop) is up to five line lights: the top, two sides and
// two bottom halves. Line lights after Karis (Real Shading in UE4): the
// diffuse is the two-endpoint approximation, the specular a GGX lobe at the
// point on the segment nearest the reflection ray, widened by the tube's
// radius. So the walls catch the portals as glints, and the wet floor shows
// them as streaks.
//  0 floor: dark polished concrete, glossy where it's wet (big noise).
//  1 walls: dark brushed steel, streaked along the hall, seams every 2 m.
//  2 ceiling: rougher, darker steel.
//  3 channel / ribs: near-black satin metal.
//  4 neon tube: the gas glows (_NCol[_Idx] x level) where the loop is lit,
//    white-hot in the core when bright; the glass dimly reflects the rest.
Shader "Trippin/HqHall"
{
    Properties
    {
        _Mode ("Mode", Float) = 0
        _Idx ("Portal", Float) = 0
    }
    SubShader
    {
        Tags { "RenderType"="Opaque" "Queue"="Geometry" "RenderPipeline"="UniversalPipeline" }
        Pass
        {
            ZWrite On
            Cull Back
            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 4.5
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            #define NP 10
            float _Mode, _Idx;
            float4 _NHall;          // half width, bottom y, top y, first portal z
            float4 _NStep;          // portal spacing z, tube radius, count, fog distance
            float4 _NLv[NP];        // x: level (HDR), y: lit share of the loop 0..1, z: the portal's z
            float4 _NCol[NP];       // rgb colour of each portal's gas
            float _NScroll;         // how far the hall has travelled (textures scroll with it)
            float4 _NAmb;           // rgb: ambient fill in the hall; w: how much light the tubes cast

            struct A { float4 pos : POSITION; float3 n : NORMAL; float2 uv : TEXCOORD0; };
            struct V { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; float3 wp : TEXCOORD1; float3 wn : TEXCOORD2; };

            V vert(A i)
            {
                V o;
                o.wp = TransformObjectToWorld(i.pos.xyz);
                o.wn = TransformObjectToWorldNormal(i.n);
                o.uv = i.uv;
                o.pos = TransformWorldToHClip(o.wp);
                return o;
            }

            float H21(float2 p)
            {
                p = frac(p * float2(123.34, 456.21));
                p += dot(p, p + 45.32);
                return frac(p.x * p.y);
            }
            float N2(float2 p)
            {
                float2 i = floor(p), f = frac(p);
                f = f * f * (3.0 - 2.0 * f);
                float a = H21(i), b = H21(i + float2(1, 0)), c = H21(i + float2(0, 1)), d = H21(i + float2(1, 1));
                return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
            }
            float F2(float2 p)
            {
                float s = 0.0, a = 0.5;
                [unroll] for (int k = 0; k < 5; k++) { s += a * N2(p); p = p * 2.03 + 17.1; a *= 0.5; }
                return s;
            }

            // One line light A..B of colour c: diffuse + specular at p.
            float3 Line(float3 a, float3 b, float3 c, float3 p, float3 n, float3 v, float3 diff, float3 f0, float rough)
            {
                float3 l0 = a - p, l1 = b - p;
                float d0 = length(l0), d1 = length(l1);
                float nl = 2.0 * saturate(dot(n, l0) / (2.0 * d0) + dot(n, l1) / (2.0 * d1)) / (d0 * d1 + dot(l0, l1) + 2.0);
                float3 col = diff * nl;
                // Specular: the point on the segment nearest the reflection ray.
                float3 r = reflect(-v, n);
                float3 ld = l1 - l0;
                float rl = dot(r, ld);
                float t = saturate((dot(r, l0) * rl - dot(l0, ld)) / max(dot(ld, ld) - rl * rl, 1e-5));
                float3 lp = l0 + t * ld;
                float dist = length(lp);
                float3 l = lp / dist;
                float3 h = normalize(l + v);
                float nh = saturate(dot(n, h)), nlv = saturate(dot(n, l)), nv = saturate(dot(n, v)) + 1e-4;
                float al = max(rough * rough, 0.003);
                float al2 = saturate(al + _NStep.y / (2.0 * dist));   // the tube's width
                float norm = (al / al2) * (al / al2);
                float dd = nh * nh * (al2 * al2 - 1.0) + 1.0;
                float D = al2 * al2 / (3.14159 * dd * dd) * norm;
                float3 F = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(h, v)), 5.0);
                float vis = 0.25 / max(max(nlv, nv), 0.1);
                // The specular lobe sees the whole segment: scale by how long it is.
                col += D * F * vis * nlv * saturate(length(ld) / (dist + 0.5)) * 1.5;
                return col * c;
            }

            float3 Lights(float3 p, float3 n, float3 v, float3 diff, float3 f0, float rough)
            {
                float hw = _NHall.x, y0 = _NHall.y, y1 = _NHall.z, hh = y1 - y0;
                float half_ = hw + hh + hw;
                float3 acc = _NAmb.rgb * diff;
                [loop] for (int i = 0; i < NP; i++)
                {
                    float lv = _NLv[i].x;
                    if (lv <= 0.001) continue;
                    float z = _NLv[i].z;
                    float L = saturate(_NLv[i].y) * half_;
                    float3 c = _NCol[i].rgb * lv * _NAmb.w;
                    // Top (from the centre out to both corners).
                    float xt = min(L, hw);
                    acc += Line(float3(-xt, y1, z), float3(xt, y1, z), c, p, n, v, diff, f0, rough);
                    // Sides, from the top down.
                    if (L > hw)
                    {
                        float ys = y1 - min(L - hw, hh);
                        acc += Line(float3(-hw, y1, z), float3(-hw, ys, z), c, p, n, v, diff, f0, rough);
                        acc += Line(float3(hw, y1, z), float3(hw, ys, z), c, p, n, v, diff, f0, rough);
                    }
                    // Bottom halves, from the corners in.
                    if (L > hw + hh)
                    {
                        float xb = hw - min(L - hw - hh, hw);
                        acc += Line(float3(-hw, y0, z), float3(-xb, y0, z), c, p, n, v, diff, f0, rough);
                        acc += Line(float3(hw, y0, z), float3(xb, y0, z), c, p, n, v, diff, f0, rough);
                    }
                }
                return acc;
            }

            float4 frag(V i) : SV_Target
            {
                float3 n = normalize(i.wn);
                float3 v = normalize(_WorldSpaceCameraPos - i.wp);
                int mode = (int)round(_Mode);
                float3 p = i.wp;
                float3 col;
                if (mode == 4)
                {
                    int k = clamp((int)round(_Idx), 0, NP - 1);
                    // uv.y runs round the loop from the top centre and back:
                    // s is 0 at the top centre, 1 at the bottom centre.
                    float s = 1.0 - abs(1.0 - 2.0 * i.uv.y);
                    float lit = smoothstep(_NLv[k].y + 0.015, _NLv[k].y - 0.015, s);
                    float lv = _NLv[k].x;
                    float core = pow(saturate(dot(n, v)), 2.0);
                    float3 gas = _NCol[k].rgb * lv * lit * (0.55 + 0.45 * core);
                    gas += lv * lv * lit * core * 0.12;                        // white-hot core
                    // Unlit glass: a faint tint and the other tubes' reflections.
                    float3 glass = _NCol[k].rgb * 0.02 + Lights(p, n, v, 0.0, 0.04, 0.08) * 0.3;
                    col = gas + glass * (1.0 - lit * 0.7);
                }
                else
                {
                    float3 base; float metal, rough;
                    if (mode == 0)
                    {
                        float2 fq = float2(p.x, p.z + _NScroll);
                        float big = F2(fq * 0.35);
                        float fine = F2(fq * 18.0);
                        float wet = smoothstep(0.42, 0.62, big);
                        base = lerp(0.018, 0.05, fine).xxx;
                        metal = 0.0;
                        rough = lerp(0.5, 0.05, wet);
                        // Grain in the normal.
                        float e = 0.004;
                        float gx = F2((fq + float2(e, 0)) * 18.0) - fine, gz = F2((fq + float2(0, e)) * 18.0) - fine;
                        n = normalize(n + float3(-gx, 0, -gz) * 0.6 * (1.0 - wet));
                    }
                    else if (mode == 1 || mode == 2)
                    {
                        float streak = F2(float2((p.z + _NScroll) * 3.0, (mode == 1 ? p.y : p.x) * 90.0));
                        base = (mode == 1 ? 0.05 : 0.03).xxx;
                        metal = 0.9;
                        rough = (mode == 1 ? 0.34 : 0.5) * lerp(0.88, 1.12, streak);
                        float seam = frac((p.z + _NScroll) * 0.5);
                        seam = smoothstep(0.0, 0.012, seam) * smoothstep(1.0, 0.988, seam);
                        base *= lerp(0.25, 1.0, seam);
                    }
                    else
                    {
                        base = 0.015.xxx; metal = 0.7; rough = 0.55;
                    }
                    float3 diff = base * (1.0 - metal);
                    float3 f0 = lerp(0.04.xxx, base * 3.0, metal);
                    col = Lights(p, n, v, diff, f0, rough);
                }
                // Far end falls into the dark.
                float d = length(_WorldSpaceCameraPos - p);
                col *= exp(-d / max(_NStep.w, 1.0));
                return float4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
