use std::collections::BTreeMap;

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::{
        host::LogLevel,
        middleware::{
            MiddlewareBodyFrame, MiddlewareBodyFraming, MiddlewareHeader, MiddlewareMount,
            MiddlewareTransport,
        },
    },
    client::{MiddlewareBody, MiddlewareResponse, RequestCall},
};
use serde_json::json;

use crate::{
    config::PluginConfig,
    expiration::{format_rfc3339_utc, is_expired, now_ms},
    host_calls::{get_expiration, log_best_effort},
};

/// 请求阶段中间件：仅检查 Client Key 过期期限，未过期时 1:1 透传并保留宿主原始正文
pub(crate) async fn handle(
    config: PluginConfig,
    call: RequestCall,
) -> Result<MiddlewareResponse, PluginFault> {
    if call.request.head.mount != MiddlewareMount::Request {
        return call.next.run(call.request).await;
    }

    let client_key_id = call.request.head.client_key_id.clone();
    if let Some((record, _version)) = get_expiration(&call.host, &client_key_id).await? {
        let current_ms = now_ms();
        if is_expired(record.expires_at_ms, current_ms) {
            let expires_at_iso = format_rfc3339_utc(record.expires_at_ms);
            let mut fields = BTreeMap::new();
            fields.insert("client_key_id".to_owned(), json!(client_key_id));
            fields.insert("expires_at_ms".to_owned(), json!(record.expires_at_ms));
            fields.insert("endpoint".to_owned(), json!(call.request.head.endpoint));
            fields.insert(
                "transport".to_owned(),
                json!(transport_name(call.request.head.transport)),
            );
            log_best_effort(&call.host, LogLevel::Info, "key_expiration.blocked", fields).await;

            let message = format!("API key expired at {expires_at_iso}.");
            return reject_expired(
                config,
                call.request.head.protocol,
                call.request.head.transport,
                &message,
            );
        }
    }

    call.next.run(call.request).await
}

fn reject_expired(
    config: PluginConfig,
    protocol: String,
    transport: MiddlewareTransport,
    message: &str,
) -> Result<MiddlewareResponse, PluginFault> {
    match transport {
        // HTTP JSON / SSE 在非 2xx 状态下按 SinglePayload 交付错误 JSON；
        // Anthropic 与 GenAI 入口会自动投影 /error/message 到各自协议错误结构。
        MiddlewareTransport::HttpJson | MiddlewareTransport::HttpSse => {
            let body = serde_json::to_vec(&json!({
                "error": {
                    "message": message,
                    "type": "authentication_error",
                    "code": "key_expired"
                }
            }))
            .map_err(|_| PluginFault::new(ErrorCode::Fault, "无法编码过期错误响应"))?;
            let headers = vec![MiddlewareHeader {
                name: "content-type".to_owned(),
                value: b"application/json".to_vec(),
            }];
            Ok(MiddlewareResponse::direct(
                protocol,
                config.reject_status_code,
                headers,
                MiddlewareBody::from_frames(
                    MiddlewareBodyFraming::JsonDocument,
                    vec![MiddlewareBodyFrame::new(body, true)],
                ),
            ))
        }
        // WebSocket 与内部调用使用 Rejected 故障，交由宿主按协议边界返回 403 拒绝事件。
        MiddlewareTransport::WebSocket | MiddlewareTransport::Internal => {
            Err(PluginFault::new(ErrorCode::Rejected, message))
        }
    }
}

const fn transport_name(transport: MiddlewareTransport) -> &'static str {
    match transport {
        MiddlewareTransport::HttpJson => "http_json",
        MiddlewareTransport::HttpSse => "http_sse",
        MiddlewareTransport::WebSocket => "websocket",
        MiddlewareTransport::Internal => "internal",
    }
}
