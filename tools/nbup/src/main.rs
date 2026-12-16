//! `nbup`：NetBSD Internals 上游同步与 Markdown 检查工具。

mod codecheck;
mod coverage;
mod mdcheck;
mod upstream;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "nbup",
    version,
    about = "NetBSD Internals 上游同步与 Markdown 检查工具",
    long_about = None
)]
struct Cli {
    /// 仓库根目录；省略时从当前目录向上查找
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 抓取上游 HEAD，写入快照与锁定清单
    Lock {
        /// 即使修订号未变也重写快照
        #[arg(long)]
        force: bool,
    },
    /// 比对锁定快照与上游 HEAD（只读）
    Check,
    /// 输出快照与上游 HEAD 的统一差异
    Diff,
    /// 检查 Markdown 结构、链接、图片与禁止项
    CheckMd,
    /// 检查源文锚点在译文中的覆盖率
    Coverage,
    /// 检查代码清单是否原样保留
    CheckCode,
}

fn find_root(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return path
            .canonicalize()
            .with_context(|| format!("无法定位仓库根目录：{}", path.display()));
    }
    let start = std::env::current_dir().context("无法读取当前目录")?;
    for ancestor in start.ancestors() {
        if ancestor.join("AGENTS.md").is_file()
            && ancestor.join("tools").join("Cargo.toml").is_file()
        {
            return Ok(ancestor.to_path_buf());
        }
    }
    bail!("未找到仓库根目录，请使用 --root 指定")
}

fn main() {
    if let Err(error) = run() {
        eprintln!("错误：{error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = find_root(cli.root)?;
    match cli.command {
        Command::Lock { force } => upstream::run_lock(&root, force),
        Command::Check => upstream::run_check(&root),
        Command::Diff => upstream::run_diff(&root),
        Command::CheckMd => mdcheck::run(&root),
        Command::Coverage => coverage::run(&root),
        Command::CheckCode => codecheck::run(&root),
    }
}
