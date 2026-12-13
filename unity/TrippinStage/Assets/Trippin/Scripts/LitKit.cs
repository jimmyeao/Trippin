// The "practical light" kit: shows whose only lights are their own fixtures
// (neon tubes, bulbs, light bars), lighting dark lit materials through
// HqLit.shader. The Resolume-footage idiom: restrained colour, lit
// materials, one strong composition (unity_neon_hall was the pilot).
//  - LineLights: up to 32 line/point lights a frame, pushed as globals.
//  - LitShow: a KitShow with the HqLit materials, a palette pair that eases
//    (the Palette control blends back to the show's classic colours), and a
//    travel integrator on the energy clock (never jumps on a Speed change).
//  - LitMesh: meshes the shows share (UV sphere, a resampled polyline, a
//    circle) for GearMesh.Tube.
using System.Collections.Generic;
using UnityEngine;

namespace TrippinStage
{
    public static class LineLights
    {
        public const int Max = 32;
        static readonly Vector4[] _a = new Vector4[Max], _b = new Vector4[Max], _c = new Vector4[Max];
        static int _n;

        public static int Count => _n;
        public static void Clear() { _n = 0; }

        /// A line light from a to b (a == b: a point), colour c (HDR), fixture radius r.
        public static void Add(Vector3 a, Vector3 b, Color c, float r = 0.03f)
        {
            if (_n >= Max) return;
            if (c.r + c.g + c.b < 1e-4f) return;
            _a[_n] = new Vector4(a.x, a.y, a.z, r);
            _b[_n] = new Vector4(b.x, b.y, b.z, 0f);
            _c[_n] = new Vector4(c.r, c.g, c.b, 0f);
            _n++;
        }

        public static void Push(Color ambient, float fog)
        {
            for (int i = _n; i < Max; i++) _c[i] = Vector4.zero;
            Shader.SetGlobalVectorArray("_LLa", _a);
            Shader.SetGlobalVectorArray("_LLb", _b);
            Shader.SetGlobalVectorArray("_LLc", _c);
            Shader.SetGlobalFloat("_LLn", _n);
            Shader.SetGlobalVector("_LAmb", new Vector4(ambient.r, ambient.g, ambient.b, fog));
        }
    }

    public static class LitMesh
    {
        /// A UV sphere of radius r (outward normals, culled correctly).
        public static Mesh Sphere(float r, int lon = 24, int lat = 16, string name = "sphere")
        {
            var v = new List<Vector3>(); var nn = new List<Vector3>(); var uv = new List<Vector2>(); var t = new List<int>();
            for (int j = 0; j <= lat; j++)
            {
                float th = Mathf.PI * j / lat;
                for (int i = 0; i <= lon; i++)
                {
                    float ph = 2f * Mathf.PI * i / lon;
                    var d = new Vector3(Mathf.Sin(th) * Mathf.Cos(ph), Mathf.Cos(th), Mathf.Sin(th) * Mathf.Sin(ph));
                    v.Add(d * r); nn.Add(d); uv.Add(new Vector2(i / (float)lon, j / (float)lat));
                }
            }
            int w = lon + 1;
            for (int j = 0; j < lat; j++)
                for (int i = 0; i < lon; i++)
                {
                    int a = j * w + i, b = a + 1, c = a + w, d = c + 1;
                    t.Add(a); t.Add(b); t.Add(c);
                    t.Add(b); t.Add(d); t.Add(c);
                }
            var m = new Mesh { name = name };
            m.indexFormat = UnityEngine.Rendering.IndexFormat.UInt32;
            m.SetVertices(v); m.SetNormals(nn); m.SetUVs(0, uv); m.SetTriangles(t, 0);
            m.RecalculateBounds();
            // Make sure the winding faces out (Unity is clockwise = front).
            var tri = m.triangles; var vs = m.vertices;
            var fn = Vector3.Cross(vs[tri[1 + 3 * lon]] - vs[tri[3 * lon]], vs[tri[2 + 3 * lon]] - vs[tri[3 * lon]]);
            var mid = (vs[tri[3 * lon]] + vs[tri[1 + 3 * lon]] + vs[tri[2 + 3 * lon]]) / 3f;
            if (Vector3.Dot(fn, mid) > 0f)
            {
                for (int k = 0; k < tri.Length; k += 3) { int s = tri[k + 1]; tri[k + 1] = tri[k + 2]; tri[k + 2] = s; }
                m.triangles = tri;
            }
            return m;
        }

        /// Even spacing along a polyline (so a tube's uv.y is its share of the length).
        public static Vector3[] Resample(IList<Vector3> pts, int n)
        {
            float total = 0f;
            for (int i = 1; i < pts.Count; i++) total += Vector3.Distance(pts[i - 1], pts[i]);
            var o = new Vector3[n + 1];
            int j = 1; float acc = 0f;
            for (int s = 0; s <= n; s++)
            {
                float want = total * s / n;
                while (j < pts.Count - 1 && acc + Vector3.Distance(pts[j - 1], pts[j]) < want) { acc += Vector3.Distance(pts[j - 1], pts[j]); j++; }
                float seg = Vector3.Distance(pts[j - 1], pts[j]);
                o[s] = Vector3.Lerp(pts[j - 1], pts[j], seg > 1e-5f ? Mathf.Clamp01((want - acc) / seg) : 0f);
            }
            return o;
        }

        public static Mesh Tube(IList<Vector3> pts, float r, int samples = 96, int sides = 10, string name = "tube")
        {
            var p = Resample(pts, samples);
            var rad = new float[p.Length];
            for (int i = 0; i < rad.Length; i++) rad[i] = r;
            return GearMesh.Tube(p, rad, sides, name);
        }

        /// Rounds a polyline's corners (Chaikin, ends kept).
        public static List<Vector3> Smooth(IList<Vector3> pts, int iters = 3)
        {
            var cur = new List<Vector3>(pts);
            for (int it = 0; it < iters; it++)
            {
                var o = new List<Vector3> { cur[0] };
                for (int i = 0; i < cur.Count - 1; i++)
                {
                    o.Add(Vector3.Lerp(cur[i], cur[i + 1], 0.25f));
                    o.Add(Vector3.Lerp(cur[i], cur[i + 1], 0.75f));
                }
                o.Add(cur[cur.Count - 1]);
                cur = o;
            }
            return cur;
        }

        /// Rounds a polyline's corners with a bend of about `d` metres (a fixed
        /// radius, like bent glass tube; Smooth alone cuts long corners deep).
        public static List<Vector3> Fillet(IList<Vector3> pts, float d, int iters = 3)
        {
            var dense = new List<Vector3> { pts[0] };
            for (int i = 0; i < pts.Count - 1; i++)
            {
                var a = pts[i]; var b = pts[i + 1];
                float len = Vector3.Distance(a, b);
                if (len < 1e-5f) continue;
                float e = Mathf.Min(d, len * 0.3f) / len;
                if (i > 0) dense.Add(Vector3.Lerp(a, b, e));
                if (i < pts.Count - 2) dense.Add(Vector3.Lerp(a, b, 1f - e));
                dense.Add(b);
            }
            return Smooth(dense, iters);
        }

        /// A hanging cable from a to b sagging by `sag` metres.
        public static List<Vector3> Catenary(Vector3 a, Vector3 b, float sag, int n = 24)
        {
            var o = new List<Vector3>();
            for (int i = 0; i <= n; i++)
            {
                float t = i / (float)n;
                var p = Vector3.Lerp(a, b, t);
                p.y -= sag * 4f * t * (1f - t);
                o.Add(p);
            }
            return o;
        }

        /// A circle of radius r in the xy plane, from the top, closed.
        public static List<Vector3> Circle(float r, int n = 96, float a0 = 90f)
        {
            var o = new List<Vector3>();
            for (int i = 0; i <= n; i++)
            {
                float a = (a0 - 360f * i / n) * Mathf.Deg2Rad;
                o.Add(new Vector3(Mathf.Cos(a) * r, Mathf.Sin(a) * r, 0f));
            }
            return o;
        }
    }

    public abstract class LitShow : KitShow
    {
        public Material litMat;

        [TrippinParam("Glow", 0.2f, 2f)] public float glow = 1f;
        [TrippinParam("Room light", 0f, 3f)] public float cast = 1f;
        [TrippinParam("Speed", 0f, 2f)] public float speed = 1f;
        [TrippinParam("Palette", 0f, 1f)] public float usePalette = 1f;

        protected Material mPanel, mSteel, mChrome, mBlack, mNeon, mBulb, mCable, mWet, mConcrete, mScreen;
        protected Color colA, colB;
        protected float travel;           // beats of energy clock x Speed
        float _lastClk = float.NaN;
        bool _colSet;

        protected abstract Color ClassicA { get; }
        protected abstract Color ClassicB { get; }
        /// Where on the palette the two colours come from, and how far B is softened to white.
        protected virtual Vector3 PaletteSpots => new Vector3(0.15f, 0.65f, 0.45f);

        protected Material Lit(int mode)
        {
            var m = new Material(litMat);
            m.SetFloat("_Mode", mode);
            return m;
        }

        protected void LitMaterials()
        {
            mPanel = Lit(0); mSteel = Lit(1); mChrome = Lit(2); mBlack = Lit(3);
            mNeon = Lit(4); mBulb = Lit(5); mCable = Lit(6); mWet = Lit(7); mConcrete = Lit(8); mScreen = Lit(9);
        }

        /// Call at the top of Frame: eases the palette pair, integrates travel.
        protected void LitTick(float dt)
        {
            GearDraw.BeginFrame();
            LineLights.Clear();
            var sp = PaletteSpots;
            Color wa = Color.Lerp(ClassicA, Kit.Hue(sp.x), usePalette);
            Color wb = Color.Lerp(ClassicB, Color.Lerp(Kit.Hue(sp.y), Color.white, sp.z), usePalette);
            if (!_colSet) { colA = wa; colB = wb; _colSet = true; }
            float k = 1f - Mathf.Exp(-dt * 2f);
            colA = Color.Lerp(colA, wa, k); colB = Color.Lerp(colB, wb, k);
            float dc = float.IsNaN(_lastClk) ? 0f : Mathf.Clamp(rx.clk - _lastClk, 0f, 0.5f);
            _lastClk = rx.clk;
            travel = Mathf.Repeat(travel + dc * speed, 4096f);
        }

        protected MaterialPropertyBlock Emit(Color c, float level, float share = 1f)
        {
            var p = GearDraw.Props;
            p.SetVector("_Emit", new Vector4(c.r * level, c.g * level, c.b * level, share));
            return p;
        }

        /// A beat-locked pulse arriving at `arrive` (0..0.6 of a beat): sharp
        /// attack, ~0.16-beat decay, plus the previous beat's tail.
        protected static float Pulse(float ph, float arrive)
        {
            float d = ph - arrive;
            float p = d < 0f ? Mathf.Exp(-(d / 0.035f) * (d / 0.035f)) : Mathf.Exp(-d / 0.16f);
            return p + Mathf.Exp(-(ph + 1f - arrive) / 0.16f) * 0.6f;
        }

        protected void PushLights(float fog, float amb = 0.002f)
        {
            LineLights.Push(new Color(amb, amb, amb * 1.2f), fog);
        }
    }
}
