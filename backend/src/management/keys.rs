use std::collections::BTreeMap;

use gateway_plugin_sdk::{
    call::{host::LogLevel, management::ManagementRequest},
    client::TypedCall,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    config::PluginConfig,
    expiration::{
        ExpirationRecord, ExpirationStatus, evaluate_status, format_rfc3339_utc, normalize_note,
        now_ms, validate_client_key_id, validate_expires_at_ms,
    },
    host_calls::{
        delete_expiration, get_expiration, get_key_facts, list_keys, log_best_effort,
        put_expiration,
    },
};

use super::response::{ApiError, ApiResult, json_reply};

const DEFAULT_PAGE_LIMIT: u16 = 100;
const MAXIMUM_PAGE_LIMIT: u16 = 200;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyExpirationItem {
    id: String,
    name: String,
    enabled: bool,
    status: ExpirationStatus,
    expires_at_ms: Option<i64>,
    expires_at_iso: Option<String>,
    note: Option<String>,
    updated_at_ms: Option<i64>,
    version: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyListResponse {
    server_now_ms: i64,
    reject_status_code: u16,
    items: Vec<KeyExpirationItem>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetExpirationBody {
    client_key_id: String,
    expires_at_ms: i64,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetExpirationResponse {
    client_key_id: String,
    status: ExpirationStatus,
    expires_at_ms: i64,
    expires_at_iso: String,
    note: Option<String>,
    updated_at_ms: i64,
    version: u64,
    server_now_ms: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClearExpirationBody {
    client_key_id: String,
    expected_version: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClearExpirationResponse {
    client_key_id: String,
    deleted: bool,
    server_now_ms: i64,
}

pub(super) async fn list(config: PluginConfig, call: TypedCall<ManagementRequest>) -> ApiResult {
    if !call.payload.is_empty() {
        return Err(ApiError::invalid("GET 接口不接受请求正文"));
    }
    let (cursor, limit) = parse_list_query(&call.request.query)?;
    let page = list_keys(&call.host, cursor, limit).await?;
    let current_ms = now_ms();
    let mut items = Vec::with_capacity(page.keys.len());
    for key in page.keys {
        let state = get_expiration(&call.host, &key.id).await?;
        let (expires_at_ms, expires_at_iso, note, updated_at_ms, version) = match state {
            Some((record, version)) => (
                Some(record.expires_at_ms),
                Some(format_rfc3339_utc(record.expires_at_ms)),
                record.note,
                Some(record.updated_at_ms),
                Some(version),
            ),
            None => (None, None, None, None, None),
        };
        items.push(KeyExpirationItem {
            id: key.id,
            name: key.name,
            enabled: key.enabled,
            status: evaluate_status(expires_at_ms, current_ms),
            expires_at_ms,
            expires_at_iso,
            note,
            updated_at_ms,
            version,
        });
    }
    json_reply(&KeyListResponse {
        server_now_ms: current_ms,
        reject_status_code: config.reject_status_code,
        items,
        next_cursor: page.next_cursor,
    })
}

pub(super) async fn set(call: TypedCall<ManagementRequest>) -> ApiResult {
    let body: SetExpirationBody =
        serde_json::from_slice(&call.payload).map_err(|_| ApiError::invalid("请求 JSON 无效"))?;
    validate_client_key_id(&body.client_key_id).map_err(ApiError::invalid)?;
    let expires_at_ms = validate_expires_at_ms(body.expires_at_ms).map_err(ApiError::invalid)?;
    let note = normalize_note(body.note).map_err(ApiError::invalid)?;
    if body.expected_version == Some(0) {
        return Err(ApiError::invalid("expectedVersion 必须大于 0 或省略"));
    }

    // 确认目标 Key 存在，避免为不存在的 ID 写入孤立状态。
    let _ = get_key_facts(&call.host, &body.client_key_id).await?;

    let current_ms = now_ms();
    let record = ExpirationRecord {
        expires_at_ms,
        note,
        updated_at_ms: current_ms,
    };
    let version = put_expiration(
        &call.host,
        &body.client_key_id,
        &record,
        body.expected_version,
    )
    .await?;

    let mut fields = BTreeMap::new();
    fields.insert("client_key_id".to_owned(), json!(body.client_key_id));
    fields.insert("expires_at_ms".to_owned(), json!(record.expires_at_ms));
    fields.insert("version".to_owned(), json!(version));
    log_best_effort(&call.host, LogLevel::Info, "key_expiration.updated", fields).await;

    let expires_at_iso = format_rfc3339_utc(record.expires_at_ms);
    json_reply(&SetExpirationResponse {
        client_key_id: body.client_key_id,
        status: evaluate_status(Some(record.expires_at_ms), current_ms),
        expires_at_ms: record.expires_at_ms,
        expires_at_iso,
        note: record.note,
        updated_at_ms: record.updated_at_ms,
        version,
        server_now_ms: current_ms,
    })
}

pub(super) async fn clear(call: TypedCall<ManagementRequest>) -> ApiResult {
    let body: ClearExpirationBody =
        serde_json::from_slice(&call.payload).map_err(|_| ApiError::invalid("请求 JSON 无效"))?;
    validate_client_key_id(&body.client_key_id).map_err(ApiError::invalid)?;
    if body.expected_version == 0 {
        return Err(ApiError::invalid("expectedVersion 必须大于 0"));
    }

    let deleted = delete_expiration(&call.host, &body.client_key_id, body.expected_version).await?;
    let current_ms = now_ms();

    let mut fields = BTreeMap::new();
    fields.insert("client_key_id".to_owned(), json!(body.client_key_id));
    fields.insert("deleted".to_owned(), json!(deleted));
    log_best_effort(&call.host, LogLevel::Info, "key_expiration.cleared", fields).await;

    json_reply(&ClearExpirationResponse {
        client_key_id: body.client_key_id,
        deleted,
        server_now_ms: current_ms,
    })
}

fn parse_list_query(query: &str) -> Result<(Option<String>, u16), ApiError> {
    if query.is_empty() {
        return Ok((None, DEFAULT_PAGE_LIMIT));
    }
    let mut cursor: Option<String> = None;
    let mut limit: Option<u16> = None;
    for pair in query.split('&') {
        if pair.is_empty() {
            return Err(ApiError::invalid("查询参数格式无效"));
        }
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| ApiError::invalid("查询参数缺少值"))?;
        match key {
            "cursor" => {
                if cursor.is_some() {
                    return Err(ApiError::invalid("cursor 参数重复"));
                }
                if value.is_empty()
                    || value.len() > 2048
                    || !value
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
                {
                    return Err(ApiError::invalid("cursor 参数无效"));
                }
                cursor = Some(value.to_owned());
            }
            "limit" => {
                if limit.is_some() {
                    return Err(ApiError::invalid("limit 参数重复"));
                }
                let parsed = value
                    .parse::<u16>()
                    .map_err(|_| ApiError::invalid("limit 必须是正整数"))?;
                if parsed == 0 || parsed > MAXIMUM_PAGE_LIMIT {
                    return Err(ApiError::invalid(format!(
                        "limit 必须在 1 到 {MAXIMUM_PAGE_LIMIT} 之间"
                    )));
                }
                limit = Some(parsed);
            }
            _ => return Err(ApiError::invalid(format!("不支持的查询参数：{key}"))),
        }
    }
    Ok((cursor, limit.unwrap_or(DEFAULT_PAGE_LIMIT)))
}
