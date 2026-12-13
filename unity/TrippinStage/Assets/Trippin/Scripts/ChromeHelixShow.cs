// unity_chrome_helix: a ribbon of chrome slats twisting along a slow curve
// through the dark, each slat edged with a fine light strip. Two long light
// bars run beside the curve and a comet of light rides down it on every
// beat; the chrome shows them as glints that ripple along the twist (LitKit).
//  - Shape: the bass tightens the twist (the ribbon winds up on the drop and
//    relaxes in breakdowns).
//  - Motion: the slats flow along the curve on the energy clock; on every
//    beat a comet runs down the ribbon towards the camera, lighting each
//    slat's strip as it passes; the side bars swing slowly with the phrase.
//  - Colour: the palette's two ends (Palette control: back to ice and white).
using UnityEngine;

namespace TrippinStage
{
    public sealed class ChromeHelixShow : LitShow
    {
        const int NS = 110;
        const float Gap = 0.42f, S0 = 0f, Span = NS * Gap;

        protected override Color ClassicA => new Color(0.55f, 0.8f, 1f);
        protected override Color ClassicB => new Color(1f, 0.95f, 0.9f);

        Mesh _slat, _strip, _floor, _bar;
        int _shot = -1;
        float _twist = 20f, _kick, _spin;

        static Vector3 Path(float s) => new Vector3(Mathf.Sin(s * 0.14f) * 2.4f, 1.7f + Mathf.Sin(s * 0.09f + 1f) * 0.6f, s);

        protected override void Build()
        {
            Env(50f, 0.02f, false);
            LitMaterials();
            _slat = GearMesh.RoundedBox(new Vector3(2.0f, 0.1f, 0.28f), 0.03f, 2, "helix slat");
            _strip = GearMesh.RoundedBox(new Vector3(1.94f, 0.022f, 0.03f), 0.01f, 1, "helix strip");
            _floor = GearMesh.RoundedBox(new Vector3(80f, 0.2f, 120f), 0f, 1, "helix floor");
            _bar = LitMesh.Tube(new[] { new Vector3(0f, 0f, 0f), new Vector3(0f, 0f, Span) }, 0.035f, 64, 10, "helix bar");
        }

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float wantTwist = Mathf.Lerp(18f + 16f * Mathf.Clamp01(rx.bassFast * 1.3f) + 6f * _kick, 12f, calm);
            _twist = Eased.Follow(_twist, wantTwist, 3f, 1.2f, dt);
            float ph = b - Mathf.Floor(b);
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.65f;
            float amp = (0.6f + 0.8f * _kick) * accent * (1f - calm);
            // The comet: from the far end to the near on each beat, eased out.
            float cs = Mathf.Lerp(Span - 2f, 1.5f, 1f - (1f - ph) * (1f - ph));
            float ci = amp * Mathf.Exp(-ph * 1.4f);
            float flow = Mathf.Repeat(travel * 0.35f, Gap);
            _spin += dt * 4f * Mathf.Sin(b / 32f * Mathf.PI);   // a slow roll of the whole ribbon, reversing with the phrase

            for (int i = 0; i < NS; i++)
            {
                float sPos = S0 + i * Gap - flow;
                if (sPos < S0) sPos += Span;
                var p = Path(sPos);
                var t = (Path(sPos + 0.05f) - Path(sPos - 0.05f)).normalized;
                float th = (sPos - 12f) * _twist + _spin;
                var q = Quaternion.LookRotation(t, Vector3.up) * Quaternion.Euler(0f, 0f, th);
                var m = Matrix4x4.TRS(p, q, Vector3.one);
                GearDraw.Draw(_slat, mChrome, m);
                float near = Mathf.Exp(-Mathf.Abs(sPos - cs) / 1.3f) * ci;
                float edgeFade = Mathf.Clamp01(sPos / 2f) * Mathf.Clamp01((Span - sPos) / 4f);
                float level = (0.3f + 1.4f * near + 0.15f * calm) * gain * 2.4f * edgeFade;
                var col = i % 6 < 3 ? colA : colB;
                GearDraw.Draw(_strip, mNeon, m * Matrix4x4.Translate(new Vector3(0f, 0.062f, 0.1f)), Emit(col, level));
            }
            // Light: two long bars beside the curve, and the comet itself.
            float sw = Mathf.Sin(b / 32f * Mathf.PI) * 0.8f;
            float bar = (1.4f + 0.6f * rx.lum + 0.8f * calm) * gain * cast;
            var b1 = new Vector3(-3.6f + sw, 4.6f, 0f); var b2 = new Vector3(4.2f - sw, 0.1f, 0f);
            LineLights.Add(b1, b1 + new Vector3(0f, 0f, Span), colA * bar, 0.35f);
            LineLights.Add(b2, b2 + new Vector3(0f, 0f, Span), colB * (bar * 0.8f), 0.35f);
            // The bars themselves, so their glints have a source.
            GearDraw.Draw(_bar, mNeon, GearDraw.T(b1), Emit(colA, 0.9f * gain));
            GearDraw.Draw(_bar, mNeon, GearDraw.T(b2), Emit(colB, 0.75f * gain));
            // A broad softbox high over the ribbon: the chrome's gradients.
            LineLights.Add(new Vector3(0f, 8f, 0f), new Vector3(0f, 8f, Span), Color.Lerp(colB, Color.white, 0.5f) * (bar * 0.6f), 1.5f);
            var cp = Path(cs);
            LineLights.Add(cp - new Vector3(0f, 0f, 0.6f), cp + new Vector3(0f, 0f, 0.6f), colB * (ci * 3f * gain * cast), 0.15f);
            GearDraw.Draw(_floor, mBlack, GearDraw.T(new Vector3(0f, -0.7f, 30f)));
            PushLights(45f, 0.0025f);
            hazeScale = 0.5f;

            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            // A slow orbit round the middle of the ribbon: swinging ~100 degrees
            // to and fro over 16 bars on the energy clock, rising and falling,
            // always on one side of the ribbon and well above it.
            float swingA = Mathf.Sin(travel / 64f * Mathf.PI * 2f);
            float bob = Mathf.Sin(travel / 48f * Mathf.PI * 2f);
            Vector3 look, pos;
            float r, yy, a0;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: look = new Vector3(0f, 1.5f, 12f); r = 11f; yy = 4.4f + 1.2f * bob; a0 = -60f; break;   // from the right, ahead
                case 1: look = new Vector3(0f, 1.6f, 14f); r = 15f; yy = 3.2f + 0.8f * bob; a0 = -150f; break;  // down the ribbon's length
                case 2: look = new Vector3(0f, 1.4f, 14f); r = 13f; yy = 8.0f + 1.5f * bob; a0 = 70f; break;     // high from the left
            }
            float ang = (a0 + 50f * swingA) * Mathf.Deg2Rad;
            pos = look + new Vector3(Mathf.Cos(ang) * r, yy - look.y, Mathf.Sin(ang) * r);
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(Vector3.Distance(pos, look), calm > 0.5f ? 4f : 5.6f, 50f);
        }
    }
}
