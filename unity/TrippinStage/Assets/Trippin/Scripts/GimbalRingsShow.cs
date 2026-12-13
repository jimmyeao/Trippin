// unity_gimbal_rings: four nested chrome rings, a gyroscope hung in the
// dark over a black mirror floor. A neon strip runs round the inside of each
// ring; the strips and one soft bar overhead are the only lights, so the
// chrome shows the other rings' neon as moving glints (LitKit, HqLit).
//  - Shape: each ring's neon draws round its circle with its band (outer =
//    bass .. inner = highs), and the ring swells with it and the kick; a
//    build draws them in, a drop lights them all.
//  - Motion: the rings turn on their nested axes on the energy clock, the
//    spin swinging round and reversing over each 8 bars; on every beat a
//    wave of light runs from the outer ring in (out again every two bars).
//  - Breakdown: the waves stop and a slow swell rolls through the rings.
//  - The camera orbits slowly; wide, close and low shots, one per 8 bars.
using UnityEngine;

namespace TrippinStage
{
    public sealed class GimbalRingsShow : LitShow
    {
        const int N = 4;
        static readonly float[] Radius = { 2.2f, 1.72f, 1.26f, 0.82f };
        static readonly float[] Rate = { 9f, -14f, 19f, -26f };     // degrees per beat

        protected override Color ClassicA => new Color(0.25f, 0.85f, 1f);
        protected override Color ClassicB => new Color(0.8f, 0.95f, 1f);

        Mesh _floor;
        readonly Mesh[] _ring = new Mesh[N], _neon = new Mesh[N];
        readonly float[] _ang = new float[N], _share = new float[N], _swellK = new float[N];
        float _lastTravel = -1f, _kick, _swell;
        int _shot = -1;

        protected override void Build()
        {
            Env(60f, 0.02f, false);
            LitMaterials();
            _floor = GearMesh.RoundedBox(new Vector3(60f, 0.2f, 60f), 0f, 1, "mirror floor");
            for (int k = 0; k < N; k++)
            {
                _ring[k] = LitMesh.Tube(LitMesh.Circle(Radius[k], 160), 0.07f, 160, 16, "gimbal ring");
                _neon[k] = LitMesh.Tube(LitMesh.Circle(Radius[k] - 0.08f, 160), 0.022f, 160, 10, "gimbal neon");
                _share[k] = 1f;
            }
        }

        Quaternion Axis(int k, float a) => k % 2 == 0 ? Quaternion.Euler(0f, a, 0f) : Quaternion.Euler(a, 0f, 0f);

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float dtr = _lastTravel < 0f ? 0f : travel - _lastTravel;
            if (dtr < 0f) dtr += 4096f;
            _lastTravel = travel;
            float swing = Mathf.Sin(b / 32f * Mathf.PI);           // reverses over each 8 bars, smoothly
            float ph = b - Mathf.Floor(b);
            int bar = Mathf.FloorToInt(b / 4f);
            bool outward = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float amp = (0.5f + 0.9f * _kick + 0.5f * rx.bassFast) * accent * (1f - calm);
            _swell += dt * (0.12f + 0.08f * rx.lum);
            float[] band = { rx.bassFast, rx.midFast, rx.mhFast, rx.highFast };

            GearDraw.Draw(_floor, mBlack, GearDraw.T(new Vector3(0f, -2.9f, 0f)));
            Quaternion q = Quaternion.identity;
            for (int k = 0; k < N; k++)
            {
                _ang[k] = Mathf.Repeat(_ang[k] + dtr * Rate[k] * swing, 360f);
                q = q * Axis(k, _ang[k]);
                _swellK[k] = Eased.Follow(_swellK[k], 0.08f * Mathf.Clamp01(band[k] * 1.2f) + 0.05f * _kick, 14f, 3.5f, dt);
                float sc = 1f + _swellK[k];
                var m = Matrix4x4.TRS(Vector3.zero, q, Vector3.one * sc);

                float order = outward ? (N - 1 - k) / (N - 1f) : k / (N - 1f);
                float wave = Pulse(ph, order * 0.5f) * amp;
                float drift = 0.5f + 0.5f * Mathf.Sin((_swell - k * 0.18f) * Mathf.PI * 2f);
                wave = Mathf.Lerp(wave, drift * 0.8f, calm);
                float want = Mathf.Lerp(0.3f + 0.7f * Mathf.Clamp01(band[k] * 1.3f), 1f, calm);
                want = Mathf.Lerp(want, 0.12f, rx.tension * 0.8f);
                want = Mathf.Lerp(want, 1f, rx.impact);
                _share[k] = Eased.Follow(_share[k], want, 10f, 2.5f, dt);
                float level = (0.3f + wave) * gain * (1f + rx.impact * 0.8f) * 2.6f;
                var col = k % 2 == 0 ? colA : colB;

                GearDraw.Draw(_ring[k], mChrome, m);
                GearDraw.Draw(_neon[k], mNeon, m, Emit(col, level, _share[k]));
                // The lit arc as 7 chords of line light.
                float r = (Radius[k] - 0.08f);
                const int C = 7;
                var lc = col * (level * cast * 0.5f / C * 3f);
                for (int j = 0; j < C; j++)
                {
                    float a0 = (90f - 360f * _share[k] * j / C) * Mathf.Deg2Rad, a1 = (90f - 360f * _share[k] * (j + 1) / C) * Mathf.Deg2Rad;
                    var p0 = m.MultiplyPoint3x4(new Vector3(Mathf.Cos(a0) * r, Mathf.Sin(a0) * r, 0f));
                    var p1 = m.MultiplyPoint3x4(new Vector3(Mathf.Cos(a1) * r, Mathf.Sin(a1) * r, 0f));
                    LineLights.Add(p0, p1, lc, 0.03f);
                }
            }
            // One soft bar high overhead, so the chrome keeps its form.
            LineLights.Add(new Vector3(-3f, 6f, 1.5f), new Vector3(3f, 6f, 1.5f), new Color(0.5f, 0.52f, 0.55f) * (0.6f + 0.4f * calm), 0.4f);
            PushLights(40f);
            hazeScale = 0.5f;

            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float th = travel * 1.4f * Mathf.Deg2Rad;
            float rad; float y; Vector3 look = new Vector3(0f, 0f, 0f);
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: rad = 7.2f; y = 0.9f; break;
                case 1: rad = 4.6f; y = 0.4f; break;
                case 2: rad = 6.2f; y = -1.9f; look = new Vector3(0f, 0.4f, 0f); break;
            }
            var pos = new Vector3(Mathf.Sin(th) * rad, y, -Mathf.Cos(th) * rad);
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 45f;
            HqPost.Focus(rad, calm > 0.5f ? 4f : 5.6f, 50f);
        }
    }
}
