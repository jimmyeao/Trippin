// Adds a texture onto the target (NeonTextLayer: the words' own render,
// added over the show's frame). Graphics.Blit binds the source as _MainTex.
Shader "Trippin/AddBlit"
{
    Properties
    {
        _MainTex ("Source", 2D) = "black" {}
    }
    SubShader
    {
        Tags { "RenderType"="Transparent" "Queue"="Overlay" "RenderPipeline"="UniversalPipeline" }
        Blend One One
        ZWrite Off
        ZTest Always
        Cull Off
        Pass
        {
            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"

            TEXTURE2D(_MainTex);
            SAMPLER(sampler_MainTex);

            struct A { float4 pos : POSITION; float2 uv : TEXCOORD0; };
            struct V { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; };

            V vert(A i) { V o; o.pos = TransformObjectToHClip(i.pos.xyz); o.uv = i.uv; return o; }

            float4 frag(V i) : SV_Target
            {
                return float4(SAMPLE_TEXTURE2D(_MainTex, sampler_MainTex, i.uv).rgb, 0);
            }
            ENDHLSL
        }
    }
}
