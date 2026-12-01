## Key 过期期限插件

为 `codex-proxy-rs` 的 Client Key 提供独立过期期限控制：

- **请求中间件即时拦截**：仅挂载 `request` 阶段并声明 `omitBodyAt: ["request"]`，不读取请求正文，到达到期时间后立即拦截调用，不修改宿主原生 Key 的启停状态；延期或清除期限后即刻恢复。
- **管理页面**：在网关后台按状态筛选、搜索并设置/修改/清除各 Client Key 的过期时间与备注，支持快捷时长预设与乐观锁并发保护。
- **CLI 命令**：提供 `list`、`get`、`set`、`clear` 命令，支持 RFC 3339 绝对时间、Unix 毫秒及 `--ttl` 相对时长。

### 兼容范围

- 宿主版本：`codex-proxy-rs >=3.56.0, <4.0.0`
- 清单版本：`v2` · 进程协议：`v7`
- 能力声明：`middleware v6`、`management v2`、`command_line v1`
