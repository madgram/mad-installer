use std::{
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, AppResult};

pub const REPO: &str = "madgram/mad-iOS";

#[derive(Serialize, Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    published_at: Option<String>,
    prerelease: bool,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub asset_name: String,
    pub size: u64,
    pub url: String,
    pub sha256: Option<String>,
    pub cached: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub tag: String,
    pub received: u64,
    pub total: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IpaInfo {
    pub bundle_id: String,
    pub version: String,
    pub extensions: Vec<String>,
}

pub fn http() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("mad-installer/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| AppError::new("network", e.to_string()))
}

fn cache_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::new("fs", e.to_string()))?
        .join("ipa");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::new("fs", e.to_string()))?;
    Ok(dir)
}

pub fn cached_path(app: &AppHandle, release: &Release) -> AppResult<PathBuf> {
    Ok(cache_dir(app)?.join(format!("{}-{}", release.tag, release.asset_name)))
}

fn is_cached(path: &Path, size: u64) -> bool {
    std::fs::metadata(path).map(|m| m.len() == size).unwrap_or(false)
}

fn version_from(asset: &str, tag: &str) -> String {
    asset
        .strip_prefix("mad-")
        .and_then(|s| s.strip_suffix(".ipa"))
        .map(str::to_string)
        .unwrap_or_else(|| tag.trim_start_matches('v').to_string())
}

const LIST_TTL: Duration = Duration::from_secs(600);
const LIST_TIMEOUT: Duration = Duration::from_secs(15);

fn net(e: reqwest::Error) -> AppError {
    AppError::new("network", e.to_string())
}

async fn get_ok(client: &reqwest::Client, url: &str) -> AppResult<reqwest::Response> {
    let resp = client
        .get(url)
        .timeout(LIST_TIMEOUT)
        .send()
        .await
        .map_err(net)?;
    if !resp.status().is_success() {
        return Err(AppError::new("github", format!("HTTP {}", resp.status())));
    }
    Ok(resp)
}

async fn fetch_api(client: &reqwest::Client) -> AppResult<Vec<GhRelease>> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=50");
    get_ok(client, &url)
        .await?
        .json()
        .await
        .map_err(|e| AppError::new("github", e.to_string()))
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let len = text[from..].find(end)?;
    Some(&text[from..from + len])
}

async fn fetch_web_asset(client: &reqwest::Client, tag: &str) -> AppResult<Option<GhAsset>> {
    let page = format!("https://github.com/{REPO}/releases/expanded_assets/{tag}");
    let html = get_ok(client, &page).await?.text().await.map_err(net)?;
    let prefix = format!("/releases/download/{tag}/");
    let Some(name) = html
        .split(&prefix)
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .find(|name| name.starts_with("mad-") && name.ends_with(".ipa"))
    else {
        return Ok(None);
    };
    let row = &html[html.find(&format!("{prefix}{name}")).unwrap_or(0)..];
    let row = row.split("</li>").next().unwrap_or(row);
    let digest = between(row, "sha256:", "<")
        .filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|d| format!("sha256:{d}"));
    let url = format!("https://github.com/{REPO}{prefix}{name}");
    let head = client
        .head(&url)
        .timeout(LIST_TIMEOUT)
        .send()
        .await
        .map_err(net)?;
    let size = head
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .filter(|_| head.status().is_success())
        .ok_or_else(|| AppError::new("github", "no asset size"))?;
    Ok(Some(GhAsset {
        name: name.to_string(),
        size,
        browser_download_url: url,
        digest,
    }))
}

async fn fetch_web(client: &reqwest::Client) -> AppResult<Vec<GhRelease>> {
    let feed_url = format!("https://github.com/{REPO}/releases.atom");
    let latest_url = format!("https://github.com/{REPO}/releases/latest");
    let (feed, latest) = futures::join!(get_ok(client, &feed_url), get_ok(client, &latest_url));
    let feed = feed?.text().await.map_err(net)?;
    let latest = latest?
        .url()
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or_default()
        .to_string();
    let entries: Vec<(String, Option<String>, Option<String>)> = feed
        .split("<entry>")
        .skip(1)
        .filter_map(|e| {
            Some((
                between(e, "/releases/tag/", "\"")?.to_string(),
                between(e, "<title>", "</title>").map(str::to_string),
                between(e, "<updated>", "</updated>").map(str::to_string),
            ))
        })
        .collect();
    let latest_at = entries.iter().position(|(tag, _, _)| *tag == latest).unwrap_or(0);
    let assets =
        futures::future::try_join_all(entries.iter().map(|(tag, _, _)| fetch_web_asset(client, tag)))
            .await?;
    let list: Vec<GhRelease> = entries
        .into_iter()
        .zip(assets)
        .enumerate()
        .map(|(i, ((tag_name, name, published_at), asset))| GhRelease {
            tag_name,
            name,
            published_at,
            prerelease: i < latest_at,
            draft: false,
            assets: asset.into_iter().collect(),
        })
        .collect();
    if list.iter().all(|r| r.assets.is_empty()) {
        return Err(AppError::new("github", "no releases on the web page"));
    }
    Ok(list)
}

fn read_list(path: &Path, max_age: Option<Duration>) -> Option<Vec<GhRelease>> {
    if let Some(max_age) = max_age {
        let age = std::fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()?;
        if age > max_age {
            return None;
        }
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

async fn load_list(path: &Path) -> AppResult<Vec<GhRelease>> {
    if let Some(list) = read_list(path, Some(LIST_TTL)) {
        return Ok(list);
    }
    let client = http()?;
    let fetched = match fetch_api(&client).await {
        Ok(list) => Ok(list),
        Err(e) => {
            tracing::warn!("releases api failed: {e}");
            fetch_web(&client).await
        }
    };
    match fetched {
        Ok(list) => {
            if let Ok(json) = serde_json::to_vec(&list) {
                let _ = std::fs::write(path, json);
            }
            Ok(list)
        }
        Err(e) => read_list(path, None).ok_or(e),
    }
}

#[tauri::command]
pub async fn list_releases(app: AppHandle) -> AppResult<Vec<Release>> {
    let releases = load_list(&cache_dir(&app)?.join("releases.json")).await?;
    let dir = cache_dir(&app)?;
    let mut out = Vec::new();
    for r in releases.into_iter().filter(|r| !r.draft) {
        let Some(asset) = r
            .assets
            .into_iter()
            .find(|a| a.name.starts_with("mad-") && a.name.ends_with(".ipa"))
        else {
            continue;
        };
        let path = dir.join(format!("{}-{}", r.tag_name, asset.name));
        out.push(Release {
            version: version_from(&asset.name, &r.tag_name),
            name: r.name.unwrap_or_else(|| r.tag_name.clone()),
            tag: r.tag_name,
            published_at: r.published_at,
            prerelease: r.prerelease,
            cached: is_cached(&path, asset.size),
            size: asset.size,
            sha256: asset
                .digest
                .and_then(|d| d.strip_prefix("sha256:").map(str::to_lowercase)),
            url: asset.browser_download_url,
            asset_name: asset.name,
        });
    }
    Ok(out)
}

static DOWNLOAD_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tauri::command]
pub async fn download_release(app: AppHandle, release: Release) -> AppResult<()> {
    download(&app, &release).await.map(|_| ())
}

pub async fn download(app: &AppHandle, release: &Release) -> AppResult<PathBuf> {
    let _lock = DOWNLOAD_LOCK.lock().await;
    let dest = cached_path(app, release)?;
    if is_cached(&dest, release.size) {
        let _ = app.emit(
            "download-progress",
            DownloadProgress {
                tag: release.tag.clone(),
                received: release.size,
                total: release.size,
            },
        );
        return Ok(dest);
    }
    let part = dest.with_extension("part");
    let resp = http()?
        .get(&release.url)
        .send()
        .await
        .map_err(|e| AppError::new("network", e.to_string()))?;
    if !resp.status().is_success() {
        return Err(AppError::new("download", format!("HTTP {}", resp.status())));
    }
    let total = resp.content_length().unwrap_or(release.size);
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| AppError::new("fs", e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut last = Instant::now();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| AppError::new("network", e.to_string()))?;
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| AppError::new("fs", e.to_string()))?;
        received += chunk.len() as u64;
        if last.elapsed() > Duration::from_millis(80) {
            last = Instant::now();
            let _ = app.emit("download-progress", DownloadProgress { tag: release.tag.clone(), received, total });
        }
    }
    file.flush().await.map_err(|e| AppError::new("fs", e.to_string()))?;
    drop(file);
    if let Some(expected) = &release.sha256 {
        let actual = hex::encode(hasher.finalize());
        if &actual != expected {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(AppError::new("checksum", "sha256 mismatch"));
        }
    }
    tokio::fs::rename(&part, &dest)
        .await
        .map_err(|e| AppError::new("fs", e.to_string()))?;
    let _ = app.emit("download-progress", DownloadProgress { tag: release.tag.clone(), received: total, total });
    Ok(dest)
}

pub fn inspect(path: &Path) -> AppResult<IpaInfo> {
    let file = std::fs::File::open(path).map_err(|e| AppError::new("fs", e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| AppError::new("ipa", e.to_string()))?;
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let main = names
        .iter()
        .find(|n| {
            let parts: Vec<&str> = n.split('/').collect();
            parts.len() == 3 && parts[0] == "Payload" && parts[1].ends_with(".app") && parts[2] == "Info.plist"
        })
        .cloned()
        .ok_or_else(|| AppError::new("ipa", "no Info.plist"))?;
    let read_plist = |zip: &mut zip::ZipArchive<std::fs::File>, name: &str| -> AppResult<plist::Dictionary> {
        let mut buf = Vec::new();
        zip.by_name(name)
            .map_err(|e| AppError::new("ipa", e.to_string()))?
            .read_to_end(&mut buf)
            .map_err(|e| AppError::new("ipa", e.to_string()))?;
        plist::from_bytes(&buf).map_err(|e| AppError::new("ipa", e.to_string()))
    };
    let dict = read_plist(&mut zip, &main)?;
    let get = |d: &plist::Dictionary, k: &str| {
        d.get(k).and_then(|v| v.as_string()).unwrap_or_default().to_string()
    };
    let extensions = names
        .iter()
        .filter(|n| n.contains(".appex/") && n.ends_with(".appex/Info.plist") && n.matches(".appex/").count() == 1)
        .filter_map(|n| read_plist(&mut zip, n).ok().map(|d| get(&d, "CFBundleIdentifier")))
        .collect();
    Ok(IpaInfo {
        bundle_id: get(&dict, "CFBundleIdentifier"),
        version: get(&dict, "CFBundleShortVersionString"),
        extensions,
    })
}
