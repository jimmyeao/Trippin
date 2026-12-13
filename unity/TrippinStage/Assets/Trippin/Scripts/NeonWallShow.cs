// unity_neon_wall: a neon sign wall. Real words bent in glass tube (NeonFont)
// on a dark panel among hanging cables, each line underlined in tube: the
// track playing now ("Artist - Title" on lines of their own), else the DJ
// name, else TRIPPIN; or, in a timeline show, the text cued while the sign
// is on air, which Trippin then keeps off its overlay (ShowState.text). The letters are
// the only lights, so the cables and the wet floor catch them (LitKit).
//  - Shape: each line's underline is a level meter, its lit length that
//    line's band of the spectrum (top line = bass). The letters stay whole
//    and stay lit (a floor in quiet passages) so the words always read; a
//    build draws the meters in, a drop lights them all, and new words (a
//    new track) write themselves in letter by letter.
//  - Motion: on every beat a wave of light sweeps across the letters, left
//    to right for two bars, back for the next two (Trippin's beat); the
//    camera dollies along the wall on the energy clock.
//  - Breakdown: the waves stop and a slow swell drifts across the wall.
//  - Colour: letters in the palette's first colour, underlines in the
//    second (Palette control: back to warm gold).
using System.Collections.Generic;
using UnityEngine;

namespace TrippinStage
{
    public sealed class NeonWallShow : LitShow
    {
        const float H = 0.85f, Adv = NeonFont.Width * H + 0.2f, Space = 0.45f, LineGap = 1.35f, Yc = 2.9f, Zg = -0.16f;
        const int MaxLines = 4, MaxChars = 13, Bins = 12;

        protected override Color ClassicA => new Color(1f, 0.55f, 0.18f);
        protected override Color ClassicB => new Color(1f, 0.85f, 0.6f);

        sealed class Letter
        {
            public readonly List<Mesh> strokes = new List<Mesh>();
            public Vector3 pos;
            public float x01, share, delay;
            public bool underline;
            public float band;
        }

        Mesh _panel, _floor;
        readonly List<Letter> _letters = new List<Letter>();
        readonly List<Mesh> _drapes = new List<Mesh>(), _feeds = new List<Mesh>();
        readonly Color[] _bin = new Color[Bins];
        string _text;
        float _halfW = 4f, _top = Yc, _bottom = Yc, _kick, _swell;
        int _shot = -1;

        protected override void Build()
        {
            Env(60f, 0.02f, false);
            LitMaterials();
            _panel = GearMesh.RoundedBox(new Vector3(40f, 14f, 0.2f), 0f, 1, "wall panel");
            _floor = GearMesh.RoundedBox(new Vector3(40f, 0.2f, 16f), 0f, 1, "wall floor");
            // Loose cable runs draped across the wall, a fifth in front of the letters.
            for (int k = 0; k < 150; k++)
            {
                float x0 = (Kit.H(k, 21) - 0.5f) * 20f, y0 = 0.1f + Kit.H(k, 22) * 6.2f;
                float z = Kit.H(k, 28) < 0.2f ? -0.24f - Kit.H(k, 23) * 0.08f : -0.03f - Kit.H(k, 23) * 0.1f;
                var a = new Vector3(x0, y0, z);
                var bb = new Vector3(x0 + (Kit.H(k, 24) - 0.5f) * 5f, y0 + (Kit.H(k, 25) - 0.5f) * 1.5f, a.z);
                _drapes.Add(LitMesh.Tube(LitMesh.Catenary(a, bb, 0.3f + Kit.H(k, 26) * 1.2f), 0.007f + Kit.H(k, 27) * 0.006f, 32, 6, "drape"));
            }
        }

        /// Upper-case words wrapped into at most MaxLines lines; " - " starts a
        /// new line. Every word is spelled: a long line widens the lines (the
        /// camera frames the width) rather than losing its end, which cut sung
        /// lines short ("...THAT I'D GET CAUGHT UP" lost words at 4 lines of 13).
        static List<string> Wrap(string text)
        {
            List<string> lines = WrapAt(text, MaxChars);
            for (int max = MaxChars + 1; lines.Count > MaxLines && max <= 32; max++)
                lines = WrapAt(text, max);
            if (lines.Count == 0) lines.Add("TRIPPIN");
            return lines;
        }

        static List<string> WrapAt(string text, int maxChars)
        {
            var lines = new List<string>();
            foreach (var part in text.ToUpperInvariant().Split(new[] { " - ", " – ", "\n" }, System.StringSplitOptions.RemoveEmptyEntries))
            {
                string cur = "";
                foreach (var w0 in part.Split(' '))
                {
                    var w = w0.Trim();
                    if (w.Length == 0) continue;
                    if (cur.Length == 0) cur = w;
                    else if (cur.Length + 1 + w.Length <= maxChars) cur += " " + w;
                    else { lines.Add(cur); cur = w; }
                }
                if (cur.Length > 0) lines.Add(cur);
            }
            return lines;
        }

        static float LineWidth(string l)
        {
            float w = 0f;
            foreach (var ch in l) w += ch == ' ' ? Space : Adv;
            return Mathf.Max(0f, w - 0.2f);
        }

        void Spell(string text)
        {
            foreach (var l in _letters) foreach (var m in l.strokes) Destroy(m);
            foreach (var m in _feeds) Destroy(m);
            _letters.Clear(); _feeds.Clear();
            var lines = Wrap(text);
            float y0 = Yc + (lines.Count - 1) * LineGap * 0.5f;
            _halfW = 2f; _top = y0 + H; _bottom = y0 - (lines.Count - 1) * LineGap;
            for (int li = 0; li < lines.Count; li++)
            {
                string l = lines[li];
                float w = LineWidth(l);
                _halfW = Mathf.Max(_halfW, w * 0.5f);
                float x = -w * 0.5f, y = y0 - li * LineGap - H * 0.5f;
                int n = 0;
                foreach (var ch in l)
                {
                    if (ch == ' ') { x += Space; continue; }
                    var strokes = NeonFont.Strokes(ch);
                    if (strokes.Count > 0)
                    {
                        var L = new Letter { pos = new Vector3(x, y, Zg - Kit.H(n + li * 31, 8) * 0.03f), delay = n * 0.03f + li * 0.08f };
                        foreach (var st in strokes)
                        {
                            var pts = new List<Vector3>();
                            foreach (var p in st) pts.Add(new Vector3(p.x * H, p.y * H, 0f));
                            if (pts.Count < 2) continue;
                            L.strokes.Add(LitMesh.Tube(pts.Count > 2 ? LitMesh.Fillet(pts, 0.05f, 3) : pts, 0.026f, 64, 10, "letter"));
                        }
                        _letters.Add(L);
                        // Its feed cable, up into the dark.
                        var a = L.pos + new Vector3(NeonFont.Width * H * 0.5f, H, 0.08f);
                        var top = new Vector3(a.x + (Kit.H(n + li * 17, 11) - 0.5f) * 2f, 7.5f, -0.06f);
                        _feeds.Add(LitMesh.Tube(LitMesh.Catenary(a, top, 0.5f + Kit.H(n + li * 17, 13) * 0.7f), 0.009f, 32, 6, "feed"));
                    }
                    x += Adv; n++;
                }
                // The line's underline, in tube.
                var u = new Letter { pos = new Vector3(-w * 0.5f, y - 0.22f, Zg), underline = true, delay = li * 0.08f + 0.15f, band = lines.Count > 1 ? li / (lines.Count - 1f) : 0.3f };
                u.strokes.Add(LitMesh.Tube(new[] { Vector3.zero, new Vector3(w, 0f, 0f) }, 0.022f, 64, 10, "underline"));
                _letters.Add(u);
            }
            foreach (var L in _letters) { L.x01 = Mathf.InverseLerp(-_halfW, _halfW, L.pos.x + 0.25f); L.share = -L.delay * 3f; }
        }

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            string want = string.IsNullOrWhiteSpace(s.text) ? "TRIPPIN" : s.text.Trim();
            if (want != _text) { _text = want; Spell(want); }
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float ph = b - Mathf.Floor(b);
            int bar = Mathf.FloorToInt(b / 4f);
            bool rightToLeft = (((bar >> 1) % 2) + 2) % 2 == 1;
            float accent = Mathf.Repeat(b, 4f) < 1f ? 1f : 0.6f;
            float amp = (0.5f + 0.9f * _kick + 0.5f * rx.bassFast) * accent * (1f - calm);
            _swell += dt * (0.12f + 0.08f * rx.lum);

            GearDraw.Draw(_panel, mPanel, GearDraw.T(new Vector3(0f, 3f, 0.1f)));
            GearDraw.Draw(_floor, mWet, GearDraw.T(new Vector3(0f, -0.3f, -8f)));
            foreach (var m in _drapes) GearDraw.Draw(m, mCable, Matrix4x4.identity);
            foreach (var m in _feeds) GearDraw.Draw(m, mCable, Matrix4x4.identity);
            for (int i = 0; i < Bins; i++) _bin[i] = Color.black;

            foreach (var L in _letters)
            {
                float x = L.x01;
                float order = rightToLeft ? 1f - x : x;
                float wave = Pulse(ph, order * 0.55f) * amp;
                float drift = 0.5f + 0.5f * Mathf.Sin((_swell - x * 0.7f) * Mathf.PI * 2f);
                wave = Mathf.Lerp(wave, drift * 0.8f, calm);
                float target = L.underline ? Mathf.Lerp(0.1f + 0.9f * Mathf.Clamp01(rx.Spec(0.06f + 0.8f * L.band) * 1.5f), 0.6f, calm) : 1f;
                // Only the meters draw back in a build: the words must always read.
                if (L.underline)
                {
                    target = Mathf.Lerp(target, 0.15f, rx.tension * 0.8f);
                    target = Mathf.Lerp(target, 1f, rx.impact);
                }
                // New words draw in one letter after another (share starts below zero).
                L.share = L.share < 0f ? L.share + dt * 3f : Eased.Follow(L.share, target, 10f, 2.5f, dt);
                float sh = Mathf.Clamp01(L.share);
                float level = (0.3f + wave) * gain * (1f + rx.impact * 0.8f) * 2.4f;
                // A floor so quiet passages never leave the words dark.
                if (!L.underline) level = Mathf.Max(level, 1.3f * glow);
                var col = L.underline ? colB : colA;
                var m = GearDraw.T(L.pos);
                foreach (var st in L.strokes) GearDraw.Draw(st, mNeon, m, Emit(col, L.underline ? level * 0.8f : level, sh));
                int bi = Mathf.Clamp((int)(x * Bins), 0, Bins - 1);
                _bin[bi] += col * (level * cast * (0.3f + 0.7f * sh) * (L.underline ? 1.5f : 1f));
            }
            // The light thrown: one line per bin across the wall, down the text.
            for (int i = 0; i < Bins; i++)
            {
                float x = Mathf.Lerp(-_halfW, _halfW, (i + 0.5f) / Bins);
                LineLights.Add(new Vector3(x, _bottom - 0.2f, Zg - 0.05f), new Vector3(x, _top, Zg - 0.05f), _bin[i] * 0.25f, 0.45f);
            }
            PushLights(30f, 0.004f);
            hazeScale = 0.6f;

            // Shots: every one keeps the whole text in frame and readable
            // (owner: a close-up on one line and a steep low angle weren't):
            // frontal, then gentle three-quarter views from the left and from
            // low right (under ~20 degrees), each drifting a little.
            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float dolly = Mathf.Sin(travel / 64f * Mathf.PI * 2f);
            float wideZ = Mathf.Max(5f, (_halfW + 0.9f) / (Mathf.Tan(25f * Mathf.Deg2Rad) * cam.aspect));
            float midY = (_top + _bottom) * 0.5f;
            Vector3 look = new Vector3(0f, midY, 0f), pos;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(dolly * 0.5f, midY + 0.1f, -wideZ); break;
                case 1: pos = new Vector3(-wideZ * 0.32f + dolly * 0.4f, midY + 0.4f, -wideZ * 1.08f); break;
                case 2: pos = new Vector3(wideZ * 0.3f + dolly * 0.4f, midY - 0.7f, -wideZ * 1.08f); break;
            }
            float fd = Vector3.Distance(pos, look);
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(fd, calm > 0.5f ? 4f : 5.6f, 50f);
        }
    }
}
