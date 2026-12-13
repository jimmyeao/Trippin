// A single-stroke block font for neon signs (unity_neon_wall): each glyph is
// a few strokes in a box 0.62 wide and 1 high (origin bottom-left), with
// the corners later rounded (LitMesh.Smooth) like bent glass tube. Capitals,
// digits and a little punctuation; anything else is a space.
using System.Collections.Generic;
using UnityEngine;

namespace TrippinStage
{
    public static class NeonFont
    {
        public const float Width = 0.62f;

        static List<Vector2> Arc(float cx, float cy, float rx, float ry, float a0, float a1, int n = 14)
        {
            var o = new List<Vector2>();
            for (int i = 0; i <= n; i++)
            {
                float a = Mathf.Lerp(a0, a1, i / (float)n) * Mathf.Deg2Rad;
                o.Add(new Vector2(cx + rx * Mathf.Cos(a), cy + ry * Mathf.Sin(a)));
            }
            return o;
        }

        static List<Vector2> P(params float[] xy)
        {
            var o = new List<Vector2>();
            for (int i = 0; i + 1 < xy.Length; i += 2) o.Add(new Vector2(xy[i], xy[i + 1]));
            return o;
        }

        static List<Vector2> Cat(params List<Vector2>[] parts)
        {
            var o = new List<Vector2>();
            foreach (var p in parts) o.AddRange(p);
            return o;
        }

        /// The strokes of `c` (upper-cased), empty for a space or an unknown character.
        public static List<List<Vector2>> Strokes(char c)
        {
            var s = new List<List<Vector2>>();
            switch (char.ToUpperInvariant(c))
            {
                case 'A': s.Add(P(0, 0, 0.31f, 1, 0.62f, 0)); s.Add(P(0.12f, 0.38f, 0.5f, 0.38f)); break;
                case 'B': s.Add(P(0, 0.52f, 0, 1, 0.42f, 1, 0.55f, 0.9f, 0.55f, 0.62f, 0.42f, 0.52f, 0, 0.52f, 0, 0, 0.47f, 0, 0.6f, 0.1f, 0.6f, 0.42f, 0.42f, 0.52f)); break;
                case 'C': s.Add(Arc(0.33f, 0.5f, 0.33f, 0.5f, 45, 315)); break;
                case 'D': s.Add(P(0, 0, 0, 1, 0.3f, 1, 0.6f, 0.75f, 0.6f, 0.25f, 0.3f, 0, 0, 0)); break;
                case 'E': s.Add(P(0.6f, 1, 0, 1, 0, 0, 0.6f, 0)); s.Add(P(0, 0.52f, 0.45f, 0.52f)); break;
                case 'F': s.Add(P(0.6f, 1, 0, 1, 0, 0)); s.Add(P(0, 0.52f, 0.45f, 0.52f)); break;
                case 'G': s.Add(Cat(Arc(0.32f, 0.5f, 0.32f, 0.5f, 50, 330), P(0.62f, 0.42f, 0.34f, 0.42f))); break;
                case 'H': s.Add(P(0, 0, 0, 1)); s.Add(P(0.6f, 0, 0.6f, 1)); s.Add(P(0, 0.52f, 0.6f, 0.52f)); break;
                case 'I': s.Add(P(0.31f, 0, 0.31f, 1)); break;
                case 'J': s.Add(Cat(P(0.55f, 1), Arc(0.3f, 0.25f, 0.25f, 0.25f, 0, -180))); break;
                case 'K': s.Add(P(0, 0, 0, 1)); s.Add(P(0.6f, 1, 0, 0.45f, 0.6f, 0)); break;
                case 'L': s.Add(P(0, 1, 0, 0, 0.58f, 0)); break;
                case 'M': s.Add(P(0, 0, 0, 1, 0.31f, 0.45f, 0.62f, 1, 0.62f, 0)); break;
                case 'N': s.Add(P(0, 0, 0, 1, 0.6f, 0, 0.6f, 1)); break;
                case 'O': case '0': s.Add(Arc(0.31f, 0.5f, 0.31f, 0.5f, 90, 450, 28)); break;
                case 'P': s.Add(P(0, 0, 0, 1, 0.45f, 1, 0.6f, 0.85f, 0.6f, 0.62f, 0.45f, 0.48f, 0, 0.48f)); break;
                case 'Q': s.Add(Arc(0.31f, 0.5f, 0.31f, 0.5f, 90, 450, 28)); s.Add(P(0.38f, 0.25f, 0.65f, -0.05f)); break;
                case 'R': s.Add(P(0, 0, 0, 1, 0.45f, 1, 0.6f, 0.85f, 0.6f, 0.62f, 0.45f, 0.48f, 0, 0.48f)); s.Add(P(0.3f, 0.48f, 0.6f, 0)); break;
                case 'S': s.Add(P(0.58f, 0.88f, 0.42f, 1, 0.18f, 1, 0.02f, 0.85f, 0.02f, 0.65f, 0.18f, 0.53f, 0.44f, 0.47f, 0.6f, 0.35f, 0.6f, 0.14f, 0.44f, 0, 0.18f, 0, 0.02f, 0.12f)); break;
                case 'T': s.Add(P(0, 1, 0.62f, 1)); s.Add(P(0.31f, 1, 0.31f, 0)); break;
                case 'U': s.Add(Cat(P(0, 1), Arc(0.31f, 0.3f, 0.31f, 0.3f, 180, 360), P(0.62f, 1))); break;
                case 'V': s.Add(P(0, 1, 0.31f, 0, 0.62f, 1)); break;
                case 'W': s.Add(P(0, 1, 0.15f, 0, 0.31f, 0.6f, 0.47f, 0, 0.62f, 1)); break;
                case 'X': s.Add(P(0, 1, 0.62f, 0)); s.Add(P(0.62f, 1, 0, 0)); break;
                case 'Y': s.Add(P(0, 1, 0.31f, 0.5f, 0.62f, 1)); s.Add(P(0.31f, 0.5f, 0.31f, 0)); break;
                case 'Z': s.Add(P(0, 1, 0.62f, 1, 0, 0, 0.62f, 0)); break;
                case '1': s.Add(P(0.15f, 0.8f, 0.35f, 1, 0.35f, 0)); break;
                case '2': s.Add(P(0.03f, 0.8f, 0.2f, 1, 0.45f, 1, 0.6f, 0.82f, 0.6f, 0.62f, 0, 0, 0.62f, 0)); break;
                case '3': s.Add(P(0.02f, 0.9f, 0.2f, 1, 0.45f, 1, 0.6f, 0.85f, 0.6f, 0.65f, 0.45f, 0.53f, 0.2f, 0.53f)); s.Add(P(0.45f, 0.53f, 0.62f, 0.4f, 0.62f, 0.15f, 0.45f, 0, 0.2f, 0, 0.02f, 0.1f)); break;
                case '4': s.Add(P(0.45f, 0, 0.45f, 1, 0, 0.3f, 0.62f, 0.3f)); break;
                case '5': s.Add(P(0.6f, 1, 0.05f, 1, 0.02f, 0.55f, 0.4f, 0.6f, 0.6f, 0.42f, 0.6f, 0.15f, 0.42f, 0, 0.15f, 0, 0, 0.1f)); break;
                case '6': s.Add(P(0.55f, 0.92f, 0.38f, 1, 0.2f, 1, 0.02f, 0.75f, 0.02f, 0.25f, 0.2f, 0, 0.45f, 0, 0.62f, 0.18f, 0.62f, 0.4f, 0.45f, 0.58f, 0.2f, 0.58f, 0.02f, 0.4f)); break;
                case '7': s.Add(P(0, 1, 0.62f, 1, 0.2f, 0)); break;
                case '8': s.Add(P(0.31f, 0.55f, 0.08f, 0.66f, 0.08f, 0.9f, 0.2f, 1, 0.42f, 1, 0.54f, 0.9f, 0.54f, 0.66f, 0.31f, 0.55f, 0.04f, 0.42f, 0.04f, 0.12f, 0.18f, 0, 0.44f, 0, 0.58f, 0.12f, 0.58f, 0.42f, 0.31f, 0.55f)); break;
                case '9': s.Add(P(0.07f, 0.08f, 0.24f, 0, 0.42f, 0, 0.6f, 0.25f, 0.6f, 0.75f, 0.42f, 1, 0.17f, 1, 0, 0.82f, 0, 0.6f, 0.17f, 0.42f, 0.42f, 0.42f, 0.6f, 0.6f)); break;
                case '-': s.Add(P(0.1f, 0.5f, 0.52f, 0.5f)); break;
                case '+': s.Add(P(0.06f, 0.5f, 0.56f, 0.5f)); s.Add(P(0.31f, 0.25f, 0.31f, 0.75f)); break;
                case '&': s.Add(P(0.62f, 0, 0.1f, 0.62f, 0.1f, 0.88f, 0.22f, 1, 0.38f, 1, 0.48f, 0.88f, 0.48f, 0.72f, 0.04f, 0.32f, 0.04f, 0.12f, 0.18f, 0, 0.36f, 0, 0.62f, 0.3f)); break;
                case '!': s.Add(P(0.31f, 1, 0.31f, 0.32f)); s.Add(P(0.31f, 0.08f, 0.31f, 0.0f)); break;
                case '?': s.Add(P(0.04f, 0.82f, 0.2f, 1, 0.45f, 1, 0.6f, 0.85f, 0.6f, 0.65f, 0.31f, 0.45f, 0.31f, 0.28f)); s.Add(P(0.31f, 0.08f, 0.31f, 0f)); break;
                case '.': s.Add(P(0.28f, 0.03f, 0.34f, 0.03f)); break;
                case ',': s.Add(P(0.33f, 0.08f, 0.26f, -0.12f)); break;
                case '\'': s.Add(P(0.33f, 1, 0.29f, 0.75f)); break;
                case ':': s.Add(P(0.31f, 0.7f, 0.31f, 0.62f)); s.Add(P(0.31f, 0.08f, 0.31f, 0f)); break;
                case '/': s.Add(P(0.05f, 0, 0.57f, 1)); break;
            }
            return s;
        }
    }
}
