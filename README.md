# Key 过期期限（`zabbits.cpr-key-exp`）

面向 [codex-proxy-rs](https://github.com/zyycn/codex-proxy-rs) 的独立插件：为 Client Key 设置过期期限，到期后在请求中间件层即时拦截调用。

## 设计原则（最小暴露）

- **仅声明必需能力**：`middleware`（仅 `request` 阶段）、`management`（仅内部管理路由与单页，无公开资源和回调）、`command_line`（`list` / `get` / `set` / `clear`）。
- **零正文透传**：清单声明 `omitBodyAt: ["request"]`，宿主不向插件传输请求正文；未过期请求 1:1 保留原始正文、头部与响应流。
- **不改动宿主原生 Key 状态**：仅在请求中间件层按私有状态即时拦截，不修改宿主原生的 Key 启用/停用开关；延长或清除过期期限后立即恢复调用。
- **不读取 Key 明文**：仅通过 `host.keys.list` 与 `host.data.keys.get` 读取非秘密 ID、名称与启用状态。
- **跨协议拦截**：
  - HTTP JSON / SSE（OpenAI Responses、Chat Completions、Anthropic Messages、Google GenAI、Models、Usage 等）返回可配置的 `403`（默认）或 `401` JSON 错误（`code: "key_expired"`），并由宿主入口自动投影至对应协议错误结构。
  - Responses WebSocket 与内部模型调用返回 `Rejected` 拒绝信号，由宿主按协议边界输出 403 拒绝事件。

## 兼容范围

| 项目 | 版本要求 |
| --- | --- |
| `codex-proxy-rs` | `>=3.56.0, <4.0.0` |
| 清单格式 | `manifestVersion: 2` |
| RPC 协议 | `v7` |
| 扩展能力 | `middleware v6`、`management v2`、`command_line v1` |
| 支持平台 | `x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`、`aarch64-apple-darwin` |

## 安装与配置

1. 从 Release 或本地 `dist/` 获取目标平台对应的 `.tar.gz` 安装包与 `.sha256` 校验文件。
2. 在网关后台「插件管理」上传安装包或配置 GitHub 来源，核对摘要并确认信任后安装。
3. 安装后宿主会自动填入默认配置（`rejectStatusCode: 403`）并生成全局 `request` 阶段默认绑定，随即启用生效。
4. 可在插件「设置」中将过期拦截状态码调整为 `401` 或 `403`。

## 使用方式

### 管理页面

从网关左侧插件导航或插件详情打开 **Key 过期期限** 页面：

- 按 `全部 / 生效中 / 已过期 / 不限期` 筛选，支持按 Key 名称、ID 或备注搜索。
- 点击「设置期限 / 修改」选择快捷时长（`+1 小时`、`+24 小时`、`+7 天`、`+30 天`、`+90 天`、`+1 年`）或自定义到期时间，并可附加备注。
- 点击「清除」移除到期限制，若 Key 在宿主中处于启用状态则立即恢复调用。

### 命令行（CLI）

在宿主运行环境中通过插件实例 ID 调用：

```bash
# 查看帮助
codex-proxy-rs plugin <实例 ID> --help

# 列出 Key 及其过期状态
codex-proxy-rs plugin <实例 ID> list

# 查询单个 Key 过期详情
codex-proxy-rs plugin <实例 ID> get --key-id <client_key_id>

# 按绝对时间设置（支持 RFC 3339 或 Unix 毫秒）
codex-proxy-rs plugin <实例 ID> set --key-id <client_key_id> --expires-at 2026-12-31T23:59:59Z --note "年底到期"

# 按相对有效期设置（如 24h、30m）
codex-proxy-rs plugin <实例 ID> set --key-id <client_key_id> --ttl 168h --note "7 天试用"

# 清除过期期限
codex-proxy-rs plugin <实例 ID> clear --key-id <client_key_id>
```

## 本地开发与打包

### 环境要求

- Rust `1.99.1`（见 `rust-toolchain.toml`）
- Node.js `>=24` 与 `pnpm`
- `cpr-plugin`（`codex-proxy-plugin-cli`）

### 安装打包工具

```bash
cargo +1.99.1 install --locked \
  --git https://github.com/zyycn/codex-proxy-rs.git \
  --rev 82cb91e1af1460fb53c90f9c2dc47ebfaf2f74ce \
  codex-proxy-plugin-cli
```

### 测试与检查

```bash
# Rust 检查与 RPC 集成测试
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets --all-features --locked -- -D warnings
cargo test --manifest-path backend/Cargo.toml --locked

# 前端检查与构建
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend build
```

### 打包安装包

```bash
# 默认打包当前宿主平台（例如 macOS Apple Silicon: aarch64-apple-darwin）
bash scripts/package

# 指定目标平台（须具备对应平台编译环境）
bash scripts/package x86_64-unknown-linux-gnu
bash scripts/package aarch64-unknown-linux-gnu
bash scripts/package aarch64-apple-darwin
```

产物输出在 `dist/` 目录：
- `zabbits.cpr-key-exp-<version>-<target>.tar.gz`
- `zabbits.cpr-key-exp-<version>-<target>.tar.gz.sha256`

### 多平台自动发布

推送与 `plugin.json` 版本一致的标签（如 `v0.1.0`）或手动触发 `.github/workflows/release.yml`，即可自动构建 Linux (`x86_64` / `aarch64`) 与 macOS (`aarch64`) 三个平台的安装包并创建 GitHub Release。
