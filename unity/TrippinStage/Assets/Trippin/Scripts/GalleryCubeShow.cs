// unity_gallery_cube: a bare concrete gallery, its back wall one big wall of
// light, a chrome cage of a cube hung over a plinth with polished black
// spheres rolling inside it, a bench in silhouette (LitKit). After Resolume's
// "Primal Spaces" gallery.
//  - Shape: the spheres swell with the bass and burst out to the cage on
//    every kick, gathering again between; a thin neon bar over the light
//    wall is a level meter.
//  - Motion: the cube turns on the energy clock, its tilt swinging round and
//    back over each 8 bars; the spheres orbit inside it; the camera drifts.
//  - Breakdown: the spheres gather into a slow-turning cluster and the light
//    wall brightens to a soft haze.
//  - Colour: the light wall in the palette's softened second colour, the bar
//    in the first (Palette control: back to cold blue-white).
using UnityEngine;

namespace TrippinStage
{
    public sealed class GalleryCubeShow : LitShow
    {
        const int NS = 20;
        const float Half = 0.85f, Zc = 3.5f, Yc = 2.3f, WallZ = 8f;

        protected override Color ClassicA => new Color(0.55f, 0.75f, 1f);
        protected override Color ClassicB => new Color(0.8f, 0.9f, 1f);
        protected override Vector3 PaletteSpots => new Vector3(0.15f, 0.65f, 0.4f);

        Mesh _floor, _wall, _side, _ceil, _plinth, _seat, _leg, _lightWall, _bar, _sphere;
        readonly Mesh[] _edge = new Mesh[12];
        readonly Vector3[] _home = new Vector3[NS];
        readonly float[] _r = new float[NS];
        float _kick, _burst, _yaw, _lastTravel = -1f, _barShare = 1f, _wallLv;
        int _shot = -1;

        protected override void Build()
        {
            Env(60f, 0.03f, false);
            LitMaterials();
            _floor = GearMesh.RoundedBox(new Vector3(18f, 0.2f, 18f), 0f, 1, "gallery floor");
            _wall = GearMesh.RoundedBox(new Vector3(18f, 7f, 0.3f), 0f, 1, "gallery wall");
            _side = GearMesh.RoundedBox(new Vector3(0.3f, 7f, 18f), 0f, 1, "gallery side");
            _ceil = GearMesh.RoundedBox(new Vector3(18f, 0.3f, 18f), 0f, 1, "gallery ceiling");
            _plinth = GearMesh.RoundedBox(new Vector3(3.2f, 0.3f, 2.2f), 0.02f, 2, "plinth");
            _seat = GearMesh.RoundedBox(new Vector3(2.2f, 0.12f, 0.5f), 0.04f, 3, "bench seat");
            _leg = GearMesh.RoundedBox(new Vector3(0.04f, 0.42f, 0.04f), 0.01f, 1, "bench leg");
            _lightWall = GearMesh.Quad(9.5f, 4.6f, "light wall");
            _bar = LitMesh.Tube(new[] { new Vector3(-3.6f, 0f, 0f), new Vector3(3.6f, 0f, 0f) }, 0.025f, 64, 10, "wall bar");
            _sphere = LitMesh.Sphere(1f, 32, 20, "cube sphere");
            var c = new Vector3[8];
            for (int i = 0; i < 8; i++) c[i] = new Vector3((i & 1) == 0 ? -Half : Half, (i & 2) == 0 ? -Half : Half, (i & 4) == 0 ? -Half : Half);
            int e = 0;
            for (int i = 0; i < 8; i++)
                for (int bit = 1; bit < 8; bit <<= 1)
                    if ((i & bit) == 0) _edge[e++] = LitMesh.Tube(new[] { c[i], c[i | bit] }, 0.03f, 8, 12, "cube edge");
            for (int k = 0; k < NS; k++)
            {
                var v = new Vector3(Kit.H(k, 1) - 0.5f, Kit.H(k, 2) - 0.5f, Kit.H(k, 3) - 0.5f);
                _home[k] = v.normalized * Mathf.Pow(Kit.H(k, 4), 0.5f) * 0.45f;
                _r[k] = 0.13f + Kit.H(k, 5) * 0.12f;
            }
        }

        protected override void Frame(ShowState s, float dt)
        {
            dt = Mathf.Clamp(dt, 1e-4f, 1f / 20f);
            LitTick(dt);
            float b = rx.beatS, calm = rx.calm;
            _kick = Eased.Follow(_kick, rx.kick, 20f, 4f, dt);
            _burst = Eased.Follow(_burst, Mathf.Max(_kick, rx.bassFast * 0.6f) * (1f - calm), 16f, 3f, dt);
            float gain = rx.Gain(0.75f, 1.3f) * glow;
            float dtr = _lastTravel < 0f ? 0f : travel - _lastTravel;
            if (dtr < 0f) dtr += 4096f;
            _lastTravel = travel;
            float swing = Mathf.Sin(b / 32f * Mathf.PI);
            _yaw += dtr * 14f * (0.4f + 0.6f * swing);
            var q = Quaternion.Euler(28f * swing + 20f, _yaw, 18f * Mathf.Sin(b / 64f * Mathf.PI * 2f));
            var cc = new Vector3(0f, Yc + 0.12f * Mathf.Sin(b / 16f * Mathf.PI), Zc);

            // The room.
            GearDraw.Draw(_floor, mWet, GearDraw.T(new Vector3(0f, -0.1f, 2f)));
            GearDraw.Draw(_wall, mConcrete, GearDraw.T(new Vector3(0f, 3.4f, WallZ + 0.2f)));
            GearDraw.Draw(_side, mConcrete, GearDraw.T(new Vector3(-6.5f, 3.4f, 2f)));
            GearDraw.Draw(_side, mConcrete, GearDraw.T(new Vector3(6.5f, 3.4f, 2f)));
            GearDraw.Draw(_ceil, mConcrete, GearDraw.T(new Vector3(0f, 6.9f, 2f)));
            GearDraw.Draw(_plinth, mConcrete, GearDraw.T(new Vector3(0f, 0.15f, Zc)));
            // A soft fill from the camera side, so the concrete reads.
            LineLights.Add(new Vector3(-4f, 5.5f, -4f), new Vector3(4f, 5.5f, -4f), colB * (0.9f * cast), 2f);
            float bz = 1.2f;
            GearDraw.Draw(_seat, mBlack, GearDraw.T(new Vector3(0f, 0.48f, bz)));
            for (int l = 0; l < 4; l++)
                GearDraw.Draw(_leg, mSteel, GearDraw.T(new Vector3((l & 1) == 0 ? -0.95f : 0.95f, 0.21f, bz + ((l & 2) == 0 ? -0.18f : 0.18f))));

            // The light wall: a slow breathe, a haze in breakdowns.
            float wantWall = (0.9f + 0.25f * rx.lum + 0.35f * calm + 0.4f * rx.impact) * gain;
            _wallLv = Eased.Follow(_wallLv, wantWall, 3f, 1.5f, dt);
            var wc = colB;
            GearDraw.Draw(_lightWall, mScreen, Matrix4x4.TRS(new Vector3(0f, 2.75f, WallZ - 0.02f), Quaternion.Euler(-90f, 0f, 0f), Vector3.one), Emit(wc, _wallLv * 0.85f));
            for (int k = 0; k < 4; k++)
            {
                float y = 0.9f + k * 1.25f;
                LineLights.Add(new Vector3(-4.5f, y, WallZ - 0.15f), new Vector3(4.5f, y, WallZ - 0.15f), wc * (_wallLv * cast * 2.2f), 1.4f);
            }
            // The bar over it: a level meter.
            float ph = b - Mathf.Floor(b);
            _barShare = Eased.Follow(_barShare, Mathf.Lerp(0.15f + 0.85f * Mathf.Clamp01(rx.Spec(0.08f) * 1.5f), 1f, calm), 14f, 3f, dt);
            float barLv = (0.8f + Pulse(ph, 0f) * 0.8f * (1f - calm)) * gain * 2f;
            GearDraw.Draw(_bar, mNeon, GearDraw.T(new Vector3(0f, 5.55f, WallZ - 0.3f)), Emit(colA, barLv, _barShare));
            LineLights.Add(new Vector3(-3.6f, 5.55f, WallZ - 0.3f), new Vector3(-3.6f + 7.2f * _barShare, 5.55f, WallZ - 0.3f), colA * (barLv * cast * 0.4f), 0.05f);
            // A soft top light, so the chrome and spheres keep their form.
            LineLights.Add(new Vector3(-1.5f, 6.6f, Zc - 1f), new Vector3(1.5f, 6.6f, Zc - 1f), new Color(0.35f, 0.37f, 0.4f) * (1.4f + 0.4f * calm), 0.6f);
            // A side light across the room: the cube's chrome and the floor catch it.
            LineLights.Add(new Vector3(-6f, 4.5f, 0f), new Vector3(-6f, 4.5f, 6f), colB * (0.8f * cast), 0.6f);

            // A key on the cube from the front, so it isn't only a silhouette.
            LineLights.Add(new Vector3(-2.2f, 3.6f, 0.6f), new Vector3(2.2f, 3.6f, 0.6f), Color.Lerp(colB, Color.white, 0.5f) * (1.6f * cast), 0.3f);
            // The cube and its spheres.
            var cm = Matrix4x4.TRS(cc, q, Vector3.one);
            for (int e = 0; e < 12; e++) GearDraw.Draw(_edge[e], mSteel, cm);
            float t = travel * 0.08f;
            for (int k = 0; k < NS; k++)
            {
                var h = _home[k];
                // Orbit about a per-sphere axis, gather in breakdowns, burst on kicks.
                var ax = new Vector3(Kit.H(k, 7) - 0.5f, 1f, Kit.H(k, 8) - 0.5f).normalized;
                var p = Quaternion.AngleAxis((t * (0.6f + Kit.H(k, 9)) * 360f) % 360f, ax) * h;
                p *= Mathf.Lerp(1f, 0.6f, calm);
                var dir = p.sqrMagnitude > 1e-4f ? p.normalized : Vector3.up;
                p += dir * (_burst * 0.32f);
                float rr = _r[k] * (1f + 0.25f * Mathf.Clamp01(rx.bassFast * 1.3f));
                // Stay inside the cage.
                float lim = Half - rr - 0.04f;
                p = new Vector3(Mathf.Clamp(p.x, -lim, lim), Mathf.Clamp(p.y, -lim, lim), Mathf.Clamp(p.z, -lim, lim));
                GearDraw.Draw(_sphere, mBlack, cm * Matrix4x4.TRS(p, Quaternion.identity, Vector3.one * rr));
            }
            PushLights(40f, 0.035f);
            hazeScale = 1.4f;

            // Shots: frontal, three-quarter, low and close; a slow drift.
            int sb = Mathf.FloorToInt(b / 32f);
            if (sb != _shot) { _shot = sb; rig.Snap(); }
            float drift = Mathf.Sin(travel / 64f * Mathf.PI * 2f);
            Vector3 pos, look;
            switch (((sb % 3) + 3) % 3)
            {
                default:
                case 0: pos = new Vector3(drift * 0.8f, 1.8f, -4.2f); look = new Vector3(0f, 2.3f, 5f); break;
                case 1: pos = new Vector3(4.2f + drift * 0.4f, 2.6f, -1.6f); look = new Vector3(0f, 2.1f, Zc + 0.5f); break;
                case 2: pos = new Vector3(-1.4f + drift * 0.5f, 0.7f, 0.3f); look = new Vector3(0f, Yc + 0.2f, Zc); break;
            }
            rig.Move(cam, pos, look, dt, 2f);
            cam.fieldOfView = 50f;
            HqPost.Focus(Vector3.Distance(pos, cc), 5.6f, 50f);
        }
    }
}
