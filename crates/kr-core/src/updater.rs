use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const GITHUB_REPO: &str = "dayy4dev/kashi-rhythm";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub html_url: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub checksum_url: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate(String),
    Available(ReleaseInfo),
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw
        .trim()
        .strip_prefix('v')
        .or_else(|| raw.trim().strip_prefix('V'))
        .unwrap_or(raw.trim());
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn is_installer_asset(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.contains("setup") || low.contains("installer")
}

fn pick_windows_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    assets
        .iter()
        .find(|a| {
            let low = a.name.to_ascii_lowercase();
            low.ends_with(".exe") && !is_installer_asset(&low)
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
}

pub fn releases_page_url() -> String {
    format!("https://github.com/{GITHUB_REPO}/releases")
}

fn fallback_latest_release() -> Option<ReleaseInfo> {
    let latest_url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let no_redirect: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let resp = no_redirect
        .get(&latest_url)
        .header("User-Agent", &format!("kashi-rhythm/{CURRENT_VERSION}"))
        .call()
        .ok()?;
    let loc = resp.headers().get("location")?.to_str().ok()?;
    let tag = loc.rsplit("/tag/").next()?.trim().to_owned();
    if tag.is_empty() || tag.contains('/') {
        return None;
    }
    let version = tag.trim_start_matches(['v', 'V']).to_owned();
    let base_dl = format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}");
    let asset_name = if cfg!(windows) {
        Some("kashi-rhythm.exe".to_owned())
    } else {
        None
    };
    let asset_url = asset_name.as_deref().map(|n| format!("{base_dl}/{n}"));
    Some(ReleaseInfo {
        html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"),
        checksum_url: Some(format!("{base_dl}/SHA256SUMS.txt")),
        tag,
        version,
        asset_url,
        asset_name,
        notes: String::new(),
    })
}

pub fn check_latest_release() -> UpdateStatus {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let resp = agent
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &format!("kashi-rhythm/{CURRENT_VERSION}"))
        .call();

    let body = match resp {
        Ok(mut r) => match r.body_mut().read_to_string() {
            Ok(s) => s,
            Err(err) => return UpdateStatus::Failed(format!("Read error: {err}")),
        },
        Err(ureq::Error::StatusCode(404)) => {
            return UpdateStatus::UpToDate(CURRENT_VERSION.to_owned());
        }
        Err(ureq::Error::StatusCode(403 | 429)) => {
            if let Some(info) = fallback_latest_release() {
                return if is_newer(&info.version, CURRENT_VERSION) {
                    UpdateStatus::Available(info)
                } else {
                    UpdateStatus::UpToDate(CURRENT_VERSION.to_owned())
                };
            }
            return UpdateStatus::Failed(
                "GitHub rate limit reached (HTTP 403). Try again later or open Releases."
                    .to_owned(),
            );
        }
        Err(err) => return UpdateStatus::Failed(format!("Check failed: {err}")),
    };

    let release: GithubRelease = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(err) => return UpdateStatus::Failed(format!("Invalid release data: {err}")),
    };

    let remote_ver = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    if !is_newer(&remote_ver, CURRENT_VERSION) {
        return UpdateStatus::UpToDate(CURRENT_VERSION.to_owned());
    }

    let picked_asset = if cfg!(windows) {
        pick_windows_asset(&release.assets)
    } else {
        release.assets.first()
    };

    let checksum_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    let notes = release.body.trim().to_owned();

    UpdateStatus::Available(ReleaseInfo {
        tag: release.tag_name,
        version: remote_ver,
        html_url: release.html_url,
        asset_url: picked_asset.map(|a| a.browser_download_url.clone()),
        asset_name: picked_asset.map(|a| a.name.clone()),
        checksum_url,
        notes,
    })
}

pub fn parse_sha256sum(contents: &str, asset_name: &str) -> Option<String> {
    for line in contents.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let clean_name = name.trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && clean_name.eq_ignore_ascii_case(asset_name)
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let digest = Sha256::digest(bytes);
    let mut actual = String::with_capacity(64);
    for byte in digest {
        actual.push_str(&format!("{byte:02x}"));
    }
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

fn is_trusted_github_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(rest) = trimmed
        .get(..8)
        .filter(|s| s.eq_ignore_ascii_case("https://"))
        .and_then(|_| trimmed.get(8..))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = match authority.split_once(':') {
        Some((h, "443")) => h,
        Some(_) => return false,
        None => authority,
    }
    .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "github.com"
            | "api.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
    ) || (host.ends_with(".githubusercontent.com") && !host.starts_with('.'))
}

fn sanitize_update_filename(raw: &str) -> String {
    let leaf = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = leaf
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    if cleaned.is_empty()
        || cleaned == "."
        || cleaned == ".."
        || cleaned.contains("..")
        || !cleaned.to_ascii_lowercase().ends_with(".exe")
    {
        "kashi-rhythm-update.exe".to_owned()
    } else {
        cleaned
    }
}

fn validate_open_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Invalid URL.".to_owned());
    }
    let ok_scheme = trimmed
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
        || trimmed
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("http://"));
    if !ok_scheme {
        return Err("Only http and https URLs can be opened.".to_owned());
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '&' | '|' | '^' | '%' | '"' | '<' | '>' | '`' | '$' | ';'))
    {
        return Err("URL contains unsupported characters.".to_owned());
    }
    Ok(trimmed.to_owned())
}

pub fn open_url(url: &str) -> Result<(), String> {
    let safe_url = validate_open_url(url)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", &safe_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(&safe_url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        Ok(())
    }
}

#[cfg(any(windows, test))]
fn portable_update_script(tmp_path: &std::path::Path, current_exe: &std::path::Path) -> String {
    let tmp = tmp_path.display().to_string().replace('\'', "''");
    let exe = current_exe.display().to_string().replace('\'', "''");
    format!(
        "Start-Sleep -Milliseconds 900; Stop-Process -Name 'kashi-rhythm' -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400; try {{ Copy-Item -LiteralPath '{tmp}' -Destination '{exe}' -Force -ErrorAction Stop; Remove-Item -LiteralPath '{tmp}' -Force -ErrorAction SilentlyContinue }} catch {{}}; Start-Process -FilePath '{exe}' -ArgumentList '--open-settings'",
    )
}

const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 1024 * 1024;

pub fn download_and_install(release: &ReleaseInfo) -> Result<PathBuf, String> {
    download_and_install_with_progress(release, |_, _| {})
}

pub fn download_and_install_with_progress<F>(
    release: &ReleaseInfo,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u64, Option<u64>),
{
    let Some(url) = release.asset_url.as_deref() else {
        return Err("No downloadable binary found for this release.".to_owned());
    };
    if !is_trusted_github_url(url) {
        return Err("Refusing to download update from an untrusted URL.".to_owned());
    }
    let Some(checksum_url) = release.checksum_url.as_deref() else {
        return Err("Release is missing SHA256SUMS.txt checksum verification.".to_owned());
    };
    if !is_trusted_github_url(checksum_url) {
        return Err("Refusing to download checksums from an untrusted URL.".to_owned());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .header("User-Agent", &format!("kashi-rhythm/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;

    let total_bytes = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&n| n > 0);
    if let Some(total) = total_bytes
        && total > MAX_DOWNLOAD_BYTES
    {
        return Err("Downloaded file exceeds size limit.".to_owned());
    }

    let raw_name = release
        .asset_name
        .as_deref()
        .unwrap_or("kashi-rhythm-update.exe");
    let file_name = sanitize_update_filename(raw_name);
    let tmp_path = std::env::temp_dir().join(format!("kr-update-{file_name}"));
    let mut f = fs::File::create(&tmp_path).map_err(|e| format!("Temp create failed: {e}"))?;
    let mut hasher = Sha256::new();
    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_report = 0u64;
    on_progress(0, total_bytes);
    let stream_res: Result<(), String> = (|| {
        loop {
            let n = std::io::Read::read(&mut reader, &mut buf)
                .map_err(|e| format!("Download read failed: {e}"))?;
            if n == 0 {
                break;
            }
            downloaded = downloaded.saturating_add(n as u64);
            if downloaded > MAX_DOWNLOAD_BYTES {
                return Err("Downloaded file exceeds size limit.".to_owned());
            }
            hasher.update(&buf[..n]);
            f.write_all(&buf[..n])
                .map_err(|e| format!("Temp write failed: {e}"))?;
            if downloaded.saturating_sub(last_report) >= 128 * 1024
                || total_bytes.is_some_and(|t| downloaded >= t)
            {
                last_report = downloaded;
                on_progress(downloaded, total_bytes);
            }
        }
        f.flush().map_err(|e| format!("Temp flush failed: {e}"))?;
        Ok(())
    })();
    drop(f);
    if let Err(err) = stream_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    on_progress(downloaded, total_bytes);
    if downloaded == 0 {
        let _ = fs::remove_file(&tmp_path);
        return Err("Downloaded file was empty.".to_owned());
    }

    let mut actual_hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        actual_hex.push_str(&format!("{byte:02x}"));
    }
    let verify_res: Result<(), String> = (|| {
        let mut c_resp = agent
            .get(checksum_url)
            .header("User-Agent", &format!("kashi-rhythm/{CURRENT_VERSION}"))
            .call()
            .map_err(|e| format!("Checksum download failed: {e}"))?;
        let mut c_bytes = Vec::new();
        let mut c_reader =
            std::io::Read::take(c_resp.body_mut().as_reader(), MAX_CHECKSUM_BYTES + 1);
        std::io::Read::read_to_end(&mut c_reader, &mut c_bytes)
            .map_err(|e| format!("Checksum read failed: {e}"))?;
        if c_bytes.len() as u64 > MAX_CHECKSUM_BYTES {
            return Err("Checksum file exceeds size limit.".to_owned());
        }
        let sums_text = String::from_utf8(c_bytes)
            .map_err(|_| "Checksum file is not valid UTF-8.".to_owned())?;
        let expected = parse_sha256sum(&sums_text, raw_name)
            .or_else(|| parse_sha256sum(&sums_text, &file_name))
            .ok_or_else(|| format!("No SHA-256 entry found for {file_name}."))?;
        if !actual_hex.eq_ignore_ascii_case(expected.trim()) {
            return Err("SHA-256 verification failed for downloaded update.".to_owned());
        }
        Ok(())
    })();
    if let Err(err) = verify_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    #[cfg(windows)]
    {
        if is_installer_asset(&file_name) {
            Command::new(&tmp_path)
                .args(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
        } else {
            let current_exe =
                std::env::current_exe().map_err(|e| format!("Locate current exe failed: {e}"))?;
            let script = portable_update_script(&tmp_path, &current_exe);
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Failed to start updater: {e}"))?;
        }
    }

    Ok(tmp_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        assert_eq!(parse_semver("v0.2.3"), Some((0, 2, 3)));
        assert_eq!(parse_semver("1.4.0-beta.1"), Some((1, 4, 0)));
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn prefers_portable_exe_over_installer_asset() {
        let assets = vec![
            GithubAsset {
                name: "KashiRhythm-Setup-v0.2.0.exe".to_owned(),
                browser_download_url: "https://example.com/setup.exe".to_owned(),
            },
            GithubAsset {
                name: "kashi-rhythm.exe".to_owned(),
                browser_download_url: "https://example.com/app.exe".to_owned(),
            },
        ];
        assert_eq!(
            pick_windows_asset(&assets).map(|a| a.name.as_str()),
            Some("kashi-rhythm.exe")
        );
    }

    #[test]
    fn validates_updater_urls_and_filenames() {
        assert!(is_trusted_github_url(
            "https://github.com/dayy4dev/kashi-rhythm/releases/download/v0.8.0/kashi-rhythm.exe"
        ));
        assert!(is_trusted_github_url(
            "https://objects.githubusercontent.com/some/path"
        ));
        assert!(!is_trusted_github_url("http://github.com/foo/bar.exe"));
        assert!(!is_trusted_github_url(
            "https://github.com@evil.com/foo.exe"
        ));
        assert!(!is_trusted_github_url("https://evil.com/kashi-rhythm.exe"));
        assert_eq!(sanitize_update_filename("../../evil.exe"), "evil.exe");
        assert_eq!(
            sanitize_update_filename("..\\..\\bad"),
            "kashi-rhythm-update.exe"
        );
        assert!(validate_open_url("https://github.com/dayy4dev/kashi-rhythm").is_ok());
        assert!(validate_open_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(validate_open_url("https://example.com/?a=1&calc").is_err());
    }

    #[test]
    fn parses_and_verifies_sha256_checksums() {
        let data = b"kashi-rhythm";
        let digest = Sha256::digest(data);
        let mut hex = String::with_capacity(64);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        let sums = format!(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  other.exe\n{hex}  kashi-rhythm.exe\n"
        );
        let parsed = parse_sha256sum(&sums, "kashi-rhythm.exe").expect("hash entry");
        assert_eq!(parsed, hex);
        assert!(verify_sha256(data, &parsed));
        assert!(!verify_sha256(b"tampered", &parsed));
        assert_eq!(parse_sha256sum(&sums, "missing.exe"), None);
    }

    #[test]
    fn portable_updater_restarts_with_open_settings_flag() {
        let script = portable_update_script(
            std::path::Path::new(r"C:\Temp\kr-update.exe"),
            std::path::Path::new(r"C:\Apps\Kashi's\kashi-rhythm.exe"),
        );
        assert!(script.contains(
            "Start-Process -FilePath 'C:\\Apps\\Kashi''s\\kashi-rhythm.exe' -ArgumentList '--open-settings'"
        ));
    }
}
