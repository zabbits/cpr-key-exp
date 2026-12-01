use serde_json::Value;

/// 默认过期拦截 HTTP 状态码
pub const DEFAULT_REJECT_STATUS_CODE: u16 = 403;

/// 插件运行配置（由宿主在握手阶段传入）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginConfig {
    pub reject_status_code: u16,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            reject_status_code: DEFAULT_REJECT_STATUS_CODE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl PluginConfig {
    /// 按 `configurationSchema` 校验并解析握手配置
    ///
    /// # Errors
    ///
    /// 配置不是 JSON 对象、含未声明字段或状态码超出 `{401, 403}` 时返回错误
    pub fn from_value(value: &Value) -> Result<Self, ConfigError> {
        let Some(object) = value.as_object() else {
            return Err(ConfigError("插件配置必须是 JSON 对象".to_owned()));
        };
        for key in object.keys() {
            if key != "rejectStatusCode" {
                return Err(ConfigError(format!("不支持的配置项：{key}")));
            }
        }
        let reject_status_code = match object.get("rejectStatusCode") {
            None => DEFAULT_REJECT_STATUS_CODE,
            Some(raw) => {
                let Some(code) = raw.as_u64() else {
                    return Err(ConfigError("rejectStatusCode 必须是整数".to_owned()));
                };
                match code {
                    401 => 401,
                    403 => 403,
                    _ => {
                        return Err(ConfigError("rejectStatusCode 仅支持 401 或 403".to_owned()));
                    }
                }
            }
        };
        Ok(Self { reject_status_code })
    }
}
