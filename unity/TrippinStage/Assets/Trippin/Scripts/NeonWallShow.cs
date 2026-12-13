// unity_neon_wall: a wall of bent neon glyphs (chevrons, rings, squares,
// zigzags, spirals, brackets) mounted on a dark panel among hanging cables,
// in warm gold; the glyphs are the only lights, so the cables and the wet
// floor catch them (LitKit, HqLit.shader).
//  - Shape: how much of each glyph's tube is lit is the spectrum across the
//    wall (left = bass, right = highs); a build draws them in, a drop lights
//    them all.
//  - Motion: on every beat a wave of light sweeps across the columns, left
//    to right for two bars, back for the next two (Trippin's beat); the
//    glyphs sway a few degrees with the phrase, the camera dollies along
//    the wall on the energy clock.
//  - Breakdown: the waves stop and a slow swell drifts across the wall.
//  - Colour: the palette's two ends (Palette control: back to warm gold).
using UnityEngine;

namespace TrippinStage
{
    public sealed class NeonWallShow : LitShow
    {
        const int Cols = 11, Rows = 5;
        const float Dx = 1.3f, Dy = 1.15f, Y0 = 0.6f, Zg = -0.16f;

        protected override Color ClassicA => new Color(1f, 0.55f, 0.18f);
        protected override Color ClassicB => new Color(1f, 0.85f, 0.6f);

        Mesh _panel, _floor;
        readonly Mesh[] _glyph = new Mesh[Cols * Rows];
        readonly Vector3[] _pos = new Vector3[Cols * Rows];
        readonly float[] _share = new float[Cols * Rows], _sway = new float[Cols * Rows];
        readonly System.Collections.Generic.List<Mesh> _cables = new System.Collections.Generic.List<Mesh>();
        readonly Color[] _colLight = new Color[Cols];
        int _shot = -1;
        float _kick, _swell;

        static System.Collections.Generic.List<Vector3> Glyph(int type, float rot)
        {
            var g = new System.Collections.Generic.List<Vector3>();
            switch (type)
            {
                case 0: g.AddRange(new[] { new Vector3(-0.28f, 0.48f, 0), new Vector3(0.3f, 0f, 0), new Vector3(-0.28f, -0.48f, 0) }); break;
                case 1: g.AddRange(new[] { new Vector3(0f, 0.42f, 0), new Vector3(0.42f, 0.42f, 0), new Vector3(0.42f, -0.42f, 0), new Vector3(-0.42f, -0.42f, 0), new Vector3(-0.42f, 0.42f, 0), new Vector3(0f, 0.42f, 0) }); break;
                case 2: return LitMesh.Circle(0.44f, 72);
                case 3: g.AddRange(new[] { new Vector3(-0.5f, -0.3f, 0), new Vector3(-0.25f, 0.3f, 0), new Vector3(0f, -0.3f, 0), new Vector3(0.25f, 0.3f, 0), new Vector3(0.5f, -0.3f, 0) }); break;
                case 4:
                    {
                        float r = 0.46f; var p = new Vector3(-r, r, 0); g.Add(p);
                        int[] dx = { 1, 0, -1, 0 }, dy = { 0, -1, 0, 1 };
                        float len = 2f * r;
                        for (int k = 0; k < 7; k++)
                        {
                            p += new Vector3(dx[k % 4], dy[k % 4], 0) * len; g.Add(p);
                            if (k % 2 == 0) len -= 0.18f;
                        }
                        break;
                    }
                default: g.AddRange(new[] { new Vector3(-0.36f, 0.46f, 0), new Vector3(-0.36f, -0.4f, 0), new Vector3(0.36f, -0.4f, 0), new Vector3(0.36f, 0.46f, 0) }); break;
            }
            var q = Quaternion.Euler(0, 0, rot);
            for (int i = 0; i < g.Count; i++) g[i] = q * g[i];
            return LitMesh.Smooth(g, 3);
        }

        protected override void Build()
        {
            Env(60f, 0.02f, false);
            LitMaterials();
            _panel = GearMesh.RoundedBox(new Vector3(34f, 14f, 0.2f), 0f, 1, "wall panel");
            _floor = GearMesh.RoundedBox(new Vector3(34f, 0.2f, 16f), 0f, 1, "wall floor");
            for (int r = 0; r < Rows; r++)
                for (int c = 0; c < Cols; c++)
                {
                    int i = r * Cols + c;
                    int type = (int)(Kit.H(i, 3) * 6f);
                    float rot = Mathf.Floor(Kit.H(i, 5) * 4f) * 90f;
                    _glyph[i] = LitMesh.Tube(Glyph(type, rot), 0.028f, 120, 10, "glyph");
                    _pos[i] = new Vector3((c - (Cols - 1) * 0.5f) * Dx + (Kit.H(i, 7) - 0.5f) * 0.15f, Y0 + r * Dy, Zg - Kit.H(i, 8) * 0.08f);
                    _sway[i] = (Kit.H(i, 9) - 0.5f) * 2f;
                    _share[i] = 1f;
                    // Its feed cables, up to the top of the wall.
                    for (int k = 0; k < 2; k++)
                    {
                        var a = _pos[i] + new Vector3((k - 0.5f) * 0.4f, 0.3f, 0.06f);
                        var b = new Vector3(a.x + (Kit.H(i, 11 + k) - 0.5f) * 2.5f, 7f, -0.06f);
                        _cables.Add(LitMesh.Tube(LitMesh.Catenary(a, b, 0.6f + Kit.H(i, 13 + k) * 0.8f), 0.009f, 32, 6, "cable"));
                    }
                }
            // Loose cable runs draped across the wall behind the glyphs.
            for (int k = 0; k < 140; k++)
            {
                float x0 = (Kit.H(k, 21) - 0.5f) * 18f, y0 = 0.1f + Kit.H(k, 22) * 6.2f;
                // Most behind the glyphs, a fifth hanging in front of them.
                float z = Kit.H(k, 28) < 0.2f ? -0.24f - Kit.H(k, 23) * 0.08f : -0.03f - Kit.H(k, 23) * 0.1f;
                var a = new Vector3(x0, y0, z);
                var b = new Vector3(x0 + (Kit.H(k, 24) - 0.5f) * 5f, y0 + (Kit.H(k, 25) - 0.5f) * 1.5f, a.z);
                _cables.Add(LitMesh.Tube(LitMesh.Catenary(a, b, 0.3f + Kit.H(k, 26) * 1.2f), 0.007f + Kit.H(k, 27) * 0.006f, 32, 6, "drape"));
            }
        }

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float ph = b - Mathf.Floor(b);
            int bar = Mathf.FloorToInt(b / 4f);
            bool rightToLeft = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float amp = (0.5f + 0.9f * _kick + 0.5f * rx.bassFast) * accent * (1f - calm);
            _swell += dt * (0.12f + 0.08f * rx.lum);
            float phrase = Mathf.Sin(b / 32f * Mathf.PI);

            GearDraw.Draw(_panel, mPanel, GearDraw.T(new Vector3(0f, 3f, 0.1f)));
            GearDraw.Draw(_floor, mWet, GearDraw.T(new Vector3(0f, -0.3f, -8f)));
            foreach (var m in _cables) GearDraw.Draw(m, mCable, Matrix4x4.identity);

            for (int r = 0; r < Rows; r++)
                for (int c = 0; c < Cols; c++)
                {
                    int i = r * Cols + c;
                    float x = c / (Cols - 1f);
                    float order = rightToLeft ? 1f - x : x;
                    float wave = Pulse(ph, order * 0.55f) * amp;
                    float drift = 0.5f + 0.5f * Mathf.Sin((_swell - x * 0.7f - r * 0.15f) * Mathf.PI * 2f);
                    wave = Mathf.Lerp(wave, drift * 0.8f, calm);
                    float spec = rx.Spec(0.05f + 0.9f * x);
                    float want = Mathf.Lerp(0.25f + 0.75f * Mathf.Clamp01(spec * 1.3f + r * 0.05f), 1f, calm);
                    want = Mathf.Lerp(want, 0.15f, rx.tension * 0.8f);
                    want = Mathf.Lerp(want, 1f, rx.impact);
                    _share[i] = Eased.Follow(_share[i], want, 10f, 2.5f, dt);
                    float level = (0.3f + wave) * gain * (1f + rx.impact * 0.8f) * 2.4f;
                    var col = (c + r) % 3 == 0 ? colB : colA;
                    var q = Quaternion.Euler(0, 0, _sway[i] * 6f * phrase);
                    GearDraw.Draw(_glyph[i], mNeon, GearDraw.TRS(_pos[i], q), Emit(col, level, _share[i]));
                    _colLight[c] += col * (level * cast * (0.3f + 0.7f * _share[i]));
                }
            // The light thrown: one line per column, down its glyphs.
            for (int c = 0; c < Cols; c++)
            {
                float x = (c - (Cols - 1) * 0.5f) * Dx;
                LineLights.Add(new Vector3(x, Y0, Zg - 0.05f), new Vector3(x, Y0 + (Rows - 1) * Dy, Zg - 0.05f), _colLight[c] * 0.6f, 0.45f);
                _colLight[c] = Color.black;
            }
            PushLights(30f, 0.004f);
            hazeScale = 0.6f;

            // Shots: wide, close, low; the camera dollies along the wall.
            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float x0 = 3.2f * Mathf.Sin(travel / 64f * Mathf.PI * 2f);
            Vector3 pos, look; float fd;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(x0, 2.9f, -5.5f); look = new Vector3(x0 * 0.7f, 2.9f, 0f); fd = 5.5f; break;
                case 1: pos = new Vector3(x0 * 0.5f + 1f, 3.2f, -2.4f); look = new Vector3(x0 * 0.5f + 0.4f, 3.0f, 0f); fd = 2.5f; break;
                case 2: pos = new Vector3(x0, 0.4f, -3.6f); look = new Vector3(x0 * 0.8f, 3.4f, 0f); fd = 4.2f; break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(fd, calm > 0.5f ? 4f : 5.6f, 50f);
        }
    }
}
