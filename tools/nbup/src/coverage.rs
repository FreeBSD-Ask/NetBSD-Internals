//! 源文锚点覆盖率检查：每个 DocBook `id` 都必须出现在译文中。

use std::{collections::HashSet, fs, path::Path};

use anyhow::{Context, Result};
use regex::Regex;
use walkdir::WalkDir;

pub fn run(root: &Path) -> Result<()> {
    let id_re = Regex::new(
        r#"<(?:sect1|sect2|sect3|sect4|chapter|appendix|preface|bibliography|biblioentry|listitem)\s+[^>]*\bid=["']([^"']+)["']"#,
    )
    .context("编译源文 id 正则失败")?;
    let anchor_re = Regex::new(r#"<a\s+id="([^"]+)"\s*>"#).context("编译锚点正则失败")?;

    let upstream = root.join("upstream").join("en");
    let mut expected = HashSet::new();
    for entry in WalkDir::new(&upstream).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file()
            && entry.path().extension().and_then(|s| s.to_str()) == Some("xml")
        {
            let text = fs::read_to_string(entry.path())
                .with_context(|| format!("读取 {} 失败", entry.path().display()))?;
            for caps in id_re.captures_iter(&text) {
                if let Some(id) = caps.get(1) {
                    expected.insert(id.as_str().to_owned());
                }
            }
        }
    }

    let mut found = HashSet::new();
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        if path.starts_with(root.join(".work")) || path.starts_with(root.join("upstream")) {
            continue;
        }
        if path.parent() == Some(root) {
            // 项目治理文件（README、AGENTS、CONTRIBUTING 等）不属于书籍正文。
            continue;
        }
        let text =
            fs::read_to_string(path).with_context(|| format!("读取 {} 失败", path.display()))?;
        for caps in anchor_re.captures_iter(&text) {
            if let Some(id) = caps.get(1) {
                found.insert(id.as_str().to_owned());
            }
        }
    }

    let mut missing: Vec<&String> = expected.difference(&found).collect();
    missing.sort();
    let mut orphan: Vec<&String> = found.difference(&expected).collect();
    orphan.sort();

    println!(
        "源文锚点 {} 个，译文锚点 {} 个。",
        expected.len(),
        found.len()
    );
    for id in &missing {
        println!("缺失锚点：{id}");
    }
    for id in &orphan {
        println!("多余锚点（不在源文中）：{id}");
    }
    if missing.is_empty() {
        println!("锚点覆盖完整。");
        Ok(())
    } else {
        eprintln!("缺 {} 个源文锚点。", missing.len());
        std::process::exit(2);
    }
}
