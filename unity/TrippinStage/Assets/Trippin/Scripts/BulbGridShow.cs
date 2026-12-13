// unity_bulb_grid: a wall of 16 x 9 glass bulbs in steel sockets over a wet
// floor; the bulbs are the only lights (LitKit, HqLit mode 5).
//  - Formations, a new one every 4 bars, morphing in over a beat: rings of
//    light rippling out from the centre on each beat (their reach is the
//    kick), a cross of light riding over the wall on the energy clock, the
//    spectrum as columns (bass left), and a checker swapping on the beat.
//  - Shape: a lit bulb pushes forward out of its socket and swells.
//  - Breakdown: a slow diagonal swell instead of the formations.
//  - Colour: the palette's two ends in diagonal bands (Palette control:
//    back to gold and violet).
//  - The camera: front-on, a close angle with the far bulbs out of focus,
//    and a low one; a slow drift.
using UnityEngine;

namespace TrippinStage
{
    public sealed class BulbGridShow : LitShow
    {
        const int Cols = 16, Rows = 9;
        const float D = 0.55f, Yc = 2.4f;

        protected override Color ClassicA => new Color(1f, 0.62f, 0.2f);
        protected override Color ClassicB => new Color(0.62f, 0.35f, 1f);
        protected override Vector3 PaletteSpots => new Vector3(0.15f, 0.65f, 0.15f);

        Mesh _bulb, _socket, _panel, _floor;
        readonly float[] _v = new float[Cols * Rows];
        readonly Color[] _rowL = new Color[Rows * 2];
        int _shot = -1;
        float _kick, _swell;

        protected override void Build()
        {
            Env(50f, 0.02f, false);
            LitMaterials();
            _bulb = LitMesh.Sphere(0.2f, 24, 16, "bulb");
            _socket = GearMesh.RoundedBox(new Vector3(0.2f, 0.2f, 0.16f), 0.03f, 3, "socket");
            _panel = GearMesh.RoundedBox(new Vector3(14f, 8f, 0.2f), 0f, 1, "bulb panel");
            _floor = GearMesh.RoundedBox(new Vector3(30f, 0.2f, 16f), 0f, 1, "bulb floor");
        }

        float Formation(int f, int c, int r, float b, float ph)
        {
            float x = c - (Cols - 1) * 0.5f, y = r - (Rows - 1) * 0.5f;
            switch (f)
            {
                default:
                case 0:
                    {
                        float d = Mathf.Sqrt(x * x + y * y * 1.4f);
                        float reach = 7f + 4f * _kick;
                        float ring = ph * reach;
                        float w = Mathf.Exp(-(d - ring) * (d - ring) / 1.2f) * Mathf.Exp(-ph * 1.2f);
                        return w;
                    }
                case 1:
                    {
                        float px = Mathf.Sin(travel / 16f * Mathf.PI * 2f) * 6f, py = Mathf.Sin(travel / 11f * Mathf.PI * 2f) * 3.2f;
                        float a = Mathf.Exp(-(x - px) * (x - px) / 0.5f), bb = Mathf.Exp(-(y - py) * (y - py) / 0.4f);
                        return Mathf.Max(a, bb) * 0.85f + a * bb * 0.4f;
                    }
                case 2:
                    {
                        float h = Mathf.Clamp01(rx.Spec(0.04f + 0.92f * c / (Cols - 1f)) * 1.3f) * Rows;
                        return Mathf.SmoothStep(0f, 1f, Mathf.Clamp01(h - r + 0.5f));
                    }
                case 3:
                    {
                        int beatN = Mathf.FloorToInt(b);
                        bool on = ((c + r + beatN) & 1) == 0;
                        return on ? 0.35f + 0.65f * Pulse(ph, 0f) : 0.05f;
                    }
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
            _swell += dt * (0.12f + 0.08f * rx.lum);
            int block = Mathf.FloorToInt(b / 16f);
            int f = ((block % 4) + 4) % 4, fPrev = (((block - 1) % 4) + 4) % 4;
            float inBlock = b - block * 16f;
            float morph = Mathf.SmoothStep(0f, 1f, Mathf.Clamp01(inBlock));

            GearDraw.Draw(_panel, mPanel, GearDraw.T(new Vector3(0f, Yc, 0.3f)));
            GearDraw.Draw(_floor, mWet, GearDraw.T(new Vector3(0f, -0.3f, -7f)));
            for (int i = 0; i < _rowL.Length; i++) _rowL[i] = Color.black;
            for (int r = 0; r < Rows; r++)
                for (int c = 0; c < Cols; c++)
                {
                    int i = r * Cols + c;
                    float v = Mathf.Lerp(Formation(fPrev, c, r, b, ph), Formation(f, c, r, b, ph), morph);
                    float drift = 0.5f + 0.5f * Mathf.Sin((_swell - (c + r) * 0.06f) * Mathf.PI * 2f);
                    v = Mathf.Lerp(v, drift * 0.7f, calm);
                    v = Mathf.Lerp(v, 1f, rx.impact * 0.6f);
                    _v[i] = Eased.Follow(_v[i], v, 24f, 6f, dt);
                    float e = _v[i];
                    var col = ((c + r) / 3) % 2 == 0 ? colA : colB;
                    float level = (0.06f + e * 1.1f) * gain * 2.4f;
                    var p = new Vector3((c - (Cols - 1) * 0.5f) * D, Yc + (r - (Rows - 1) * 0.5f) * D, 0f);
                    GearDraw.Draw(_socket, mSteel, GearDraw.T(p + new Vector3(0f, 0f, 0.14f)));
                    var bp = p + new Vector3(0f, 0f, -0.14f * e);
                    GearDraw.Draw(_bulb, mBulb, Matrix4x4.TRS(bp, Quaternion.identity, Vector3.one * (1f + 0.14f * e)), Emit(col, level));
                    _rowL[r * 2 + (c < Cols / 2 ? 0 : 1)] += col * level;
                }
            for (int r = 0; r < Rows; r++)
                for (int h = 0; h < 2; h++)
                {
                    float y = Yc + (r - (Rows - 1) * 0.5f) * D;
                    float x0 = h == 0 ? -(Cols - 1) * 0.5f * D : 0.1f, x1 = h == 0 ? -0.1f : (Cols - 1) * 0.5f * D;
                    LineLights.Add(new Vector3(x0, y, -0.25f), new Vector3(x1, y, -0.25f), _rowL[r * 2 + h] * (cast * 0.05f), 0.25f);
                }
            PushLights(30f, 0.003f);
            hazeScale = 0.6f;

            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float dx = 1.2f * Mathf.Sin(travel / 48f * Mathf.PI * 2f);
            Vector3 pos, look; float fd, fs;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(dx, Yc, -6.2f); look = new Vector3(dx * 0.5f, Yc, 0f); fd = 6.2f; fs = 5.6f; break;
                case 1: pos = new Vector3(-2.6f + dx * 0.4f, Yc + 0.5f, -2.4f); look = new Vector3(0.4f, Yc, 0f); fd = 2.9f; fs = 2.8f; break;
                case 2: pos = new Vector3(1.4f + dx * 0.5f, 0.3f, -3.6f); look = new Vector3(0f, Yc + 0.4f, 0f); fd = 4.2f; fs = 4f; break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(fd, fs, 50f);
        }
    }
}
