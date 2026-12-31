import Foundation

/// One entry of the server's advertised action list.
struct RemoteAction: Identifiable, Hashable {
    let id: JSON      // sent back verbatim in {"cmd":"action","action":…}
    let label: String
    var key: String { id.label }
}

/// A saved Look (scene, palette, effect and dancer), recalled by id.
struct SavedLook: Identifiable, Hashable {
    let id: String
    let name: String
}

/// A Style: the vibe steering the auto-pilot's picks.
struct ShowStyle: Identifiable, Hashable {
    let id: String
    let name: String
    let about: String
}

/// The `hello` reply: what this Trippin can do.
struct ServerInfo {
    var version = ""
    var addr = ""
    /// Ids: the keys for every command. `sceneTitles` are for showing.
    var scenes: [String] = []
    var sceneTitles: [String] = []
    var heavy: [Bool] = []
    var clips: [String] = []
    var clipTitles: [String] = []
    var palettes: [String] = []
    var actions: [RemoteAction] = []
    /// nil from a server without saved Looks (then its slot pads show).
    var looks: [SavedLook]?
    /// Empty from a server without Styles.
    var styles: [ShowStyle] = []

    init() {}
    init(_ j: JSON) {
        version = j["version"].string ?? ""
        addr = j["addr"].string ?? ""
        scenes = j["scenes"].array.compactMap(\.string)
        sceneTitles = j["scene_titles"].array.map { $0.string ?? "" }
        heavy = j["heavy"].array.map { $0.bool ?? false }
        clips = j["clips"].array.compactMap(\.string)
        clipTitles = j["clip_titles"].array.map { $0.string ?? "" }
        palettes = j["palettes"].array.compactMap(\.string)
        actions = j["actions"].array.map {
            RemoteAction(id: $0["id"], label: $0["label"].string ?? $0["id"].label)
        }
        if !j["looks"].isNull {
            looks = j["looks"].array.compactMap { l in
                l["id"].string.map { SavedLook(id: $0, name: l["name"].string ?? $0) }
            }
        }
        styles = j["styles"].array.compactMap { t in
            t["id"].string.map { ShowStyle(id: $0, name: t["name"].string ?? $0, about: t["about"].string ?? "") }
        }
    }

    func action(_ key: String) -> RemoteAction? { actions.first { $0.key == key } }

    func sceneTitle(_ i: Int) -> String { Self.title(i, sceneTitles, scenes) }
    func clipTitle(_ i: Int) -> String { Self.title(i, clipTitles, clips) }

    /// The server's title, else (older servers) the id made readable.
    private static func title(_ i: Int, _ titles: [String], _ ids: [String]) -> String {
        if titles.count == ids.count, titles.indices.contains(i), !titles[i].isEmpty { return titles[i] }
        return ids.indices.contains(i) ? readable(ids[i]) : ""
    }

    static func readable(_ id: String) -> String { id.replacingOccurrences(of: "_", with: " ") }
}

/// The loaded timeline song, if any (`state.song`).
struct SongState: Equatable {
    var playing = false
    var pos = 0.0
    var len: Double?
    var name: String?

    init?(_ j: JSON) {
        guard case .object = j else { return nil }
        playing = j["playing"].bool ?? false
        pos = j["pos"].double ?? 0
        len = j["len"].double
        name = j["name"].string
    }
}

/// One control of the scene on air (`state.scene_controls`): a camera
/// scene's, the rotoscope look's or a native show's. Sent back as
/// `scene_ctl:<index>` with the value as 0..1 of the range.
struct SceneControl: Equatable {
    var label: String
    var min: Double
    var max: Double
    var value: Double
    var whole: Bool

    init(_ j: JSON) {
        label = j["label"].string ?? ""
        min = j["min"].double ?? 0
        max = j["max"].double ?? 1
        value = j["value"].double ?? min
        whole = j["whole"].bool ?? false
    }
}

/// A `state` frame (~10 Hz). Missing fields keep sane defaults.
struct ShowState {
    var bpm = 0.0
    var conf = 0.0
    var beatInBar = 0
    var fps = 0.0
    var silent = false
    var scene = -1
    var sceneName = ""
    /// Display names, from the server or made from the ids.
    var sceneTitle = ""
    var nextScene: Int?
    var nextSceneTitle: String?
    var barInScene = 0
    var barsTotal = 0
    var clip: String?
    var clipTitle: String?
    var blackout = false
    var strobe = false
    /// nil from a server that doesn't echo it.
    var cutOnDrops: Bool?
    var song: SongState?
    var fx = "Off"
    var calm = 0.0
    var nowPlaying: String?
    var recOn = false
    var mode = ""
    var dancer = false
    var palette = ""
    /// The Style's id; nil = none (or an older server).
    var style: String?
    var phraseBars = 16
    var fxAmt = 0.5
    var fxAuto = false
    var dancerSize = 0.7
    var dancerTrails = false
    var latencyMs = 0.0
    var npSize = 1.0
    /// The branding block's master switch. The Logo and DJ-name pads
    /// toggle the pieces inside it (and only ever turn this on), so it says
    /// nothing about whether the logo itself is showing.
    var randomOrder = false
    var fullscreen = false
    /// `dancer::STYLES` index; nil = automatic.
    var dancerStyle: Int?
    /// Not sent yet (asked server-side): "Auto" / "On" / "Off".
    var canon: String?
    var timelineRecording: Bool?
    var brandOn = false
    /// The pieces, when the server reports them (nil from older servers).
    var brandLogoOn: Bool?
    var brandNameOn: Bool?
    /// Whether a logo image is configured at all (nil = unknown).
    var hasLogo: Bool?
    var hasName: Bool?
    var brandOpacity = 1.0
    var tickerOn = false
    var tickerSpeed = 1.0
    var tickerText = ""
    // The layers (Trippin 0.29.2+; nil/empty from older servers).
    var accentAuto: Bool?
    var accentAmt: Double?
    /// "Auto" / "On" / "Off".
    var echo: String?
    var echoAmt: Double?
    /// A camera is picked in Trippin's Settings / frames are arriving.
    var cameraSet: Bool?
    var cameraLive = false
    /// "Off" / "Behind" / "Front".
    var cameraLayer: String?
    var cameraKey: String?
    var cameraAmt: Double?
    var cameraTol: Double?
    var cameraRoto = false
    var sceneControls: [SceneControl] = []
    var sceneControlsTitle = ""

    init() {}
    init(_ j: JSON) {
        bpm = j["bpm"].double ?? 0
        conf = j["conf"].double ?? 0
        beatInBar = j["beat_in_bar"].int ?? 0
        fps = j["fps"].double ?? 0
        silent = j["silent"].bool ?? false
        scene = j["scene"].int ?? -1
        sceneName = j["scene_name"].string ?? ""
        nextScene = j["next_scene"].int
        sceneTitle = j["scene_title"].string ?? ServerInfo.readable(sceneName)
        nextSceneTitle = j["next_scene_title"].string ?? j["next_scene_name"].string.map(ServerInfo.readable)
        barInScene = j["bar_in_scene"].int ?? 0
        barsTotal = j["bars_total"].int ?? 0
        clip = j["clip"].string
        clipTitle = j["clip_title"].string ?? clip.map(ServerInfo.readable)
        blackout = j["blackout"].bool ?? false
        strobe = j["strobe"].bool ?? false
        cutOnDrops = j["cut_on_drops"].bool
        song = SongState(j["song"])
        fx = j["fx"].string ?? "Off"
        calm = j["calm"].double ?? 0
        nowPlaying = ShowState.track(j["np"])
        recOn = j["rec_on"].bool ?? false
        mode = j["mode"].label
        dancer = j["dancer"].bool ?? false
        palette = j["palette"].string ?? ""
        style = j["style"].string
        phraseBars = j["phrase_bars"].int ?? 16
        fxAmt = j["fx_amt"].double ?? 0.5
        fxAuto = j["fx_auto"].bool ?? false
        dancerSize = j["dancer_size"].double ?? 0.7
        dancerTrails = j["dancer_trails"].bool ?? false
        latencyMs = j["latency_ms"].double ?? 0
        npSize = j["np_size"].double ?? 1
        randomOrder = j["random_order"].bool ?? false
        fullscreen = j["fullscreen"].bool ?? false
        dancerStyle = j["dancer_style"].int
        canon = j["canon"].string
        timelineRecording = j["timeline_recording"].bool
        brandOn = j["brand_on"].bool ?? false
        brandLogoOn = j["brand_logo_on"].bool
        brandNameOn = j["brand_name_on"].bool
        hasLogo = j["has_logo"].bool
        hasName = j["has_name"].bool
        brandOpacity = j["brand_opacity"].double ?? 1
        tickerOn = j["ticker_on"].bool ?? false
        tickerSpeed = j["ticker_speed"].double ?? 1
        tickerText = j["ticker_text"].string ?? ""
        accentAuto = j["accent_auto"].bool
        accentAmt = j["accent_amt"].double
        echo = j["echo"].string
        echoAmt = j["echo_amt"].double
        cameraSet = j["camera_set"].bool
        cameraLive = j["camera_live"].bool ?? false
        cameraLayer = j["camera_layer"].string
        cameraKey = j["camera_key"].string
        cameraAmt = j["camera_amt"].double
        cameraTol = j["camera_tol"].double
        cameraRoto = j["camera_roto"].bool ?? false
        sceneControls = j["scene_controls"].array.map(SceneControl.init)
        sceneControlsTitle = j["scene_controls_title"].string ?? ""
    }

    /// Now playing arrives as a string or as an object with artist/title.
    private static func track(_ j: JSON) -> String? {
        if let s = j.string { return s.isEmpty ? nil : s }
        let artist = j["artist"].string ?? "", title = j["title"].string ?? ""
        switch (artist.isEmpty, title.isEmpty) {
        case (true, true): return nil
        case (false, false): return "\(artist) — \(title)"
        default: return artist + title
        }
    }
}

/// The whole-frame post effects Trippin knows (`config::Fx`).
let fxModes = ["Off", "MirrorX", "MirrorY", "Quad", "Kaleido6", "Kaleido8",
               "GlassRibs", "GlassFan", "FlyEye", "Anamorphic", "Melt", "Pixels", "Tiles", "Twist"]
