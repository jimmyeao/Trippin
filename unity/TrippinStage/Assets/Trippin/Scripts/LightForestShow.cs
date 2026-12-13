// unity_light_forest: a forest of vertical light tubes hung at uneven
// heights among thin steel poles over a black mirror of a floor; the
// camera walks slowly down an aisle through it (LitKit). After Resolume's
// "Primal Spaces" pole forest.
//  - Shape: each tube's lit length is the spectrum at its place across the
//    forest (left = bass, right = highs); a build draws them down, a drop
//    lights them all.
//  - Motion: the walk runs on the energy clock; on every beat a wave of light
//    runs away from the camera through the rows (towards it every other two
//    bars); the camera sways across the aisle with the phrase.
//  - Breakdown: the waves stop and a slow swell drifts through the rows.
using UnityEngine;

namespace TrippinStage
{
    public sealed class LightForestShow : LitShow
    {
        const int NC = 12, NR = 13;
        const float Dx = 1.5f, Step = 2.5f, Span = NR * Step, Z0 = -6f, MetresPerBeat = 0.45f, Aisle = 1.6f;

        protected override Color ClassicA => new Color(0.75f, 0.85f, 1f);
        protected override Color ClassicB => new Color(0.4f, 0.6f, 1f);
        protected override Vector3 PaletteSpots => new Vector3(0.15f, 0.65f, 0.55f);

        Mesh _floor, _pole;
        readonly Mesh[] _tube = new Mesh[NC * NR], _mirror = new Mesh[NC * NR];
        readonly float[] _x = new float[NC * NR], _y0 = new float[NC * NR], _len = new float[NC * NR], _share = new float[NC * NR];
        readonly bool[] _hasPole = new bool[NC * NR];
        readonly int[] _near = new int[32];
        readonly float[] _nearD = new float[32];
        float _kick, _swell;
        int _shot = -1;

        protected override void Build()
        {
            Env(60f, 0.02f, false);
            LitMaterials();
            _floor = GearMesh.RoundedBox(new Vector3(60f, 0.2f, 80f), 0f, 1, "forest floor");
            _pole = LitMesh.Tube(new[] { Vector3.zero, new Vector3(0f, 9f, 0f) }, 0.035f, 8, 8, "forest pole");
            for (int i = 0; i < NC * NR; i++)
            {
                int c = i % NC;
                float side = c < NC / 2 ? -1f : 1f;
                int k = c < NC / 2 ? NC / 2 - 1 - c : c - NC / 2;      // 0 next to the aisle
                _x[i] = side * (Aisle + k * Dx + (Kit.H(i, 1) - 0.5f) * 0.6f);
                _y0[i] = Kit.H(i, 6) < 0.6f ? 0.05f + Kit.H(i, 2) * 0.4f : 0.8f + Kit.H(i, 2) * 2.4f;   // most stand on the floor
                _len[i] = 1.6f + Kit.H(i, 3) * 3.4f;
                _hasPole[i] = Kit.H(i, 4) < 0.35f;
                _tube[i] = LitMesh.Tube(new[] { Vector3.zero, new Vector3(0f, _len[i], 0f) }, 0.03f, 16, 10, "forest tube");
                // Its reflection, lit from the floor line down as the tube is lit up.
                _mirror[i] = LitMesh.Tube(new[] { Vector3.zero, new Vector3(0f, -_len[i], 0f) }, 0.03f, 16, 10, "forest mirror");
                _share[i] = 1f;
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
            bool toward = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float amp = (0.5f + 0.9f * _kick + 0.5f * rx.bassFast) * accent * (1f - calm);
            _swell += dt * (0.1f + 0.08f * rx.lum);
            float off = Mathf.Repeat(travel * MetresPerBeat, Span);

            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float sway = Mathf.Sin(b / 64f * Mathf.PI * 2f);
            Vector3 pos, look;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(sway * 0.7f, 1.6f, -3f); look = new Vector3(sway * 0.3f, 1.9f, 12f); break;
                case 1: pos = new Vector3(sway * 0.6f, 0.45f, -3f); look = new Vector3(sway * 0.2f, 2.4f, 10f); break;
                case 2: pos = new Vector3(sway * 0.8f, 4.2f, -4f); look = new Vector3(0f, 1.6f, 14f); break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 55f;
            HqPost.Focus(9f, 8f, 50f);
            Vector3 cp = cam.transform.position;

            int nn = 0;
            for (int i = 0; i < NC * NR; i++)
            {
                int r = i / NC;
                float z = Z0 + Mathf.Repeat(r * Step - off, Span);
                float fade = Mathf.Clamp01((Z0 + Span - z) / 5f) * Mathf.Clamp01((z - Z0) / 1.5f);
                float x01 = Mathf.InverseLerp(-(Aisle + NC / 2 * Dx), Aisle + NC / 2 * Dx, _x[i]);
                float depth = (z - Z0) / Span;
                float order = toward ? 1f - depth : depth;
                float wave = Pulse(ph, order * 0.55f) * amp;
                float drift = 0.5f + 0.5f * Mathf.Sin((_swell - depth * 1.3f + x01 * 0.4f) * Mathf.PI * 2f);
                wave = Mathf.Lerp(wave, drift * 0.8f, calm);
                float want = Mathf.Lerp(0.2f + 0.8f * Mathf.Clamp01(rx.Spec(0.04f + 0.9f * x01) * 1.5f), 0.85f, calm);
                want = Mathf.Lerp(want, 0.12f, rx.tension * 0.8f);
                want = Mathf.Lerp(want, 1f, rx.impact);
                _share[i] = Eased.Follow(_share[i], want, 10f, 2.5f, dt);
                float level = (0.35f + wave) * gain * (1f + rx.impact * 0.8f) * 2.2f * fade;
                var col = Kit.H(i, 5) < 0.7f ? colA : colB;
                var p = new Vector3(_x[i], _y0[i], z);
                if (_hasPole[i]) GearDraw.Draw(_pole, mSteel, GearDraw.T(new Vector3(_x[i] + 0.09f, 0f, z)));
                GearDraw.Draw(_tube[i], mNeon, GearDraw.T(p), Emit(col, level, _share[i]));
                GearDraw.Draw(_mirror[i], mNeon, GearDraw.T(new Vector3(_x[i], -_y0[i], z)), Emit(col, level * 0.18f, _share[i]));
                if (_hasPole[i]) GearDraw.Draw(_pole, mSteel, Matrix4x4.TRS(new Vector3(_x[i] + 0.09f, 0f, z), Quaternion.Euler(180f, 0f, 0f), Vector3.one));
                // Keep the nearest tubes in front of the camera as lights.
                float d = z - cp.z;
                if (d < -1f || level < 0.01f) continue;
                d += Mathf.Abs(_x[i] - cp.x) * 0.6f;
                if (nn < _near.Length) { _near[nn] = i; _nearD[nn] = d; nn++; }
                else
                {
                    int worst = 0;
                    for (int j = 1; j < nn; j++) if (_nearD[j] > _nearD[worst]) worst = j;
                    if (d < _nearD[worst]) { _near[worst] = i; _nearD[worst] = d; }
                }
                _lv[i] = level; _col[i] = col; _z[i] = z;
            }
            for (int j = 0; j < nn; j++)
            {
                int i = _near[j];
                var a = new Vector3(_x[i], _y0[i], _z[i]);
                LineLights.Add(a, a + new Vector3(0f, _len[i] * Mathf.Max(0.05f, _share[i]), 0f), _col[i] * (_lv[i] * cast * 0.5f), 0.04f);
            }
            PushLights(14f, 0.003f);
            hazeScale = 0.7f;
        }

        readonly float[] _lv = new float[NC * NR], _z = new float[NC * NR];
        readonly Color[] _col = new Color[NC * NR];
    }
}
