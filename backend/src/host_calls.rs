use std::collections::BTreeMap;

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::{
        data::{ClientKeyFacts, ClientKeyFactsQuery},
        host::{
            KeyListRequest, KeyListResult, LogLevel, LogRequest, LogResult, STATE_DELETE,
            STATE_GET, STATE_PUT, StateDeleteRequest, StateDeleteResult, StateGetRequest,
            StateGetResult, StatePutRequest, StatePutResult,
        },
    },
    client::{HostClient, SessionError},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{expiration::ExpirationRecord, manifest::STATE_NAMESPACE};

/// 读取分页后的非秘密 Key 列表
pub(crate) async fn list_keys(
    host: &HostClient,
    cursor: Option<String>,
    limit: u16,
) -> Result<KeyListResult, PluginFault> {
    host.list_keys(KeyListRequest { cursor, limit }).await
}

/// 通过宿主事实接口核对目标 Key 是否存在（不读取明文）
pub(crate) async fn get_key_facts(
    host: &HostClient,
    client_key_id: &str,
) -> Result<ClientKeyFacts, PluginFault> {
    host.key_facts(ClientKeyFactsQuery {
        client_key_id: client_key_id.to_owned(),
    })
    .await
}

/// 读取指定 Key 的过期记录及其 CAS 版本
pub(crate) async fn get_expiration(
    host: &HostClient,
    client_key_id: &str,
) -> Result<Option<(ExpirationRecord, u64)>, PluginFault> {
    let result: StateGetResult = metadata(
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

/// 使用乐观锁创建或更新指定 Key 的过期记录
pub(crate) async fn put_expiration(
    host: &HostClient,
    client_key_id: &str,
    record: &ExpirationRecord,
    expected_version: Option<u64>,
) -> Result<u64, PluginFault> {
    let value = serde_json::to_value(record)
        .map_err(|_| PluginFault::new(ErrorCode::Fault, "序列化过期记录失败"))?;
    let result: StatePutResult = metadata(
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

/// 使用乐观锁删除指定 Key 的过期记录
pub(crate) async fn delete_expiration(
    host: &HostClient,
    client_key_id: &str,
    expected_version: u64,
) -> Result<bool, PluginFault> {
    let result: StateDeleteResult = metadata(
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

/// 向宿主写入脱敏结构化日志（尽力而为，不因日志限速中断业务）
pub(crate) async fn log_best_effort(
    host: &HostClient,
    level: LogLevel,
    event: &str,
    fields: BTreeMap<String, Value>,
) {
    let _: Result<LogResult, PluginFault> = metadata(
        host,
        gateway_plugin_sdk::call::host::LOG,
        &LogRequest {
            event: event.to_owned(),
            level,
            fields,
        },
    )
    .await;
}

async fn metadata<I, O>(host: &HostClient, method: &str, input: &I) -> Result<O, PluginFault>
where
    I: Serialize,
    O: DeserializeOwned,
{
    let reply = host
        .call(
            method,
            serde_json::to_value(input).map_err(|_| invalid_callback())?,
            Vec::new(),
        )
        .await
        .map_err(SessionError::into_plugin_fault)?;
    if !reply.payload.is_empty() {
        return Err(invalid_callback());
    }
    serde_json::from_value(reply.result).map_err(|_| invalid_callback())
}

fn invalid_callback() -> PluginFault {
    PluginFault::new(ErrorCode::Fault, "宿主回调返回了无效响应")
}
