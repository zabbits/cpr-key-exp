# cpr-key-exp

> [!NOTE]
> **项目已归档**：[codex-proxy-rs](https://github.com/zyycn/codex-proxy-rs) 从 `v3.58.0` 起已原生内置 Client Key 有效期管理（支持起止时间配置、状态展示及请求准入拦截），不再需要通过本插件实现同类功能。本仓库停止后续维护，仅作为 `3.37.0 ~ 3.57.x` 旧版本兼容或 `management v2` 插件开发参考保留。

一个给 [codex-proxy-rs](https://github.com/zyycn/codex-proxy-rs) 用的小插件，用来在管理后台里记录和查看每个 Client Key 的过期时间。

插件只做记录和展示：不会拦截请求，也不会修改网关里 Key 原本的启用或停用状态，更不会读取 Key 的明文内容。安装启用后，后台会多出一个 `cpr-key-exp` 管理页面，以卡片形式脱敏展示各个 Key，可以直接设置、调整或清除到期时间。

## 版本要求

- `codex-proxy-rs`：`>=3.37.0, <4.0.0`（支持 `manifestVersion 2`、RPC `v7` 和 `management v2`）
- 预编译安装包支持以下平台：
  - `x86_64-unknown-linux-gnu`
  - `aarch64-unknown-linux-gnu`

## 安装

从 Releases 下载对应平台的 `.tar.gz` 安装包（附带 `.sha256` 和 `checksums.txt` 校验文件），在网关后台的「插件管理」页面上传或配置 GitHub 来源安装即可。插件没有额外配置项，启用后就能直接使用。

## 开发与测试

### 环境准备

- Rust `1.99.1`（见 `rust-toolchain.toml`）
- Node.js `>=24` 和 `pnpm`
- 打包工具 `cpr-plugin`（需要构建安装包时安装）：

```bash
cargo +1.99.1 install --locked \
  --git https://github.com/zyycn/codex-proxy-rs.git \
  --rev 82cb91e1af1460fb53c90f9c2dc47ebfaf2f74ce \
  codex-proxy-plugin-cli
```

### 运行检查与测试

后端检查和集成测试：

```bash
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets --all-features --locked -- -D warnings
cargo test --manifest-path backend/Cargo.toml --locked
```

前端检查和构建：

```bash
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend build
```

### 打包

```bash
# 按当前本机平台打包
bash scripts/package

# 或者指定目标平台
bash scripts/package x86_64-unknown-linux-gnu
bash scripts/package aarch64-unknown-linux-gnu
bash scripts/package aarch64-apple-darwin
```

打包完成后，安装包和对应的 `.sha256` 校验文件会输出在 `dist/` 目录下。推送与 `plugin.json` 版本一致的 tag（例如 `v0.1.0`）会自动触发 GitHub Actions 构建 Linux（`x86_64` / `aarch64`）安装包并发布 Release。
