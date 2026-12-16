//! 上游（NetBSD htdocs CVS）的抓取、锁定与比对。
//!
//! 设计要点：
//! 1. 目录页给出每个文件的 CVS 修订号；修订号不变即内容不变（CVS 修订不可变），
//!    因此 `check` 只读目录页，不下载正文，避免大文件超时。
//! 2. 只有 `lock` 在首次建锁、修订号变化或强制时下载正文。
//! 3. 抓取仅允许 `https://cvsweb.netbsd.org`，且使用 `~checkout~` 链接；
//!    `?content-type=text/plain` 会对大文件截断，禁止使用。

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use chrono::{SecondsFormat, Utc};
use regex::Regex;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::TextDiff;

/// 唯一允许访问的上游主机。
pub const HOST: &str = "cvsweb.netbsd.org";
const DIR_URL: &str = "https://cvsweb.netbsd.org/bsdweb.cgi/htdocs/docs/internals/en/";
const CHECKOUT_BASE: &str =
    "https://cvsweb.netbsd.org/bsdweb.cgi/~checkout~/htdocs/docs/internals/en";

/// 首次建锁时使用的文件清单，顺序与上游 Makefile 的 SRCS 一致。
pub const BUILTIN_FILES: [&str; 11] = [
    "ap-ack.xml",
    "ap-biblio.xml",
    "chap-file-system.xml",
    "chap-processes.xml",
    "chap-memory.xml",
    "chap-networking-core.xml",
    "chap-networking-services.xml",
    "netbsd-internals.xml",
    "preface.xml",
    "chapters.ent",
    "Makefile",
];

type Index = HashMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockedFile {
    pub name: String,
    pub revision: String,
    pub date: String,
    pub time: String,
    pub author: String,
    pub sha256: String,
    pub size: u64,
    pub url: String,
    pub snapshot: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Lock {
    pub upstream: String,
    pub generated: String,
    pub files: Vec<LockedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RcsTag {
    revision: String,
    date: String,
    time: String,
    author: String,
}

pub fn client() -> Result<Client> {
    Client::builder()
        .user_agent(format!(
            "nbup/{} (+https://github.com/FreeBSD-Ask/NetBSD-Internals)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(600))
        .http1_only()
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.url().scheme() == "https" && attempt.url().host_str() == Some(HOST) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .context("构建 HTTP 客户端失败")
}

fn ensure_allowed(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url).with_context(|| format!("无法解析 URL：{url}"))?;
    if parsed.scheme() != "https" || parsed.host_str() != Some(HOST) {
        bail!("仅允许访问 https://{HOST}，拒绝：{url}");
    }
    Ok(())
}

fn url_for(name: &str, revision: &str) -> String {
    let content_type = if name.ends_with(".xml") || name.ends_with(".ent") {
        "application%2Fxml"
    } else {
        "text%2Fplain"
    };
    format!("{CHECKOUT_BASE}/{name}?rev={revision};content-type={content_type}")
}

fn fetch(client: &Client, name: &str, revision: &str) -> Result<Vec<u8>> {
    let url = url_for(name, revision);
    ensure_allowed(&url)?;
    get_bytes(client, &url).with_context(|| format!("抓取 {name}（修订 {revision}）失败"))
}

/// 带重试的字节抓取；cvsweb 偶发连接重置。
fn get_bytes(client: &Client, url: &str) -> Result<Vec<u8>> {
    let mut last_error: Option<anyhow::Error> = None;
    for attempt in 1..=2_u32 {
        let result = (|| -> Result<Vec<u8>> {
            let response = client
                .get(url)
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .send()
                .context("发送请求失败")?;
            if !response.status().is_success() {
                bail!("HTTP 状态 {}", response.status());
            }
            if let Some(final_host) = response.url().host_str() {
                if final_host != HOST {
                    bail!("重定向到非允许主机：{final_host}");
                }
            }
            let bytes = response.bytes().context("读取响应正文失败")?;
            if bytes.is_empty() {
                bail!("响应为空");
            }
            Ok(bytes.to_vec())
        })();
        match result {
            Ok(bytes) => return Ok(bytes),
            Err(error) => {
                last_error = Some(error);
                if attempt < 2 {
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("未知抓取错误")))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn parse_rcs(bytes: &[u8]) -> Option<RcsTag> {
    let text = String::from_utf8_lossy(bytes);
    let re = Regex::new(
        r"\$NetBSD: ([^,]+),v (\d+(?:\.\d+)+) (\d{4}/\d{2}/\d{2}) (\d{2}:\d{2}:\d{2}) ([^ ]+) Exp \$",
    )
    .ok()?;
    let caps = re.captures(&text)?;
    Some(RcsTag {
        revision: caps.get(2)?.as_str().to_owned(),
        date: caps.get(3)?.as_str().to_owned(),
        time: caps.get(4)?.as_str().to_owned(),
        author: caps.get(5)?.as_str().to_owned(),
    })
}

fn is_source_name(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".ent") || name == "Makefile"
}

fn fetch_index(client: &Client) -> Result<Index> {
    ensure_allowed(DIR_URL)?;
    let bytes = get_bytes(client, DIR_URL).context("抓取上游目录失败")?;
    let html = String::from_utf8_lossy(&bytes);
    let re =
        Regex::new(r#"href="([A-Za-z0-9._-]+)\?rev=([0-9.]+)" class="display-link">([0-9.]+)<"#)
            .context("编译目录正则失败")?;
    let mut index = Index::new();
    for caps in re.captures_iter(&html) {
        let Some(name) = caps.get(1).map(|m| m.as_str()) else {
            continue;
        };
        if !is_source_name(name) {
            continue;
        }
        let Some(revision) = caps.get(2).map(|m| m.as_str()) else {
            continue;
        };
        index.insert(name.to_owned(), revision.to_owned());
    }
    if index.is_empty() {
        bail!("上游目录页未解析出任何源文件，页面结构可能已变化");
    }
    Ok(index)
}

pub fn lock_path(root: &Path) -> PathBuf {
    root.join("upstream").join("SOURCES.lock.json")
}

fn snapshot_dir(root: &Path) -> PathBuf {
    root.join("upstream").join("en")
}

pub fn load_lock(root: &Path) -> Result<Option<Lock>> {
    let path = lock_path(root);
    if !path.exists() {
        return Ok(None);
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let lock =
        serde_json::from_str(&text).with_context(|| format!("解析 {} 失败", path.display()))?;
    Ok(Some(lock))
}

fn save_lock(root: &Path, lock: &Lock) -> Result<()> {
    let path = lock_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("创建 {} 失败", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(lock).context("序列化锁文件失败")?;
    fs::write(&path, text + "\n").with_context(|| format!("写入 {} 失败", path.display()))?;
    Ok(())
}

fn ordered_names(index: &Index, existing: Option<&Lock>) -> Vec<String> {
    let mut names: Vec<String> = BUILTIN_FILES.iter().map(|s| (*s).to_owned()).collect();
    if let Some(lock) = existing {
        for file in &lock.files {
            if !names.contains(&file.name) {
                names.push(file.name.clone());
            }
        }
    }
    let mut extra: Vec<String> = index.keys().cloned().collect();
    extra.sort();
    for name in extra {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.retain(|name| index.contains_key(name));
    names
}

pub fn run_lock(root: &Path, force: bool) -> Result<()> {
    let client = client()?;
    let index = fetch_index(&client)?;
    let existing = load_lock(root)?;
    let names = ordered_names(&index, existing.as_ref());

    let dir = snapshot_dir(root);
    fs::create_dir_all(&dir).with_context(|| format!("创建 {} 失败", dir.display()))?;

    let mut files = Vec::new();
    for name in &names {
        let Some(revision) = index.get(name) else {
            continue;
        };
        let path = dir.join(name);
        let previous = existing
            .as_ref()
            .and_then(|lock| lock.files.iter().find(|f| f.name == *name));
        let local = fs::read(&path).ok();
        let local_digest = local.as_ref().map(|bytes| sha256_hex(bytes));
        let reusable = !force
            && local.is_some()
            && previous.is_some_and(|f| f.revision == *revision)
            && previous.is_some_and(|f| Some(f.sha256.as_str()) == local_digest.as_deref());

        let bytes = if reusable {
            local.context("快照读取失败")?
        } else {
            let fetched = fetch(&client, name, revision)?;
            fs::write(&path, &fetched).with_context(|| format!("写入 {} 失败", path.display()))?;
            fetched
        };

        let tag = parse_rcs(&bytes).with_context(|| {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(120)]);
            format!(
                "{name} 缺少 $NetBSD$ 修订标记；响应开头：{}",
                head.replace('\n', " ")
            )
        })?;
        if tag.revision != *revision {
            bail!(
                "{name} 修订号不一致：目录页 {revision}，正文 {}",
                tag.revision
            );
        }
        let digest = sha256_hex(&bytes);
        println!(
            "{name:<28} {revision:<8} {} {} {}  {}",
            tag.date,
            tag.time,
            tag.author,
            if reusable {
                "复用快照"
            } else {
                "已下载"
            }
        );
        files.push(LockedFile {
            name: name.clone(),
            revision: tag.revision,
            date: tag.date,
            time: tag.time,
            author: tag.author,
            sha256: digest,
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            url: url_for(name, revision),
            snapshot: format!("upstream/en/{name}"),
        });
    }

    let lock = Lock {
        upstream: "netbsd-htdocs/docs/internals/en".to_owned(),
        generated: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        files,
    };
    save_lock(root, &lock)?;
    println!(
        "\n已写入 {} 与 {} 个快照。",
        lock_path(root).display(),
        lock.files.len()
    );
    Ok(())
}

pub fn run_check(root: &Path) -> Result<()> {
    let client = client()?;
    let lock = load_lock(root)?.context("缺少 upstream/SOURCES.lock.json，请先运行 nbup lock")?;
    let index = fetch_index(&client)?;
    let mut drift = false;
    let mut rows: Vec<(String, String, String, &'static str)> = Vec::new();

    for file in &lock.files {
        let snapshot = root.join(&file.snapshot);
        let integrity = matches!(
            fs::read(&snapshot),
            Ok(bytes) if sha256_hex(&bytes) == file.sha256
        );
        let upstream = index.get(&file.name);
        let status = match (upstream, integrity) {
            (None, _) => "上游已删除",
            (Some(_), false) => "快照被篡改",
            (Some(rev), true) if rev != &file.revision => "上游已更新",
            (Some(_), true) => "一致",
        };
        if status != "一致" {
            drift = true;
        }
        rows.push((
            file.name.clone(),
            file.revision.clone(),
            upstream.cloned().unwrap_or_else(|| "-".to_owned()),
            status,
        ));
    }

    let known: Vec<&str> = lock.files.iter().map(|f| f.name.as_str()).collect();
    let mut added: Vec<&String> = index
        .keys()
        .filter(|name| !known.contains(&name.as_str()))
        .collect();
    added.sort();
    if !added.is_empty() {
        drift = true;
    }

    println!("{:<28} {:>8} {:>8}  状态", "文件", "锁定", "上游");
    for (name, locked, upstream, status) in rows {
        println!("{name:<28} {locked:>8} {upstream:>8}  {status}");
    }
    for name in added {
        println!("{name:<28} {:>8} {:>8}  新增上游文件", "-", "-");
    }

    if drift {
        println!("\n检测到上游差异。下一步：nbup diff 查看具体修改。");
        std::process::exit(2);
    }
    println!("\n快照与上游一致。");
    Ok(())
}

pub fn run_diff(root: &Path) -> Result<()> {
    let client = client()?;
    let lock = load_lock(root)?.context("缺少 upstream/SOURCES.lock.json，请先运行 nbup lock")?;
    let index = fetch_index(&client)?;
    let mut changed = 0_u32;

    for file in &lock.files {
        let snapshot = root.join(&file.snapshot);
        let local =
            fs::read(&snapshot).with_context(|| format!("读取 {} 失败", snapshot.display()))?;
        if sha256_hex(&local) != file.sha256 {
            println!("{}: 本地快照与锁文件不一致。\n", file.name);
            changed += 1;
            continue;
        }
        let Some(upstream_rev) = index.get(&file.name) else {
            println!(
                "{}: 上游已删除（锁定修订 {}）。\n",
                file.name, file.revision
            );
            changed += 1;
            continue;
        };
        if upstream_rev == &file.revision {
            continue;
        }
        let upstream = fetch(&client, &file.name, upstream_rev)?;
        changed += 1;
        let old_text = String::from_utf8_lossy(&local);
        let new_text = String::from_utf8_lossy(&upstream);
        let diff = TextDiff::from_lines(old_text.as_ref(), new_text.as_ref());
        let unified = diff
            .unified_diff()
            .context_radius(3)
            .header(&format!("a/{}", file.name), &format!("b/{}", file.name))
            .to_string();
        println!("{}", unified.trim_end());
        println!();
    }

    let known: Vec<&str> = lock.files.iter().map(|f| f.name.as_str()).collect();
    let mut added: Vec<&String> = index
        .keys()
        .filter(|name| !known.contains(&name.as_str()))
        .collect();
    added.sort();
    for name in added {
        println!("{name}: 上游新增文件。\n");
        changed += 1;
    }

    if changed == 0 {
        println!("没有差异。");
    } else {
        println!("共 {changed} 个文件存在差异。");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{parse_rcs, url_for};

    #[test]
    fn parses_xml_rcs_tag() {
        let data =
            b"<!-- $NetBSD: ap-ack.xml,v 1.5 2011/07/21 17:27:57 jmmv Exp $ -->\n<appendix/>";
        let tag = parse_rcs(data).expect("XML 修订标记应可解析");
        assert_eq!(tag.revision, "1.5");
        assert_eq!(tag.date, "2011/07/21");
        assert_eq!(tag.time, "17:27:57");
        assert_eq!(tag.author, "jmmv");
    }

    #[test]
    fn parses_makefile_rcs_tag() {
        let data = b"# $NetBSD: Makefile,v 1.8 2020/06/21 17:46:57 rillig Exp $\n";
        let tag = parse_rcs(data).expect("Makefile 修订标记应可解析");
        assert_eq!(tag.revision, "1.8");
        assert_eq!(tag.author, "rillig");
    }

    #[test]
    fn rejects_missing_tag() {
        assert!(parse_rcs(b"<appendix/>").is_none());
    }

    #[test]
    fn urls_are_https_and_pinned() {
        let url = url_for("chap-memory.xml", "1.2");
        assert!(url.starts_with("https://cvsweb.netbsd.org/"));
        assert!(url.contains("rev=1.2"));
        assert!(url.contains("content-type=application%2Fxml"));
    }
}
