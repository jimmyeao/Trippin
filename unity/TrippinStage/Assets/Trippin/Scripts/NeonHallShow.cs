// unity_neon_hall: a hall of brushed steel over wet concrete, framed by nine
// neon-tube portals in amber and cool white (HqHall.shader). The portals are
// the only lights: the walls catch them as glints, the wet floor as streaks.
// Pilot of the Resolume-footage quality bar (restrained colour, lit
// materials, practical light fixtures, one strong composition); the same
// hall is rendered offline in tools/blender_neon_hall.py for comparison.
//  - Shape: how much of each portal's loop is lit is the music: the live
//    spectrum from the nearest portal (bass) to the farthest (highs), drawn
//    from the top centre down both sides. A build draws every loop in to the
//    top; the drop lights them all.
//  - Motion: on every beat a wave of light runs through the portals, far to
//    near for two bars, near to far for the next two (Trippin's beat, so it
//    lands on the kick); its height follows the kick and the bass. In a
//    breakdown the waves stop and a slow swell drifts down the hall on the
//    energy clock.
//  - Energy: the glow follows loudness (Rx.Gain).
//  - The camera holds one composition at a time (centred, low, high), a new
//    one every 8 bars, swaying slowly with the phrase. Never a flight.
// Controls: glow, haze, sway.
using UnityEngine;

namespace TrippinStage
{
    public sealed class NeonHallShow : KitShow
    {
        public Material hallMat;

        [TrippinParam("Glow", 0.2f, 2f)] public float glow = 1f;
        [TrippinParam("Haze", 0f, 2f)] public float hazeAmt = 1f;
        [TrippinParam("Sway", 0f, 2f)] public float sway = 1f;
        [TrippinParam("Room light", 0f, 0.5f)] public float cast = 0.12f;

        const int NP = 9;
        const float W = 6f, Hgt = 4.2f, Len = 40f, Z0 = 4f, Step = 4f;
        const float HW = W / 2f - 0.45f, Y0 = 0.25f, Y1 = Hgt - 0.45f, TubeR = 0.028f;
        static readonly Color Amber = new Color(1f, 0.3f, 0.04f), White = new Color(0.78f, 0.88f, 1f);

        Material _floor, _wall, _ceil, _chan, _tube;
        Mesh _floorM, _wallM, _ceilM, _backM, _ribSide, _ribTop, _loop, _chanLoop;
        readonly Vector4[] _lv = new Vector4[NP], _col = new Vector4[NP];
        readonly float[] _share = new float[NP], _wave = new float[NP];
        int _shot = -1;
        float _bass, _kick, _swell;

        Material M(int mode)
        {
            var m = new Material(hallMat);
            m.SetFloat("_Mode", mode);
            return m;
        }

        static Vector3[] RoundedRect(float hw, float y0, float y1, float z, float r, int seg)
        {
            // From the top centre, clockwise seen from the camera (towards +x first), back to the top centre.
            var pts = new System.Collections.Generic.List<Vector3> { new Vector3(0f, y1, z) };
            var corners = new[] { (hw - r, y1 - r, 90f), (hw - r, y0 + r, 0f), (-hw + r, y0 + r, -90f), (-hw + r, y1 - r, -180f) };
            foreach (var (cx, cy, a0) in corners)
                for (int k = 0; k <= seg; k++)
                {
                    float a = (a0 - 90f * k / seg) * Mathf.Deg2Rad;
                    pts.Add(new Vector3(cx + r * Mathf.Cos(a), cy + r * Mathf.Sin(a), z));
                }
            pts.Add(new Vector3(0f, y1, z));
            // Even spacing, so uv.y (the share of the loop) is the share of its length.
            var even = new System.Collections.Generic.List<Vector3>();
            float total = 0f;
            for (int i = 1; i < pts.Count; i++) total += Vector3.Distance(pts[i - 1], pts[i]);
            int n = 160;
            int j = 1; float acc = 0f;
            for (int s = 0; s <= n; s++)
            {
                float want = total * s / n;
                while (j < pts.Count - 1 && acc + Vector3.Distance(pts[j - 1], pts[j]) < want) { acc += Vector3.Distance(pts[j - 1], pts[j]); j++; }
                float segLen = Vector3.Distance(pts[j - 1], pts[j]);
                float t = segLen > 1e-5f ? Mathf.Clamp01((want - acc) / segLen) : 0f;
                even.Add(Vector3.Lerp(pts[j - 1], pts[j], t));
            }
            return even.ToArray();
        }

        protected override void Build()
        {
            Env(90f, 0.035f, false);
            _floor = M(0); _wall = M(1); _ceil = M(2); _chan = M(3); _tube = M(4);
            _floorM = GearMesh.RoundedBox(new Vector3(W + 1f, 0.2f, Len + 4f), 0f, 1, "hall floor");
            _ceilM = GearMesh.RoundedBox(new Vector3(W + 1f, 0.2f, Len + 4f), 0f, 1, "hall ceiling");
            _wallM = GearMesh.RoundedBox(new Vector3(0.2f, Hgt, Len + 4f), 0f, 1, "hall wall");
            _backM = GearMesh.RoundedBox(new Vector3(W + 1f, Hgt, 0.2f), 0f, 1, "hall end");
            _ribSide = GearMesh.RoundedBox(new Vector3(0.35f, Hgt, 0.5f), 0.02f, 2, "rib side");
            _ribTop = GearMesh.RoundedBox(new Vector3(W, 0.3f, 0.5f), 0.02f, 2, "rib top");
            var loop = RoundedRect(HW, Y0, Y1, 0f, 0.18f, 6);
            var rad = new float[loop.Length];
            for (int i = 0; i < rad.Length; i++) rad[i] = TubeR;
            _loop = GearMesh.Tube(loop, rad, 10, "neon loop");
            var chan = RoundedRect(HW, Y0, Y1, 0.06f, 0.18f, 6);
            var crad = new float[chan.Length];
            for (int i = 0; i < crad.Length; i++) crad[i] = 0.06f;
            _chanLoop = GearMesh.Tube(chan, crad, 8, "neon channel");
            for (int i = 0; i < NP; i++)
            {
                var c = i % 2 == 0 ? Amber : White;
                _col[i] = new Vector4(c.r, c.g, c.b, 1f);
                _share[i] = 1f;
            }
        }

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            GearDraw.BeginFrame();
            float b = rx.beatS;
            _bass = Eased.Follow(_bass, rx.bassFast, 16f, 3.5f, dt);
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float calm = rx.calm;
            float gain = rx.Gain(0.75f, 1.3f) * glow;

            // The beat's wave: where it is along the hall (0 = near, 1 = far).
            float ph = b - Mathf.Floor(b);
            int bar = Mathf.FloorToInt(b / 4f);
            bool nearToFar = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float waveAmp = (0.5f + 0.9f * _kick + 0.6f * _bass) * accent * (1f - calm);
            _swell += dt * (0.15f + 0.1f * rx.lum);
            for (int i = 0; i < NP; i++)
            {
                float order = nearToFar ? i : (NP - 1 - i);
                float arrive = order / (NP - 1f) * 0.55f;
                float d = ph - arrive;
                float pulse = d < 0f ? Mathf.Exp(-(d / 0.035f) * (d / 0.035f)) : Mathf.Exp(-d / 0.16f);
                float prev = Mathf.Exp(-(ph + 1f - arrive) / 0.16f) * 0.6f;
                float beatWave = (pulse + prev) * waveAmp;
                // Breakdown: a slow swell drifting away down the hall.
                float drift = 0.5f + 0.5f * Mathf.Sin((_swell - i * 0.09f) * Mathf.PI * 2f);
                _wave[i] = Mathf.Lerp(beatWave, drift * 0.8f, calm);

                // Shape: the lit share of the loop is the spectrum, near = bass.
                float spec = rx.Spec((i + 0.5f) / NP);
                float want = Mathf.Lerp(0.3f + 0.7f * Mathf.Clamp01(spec * 1.3f), 0.95f, calm);
                want = Mathf.Lerp(want, 0.18f, rx.tension * 0.8f);        // a build draws the loops in
                want = Mathf.Lerp(want, 1f, rx.impact);                    // the drop lights them all
                _share[i] = Eased.Follow(_share[i], want, 10f, 2.5f, dt);
                float level = (0.35f + _wave[i]) * gain * (1f + rx.impact * 0.8f);
                _lv[i] = new Vector4(level * 2.2f, _share[i], 0f, 0f);
            }
            Shader.SetGlobalVector("_NHall", new Vector4(HW, Y0, Y1, Z0));
            Shader.SetGlobalVector("_NStep", new Vector4(Step, TubeR, NP, 38f));
            Shader.SetGlobalVectorArray("_NLv", _lv);
            Shader.SetGlobalVectorArray("_NCol", _col);
            Shader.SetGlobalVector("_NAmb", new Vector4(0.002f, 0.002f, 0.0025f, cast));

            // The hall: fixed (architecture never changes shape).
            GearDraw.Draw(_floorM, _floor, GearDraw.T(new Vector3(0f, -0.1f, Len / 2f)));
            GearDraw.Draw(_ceilM, _ceil, GearDraw.T(new Vector3(0f, Hgt + 0.1f, Len / 2f)));
            GearDraw.Draw(_wallM, _wall, GearDraw.T(new Vector3(-W / 2f - 0.1f, Hgt / 2f, Len / 2f)));
            GearDraw.Draw(_wallM, _wall, GearDraw.T(new Vector3(W / 2f + 0.1f, Hgt / 2f, Len / 2f)));
            GearDraw.Draw(_backM, _chan, GearDraw.T(new Vector3(0f, Hgt / 2f, Len + 1.5f)));
            for (int i = 0; i < NP; i++)
            {
                float z = Z0 + i * Step;
                GearDraw.Draw(_ribSide, _chan, GearDraw.T(new Vector3(-W / 2f + 0.17f, Hgt / 2f, z + 0.3f)));
                GearDraw.Draw(_ribSide, _chan, GearDraw.T(new Vector3(W / 2f - 0.17f, Hgt / 2f, z + 0.3f)));
                GearDraw.Draw(_ribTop, _chan, GearDraw.T(new Vector3(0f, Hgt - 0.15f, z + 0.3f)));
                GearDraw.Draw(_chanLoop, _chan, GearDraw.T(new Vector3(0f, 0f, z)));
                var pr = GearDraw.Props;
                pr.SetFloat("_Idx", i);
                GearDraw.Draw(_loop, _tube, GearDraw.T(new Vector3(0f, 0f, z)), pr);
            }
            hazeScale = hazeAmt;

            // Shots: one composition per 8 bars, the camera well before the
            // first portal (nothing near the lens), swaying with the phrase.
            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float u = Mathf.Sin(Mathf.Repeat(b, 32f) / 32f * Mathf.PI * 2f) * sway;
            Vector3 pos, look;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(0.25f * u, 1.45f, -1f); look = new Vector3(0f, 1.9f, 20f); break;
                case 1: pos = new Vector3(-1.2f + 0.2f * u, 0.45f, 0.5f); look = new Vector3(0.6f, 2.2f, 18f); break;
                case 2: pos = new Vector3(0.2f * u, 3.2f, -0.5f); look = new Vector3(0f, 1.2f, 22f); break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 62f;
            HqPost.Focus(12f, rx.calm > 0.5f ? 4f : 5.6f, 35f);
        }
    }
}
