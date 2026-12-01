use std::collections::BTreeMap;

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::{
        host::LogLevel,
        management::{
            CommandDescriptor, CommandInvocation, CommandParameter, CommandParameterType,
            CommandRegistration, CommandResult, CommandValue,
        },
    },
    client::{TypedCall, TypedReply},
};
use serde_json::json;

use crate::{
    expiration::{
        ExpirationRecord, ExpirationStatus, evaluate_status, format_rfc3339_utc, normalize_note,
        now_ms, parse_timestamp_input, validate_client_key_id, validate_expires_at_ms,
    },
    host_calls::{
        delete_expiration, get_expiration, get_key_facts, list_keys, log_best_effort,
        put_expiration,
    },
};

const DEFAULT_LIST_LIMIT: i32 = 100;
const MAX_LIST_LIMIT: i32 = 200;

/// 注册最小 CLI 命令集：`list`、`get`、`set`、`clear`
pub(crate) fn registration() -> CommandRegistration {
    CommandRegistration {
        commands: vec![
            CommandDescriptor {
                name: "list".to_owned(),
                description: "列出 Client Key 及其过期期限状态".to_owned(),
                parameters: vec![
                    CommandParameter {
                        name: "cursor".to_owned(),
                        description: "分页游标".to_owned(),
                        value_type: CommandParameterType::String,
                        required: false,
                        sensitive: false,
                        default: None,
                    },
                    CommandParameter {
                        name: "limit".to_owned(),
                        description: "每页数量（1-200）".to_owned(),
                        value_type: CommandParameterType::Int,
                        required: false,
                        sensitive: false,
                        default: Some(CommandValue::Int(DEFAULT_LIST_LIMIT)),
                    },
                ],
            },
            CommandDescriptor {
                name: "get".to_owned(),
                description: "查询单个 Client Key 的过期期限".to_owned(),
                parameters: vec![key_id_parameter()],
            },
            CommandDescriptor {
                name: "set".to_owned(),
                description: "为 Client Key 设置或更新过期期限（--expires-at 与 --ttl 二选一）"
                    .to_owned(),
                parameters: vec![
                    key_id_parameter(),
                    CommandParameter {
                        name: "expires-at".to_owned(),
                        description: "绝对过期时间（RFC 3339 或 Unix 毫秒）".to_owned(),
                        value_type: CommandParameterType::String,
                        required: false,
                        sensitive: false,
                        default: None,
                    },
                    CommandParameter {
                        name: "ttl".to_owned(),
                        description: "相对当前时间的有效期（如 24h、30m）".to_owned(),
                        value_type: CommandParameterType::Duration,
                        required: false,
                        sensitive: false,
                        default: None,
                    },
                    CommandParameter {
                        name: "note".to_owned(),
                        description: "可选备注（最多 200 字符）".to_owned(),
                        value_type: CommandParameterType::String,
                        required: false,
                        sensitive: false,
                        default: None,
                    },
                ],
            },
            CommandDescriptor {
                name: "clear".to_owned(),
                description: "清除指定 Client Key 的过期期限".to_owned(),
                parameters: vec![key_id_parameter()],
            },
        ],
    }
}

pub(crate) async fn execute(
    call: TypedCall<CommandInvocation>,
) -> Result<TypedReply<CommandResult>, PluginFault> {
    let result = match call.request.name.as_str() {
        "list" => run_list(&call).await?,
        "get" => run_get(&call).await?,
        "set" => run_set(&call).await?,
        "clear" => run_clear(&call).await?,
        other => failure(2, format!("未知命令：{other}")),
    };
    Ok(TypedReply::new(result))
}

async fn run_list(call: &TypedCall<CommandInvocation>) -> Result<CommandResult, PluginFault> {
    let cursor = match string_arg(&call.request.arguments, "cursor") {
        Ok(cursor) => cursor.filter(|value| !value.is_empty()),
        Err(message) => return Ok(failure(2, message)),
    };
    let limit = match int_arg(&call.request.arguments, "limit") {
        Ok(Some(value)) if (1..=MAX_LIST_LIMIT).contains(&value) => {
            u16::try_from(value).unwrap_or(100)
        }
        Ok(None) => 100,
        Ok(Some(_)) => {
            return Ok(failure(
                2,
                format!("limit 必须在 1 到 {MAX_LIST_LIMIT} 之间"),
            ));
        }
        Err(message) => return Ok(failure(2, message)),
    };

    let page = list_keys(&call.host, cursor, limit).await?;
    let current_ms = now_ms();
    let mut lines = Vec::with_capacity(page.keys.len() + 2);
    if page.keys.is_empty() {
        lines.push("暂无 Client Key。".to_owned());
    } else {
        for key in page.keys {
            let state = get_expiration(&call.host, &key.id).await?;
            let (status, deadline, note) = match state {
                Some((record, _)) => (
                    status_label(evaluate_status(Some(record.expires_at_ms), current_ms)),
                    format_rfc3339_utc(record.expires_at_ms),
                    record.note.unwrap_or_default(),
                ),
                None => (
                    status_label(ExpirationStatus::Unlimited),
                    "-".to_owned(),
                    String::new(),
                ),
            };
            let enabled = if key.enabled { "enabled" } else { "disabled" };
            if note.is_empty() {
                lines.push(format!(
                    "{}\t{}\t{}\t{}\t{}",
                    key.id, key.name, enabled, status, deadline
                ));
            } else {
                lines.push(format!(
                    "{}\t{}\t{}\t{}\t{}\t{}",
                    key.id, key.name, enabled, status, deadline, note
                ));
            }
        }
    }
    if let Some(next_cursor) = page.next_cursor {
        lines.push(format!("next_cursor={next_cursor}"));
    }
    Ok(success(format!("{}\n", lines.join("\n"))))
}

async fn run_get(call: &TypedCall<CommandInvocation>) -> Result<CommandResult, PluginFault> {
    let key_id = match required_key_id(&call.request.arguments) {
        Ok(key_id) => key_id,
        Err(message) => return Ok(failure(2, message)),
    };
    let facts = match get_key_facts(&call.host, &key_id).await {
        Ok(facts) => facts,
        Err(error) if error.code == ErrorCode::Rejected => {
            return Ok(failure(1, format!("未找到 Client Key：{key_id}")));
        }
        Err(error) => return Err(error),
    };
    let current_ms = now_ms();
    let state = get_expiration(&call.host, &key_id).await?;
    let output = match state {
        Some((record, version)) => {
            let status = status_label(evaluate_status(Some(record.expires_at_ms), current_ms));
            let expires_at = format_rfc3339_utc(record.expires_at_ms);
            let note = record.note.as_deref().unwrap_or("-");
            format!(
                "key_id: {}\nenabled: {}\nstatus: {}\nexpires_at: {}\nexpires_at_ms: {}\nnote: {}\nversion: {}\n",
                facts.client_key_id,
                facts.enabled,
                status,
                expires_at,
                record.expires_at_ms,
                note,
                version
            )
        }
        None => format!(
            "key_id: {}\nenabled: {}\nstatus: unlimited\nexpires_at: -\n",
            facts.client_key_id, facts.enabled
        ),
    };
    Ok(success(output))
}

async fn run_set(call: &TypedCall<CommandInvocation>) -> Result<CommandResult, PluginFault> {
    let key_id = match required_key_id(&call.request.arguments) {
        Ok(key_id) => key_id,
        Err(message) => return Ok(failure(2, message)),
    };
    let expires_at_arg = match string_arg(&call.request.arguments, "expires-at") {
        Ok(value) => value,
        Err(message) => return Ok(failure(2, message)),
    };
    let ttl_arg = match duration_arg(&call.request.arguments, "ttl") {
        Ok(value) => value,
        Err(message) => return Ok(failure(2, message)),
    };
    let note_arg = match string_arg(&call.request.arguments, "note") {
        Ok(value) => value,
        Err(message) => return Ok(failure(2, message)),
    };
    let note = match normalize_note(note_arg) {
        Ok(note) => note,
        Err(message) => return Ok(failure(2, message)),
    };

    let current_ms = now_ms();
    let expires_at_ms = match (expires_at_arg, ttl_arg) {
        (Some(raw), None) => match parse_timestamp_input(&raw) {
            Ok(ms) => ms,
            Err(message) => return Ok(failure(2, message)),
        },
        (None, Some(nanos)) => {
            if nanos <= 0 {
                return Ok(failure(2, "ttl 必须大于 0".to_owned()));
            }
            let millis = nanos / 1_000_000;
            if millis <= 0 {
                return Ok(failure(2, "ttl 至少为 1ms".to_owned()));
            }
            let Some(deadline) = current_ms.checked_add(millis) else {
                return Ok(failure(2, "ttl 计算出的过期时间溢出".to_owned()));
            };
            match validate_expires_at_ms(deadline) {
                Ok(ms) => ms,
                Err(message) => return Ok(failure(2, message)),
            }
        }
        (Some(_), Some(_)) => {
            return Ok(failure(2, "不能同时指定 --expires-at 和 --ttl".to_owned()));
        }
        (None, None) => {
            return Ok(failure(
                2,
                "必须提供 --expires-at 或 --ttl 其中之一".to_owned(),
            ));
        }
    };

    match get_key_facts(&call.host, &key_id).await {
        Ok(_) => {}
        Err(error) if error.code == ErrorCode::Rejected => {
            return Ok(failure(1, format!("未找到 Client Key：{key_id}")));
        }
        Err(error) => return Err(error),
    }

    let existing = get_expiration(&call.host, &key_id).await?;
    let expected_version = existing.as_ref().map(|(_, version)| *version);
    let record = ExpirationRecord {
        expires_at_ms,
        note,
        updated_at_ms: current_ms,
    };
    let version = match put_expiration(&call.host, &key_id, &record, expected_version).await {
        Ok(version) => version,
        Err(error) if error.code == ErrorCode::Conflict => {
            return Ok(failure(1, "过期配置存在并发修改冲突，请重试".to_owned()));
        }
        Err(error) => return Err(error),
    };

    let mut fields = BTreeMap::new();
    fields.insert("client_key_id".to_owned(), json!(key_id));
    fields.insert("expires_at_ms".to_owned(), json!(record.expires_at_ms));
    fields.insert("version".to_owned(), json!(version));
    log_best_effort(&call.host, LogLevel::Info, "key_expiration.updated", fields).await;

    Ok(success(format!(
        "已设置 {key_id} 过期时间：{}（version={version}）\n",
        format_rfc3339_utc(record.expires_at_ms)
    )))
}

async fn run_clear(call: &TypedCall<CommandInvocation>) -> Result<CommandResult, PluginFault> {
    let key_id = match required_key_id(&call.request.arguments) {
        Ok(key_id) => key_id,
        Err(message) => return Ok(failure(2, message)),
    };
    let Some((_, version)) = get_expiration(&call.host, &key_id).await? else {
        return Ok(success(format!(
            "{key_id} 当前未设置过期时间，无需清除。\n"
        )));
    };
    match delete_expiration(&call.host, &key_id, version).await {
        Ok(true) => {
            let mut fields = BTreeMap::new();
            fields.insert("client_key_id".to_owned(), json!(key_id));
            fields.insert("deleted".to_owned(), json!(true));
            log_best_effort(&call.host, LogLevel::Info, "key_expiration.cleared", fields).await;
            Ok(success(format!("已清除 {key_id} 的过期时间。\n")))
        }
        Ok(false) => Ok(success(format!("{key_id} 的过期时间已不存在。\n"))),
        Err(error) if error.code == ErrorCode::Conflict => {
            Ok(failure(1, "过期配置存在并发修改冲突，请重试".to_owned()))
        }
        Err(error) => Err(error),
    }
}

fn key_id_parameter() -> CommandParameter {
    CommandParameter {
        name: "key-id".to_owned(),
        description: "目标 Client Key ID".to_owned(),
        value_type: CommandParameterType::String,
        required: true,
        sensitive: false,
        default: None,
    }
}

fn required_key_id(arguments: &BTreeMap<String, CommandValue>) -> Result<String, String> {
    let key_id =
        string_arg(arguments, "key-id")?.ok_or_else(|| "缺少必填参数 --key-id".to_owned())?;
    validate_client_key_id(&key_id)?;
    Ok(key_id)
}

fn string_arg(
    arguments: &BTreeMap<String, CommandValue>,
    name: &str,
) -> Result<Option<String>, String> {
    match arguments.get(name) {
        None => Ok(None),
        Some(CommandValue::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!("参数 --{name} 类型无效，应为字符串")),
    }
}

fn int_arg(arguments: &BTreeMap<String, CommandValue>, name: &str) -> Result<Option<i32>, String> {
    match arguments.get(name) {
        None => Ok(None),
        Some(CommandValue::Int(value)) => Ok(Some(*value)),
        Some(_) => Err(format!("参数 --{name} 类型无效，应为整数")),
    }
}

fn duration_arg(
    arguments: &BTreeMap<String, CommandValue>,
    name: &str,
) -> Result<Option<i64>, String> {
    match arguments.get(name) {
        None => Ok(None),
        Some(CommandValue::Duration(value)) => Ok(Some(*value)),
        Some(_) => Err(format!("参数 --{name} 类型无效，应为时长")),
    }
}

const fn status_label(status: ExpirationStatus) -> &'static str {
    match status {
        ExpirationStatus::Unlimited => "unlimited",
        ExpirationStatus::Active => "active",
        ExpirationStatus::Expired => "expired",
    }
}

fn success(stdout: String) -> CommandResult {
    CommandResult {
        stdout,
        stderr: String::new(),
        exit_code: 0,
        accounts: Vec::new(),
    }
}

fn failure(exit_code: u8, message: String) -> CommandResult {
    CommandResult {
        stdout: String::new(),
        stderr: format!("{message}\n"),
        exit_code,
        accounts: Vec::new(),
    }
}
