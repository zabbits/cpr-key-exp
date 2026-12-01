## cpr-key-exp

用于在 `codex-proxy-rs` 后台记录和展示 Client Key 过期时间的轻量管理页插件。

- 仅提供「Key 过期记录」后台页面，支持为每个 Client Key 设置、修改和清除过期时间。
- 只做记录展示，不拦截请求，不修改宿主 Key 原生状态，不读取 Key 明文。

### 兼容范围

- `codex-proxy-rs`：`>=3.37.0, <4.0.0`
- `manifestVersion: 2` / RPC `v7` / `management v2`
