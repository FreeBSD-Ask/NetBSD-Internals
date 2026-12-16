//! Markdown 结构、链接、图片与禁止项检查。

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use regex::Regex;
use walkdir::{DirEntry, WalkDir};

const SKIP_DIRS: [&str; 5] = [".git", ".work", "upstream", "target", "tools/target"];

fn skip_entry(entry: &DirEntry) -> bool {
    let path = entry.path();
    if path.is_dir() {
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if SKIP_DIRS.iter().any(|skip| skip == &name) {
                return true;
            }
        }
        if path.ends_with("tools/target") {
            return true;
        }
    }
    false
}

fn collect_markdown(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| !skip_entry(e))
    {
        let entry = entry.context("遍历目录失败")?;
        if entry.file_type().is_file() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("md") {
                files.push(path.to_path_buf());
            }
        }
    }
    files.sort();
    Ok(files)
}

fn anchors_of(text: &str) -> HashSet<String> {
    let re = Regex::new(r#"<a\s+id="([^"]+)"\s*>"#).expect("锚点正则有效");
    re.captures_iter(text)
        .filter_map(|caps| caps.get(1).map(|m| m.as_str().to_owned()))
        .collect()
}

fn has_cjk(text: &str) -> bool {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\u{4E00}-\u{9FFF}]").expect("中日韩字符正则有效"))
        .is_match(text)
}

struct Report {
    errors: Vec<String>,
    warnings: Vec<String>,
}

impl Report {
    fn new() -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn error(&mut self, path: &Path, line: usize, message: &str) {
        self.errors
            .push(format!("{}:{}: {message}", path.display(), line + 1));
    }

    fn warning(&mut self, path: &Path, line: usize, message: &str) {
        self.warnings
            .push(format!("{}:{}: {message}", path.display(), line + 1));
    }
}

pub fn run(root: &Path) -> Result<()> {
    let files = collect_markdown(root)?;
    let mut report = Report::new();
    let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();

    let link_re = Regex::new(r"(!?)\[[^\]]*\]\(([^)\s]+)\)").context("编译链接正则失败")?;
    let img_re = Regex::new(r#"<img[^>]*src="([^"]+)""#).context("编译图片正则失败")?;
    let anchor_line_re = Regex::new(r#"<a\s+id="([^"]+)"\s*>"#).context("编译锚点正则失败")?;
    let inline_code_re = Regex::new(r"`[^`]*`").context("编译行内代码正则失败")?;
    let html_tag_re = Regex::new(r"<[^>]+>").context("编译 HTML 标记正则失败")?;
    let numbered_heading = Regex::new(r"^(#{1,6})\s+\d").context("编译标题正则失败")?;

    for file in &files {
        let text =
            fs::read_to_string(file).with_context(|| format!("读取 {} 失败", file.display()))?;
        let dir = file.parent().unwrap_or(root);
        let own_anchors = anchors_of(&text);
        cache.insert(file.clone(), own_anchors.clone());

        let mut in_code = false;
        let mut fence_count = 0_u32;
        let mut seen_anchors: HashMap<String, usize> = HashMap::new();

        for (idx, raw_line) in text.lines().enumerate() {
            let line = raw_line.trim_end();

            if line.starts_with("```") || line.starts_with("~~~") {
                fence_count += 1;
                in_code = !in_code;
                continue;
            }

            if let Some(caps) = anchor_line_re.captures(line) {
                if let Some(anchor) = caps.get(1) {
                    let name = anchor.as_str().to_owned();
                    if seen_anchors.insert(name.clone(), idx).is_some() {
                        report.warning(file, idx, &format!("同一文件内锚点重复：{name}"));
                    }
                }
            }

            if in_code {
                continue;
            }

            let prose = inline_code_re.replace_all(line, " ");
            let prose_quotes = html_tag_re.replace_all(&prose, " ");

            if prose_quotes.contains('「') || prose_quotes.contains('」') {
                report.error(file, idx, "禁止使用直角引号，请改用弯引号 “ ”");
            } else if prose_quotes.contains('"') && has_cjk(&prose_quotes) {
                report.warning(file, idx, "中文行内出现英文直引号，请确认是否应改为弯引号");
            }

            for caps in link_re.captures_iter(&prose) {
                let bang = caps.get(1).map_or("", |m| m.as_str());
                let Some(target) = caps.get(2).map(|m| m.as_str()) else {
                    continue;
                };
                let target = target.trim_matches(|c| c == '<' || c == '>');
                if target.starts_with("http://")
                    || target.starts_with("https://")
                    || target.starts_with("mailto:")
                    || target.starts_with("ftp://")
                {
                    if !bang.is_empty() {
                        report.error(
                            file,
                            idx,
                            &format!("图片必须本地化，禁止远程引用：{target}"),
                        );
                    }
                    continue;
                }
                let (path_part, anchor) = match target.split_once('#') {
                    Some((p, a)) => (p, Some(a)),
                    None => (target, None),
                };
                let resolved = if path_part.is_empty() {
                    file.clone()
                } else {
                    dir.join(path_part)
                };
                if !resolved.exists() {
                    report.error(file, idx, &format!("内部链接目标不存在：{target}"));
                    continue;
                }
                if resolved.is_dir() {
                    report.error(
                        file,
                        idx,
                        &format!("内部链接指向目录，应指向具体文件：{target}"),
                    );
                    continue;
                }
                if let Some(anchor) = anchor {
                    let target_anchors = if resolved == *file {
                        own_anchors.clone()
                    } else if let Some(hit) = cache.get(&resolved) {
                        hit.clone()
                    } else {
                        let target_text = fs::read_to_string(&resolved)
                            .with_context(|| format!("读取链接目标 {} 失败", resolved.display()))?;
                        let set = anchors_of(&target_text);
                        cache.insert(resolved.clone(), set.clone());
                        set
                    };
                    if !target_anchors.contains(anchor) {
                        report.error(file, idx, &format!("链接锚点不存在：{target}"));
                    }
                }
            }

            for caps in img_re.captures_iter(&prose) {
                if let Some(src) = caps.get(1) {
                    if src.as_str().starts_with("http://") || src.as_str().starts_with("https://") {
                        report.error(
                            file,
                            idx,
                            &format!("图片必须本地化，禁止远程引用：{}", src.as_str()),
                        );
                    }
                }
            }
        }

        if fence_count % 2 != 0 {
            report.error(file, text.lines().count(), "代码围栏未闭合");
        }

        let lines: Vec<&str> = text.lines().collect();
        let mut in_fence = false;
        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            if numbered_heading.is_match(trimmed) {
                let mut next = idx + 1;
                while next < lines.len() && lines[next].trim().is_empty() {
                    next += 1;
                }
                match lines.get(next) {
                    Some(candidate) if candidate.contains("<a id=") => {}
                    _ => report.warning(file, idx, "编号标题后缺少源文锚点 <a id=\"...\"></a>"),
                }
            }
        }
    }

    println!("检查 {} 个 Markdown 文件。", files.len());
    for warning in &report.warnings {
        println!("警告：{warning}");
    }
    for error in &report.errors {
        println!("错误：{error}");
    }
    if report.errors.is_empty() {
        println!("通过，{} 条警告。", report.warnings.len());
        Ok(())
    } else {
        eprintln!(
            "未通过：{} 个错误，{} 条警告。",
            report.errors.len(),
            report.warnings.len()
        );
        std::process::exit(2);
    }
}
