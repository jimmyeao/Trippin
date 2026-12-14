// The timeline's words in real neon tube, over whatever is on air: the
// unity_neon_wall's letters (NeonFont strokes bent in tube, HqLit's neon
// mode) without the wall, on a layer of their own. Trippin sends the words
// in `words` (lines split by "\n", up to 3, "" for none) and where they sit
// in `wordsPos` (-1 top, 0 middle, 1 bottom).
//
// Its own camera renders the letters (layer 30 only, its own bloom volume,
// so a show's depth of field never blurs them) into an HDR-tonemapped
// texture, which is added onto the engine's output after the show renders.
// While a wgpu scene is on air the engine renders no show (ShowManager), so
// the frame is black plus the words, and Trippin adds it over its scene.
// On unity_neon_wall the wall spells the words itself and this stays dark.
//
// Each new line strikes in letter by letter (each tube filling along its
// length, flickering as it catches), the old one going out as it does. The
// kicks bounce the letters a little (shape) and the sign sways on a slow
// phrase-length swing (motion); the words always read.

using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace TrippinStage
{
    [DefaultExecutionOrder(-40)]
    public sealed class NeonTextLayer : MonoBehaviour
    {
        public Material litMat, addMat;
        public Camera mainCam;
        public RenderTexture output;

        // Not 30: unity_kaleido hides its full-screen pass from its chamber
        // camera on 30, and the main camera culling this layer drew it black.
        public const int Layer = 29;
        static readonly Vector3 Origin = new Vector3(0f, -2000f, 0f);
        const float H = 0.85f, Adv = NeonFont.Width * H + 0.2f, Space = 0.45f, LineGap = 1.35f;
        const float Dist = 12f, Fov = 30f;

        sealed class Letter
        {
            public readonly List<Mesh> strokes = new List<Mesh>();
            public Vector3 pos;
            public float delay, x01;
            public int line, id;
        }

        sealed class Sign
        {
            public readonly List<Letter> letters = new List<Letter>();
            public float scale, y, age, fade = 1f;
            public int lines;
            public bool leaving;
        }

        readonly List<Sign> _signs = new List<Sign>();
        readonly List<MaterialPropertyBlock> _pool = new List<MaterialPropertyBlock>();
        Material _neon;
        Camera _cam;
        RenderTexture _rt;
        string _want = "";
        // `-words "IN THIS|WHITE WAVE"` ("|" breaks a line): words without a
        // feed, for a recorded check (`-wordsPos -1, 0 or 1`).
        string _argWords;
        float _argPos;
        float _kick, _sway;
        int _used;
        bool _lit;

        void Start()
        {
            _neon = new Material(litMat) { name = "Neon text" };
            _neon.SetFloat("_Mode", 4);
            _rt = new RenderTexture(output.width, output.height, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB)
            { name = "Neon text", antiAliasing = 4 };
            _rt.Create();

            var go = new GameObject("Neon Text Camera");
            go.transform.SetParent(transform, false);
            go.transform.SetPositionAndRotation(Origin + new Vector3(0f, 0f, -Dist), Quaternion.identity);
            _cam = go.AddComponent<Camera>();
            _cam.enabled = false;
            _cam.clearFlags = CameraClearFlags.SolidColor;
            _cam.backgroundColor = Color.black;
            _cam.cullingMask = 1 << Layer;
            _cam.fieldOfView = Fov;
            _cam.nearClipPlane = 0.5f;
            _cam.farClipPlane = 100f;
            _cam.targetTexture = _rt;
            var acd = go.AddComponent<UniversalAdditionalCameraData>();
            acd.renderPostProcessing = true;
            acd.volumeLayerMask = 1 << Layer;
            acd.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing;
            acd.renderShadows = false;

            // Its own post: bloom for the glow and ACES like the shows.
            var vg = new GameObject("Neon Text Post") { layer = Layer };
            vg.transform.SetParent(transform, false);
            var vol = vg.AddComponent<Volume>();
            vol.isGlobal = true;
            var prof = ScriptableObject.CreateInstance<VolumeProfile>();
            var bloom = prof.Add<Bloom>(true);
            bloom.intensity.Override(2.2f);
            bloom.threshold.Override(0.75f);
            bloom.scatter.Override(0.8f);
            prof.Add<Tonemapping>(true).mode.Override(TonemappingMode.ACES);
            vol.sharedProfile = prof;

            // The shows never see the letters or their post.
            if (mainCam != null)
            {
                mainCam.cullingMask &= ~(1 << Layer);
                var mad = mainCam.GetComponent<UniversalAdditionalCameraData>();
                if (mad != null) mad.volumeLayerMask &= ~(1 << Layer);
            }
            if (!Application.isBatchMode) StartCoroutine(EndOfFrame());
            var a = System.Environment.GetCommandLineArgs();
            for (int i = 0; i + 1 < a.Length; i++)
            {
                if (a[i] == "-words") _argWords = a[i + 1].Replace("|", "\n");
                if (a[i] == "-wordsPos") float.TryParse(a[i + 1], System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out _argPos);
            }
        }

        MaterialPropertyBlock Props()
        {
            if (_used == _pool.Count) _pool.Add(new MaterialPropertyBlock());
            var b = _pool[_used++];
            b.Clear();
            return b;
        }

        /// Frame height at the letters' plane, in world units.
        static float FrameH => 2f * Dist * Mathf.Tan(Fov * 0.5f * Mathf.Deg2Rad);

        Sign Build(string text, float pos, float aspect)
        {
            var sign = new Sign();
            var lines = new List<string>();
            foreach (var l in text.ToUpperInvariant().Split('\n'))
                if (l.Trim().Length > 0) lines.Add(l.Trim());
            sign.lines = lines.Count;
            float widest = 0f;
            int id = 0;
            for (int li = 0; li < lines.Count; li++)
            {
                string l = lines[li];
                float w = 0f;
                foreach (var ch in l) w += ch == ' ' ? Space : Adv;
                w = Mathf.Max(0f, w - 0.2f);
                widest = Mathf.Max(widest, w);
                float x = -w * 0.5f, y = (lines.Count - 1) * LineGap * 0.5f - li * LineGap - H * 0.5f;
                int n = 0;
                foreach (var ch in l)
                {
                    if (ch == ' ') { x += Space; continue; }
                    var strokes = NeonFont.Strokes(ch);
                    if (strokes.Count > 0)
                    {
                        var L = new Letter { pos = new Vector3(x, y, 0f), delay = n * 0.035f + li * 0.12f, line = li, id = id++ };
                        foreach (var st in strokes)
                        {
                            var pts = new List<Vector3>();
                            foreach (var p in st) pts.Add(new Vector3(p.x * H, p.y * H, 0f));
                            if (pts.Count < 2) continue;
                            L.strokes.Add(LitMesh.Tube(pts.Count > 2 ? LitMesh.Fillet(pts, 0.05f, 3) : pts, 0.03f, 64, 10, "text letter"));
                        }
                        sign.letters.Add(L);
                    }
                    x += Adv; n++;
                }
            }
            foreach (var L in sign.letters) L.x01 = widest > 0f ? Mathf.InverseLerp(-widest * 0.5f, widest * 0.5f, L.pos.x) : 0.5f;
            // A line's caps ~12% of the frame's height, smaller when the
            // widest line would pass 86% of its width or 3 lines its height.
            float fh = FrameH, fw = fh * aspect;
            float cap = fh * 0.12f;
            float k = cap / H;
            if (widest * k > fw * 0.86f) k = fw * 0.86f / widest;
            float tall = (lines.Count - 1) * LineGap + H;
            if (tall * k > fh * 0.62f) k = fh * 0.62f / tall;
            sign.scale = k;
            sign.y = pos < -0.5f ? fh * 0.3f : pos > 0.5f ? -fh * 0.3f : 0f;
            return sign;
        }

        static void Free(Sign s)
        {
            foreach (var L in s.letters) foreach (var m in L.strokes) Destroy(m);
        }

        void Update()
        {
            var s = TrippinLink.State;
            float dt = Mathf.Clamp(Time.deltaTime, 1e-4f, 1f / 20f);
            // The neon wall spells the words on its own sign.
            string words = !TrippinLink.Live && _argWords != null ? _argWords : s.words;
            float wpos = !TrippinLink.Live && _argWords != null ? _argPos : s.wordsPos;
            string want = ShowManager.Current == "unity_neon_wall" ? "" : (words ?? "").Trim();
            if (want != _want)
            {
                _want = want;
                foreach (var g in _signs) g.leaving = true;
                if (want.Length > 0) _signs.Add(Build(want, wpos, (float)output.width / Mathf.Max(1, output.height)));
            }
            _kick = Eased.Follow(_kick, Mathf.Clamp01(s.kick), 18f, 4f, dt);
            _sway += dt * Mathf.Max(0.2f, s.bpm) / 60f;
            float tilt = Mathf.Sin(_sway / 32f * Mathf.PI * 2f) * 1.2f;
            float bob = Mathf.Sin(_sway / 16f * Mathf.PI * 2f) * 0.04f;
            float ph = s.beat_phase;

            _used = 0;
            _lit = false;
            for (int i = _signs.Count - 1; i >= 0; i--)
            {
                var g = _signs[i];
                g.age += dt;
                if (g.leaving)
                {
                    // Out fast when a new line is striking in, gently otherwise.
                    g.fade -= dt / (_want.Length > 0 ? 0.15f : 0.4f);
                    if (g.fade <= 0f) { Free(g); _signs.RemoveAt(i); continue; }
                }
                var block = Matrix4x4.TRS(Origin + new Vector3(0f, g.y + bob, 0f), Quaternion.Euler(0f, 0f, tilt), Vector3.one * g.scale);
                foreach (var L in g.letters)
                {
                    float t = g.age - L.delay;
                    if (t <= 0f) continue;
                    // The tube fills along its length as it strikes, flickering.
                    float share = Mathf.Clamp01(t * 4f);
                    float level = (2.6f + 1.2f * _kick) * g.fade;
                    if (t < 0.3f && Kit.H(Time.frameCount, L.id * 7 + 3) < 0.35f) level *= 0.12f;
                    var col = Color.Lerp(Kit.Hue(0.15f), Kit.Hue(0.6f), g.lines > 1 ? L.line / (g.lines - 1f) : 0f);
                    // Kick bounce: a wave through the letters on the beat.
                    float hop = 0.05f * _kick * Mathf.Max(0f, Mathf.Sin((L.x01 * 0.8f - ph) * Mathf.PI * 2f));
                    var m = block * Matrix4x4.Translate(L.pos + new Vector3(0f, hop, 0f));
                    foreach (var st in L.strokes)
                    {
                        var p = Props();
                        p.SetVector("_Emit", new Vector4(col.r * level, col.g * level, col.b * level, share));
                        // No show lights or fog on the letters: pure tube.
                        p.SetVector("_LAmb", new Vector4(0f, 0f, 0f, 1e5f));
                        p.SetFloat("_LLn", 0f);
                        var rp = new RenderParams(_neon) { layer = Layer, matProps = p, shadowCastingMode = ShadowCastingMode.Off, receiveShadows = false };
                        Graphics.RenderMesh(rp, st, 0, m);
                        _lit = true;
                    }
                }
            }
        }

        void Composite()
        {
            if (!_lit || _cam == null) return;
            _cam.Render();
            Graphics.Blit(_rt, output, addMat);
        }

        // Headless, ShowManager has rendered the show by now (order -50) and
        // the frame exporter reads the output after (order 0).
        void LateUpdate()
        {
            if (Application.isBatchMode) Composite();
        }

        // In a window the cameras render after LateUpdate: add the words then.
        System.Collections.IEnumerator EndOfFrame()
        {
            var wait = new WaitForEndOfFrame();
            while (true)
            {
                yield return wait;
                Composite();
            }
        }

        void OnDestroy()
        {
            foreach (var g in _signs) Free(g);
            if (_rt != null) _rt.Release();
        }
    }
}
