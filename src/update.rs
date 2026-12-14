//! Update check: once at startup (Settings > "Check for updates"), ask
//! GitHub for Trippin's releases and, when one is newer than this build,
//! show a banner on the control panel that opens its download page. The
//! app never downloads or installs anything itself: the installer does that.
//!
//! Only the app's own `vX.Y.Z` tags count (the repo also publishes effects
//! packs and Unity engines as releases, so "latest release" isn't the app).
//! The request carries a generic user agent and nothing about the user.

use std::sync::Mutex;
use std::time::Duration;

const RELEASES: &str = "https://api.github.com/repos/jimmyeao/Trippin/releases?per_page=30";

/// A newer release: (version, its release page).
static NEWER: Mutex<Option<(String, String)>> = Mutex::new(None);

/// "v1.2.3" / "1.2.3" -> (1, 2, 3).
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.strip_prefix('v').unwrap_or(v).split('.');
    let t = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    it.next().is_none().then_some(t)
}

/// The newest app release in GitHub's release list, if newer than `current`.
fn newest(json: &serde_json::Value, current: &str) -> Option<(String, String)> {
    let cur = parse(current)?;
    json.as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(true) && !r["prerelease"].as_bool().unwrap_or(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let v = parse(tag)?;
            Some((v, tag.trim_start_matches('v').to_string(), r["html_url"].as_str()?.to_string()))
        })
        .filter(|(v, _, _)| *v > cur)
        .max_by_key(|(v, _, _)| *v)
        .map(|(_, ver, url)| (ver, url))
}

/// Looks for a newer release on a thread of its own.
pub fn check() {
    std::thread::spawn(|| {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .tls_config(crate::config::tls())
            .build()
            .new_agent();
        let json = agent
            .get(RELEASES)
            .header("User-Agent", "Trippin-update-check")
            .header("Accept", "application/vnd.github+json")
            .call()
            .ok()
            .and_then(|mut r| r.body_mut().read_json::<serde_json::Value>().ok());
        let Some(json) = json else {
            eprintln!("update: couldn't reach GitHub's release list");
            return;
        };
        // TRIPPIN_UPDATE_AS=0.1.0 pretends to be an older build (to see the banner).
        let current = std::env::var("TRIPPIN_UPDATE_AS").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
        let found = newest(&json, &current);
        if let Some((v, _)) = &found {
            eprintln!("update: Trippin {v} is out (this is {})", env!("CARGO_PKG_VERSION"));
        }
        *NEWER.lock().unwrap_or_else(|e| e.into_inner()) = found;
    });
}

/// A newer release found by `check`: (version, release page).
pub fn available() -> Option<(String, String)> {
    NEWER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Opens a page in the default browser.
pub fn open(url: &str) {
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        eprintln!("update: couldn't open {url}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_app_releases_count() {
        let json = serde_json::json!([
            {"tag_name": "packs-v3", "draft": false, "prerelease": false, "html_url": "p"},
            {"tag_name": "unity-engine-v24", "draft": false, "prerelease": false, "html_url": "e"},
            {"tag_name": "v0.33.0", "draft": false, "prerelease": true, "html_url": "pre"},
            {"tag_name": "v0.32.1", "draft": false, "prerelease": false, "html_url": "a"},
            {"tag_name": "v0.32.0", "draft": false, "prerelease": false, "html_url": "b"},
            {"tag_name": "v0.40.0", "draft": true, "prerelease": false, "html_url": "d"},
        ]);
        assert_eq!(newest(&json, "0.32.0"), Some(("0.32.1".into(), "a".into())));
        assert_eq!(newest(&json, "0.32.1"), None);
        assert!(parse("0.10.0") > parse("0.9.9"));
    }
}
