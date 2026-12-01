use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// 备注最大字符数，与 `plugin.json` 中状态 schema 保持一致
pub const MAX_NOTE_CHARS: usize = 200;

/// Client Key ID 最大字符数，与宿主 `ClientApiKeyId` 约束保持一致
pub const MAX_CLIENT_KEY_ID_CHARS: usize = 128;

/// 存储在 `host.state.*` 中的单条 Key 过期记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpirationRecord {
    pub expires_at_ms: i64,
    #[serde(default)]
    pub note: Option<String>,
    pub updated_at_ms: i64,
}

/// Key 过期规则的当前评估状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpirationStatus {
    Unlimited,
    Active,
    Expired,
}

/// 当前 UTC Unix 毫秒时间戳
#[must_use]
pub fn now_ms() -> i64 {
    Timestamp::now().as_millisecond()
}

/// 评估 Key 在指定时刻是否已过期（采用左闭右开 `[_, expires_at)`，到达即过期）
#[must_use]
pub const fn is_expired(expires_at_ms: i64, current_ms: i64) -> bool {
    current_ms >= expires_at_ms
}

/// 计算展示状态
#[must_use]
pub const fn evaluate_status(expires_at_ms: Option<i64>, current_ms: i64) -> ExpirationStatus {
    match expires_at_ms {
        None => ExpirationStatus::Unlimited,
        Some(deadline) if is_expired(deadline, current_ms) => ExpirationStatus::Expired,
        Some(_) => ExpirationStatus::Active,
    }
}

/// 校验时间戳毫秒值合法且可表示为 UTC 时间
///
/// # Errors
///
/// 时间戳小于 1 或超出可表示范围时返回错误
pub fn validate_expires_at_ms(expires_at_ms: i64) -> Result<i64, String> {
    if expires_at_ms < 1 {
        return Err("过期时间必须大于 Unix 纪元起点".to_owned());
    }
    if Timestamp::from_millisecond(expires_at_ms).is_err() {
        return Err("过期时间戳超出可表示范围".to_owned());
    }
    Ok(expires_at_ms)
}

/// 格式化 UTC RFC 3339 字符串
#[must_use]
pub fn format_rfc3339_utc(timestamp_ms: i64) -> String {
    Timestamp::from_millisecond(timestamp_ms).map_or_else(
        |_| timestamp_ms.to_string(),
        |timestamp| timestamp.to_string(),
    )
}

/// 解析 CLI 输入的时间戳：支持 RFC 3339（含时区）或正整数 Unix 毫秒
///
/// # Errors
///
/// 格式非法或时间超出范围时返回错误
pub fn parse_timestamp_input(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("过期时间不能为空".to_owned());
    }
    if trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        let millis = trimmed
            .parse::<i64>()
            .map_err(|_| "Unix 毫秒时间戳超出范围".to_owned())?;
        return validate_expires_at_ms(millis);
    }
    let parsed: Timestamp = trimmed
        .parse()
        .map_err(|_| "过期时间必须为 RFC 3339（如 2026-12-31T23:59:59Z）或 Unix 毫秒".to_owned())?;
    validate_expires_at_ms(parsed.as_millisecond())
}

/// 规范化并校验可选备注文本
///
/// # Errors
///
/// 包含控制字符或超过最大字符数时返回错误
pub fn normalize_note(note: Option<String>) -> Result<Option<String>, String> {
    let Some(raw) = note else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().any(char::is_control) {
        return Err("备注不能包含控制字符".to_owned());
    }
    if trimmed.chars().count() > MAX_NOTE_CHARS {
        return Err(format!("备注长度不能超过 {MAX_NOTE_CHARS} 个字符"));
    }
    Ok(Some(trimmed.to_owned()))
}

/// 校验 Client Key ID 格式
///
/// # Errors
///
/// ID 为空、含首尾空白、包含控制字符或超长时返回错误
pub fn validate_client_key_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.trim() != id {
        return Err("clientKeyId 不能为空或包含首尾空白".to_owned());
    }
    if id.chars().count() > MAX_CLIENT_KEY_ID_CHARS || id.len() > 256 {
        return Err(format!(
            "clientKeyId 长度不能超过 {MAX_CLIENT_KEY_ID_CHARS} 个字符"
        ));
    }
    if id.chars().any(char::is_control) {
        return Err("clientKeyId 不能包含控制字符".to_owned());
    }
    Ok(())
}
