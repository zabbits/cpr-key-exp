## Key 过期记录插件

为 `codex-proxy-rs` 的 Client Key 提供极简的过期时间记录页面（不拦截请求、不修改宿主 Key 状态）：

- **纯记录管理页**：展示各 Client Key 的系统名称、ID、启用状态与过期时间，支持设置、修改与清除（带 CAS 乐观锁）。
- **最小暴露**：仅声明 `management v2` 能力，无请求中间件、无 CLI、无公开资源，不读取 Key 明文。

### 兼容范围

- 宿主版本：`codex-proxy-rs >=3.37.0, <4.0.0`
- 清单版本：`v2` · 进程协议：`v7`
- 能力声明：`management v2`
