//! 代码清单保真检查：源文 `programlisting` 必须原样出现在译文代码块中。
//!
//! 含注释的清单会被跳过，因为注释按项目约定译成了中文。

use std::{collections::HashSet, fs, path::Path};

use anyhow::{Context, Result};
use regex::Regex;
use walkdir::WalkDir;

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn strip_cdata(text: &str) -> String {
    text.replace("<![CDATA[", "").replace("]]>", "")
}

fn strip_markup(text: &str) -> String {
    Regex::new(r"<[^>]+>")
        .expect("标记正则有效")
        .replace_all(text, "")
        .into_owned()
}

fn has_translated_comment(text: &str) -> bool {
    text.contains("/*")
        || text.lines().any(|line| line.trim_start().starts_with("//"))
        || text.lines().any(|line| line.trim_start().starts_with("# "))
}

pub fn run(root: &Path) -> Result<()> {
    let listing_re = Regex::new(r"(?s)<programlisting[^>]*>(.*?)</programlisting>")
        .context("编译清单正则失败")?;
    let fence_re = Regex::new(r"(?s)```[^\n]*\n(.*?)```").context("编译围栏正则失败")?;
    let inline_re = Regex::new(r"`([^`\n]+)`").context("编译行内代码正则失败")?;

    let mut markdown_blocks = HashSet::new();
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        if path.starts_with(root.join(".work")) {
            continue;
        }
        let text =
            fs::read_to_string(path).with_context(|| format!("读取 {} 失败", path.display()))?;
        for caps in fence_re.captures_iter(&text) {
            if let Some(block) = caps.get(1) {
                markdown_blocks.insert(normalize(block.as_str()));
            }
        }
        for caps in inline_re.captures_iter(&text) {
            if let Some(span) = caps.get(1) {
                markdown_blocks.insert(normalize(span.as_str()));
            }
        }
    }

    let upstream = root.join("upstream").join("en");
    let mut checked = 0_u32;
    let mut skipped = 0_u32;
    let mut missing = Vec::new();

    for entry in WalkDir::new(&upstream).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file()
            || entry.path().extension().and_then(|s| s.to_str()) != Some("xml")
        {
            continue;
        }
        let text = fs::read_to_string(entry.path())
            .with_context(|| format!("读取 {} 失败", entry.path().display()))?;
        for caps in listing_re.captures_iter(&text) {
            let Some(raw) = caps.get(1).map(|m| m.as_str()) else {
                continue;
            };
            let cleaned = unescape(&strip_cdata(&strip_markup(raw)));
            if cleaned.trim().is_empty() || has_translated_comment(&cleaned) {
                skipped += 1;
                continue;
            }
            checked += 1;
            let expected = normalize(&cleaned);
            if !markdown_blocks.iter().any(|block| block == &expected) {
                let preview: String = cleaned
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("")
                    .chars()
                    .take(60)
                    .collect();
                missing.push(format!(
                    "{}：首个非空行 {}",
                    entry.path().display(),
                    preview
                ));
            }
        }
    }

    println!("检查 {checked} 个代码清单，跳过 {skipped} 个含注释的清单。");
    for item in &missing {
        println!("未匹配：{item}");
    }
    if missing.is_empty() {
        println!("代码清单保真检查通过。");
        Ok(())
    } else {
        eprintln!("{} 个代码清单未在译文中找到完全匹配。", missing.len());
        std::process::exit(2);
    }
}
