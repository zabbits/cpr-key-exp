# Key 过期记录（`zabbits.cpr-key-exp`）

面向 [codex-proxy-rs](https://github.com/zyycn/codex-proxy-rs) 的极简独立插件：仅在后台管理页记录并展示各 Client Key 的过期时间，不拦截任何请求，也不改动宿主原生 Key 状态。

## 设计原则（最小暴露）

- **仅声明单一能力**：仅声明 `management (v2)`（内部管理路由与单页，无公开资源、无回调、无中间件、无 CLI）。
- **零副作用**：仅在插件私有状态命名空间 `key_expirations` 中按 Key ID 记录 `{ expiresAtMs }`（带 CAS 乐观锁），不修改宿主原生 Key 的启停开关、预算或权限。
- **不读取 Key 明文**：仅通过宿主 `host.keys.list` 与 `host.data.keys.get` 读取非秘密元数据（`id`、`name`、`enabled`；注：当前宿主插件 SDK 尚未向插件透出系统 Key 的 `label` 字段）。
- **零配置项**：安装启用后即可使用。

## 兼容范围

| 项目 | 版本要求 |
| --- | --- |
| `codex-proxy-rs` | `>=3.37.0, <4.0.0` |
| 清单格式 | `manifestVersion: 2` |
| RPC 协议 | `v7` |
| 扩展能力 | `management v2` |
| 支持平台 | `x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`、`aarch64-apple-darwin` |

## 安装与使用

1. 从 Release 或本地 `dist/` 获取目标平台对应的 `.tar.gz` 安装包与 `.sha256` 校验文件。
2. 在网关后台「插件管理」上传安装包或配置 GitHub 来源，核对摘要并确认信任后安装启用。
3. 打开 **Key 过期记录** 页面，即可为每个 Client Key 设置、修改或清除过期时间。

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
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets --all-features --locked -- -D warnings
cargo test --manifest-path backend/Cargo.toml --locked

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

推送与 `plugin.json` 版本一致的标签（如 `v0.2.0`）或手动触发 `.github/workflows/release.yml`，即可自动构建 Linux (`x86_64` / `aarch64`) 与 macOS (`aarch64`) 三个平台的安装包并创建 GitHub Release。
