"""Builds site/*.html from pages/*.html (first line: title|description|slug-for-og).
Run: python build.py   — then deploy website/site/ to /var/www/trippin.club/"""
import json, pathlib, time
from html import escape
VER = str(int(time.time()))  # cache-bust css/js behind Cloudflare
root = pathlib.Path(__file__).parent
NAV = [("start.html","Get started"),("features.html","Features"),("scenes.html","Scenes"),("whats-new.html","What's new"),("remote.html","Remote app"),("download.html","Download")]
SHELL = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<meta name="theme-color" content="#07060d">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:type" content="website">
<meta property="og:url" content="https://trippin.club/{file}">
<meta property="og:image" content="https://trippin.club/img/hero.jpg?v=038">
<meta property="og:image:alt" content="Violet blades of light reflected in the wet floor of Trippin’s Blade Field scene">
<meta property="og:image:width" content="1920">
<meta property="og:image:height" content="1080">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="https://trippin.club/{canon}">
<link rel="icon" href="img/logo.png">
<link rel="stylesheet" href="style.css?v={ver}">
</head>
<body>
<nav id="nav">
  <div class="wrap">
    <a class="brand" href="./"><img src="img/logo.png" alt="">Trippin</a>
    <ul>{links}</ul>
    <a class="btn primary" href="download.html">Download</a>
    <button class="menu" aria-label="Menu" onclick="document.getElementById('nav').classList.toggle('open')"><svg viewBox="0 0 24 24"><path d="M4 7h16M4 12h16M4 17h16"/></svg></button>
  </div>
</nav>
{body}
<footer>
  <div class="wrap">
    <span>© <span id="yr">2026</span> Trippin · trippin.club</span>
    <span><a href="start.html">Get started</a> · <a href="remote.html">Remote app</a> · <a href="privacy.html">Privacy</a> · <a href="https://mixdis.com" target="_blank" rel="noopener">Mixdis</a> · <a href="https://beatdis.co.uk" target="_blank" rel="noopener">Beatdis</a> · <a href="https://github.com/jimmyeao/Trippin">GitHub</a> · <a href="https://github.com/jimmyeao/Trippin/issues">Support</a></span>
  </div>
</footer>
<script src="site.js?v={ver}"></script>
</body>
</html>
"""
scenes = json.loads((root/"pages/showcase.json").read_text(encoding="utf8"))

def gallery(items):
    tiles = []
    for slug, title, group, description in items:
        for extension in ("webp", "mp4"):
            if not (root/"site/img/showcase"/f"{slug}.{extension}").is_file():
                raise FileNotFoundError(f"{slug}.{extension}")
        tiles.append(f'''<a class="scene" data-watch="scene" href="img/showcase/{slug}.mp4" data-group="{escape(group)}" aria-label="Play {escape(title)}">
      <img src="img/showcase/{slug}.webp" width="1280" height="720" loading="lazy" alt="{escape(description)}">
      <span class="scene-name">{escape(title)}</span><span class="play" aria-hidden="true"></span>
    </a>''')
    return '\n    '.join(tiles)

featured = gallery(scenes[:6])
all_scenes = gallery(scenes)
for src in sorted((root/"pages").glob("*.html")):
    first, body = src.read_text(encoding="utf8").split("\n", 1)
    title, desc, _ = first.split("|")
    body = body.replace("<!-- featured -->", featured)
    body = body.replace("<!-- gallery -->", all_scenes)
    name = src.name
    links = "".join(f'<li><a href="{h}"{" class=on" if h==name else ""}>{t}</a></li>' for h, t in NAV)
    out = SHELL.format(title=title, desc=desc, file=name, canon="" if name=="index.html" else name, links=links, body=body, ver=VER)
    (root/"site"/name).write_text(out, encoding="utf8")
    print("built", name)
