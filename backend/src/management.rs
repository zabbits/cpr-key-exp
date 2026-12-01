use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::management::{
        ManagementPage, ManagementRegistration, ManagementRequest, ManagementResource,
        ManagementResponse, ManagementRoute,
    },
    client::{TypedCall, TypedReply},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::state::{
    ExpirationRecord, delete_expiration, ensure_key_exists, get_expiration, list_keys, now_ms,
    put_expiration, validate_client_key_id, validate_cursor, validate_expires_at_ms,
};

const JSON_CONTENT_TYPE: &str = "application/json";
const MAX_BODY_BYTES: usize = 4 * 1024;
const DEFAULT_PAGE_LIMIT: u16 = 100;
const MAX_PAGE_LIMIT: u16 = 200;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyItem {
    id: String,
    name: String,
    enabled: bool,
    expires_at_ms: Option<i64>,
    version: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyListResponse {
    server_now_ms: i64,
    items: Vec<KeyItem>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetExpirationBody {
    client_key_id: String,
    expires_at_ms: i64,
    #[serde(default)]
    expected_version: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetExpirationResponse {
    client_key_id: String,
    expires_at_ms: i64,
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

#[derive(Serialize)]
struct ApiError {
    #[serde(skip)]
    status: u16,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    fn invalid(message: impl Into<String>) -> Self {
        Self::new(400, "invalid_request", message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(404, "not_found", message)
    }

    fn into_reply(self) -> Result<TypedReply<ManagementResponse>, PluginFault> {
        encode(self.status, &json!({ "error": self }))
    }
}

impl From<PluginFault> for ApiError {
    fn from(error: PluginFault) -> Self {
        match error.code {
            ErrorCode::Conflict => {
                Self::new(409, "conflict", "过期记录已在其他位置更新，请刷新后重试")
            }
            ErrorCode::Rejected => Self::not_found("目标 Client Key 不存在"),
            ErrorCode::InvalidInput => Self::invalid("请求参数不符合宿主约束"),
            ErrorCode::Capacity => Self::new(
                429,
                "quota_exceeded",
                "宿主状态配额已满或回调过载，请稍后重试",
            ),
            ErrorCode::Timeout | ErrorCode::Uncertain => Self::new(
                504,
                "uncertain",
                "宿主操作超时，写入结果待核实，请刷新确认当前状态",
            ),
            _ => Self::new(502, "host_callback", "宿主操作未完成"),
        }
    }
}

pub(crate) fn registration() -> ManagementRegistration {
    let route = |method: &str, path: &str, has_body: bool| ManagementRoute {
        method: method.to_owned(),
        path: path.to_owned(),
        request_content_types: if has_body {
            vec![JSON_CONTENT_TYPE.to_owned()]
        } else {
            Vec::new()
        },
        response_content_types: vec![JSON_CONTENT_TYPE.to_owned()],
    };
    ManagementRegistration {
        routes: vec![
            route("GET", "api/keys", false),
            route("POST", "api/expiration/set", true),
            route("POST", "api/expiration/clear", true),
        ],
        resources: ["web/index.html", "web/app.js", "web/app.css"]
            .into_iter()
            .map(|path| ManagementResource {
                path: path.to_owned(),
                public: false,
            })
            .collect(),
        pages: vec![ManagementPage {
            id: "cpr-key-exp".to_owned(),
            title: "Key 过期记录".to_owned(),
            description: Some("仅记录 Client Key 的到期时间，不拦截请求或修改 Key 状态".to_owned()),
            entry: "web/index.html".to_owned(),
            icon: None,
        }],
        callbacks: Vec::new(),
    }
}

pub(crate) async fn handle(
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, PluginFault> {
    dispatch(call).await.or_else(ApiError::into_reply)
}

async fn dispatch(
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, ApiError> {
    if call.payload.len() > MAX_BODY_BYTES {
        return Err(ApiError::invalid("请求正文超过允许大小"));
    }
    match (call.request.method.as_str(), call.request.path.as_str()) {
        ("GET", "api/keys") => list(call).await,
        ("POST", "api/expiration/set") => {
            ensure_empty_query(&call.request.query)?;
            set(call).await
        }
        ("POST", "api/expiration/clear") => {
            ensure_empty_query(&call.request.query)?;
            clear(call).await
        }
        _ => Err(ApiError::not_found("未找到插件管理接口")),
    }
}

async fn list(
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, ApiError> {
    if !call.payload.is_empty() {
        return Err(ApiError::invalid("GET 接口不接受请求正文"));
    }
    let (cursor, limit) = parse_list_query(&call.request.query)?;
    let page = list_keys(&call.host, cursor, limit).await?;
    let mut items = Vec::with_capacity(page.keys.len());
    for key in page.keys {
        let state = get_expiration(&call.host, &key.id).await?;
        let (expires_at_ms, version) = match state {
            Some((record, version)) => (Some(record.expires_at_ms), Some(version)),
            None => (None, None),
        };
        items.push(KeyItem {
            id: key.id,
            name: key.name,
            enabled: key.enabled,
            expires_at_ms,
            version,
        });
    }
    json_reply(&KeyListResponse {
        server_now_ms: now_ms(),
        items,
        next_cursor: page.next_cursor,
    })
}

async fn set(
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, ApiError> {
    let body: SetExpirationBody =
        serde_json::from_slice(&call.payload).map_err(|_| ApiError::invalid("请求 JSON 无效"))?;
    validate_client_key_id(&body.client_key_id).map_err(ApiError::invalid)?;
    let expires_at_ms = validate_expires_at_ms(body.expires_at_ms).map_err(ApiError::invalid)?;
    if body.expected_version == Some(0) {
        return Err(ApiError::invalid("expectedVersion 必须大于 0 或省略"));
    }

    ensure_key_exists(&call.host, &body.client_key_id).await?;
    let version = put_expiration(
        &call.host,
        &body.client_key_id,
        ExpirationRecord { expires_at_ms },
        body.expected_version,
    )
    .await?;

    json_reply(&SetExpirationResponse {
        client_key_id: body.client_key_id,
        expires_at_ms,
        version,
        server_now_ms: now_ms(),
    })
}

async fn clear(
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, ApiError> {
    let body: ClearExpirationBody =
        serde_json::from_slice(&call.payload).map_err(|_| ApiError::invalid("请求 JSON 无效"))?;
    validate_client_key_id(&body.client_key_id).map_err(ApiError::invalid)?;
    if body.expected_version == 0 {
        return Err(ApiError::invalid("expectedVersion 必须大于 0"));
    }

    let deleted = delete_expiration(&call.host, &body.client_key_id, body.expected_version).await?;
    json_reply(&ClearExpirationResponse {
        client_key_id: body.client_key_id,
        deleted,
        server_now_ms: now_ms(),
    })
}

fn ensure_empty_query(query: &str) -> Result<(), ApiError> {
    if query.is_empty() {
        Ok(())
    } else {
        Err(ApiError::invalid("此接口不支持查询参数"))
    }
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
                validate_cursor(value).map_err(ApiError::invalid)?;
                cursor = Some(value.to_owned());
            }
            "limit" => {
                if limit.is_some() {
                    return Err(ApiError::invalid("limit 参数重复"));
                }
                let parsed = value
                    .parse::<u16>()
                    .map_err(|_| ApiError::invalid("limit 必须是正整数"))?;
                if parsed == 0 || parsed > MAX_PAGE_LIMIT {
                    return Err(ApiError::invalid(format!(
                        "limit 必须在 1 到 {MAX_PAGE_LIMIT} 之间"
                    )));
                }
                limit = Some(parsed);
            }
            _ => return Err(ApiError::invalid(format!("不支持的查询参数：{key}"))),
        }
    }
    Ok((cursor, limit.unwrap_or(DEFAULT_PAGE_LIMIT)))
}

fn json_reply(body: &impl Serialize) -> Result<TypedReply<ManagementResponse>, ApiError> {
    encode(200, body).map_err(|_| ApiError::new(500, "encoding", "管理接口响应编码失败"))
}

fn encode(
    status: u16,
    body: &impl Serialize,
) -> Result<TypedReply<ManagementResponse>, PluginFault> {
    let payload = serde_json::to_vec(body)
        .map_err(|_| PluginFault::new(ErrorCode::Fault, "管理接口响应编码失败"))?;
    Ok(TypedReply::new(ManagementResponse {
        headers: Vec::new(),
        status,
        content_type: JSON_CONTENT_TYPE.to_owned(),
    })
    .with_payload(payload))
}
