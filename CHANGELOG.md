# 变更记录

本文件记录译文版本、上游修订号变化与结构性改动。

## v0.1.1 — 2026-12-17

第二审校（第 2、3 章逐段遍历）后的修正版本。

### 修正

- `2.3-vfs-interface.md`：把脚注定义移至文件末尾，符合 `AGENTS.md` 第 11 条。
- `2.16-writing-a-file-system.md`：第 23 步的 `getmntopts(3)` 补 man 页链接。
- `3.1-process-startup.md`：恢复源文 `es_priority` 写法并加译者注；该名称与 `struct execsw` 字段 `es_prio` 不一致，属源文笔误，不静默改写。

### 说明

- 复核第 2、3 章共 36 项，34 项通过，2 项修正；未发现 Critical 缺陷。
- 源文 `XXX`、拼写与其余疑似错误继续原样保留。

## v0.1.0 — 2026-12-16

首次完整中文翻译。

### 新增

- 前言、第 1 至 5 章、附录 A/B 的完整译文。
- Handbook 式目录结构：每章一个目录、每节一个 Markdown 文件、`SUMMARY.md` 总目录。
- 源文版本钉：`upstream/SOURCES.lock.json` 与 `upstream/en/` 快照。
- Rust 工具 `nbup`：`lock`、`check`、`diff`、`check-md`、`coverage`、`check-code`。
- 项目治理文件：`AGENTS.md`、`CONTRIBUTING.md`、`TERMINOLOGY.md`、`COPYRIGHT`、`LICENSE`。
- 书名定为《NetBSD 内部机制》。
- 许可分层：原文与译文按四条款 BSD（见 `COPYRIGHT`），`tools/` 与治理文件按 BSD-2-Clause（见 `LICENSE`）。
- `.github/workflows/upstream-check.yml`：仅 `workflow_dispatch` 的手动上游检查，不设定时任务。
- `TODO-UPSTREAM.md`：源文 56 处可见 `XXX` / `TODO` 的汇总清单。
- `images/README.md`：图片本地化规则（源文当前无插图）。
- 版本控制调整：取消 `.gitignore` 对 `tools/` 与 `upstream/` 的忽略，源快照与工具随仓库分发。

### 上游版本

| 文件 | 修订 |
| ---- | ---- |
| `preface.xml` | 1.2 |
| `chap-memory.xml` | 1.2 |
| `chap-file-system.xml` | 1.6 |
| `chap-processes.xml` | 1.6 |
| `chap-networking-core.xml` | 1.1 |
| `chap-networking-services.xml` | 1.3 |
| `ap-ack.xml` | 1.5 |
| `ap-biblio.xml` | 1.2 |

### 说明

- 源文含 51 处可见 `XXX` 标记与 5 处 `TODO`，共 56 处编辑占位；译文原样保留并加译者注。
- 源文第 1 章自述极不完整，译文未补写。
