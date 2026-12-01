use std::{collections::HashMap, sync::Mutex};

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::{
        data::ClientKeyFactsQuery,
        host::{
            KeyListRequest, KeyListResult, STATE_DELETE, STATE_GET, STATE_PUT, StateDeleteRequest,
            StateDeleteResult, StateGetRequest, StateGetResult, StatePutRequest, StatePutResult,
        },
    },
    client::{HostClient, SessionError},
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::STATE_NAMESPACE;

const MAX_KEY_REFS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExpirationRecord {
    pub expires_at_ms: i64,
}

/// 在进程内维护「不透明句柄 <-> 真实 Key ID」映射，避免将完整 Key ID 返回给前端
#[derive(Default)]
pub(crate) struct KeyRefRegistry {
    inner: Mutex<KeyRefInner>,
}

#[derive(Default)]
struct KeyRefInner {
    generation: u64,
    next_seq: u64,
    id_to_ref: HashMap<String, String>,
    ref_to_id: HashMap<String, String>,
}

impl KeyRefRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register(&self, real_id: &str) -> String {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = inner.id_to_ref.get(real_id) {
            return existing.clone();
        }
        if inner.id_to_ref.len() >= MAX_KEY_REFS {
            inner.id_to_ref.clear();
            inner.ref_to_id.clear();
            inner.generation = inner.generation.saturating_add(1);
            inner.next_seq = 0;
        }
        inner.next_seq = inner.next_seq.saturating_add(1);
        let key_ref = format!("kr_{}_{}", inner.generation, inner.next_seq);
        inner.id_to_ref.insert(real_id.to_owned(), key_ref.clone());
        inner.ref_to_id.insert(key_ref.clone(), real_id.to_owned());
        key_ref
    }

    pub(crate) fn resolve(&self, key_ref: &str) -> Option<String> {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.ref_to_id.get(key_ref).cloned()
    }
}

/// 脱敏展示 Key ID，确保后端永不返回完整标识符
#[must_use]
pub(crate) fn mask_key_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    match chars.len() {
        0..=4 => "••••".to_owned(),
        5..=8 => format!("{}••••{}", chars[0], chars[chars.len() - 1]),
        9..=15 => {
            let prefix: String = chars[..3].iter().collect();
            let suffix: String = chars[chars.len() - 3..].iter().collect();
            format!("{prefix}••••{suffix}")
        }
        _ => {
            let prefix: String = chars[..6].iter().collect();
            let suffix: String = chars[chars.len() - 4..].iter().collect();
            format!("{prefix}••••{suffix}")
        }
    }
}

#[must_use]
pub(crate) fn now_ms() -> i64 {
    Timestamp::now().as_millisecond()
}

pub(crate) fn validate_expires_at_ms(expires_at_ms: i64) -> Result<i64, String> {
    if expires_at_ms < 1 {
        return Err("过期时间必须大于 Unix 纪元起点".to_owned());
    }
    if Timestamp::from_millisecond(expires_at_ms).is_err() {
        return Err("过期时间戳超出可表示范围".to_owned());
    }
    Ok(expires_at_ms)
}

pub(crate) fn validate_key_ref(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err("keyRef 参数无效".to_owned());
    }
    Ok(())
}

pub(crate) fn validate_cursor(cursor: &str) -> Result<(), String> {
    if cursor.is_empty()
        || cursor.len() > 2048
        || !cursor
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("cursor 参数无效".to_owned());
    }
    Ok(())
}

pub(crate) async fn list_keys(
    host: &HostClient,
    cursor: Option<String>,
    limit: u16,
) -> Result<KeyListResult, PluginFault> {
    host.list_keys(KeyListRequest { cursor, limit }).await
}

pub(crate) async fn ensure_key_exists(
    host: &HostClient,
    client_key_id: &str,
) -> Result<(), PluginFault> {
    let _ = host
        .key_facts(ClientKeyFactsQuery {
            client_key_id: client_key_id.to_owned(),
        })
        .await?;
    Ok(())
}

pub(crate) async fn get_expiration(
    host: &HostClient,
    client_key_id: &str,
) -> Result<Option<(ExpirationRecord, u64)>, PluginFault> {
    let result: StateGetResult = state_call(
        host,
        STATE_GET,
        &StateGetRequest {
            namespace: STATE_NAMESPACE.to_owned(),
            key: client_key_id.to_owned(),
        },
    )
    .await?;
    let Some(record) = result.record else {
        return Ok(None);
    };
    let parsed: ExpirationRecord = serde_json::from_value(record.value)
        .map_err(|_| PluginFault::new(ErrorCode::Fault, "存储的过期记录格式无效"))?;
    Ok(Some((parsed, record.version)))
}

pub(crate) async fn put_expiration(
    host: &HostClient,
    client_key_id: &str,
    record: ExpirationRecord,
    expected_version: Option<u64>,
) -> Result<u64, PluginFault> {
    let value = serde_json::to_value(record)
        .map_err(|_| PluginFault::new(ErrorCode::Fault, "序列化过期记录失败"))?;
    let result: StatePutResult = state_call(
        host,
        STATE_PUT,
        &StatePutRequest {
            namespace: STATE_NAMESPACE.to_owned(),
            key: client_key_id.to_owned(),
            value,
            expected_version,
        },
    )
    .await?;
    Ok(result.version)
}

pub(crate) async fn delete_expiration(
    host: &HostClient,
    client_key_id: &str,
    expected_version: u64,
) -> Result<bool, PluginFault> {
    let result: StateDeleteResult = state_call(
        host,
        STATE_DELETE,
        &StateDeleteRequest {
            namespace: STATE_NAMESPACE.to_owned(),
            key: client_key_id.to_owned(),
            expected_version,
        },
    )
    .await?;
    Ok(result.deleted)
}

async fn state_call<I, O>(host: &HostClient, method: &str, input: &I) -> Result<O, PluginFault>
where
    I: Serialize,
    O: DeserializeOwned,
{
    let invalid = || PluginFault::new(ErrorCode::Fault, "宿主回调返回了无效响应");
    let reply = host
        .call(
            method,
            serde_json::to_value(input).map_err(|_| invalid())?,
            Vec::new(),
        )
        .await
        .map_err(SessionError::into_plugin_fault)?;
    if !reply.payload.is_empty() {
        return Err(invalid());
    }
    serde_json::from_value(reply.result).map_err(|_| invalid())
}
