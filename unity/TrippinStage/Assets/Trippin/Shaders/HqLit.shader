// The "practical light" kit (LitKit.cs): surfaces lit only by the show's own
// light fixtures, as line lights. A show places up to 32 segments a frame
// (LineLights: _LLa xyz/w radius, _LLb xyz, _LLc rgb), a point being a
// segment of zero length. Diffuse is Karis' two-endpoint approximation; the
// specular a GGX lobe at the point of the segment nearest the reflection
// ray, widened by the fixture's radius, so polished surfaces show the
// fixtures as glints and streaks (unity_neon_hall's lighting, generalised).
// _Mode picks the surface:
//  0 dark panel (matte, faint grain)       1 brushed steel (streaks along uv.x)
//  2 chrome                                3 polished black (a mirror-dark floor)
//  4 neon tube: _Emit glows where uv.y <= _Emit.w (the lit share of its
//    length, 1 = all), white-hot in the core when bright
//  5 glass bulb: a glowing filament core in _Emit, glass glints from the rest
//  6 rubber cable (dark satin)             7 wet concrete (glossy patches)
//  8 grey concrete (matte, mottled)        9 light wall: _Emit, softly graded
//    (brighter centre, a slow drift of haze across it)
// _Emit is set per draw (GearDraw.Props). _LAmb: rgb ambient, w fog metres.
Shader "Trippin/HqLit"
{
    Properties
    {
        _Mode ("Mode", Float) = 0
        _Emit ("Emit", Vector) = (0, 0, 0, 1)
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

            #define NL 32
            float _Mode;
            float4 _Emit;
            float4 _LLa[NL];     // xyz end a, w radius
            float4 _LLb[NL];     // xyz end b
            float4 _LLc[NL];     // rgb (HDR)
            float _LLn;
            float4 _LAmb;        // rgb ambient, w fog distance (m)

            struct A { float4 pos : POSITION; float3 n : NORMAL; float2 uv : TEXCOORD0; };
            struct V { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; float3 wp : TEXCOORD1; float3 wn : TEXCOORD2; float3 op : TEXCOORD3; };

            V vert(A i)
            {
                V o;
                o.wp = TransformObjectToWorld(i.pos.xyz);
                o.wn = TransformObjectToWorldNormal(i.n);
                o.op = i.pos.xyz;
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
                [unroll] for (int k = 0; k < 4; k++) { s += a * N2(p); p = p * 2.03 + 17.1; a *= 0.5; }
                return s;
            }

            float3 Line(int k, float3 p, float3 n, float3 v, float3 diff, float3 f0, float rough)
            {
                float3 l0 = _LLa[k].xyz - p, l1 = _LLb[k].xyz - p;
                float rad = max(_LLa[k].w, 0.005);
                float d0 = length(l0), d1 = length(l1);
                float nl = 2.0 * saturate(dot(n, l0) / (2.0 * d0) + dot(n, l1) / (2.0 * d1)) / (d0 * d1 + dot(l0, l1) + 2.0);
                float3 col = diff * nl;
                float3 r = reflect(-v, n);
                float3 ld = l1 - l0;
                float rl = dot(r, ld);
                float t = saturate((dot(r, l0) * rl - dot(l0, ld)) / max(dot(ld, ld) - rl * rl, 1e-5));
                float3 lp = l0 + t * ld;
                float dist = max(length(lp), 1e-3);
                float3 l = lp / dist;
                float3 h = normalize(l + v);
                float nh = saturate(dot(n, h)), nlv = saturate(dot(n, l)), nv = saturate(dot(n, v)) + 1e-4;
                float al = max(rough * rough, 0.003);
                float al2 = saturate(al + rad / (2.0 * dist));
                float norm = (al / al2) * (al / al2);
                float dd = nh * nh * (al2 * al2 - 1.0) + 1.0;
                float D = al2 * al2 / (3.14159 * dd * dd) * norm;
                float3 F = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(h, v)), 5.0);
                float vis = 0.25 / max(max(nlv, nv), 0.1);
                col += D * F * vis * nlv * saturate((length(ld) + 4.0 * rad) / (dist + 0.5)) * 1.5;
                return col * _LLc[k].rgb;
            }

            float3 Lights(float3 p, float3 n, float3 v, float3 diff, float3 f0, float rough)
            {
                float3 acc = _LAmb.rgb * (diff + f0 * 0.3);
                int cnt = (int)_LLn;
                [loop] for (int k = 0; k < NL; k++)
                {
                    if (k >= cnt) break;
                    acc += Line(k, p, n, v, diff, f0, rough);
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
                    float lit = smoothstep(_Emit.w + 0.012, _Emit.w - 0.012, i.uv.y);
                    float core = pow(saturate(dot(n, v)), 2.0);
                    float lv = max(max(_Emit.r, _Emit.g), _Emit.b);
                    float3 gas = _Emit.rgb * lit * (0.55 + 0.45 * core);
                    gas += lv * _Emit.rgb / max(lv, 1e-3) * lit * core * core * lv * 0.08;
                    float3 glass = Lights(p, n, v, 0.0, 0.04, 0.08) * 0.3 + _Emit.rgb * 0.01;
                    col = gas + glass * (1.0 - lit * 0.7);
                }
                else if (mode == 9)
                {
                    float2 q = i.uv - 0.5;
                    float haze = F2(float2(i.uv.x * 2.0 + _Time.y * 0.03, i.uv.y * 1.5));
                    float g = (1.0 - 0.55 * dot(q, q) * 2.0) * (0.85 + 0.3 * haze);
                    col = _Emit.rgb * g;
                }
                else if (mode == 5)
                {
                    // A bulb: brightest where we look through its centre.
                    float c = saturate(dot(n, v));
                    float3 glow = _Emit.rgb * (0.15 + 0.85 * pow(c, 3.0)) + _Emit.rgb * pow(c, 24.0) * 1.5;
                    col = glow + Lights(p, n, v, 0.0, 0.05, 0.04);
                }
                else
                {
                    float3 base; float metal, rough;
                    if (mode == 0)
                    {
                        float g = F2(p.xy * 9.0 + p.z * 3.0);
                        base = lerp(0.03, 0.06, g).xxx; metal = 0.0; rough = 0.55;
                    }
                    else if (mode == 1)
                    {
                        float streak = F2(float2(i.uv.x * 3.0, i.uv.y * 160.0));
                        base = 0.05.xxx; metal = 0.9; rough = 0.33 * lerp(0.88, 1.12, streak);
                    }
                    else if (mode == 2)
                    {
                        base = 0.85.xxx; metal = 1.0; rough = 0.06;
                    }
                    else if (mode == 3)
                    {
                        base = 0.008.xxx; metal = 0.0; rough = 0.06 + 0.05 * F2(p.xz * 0.8);
                    }
                    else if (mode == 8)
                    {
                        float m = F2(p.xy * 1.3 + p.zx * 0.7) * 0.6 + F2(p.xz * 6.0 + p.y * 4.0) * 0.4;
                        base = lerp(0.1, 0.2, m).xxx; metal = 0.0; rough = 0.85;
                    }
                    else if (mode == 6)
                    {
                        base = 0.04.xxx; metal = 0.0; rough = 0.35;
                    }
                    else
                    {
                        float big = F2(p.xz * 0.35);
                        float wet = smoothstep(0.42, 0.62, big);
                        base = lerp(0.018, 0.05, F2(p.xz * 18.0)).xxx; metal = 0.0; rough = lerp(0.5, 0.05, wet);
                    }
                    float3 diff = base * (1.0 - metal);
                    float3 f0 = lerp(0.04.xxx, base, metal);
                    col = Lights(p, n, v, diff, f0, rough);
                }
                float d = length(_WorldSpaceCameraPos - p);
                col *= exp(-d / max(_LAmb.w, 1.0));
                return float4(col, 1.0);
            }
            ENDHLSL
        }
    }
}
