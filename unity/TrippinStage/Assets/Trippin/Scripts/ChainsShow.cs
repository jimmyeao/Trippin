// unity_chains: steel chains and barbed wire hanging in the dark in front of
// red light bars, swinging with the music (LitKit). After Resolume's "Thorns".
//  - Shape: the chains and wires bend and swing: each takes a push on every
//    kick (alternate ones the other way) and swings back; the bass lifts the
//    swing; a white bar low across the frame is a level meter.
//  - Motion: the strands twist slowly on the energy clock, the twist turning
//    back with the phrase; on every beat a wave of light runs across the red
//    bars behind them (back every two bars); the camera drifts.
//  - Breakdown: the swinging dies to a slow sway and the bars glow steadily.
//  - Colour: the bars in the palette's first colour, the meter in the
//    softened second (Palette control: back to blood red and white).
using UnityEngine;

namespace TrippinStage
{
    public sealed class ChainsShow : LitShow
    {
        const int N = 9, Links = 34;
        const float Top = 7.6f, Pitch = 0.205f, Spacing = 0.95f, Wire = 7.2f, Seg = Wire / 12f;

        protected override Color ClassicA => new Color(1f, 0.08f, 0.06f);
        protected override Color ClassicB => new Color(1f, 0.95f, 0.92f);
        protected override Vector3 PaletteSpots => new Vector3(0.0f, 0.65f, 0.75f);

        Mesh _link, _wire, _barb, _back, _floor, _redBar, _meter;
        readonly float[] _x = new float[N], _sw = new float[N], _sv = new float[N], _zw = new float[N], _zv = new float[N], _barLv = new float[N];
        readonly bool[] _isWire = new bool[N];
        float _kick, _lastKick, _twist, _lastTravel = -1f, _meterShare = 1f;
        int _shot = -1;

        protected override void Build()
        {
            Env(60f, 0.03f, false);
            LitMaterials();
            // A link: a stadium loop of round bar.
            var pts = new System.Collections.Generic.List<Vector3>();
            const float L = 0.13f, R = 0.065f;
            for (int i = 0; i <= 40; i++)
            {
                float a = i / 40f * Mathf.PI * 2f;
                float y = Mathf.Sin(a) * R + (Mathf.Sin(a) >= 0f ? L * 0.5f : -L * 0.5f);
                pts.Add(new Vector3(Mathf.Cos(a) * R, y, 0f));
            }
            _link = LitMesh.Tube(pts, 0.018f, 64, 8, "chain link");
            // Barbed wire: two strands twisted round each other.
            var a1 = new System.Collections.Generic.List<Vector3>();
            var a2 = new System.Collections.Generic.List<Vector3>();
            for (int i = 0; i <= 60; i++)
            {
                float y = -i / 60f * Seg, th = y * 22f;
                a1.Add(new Vector3(Mathf.Cos(th) * 0.012f, y, Mathf.Sin(th) * 0.012f));
                a2.Add(new Vector3(-Mathf.Cos(th) * 0.012f, y, -Mathf.Sin(th) * 0.012f));
            }
            var c1 = new CombineInstance { mesh = LitMesh.Tube(a1, 0.012f, 60, 6), transform = Matrix4x4.identity };
            var c2 = new CombineInstance { mesh = LitMesh.Tube(a2, 0.012f, 60, 6), transform = Matrix4x4.identity };
            _wire = new Mesh { name = "barbed wire" };
            _wire.CombineMeshes(new[] { c1, c2 });
            // A barb: four short spikes splayed out.
            var spikes = new CombineInstance[4];
            for (int k = 0; k < 4; k++)
            {
                float a = k * 90f + 45f;
                var d = Quaternion.Euler(0f, a, 0f) * new Vector3(1f, 0f, 0f);
                d = (d + new Vector3(0f, (k % 2 == 0 ? 0.35f : -0.35f), 0f)).normalized;
                spikes[k] = new CombineInstance { mesh = LitMesh.Tube(new[] { Vector3.zero, d * 0.17f }, 0.008f, 4, 5), transform = Matrix4x4.identity };
            }
            _barb = new Mesh { name = "barb" };
            _barb.CombineMeshes(spikes);
            _back = GearMesh.RoundedBox(new Vector3(30f, 14f, 0.2f), 0f, 1, "chains back");
            _floor = GearMesh.RoundedBox(new Vector3(30f, 0.2f, 16f), 0f, 1, "chains floor");
            _redBar = LitMesh.Tube(new[] { new Vector3(0f, 0.3f, 0f), new Vector3(0f, 7.2f, 0f) }, 0.03f, 32, 10, "red bar");
            _meter = LitMesh.Tube(new[] { new Vector3(-3f, 0f, 0f), new Vector3(3f, 0f, 0f) }, 0.05f, 64, 12, "meter bar");
            for (int i = 0; i < N; i++)
            {
                _x[i] = (i - (N - 1) * 0.5f) * Spacing + (Kit.H(i, 3) - 0.5f) * 0.2f;
                _isWire[i] = i % 2 == 0;
            }
        }

        /// The bent strand: offset at depth `s` (0 = top, 1 = bottom) for a swing `a`.
        static float Bend(float s) => s * s * (1.6f - 0.6f * s);

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float ph = b - Mathf.Floor(b);
            float dtr = _lastTravel < 0f ? 0f : travel - _lastTravel;
            if (dtr < 0f) dtr += 4096f;
            _lastTravel = travel;
            float phrase = Mathf.Sin(b / 32f * Mathf.PI);
            _twist += dtr * 25f * phrase;
            // A kick (the eased level crossing up) pushes each strand.
            bool hit = _kick > 0.55f && _lastKick <= 0.55f && calm < 0.5f;
            _lastKick = _kick;
            for (int i = 0; i < N; i++)
            {
                float slow = 0.12f * Mathf.Sin(b / 16f * Mathf.PI + i * 0.9f);
                float lift = 0.1f * Mathf.Clamp01(rx.bassFast * 1.3f) * (1f - calm);
                if (hit) { _sv[i] += (i % 2 == 0 ? 1f : -1f) * (0.9f + 0.5f * Kit.H(i + Mathf.FloorToInt(b), 6)); _zv[i] += (Kit.H(i, Mathf.FloorToInt(b)) - 0.5f) * 0.8f; }
                float target = slow + lift * (i % 2 == 0 ? 1f : -1f);
                _sv[i] += ((target - _sw[i]) * 9f - _sv[i] * 2.2f) * dt;
                _zv[i] += ((-_zw[i]) * 7f - _zv[i] * 2f) * dt;
                _sw[i] += _sv[i] * dt; _zw[i] += _zv[i] * dt;
            }

            GearDraw.Draw(_back, mPanel, GearDraw.T(new Vector3(0f, 4f, 1.6f)));
            GearDraw.Draw(_floor, mWet, GearDraw.T(new Vector3(0f, -0.1f, -5f)));
            int bar = Mathf.FloorToInt(b / 4f);
            bool back = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float amp = (0.5f + 0.9f * _kick) * accent * (1f - calm);
            // Red bars between the strands, behind them.
            for (int i = 0; i <= N; i++)
            {
                if (i % 2 == 1 && i != N) continue;
                float x = (i - N * 0.5f) * Spacing;
                float x01 = i / (float)N;
                float wave = Pulse(ph, (back ? 1f - x01 : x01) * 0.5f) * amp;
                float lv = (0.4f + wave + 0.4f * calm) * gain * 1.5f;
                GearDraw.Draw(_redBar, mNeon, GearDraw.T(new Vector3(x, 0f, 1.1f)), Emit(colA, lv));
                LineLights.Add(new Vector3(x, 0.3f, 1.1f), new Vector3(x, 7.2f, 1.1f), colA * (lv * cast * 0.6f), 0.06f);
            }
            // The meter, low across the front.
            _meterShare = Eased.Follow(_meterShare, Mathf.Lerp(0.12f + 0.88f * Mathf.Clamp01(rx.Spec(0.1f) * 1.5f), 0.7f, calm), 14f, 3f, dt);
            float mLv = (0.7f + 0.5f * rx.lum) * gain * 1.6f;
            GearDraw.Draw(_meter, mNeon, GearDraw.T(new Vector3(0f, 1.0f, -0.6f)), Emit(colB, mLv, _meterShare));
            LineLights.Add(new Vector3(-3f, 1.0f, -0.6f), new Vector3(-3f + 6f * _meterShare, 1.0f, -0.6f), colB * (mLv * cast * 0.35f), 0.05f);
            // A cold top light for the steel.
            LineLights.Add(new Vector3(-4f, 8f, -2f), new Vector3(4f, 8f, -2f), new Color(0.3f, 0.32f, 0.36f), 0.8f);
            // A white key from in front, high: the chrome's highlights.
            LineLights.Add(new Vector3(-5f, 6.5f, -4.5f), new Vector3(5f, 6.5f, -4.5f), colB * (2.4f * cast), 0.5f);
            LineLights.Add(new Vector3(-6f, 2f, -3.5f), new Vector3(-6f, 6f, -3.5f), colB * (1.2f * cast), 0.4f);

            for (int i = 0; i < N; i++)
            {
                float tw = _twist * (i % 2 == 0 ? 1f : -0.7f) + i * 40f;
                if (_isWire[i])
                {
                    // The wire as a whole, leaning with its swing; barbs along it.
                    var top = new Vector3(_x[i], Top, 0f);
                    for (int k = 0; k < 24; k++)
                    {
                        float sk = (k + 0.5f) / 24f;
                        var p = top + new Vector3(_sw[i] * Bend(sk), -sk * Wire, _zw[i] * Bend(sk));
                        var tq = Quaternion.Euler(0f, tw + k * 47f, 0f);
                        GearDraw.Draw(_barb, mSteel, Matrix4x4.TRS(p, tq, Vector3.one));
                    }
                    // The strand: drawn in 12 segments following the bend.
                    for (int k = 0; k < 12; k++)
                    {
                        float s0 = k / 12f, s1 = (k + 1) / 12f;
                        var p0 = top + new Vector3(_sw[i] * Bend(s0), -s0 * Wire, _zw[i] * Bend(s0));
                        var p1 = top + new Vector3(_sw[i] * Bend(s1), -s1 * Wire, _zw[i] * Bend(s1));
                        var dir = p1 - p0;
                        var q = Quaternion.FromToRotation(Vector3.down, dir.normalized) * Quaternion.Euler(0f, tw, 0f);
                        float sc = dir.magnitude / Seg;
                        GearDraw.Draw(_wire, mSteel, Matrix4x4.TRS(p0, q, new Vector3(1f, sc, 1f)));
                    }
                }
                else
                {
                    var top = new Vector3(_x[i], Top, 0f);
                    float total = Links * Pitch;
                    for (int k = 0; k < Links; k++)
                    {
                        float sk = (k + 0.5f) * Pitch / total;
                        var p = top + new Vector3(_sw[i] * Bend(sk), -sk * total, _zw[i] * Bend(sk));
                        float ds = 0.02f;
                        var p2 = top + new Vector3(_sw[i] * Bend(sk + ds), -(sk + ds) * total, _zw[i] * Bend(sk + ds));
                        var q = Quaternion.FromToRotation(Vector3.down, (p2 - p).normalized) * Quaternion.Euler(0f, tw + (k % 2) * 90f, 0f);
                        GearDraw.Draw(_link, mChrome, Matrix4x4.TRS(p, q, Vector3.one));
                    }
                }
            }
            PushLights(30f, 0.003f);
            hazeScale = 0.6f;

            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float drift = Mathf.Sin(travel / 64f * Mathf.PI * 2f);
            Vector3 pos, look;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(drift * 0.8f, 3.6f, -6.5f); look = new Vector3(drift * 0.3f, 3.6f, 0f); break;
                case 1: pos = new Vector3(1.6f + drift * 0.6f, 4.6f, -2.6f); look = new Vector3(0.6f, 4.2f, 0f); break;
                case 2: pos = new Vector3(drift * 0.6f, 0.8f, -4.5f); look = new Vector3(0f, 4.4f, 0f); break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(Vector3.Distance(pos, look), 5.6f, 50f);
        }
    }
}
