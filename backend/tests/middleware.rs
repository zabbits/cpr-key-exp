use cpr_key_exp::STATE_NAMESPACE;
use gateway_plugin_sdk::{ErrorCode, Message, Stage};
use serde_json::{Value, json};

use crate::support::{Peer, result};

fn request_head(client_key_id: &str, protocol: &str, transport: &str) -> Value {
    json!({
        "body_omitted": true,
        "settings_sources": null,
        "settings": null,
        "request_id": "test-request",
        "client_key_id": client_key_id,
        "account_group_ids": [],
        "mount": "request",
        "operation": "generate",
        "protocol": protocol,
        "endpoint": "/v1/responses",
        "transport": transport,
        "headers": []
    })
}

#[tokio::test]
async fn middleware_passes_through_unlimited_and_active_keys() {
    let future_ms = jiff::Timestamp::now().as_millisecond() + 3_600_000;
    for record in [
        Value::Null,
        json!({
            "value": {
                "expiresAtMs": future_ms,
                "note": "未过期",
                "updatedAtMs": future_ms - 10_000
            },
            "version": 1,
            "schema_version": 1
        }),
    ] {
        let mut peer = Peer::start().await;
        let mut called_next = false;
        let frame = peer
            .call_with(
                "middleware.handle",
                Stage::Request,
                request_head("ck_active", "openai", "http_sse"),
                Vec::new(),
                |method, params, payload| match method {
                    "host.state.get" => {
                        assert_eq!(params["namespace"], STATE_NAMESPACE);
                        assert_eq!(params["key"], "ck_active");
                        assert!(payload.is_empty());
                        Ok((json!({ "record": record }), Vec::new()))
                    }
                    "host.middleware.next" => {
                        called_next = true;
                        assert_eq!(params["body"], "preserve");
                        assert!(payload.is_empty());
                        Ok((
                            json!({
                                "response": "resp_1",
                                "protocol": "openai",
                                "status": 200,
                                "headers": []
                            }),
                            Vec::new(),
                        ))
                    }
                    other => panic!("未预期的回调：{other}"),
                },
            )
            .await;
        assert!(called_next);
        assert_eq!(result(&frame)["response"], "resp_1");
        assert!(peer.read_middleware_body_frames().await.is_empty());
    }
}

#[tokio::test]
async fn middleware_blocks_expired_key_on_http_and_sse_with_configured_status() {
    let expired_ms = 1_700_000_000_000_i64;
    for (config, expected_status, protocol, transport) in [
        (json!({}), 403_u64, "openai", "http_json"),
        (
            json!({"rejectStatusCode": 401}),
            401_u64,
            "anthropic",
            "http_sse",
        ),
        (
            json!({"rejectStatusCode": 403}),
            403_u64,
            "genai",
            "http_json",
        ),
    ] {
        let mut peer = Peer::start_with_config(config).await;
        let mut logged = false;
        let frame = peer
            .call_with(
                "middleware.handle",
                Stage::Request,
                request_head("ck_expired", protocol, transport),
                Vec::new(),
                |method, params, _| match method {
                    "host.state.get" => Ok((
                        json!({
                            "record": {
                                "value": {
                                    "expiresAtMs": expired_ms,
                                    "note": null,
                                    "updatedAtMs": expired_ms - 1000
                                },
                                "version": 2,
                                "schema_version": 1
                            }
                        }),
                        Vec::new(),
                    )),
                    "host.log" => {
                        logged = true;
                        assert_eq!(params["event"], "key_expiration.blocked");
                        assert_eq!(params["fields"]["client_key_id"], "ck_expired");
                        Ok((json!({ "recorded": true }), Vec::new()))
                    }
                    "host.middleware.next" => panic!("已过期 Key 不应进入下游 next"),
                    other => panic!("未预期的回调：{other}"),
                },
            )
            .await;

        assert!(logged);
        let head = result(&frame);
        assert!(head.get("response").is_none());
        assert_eq!(head["protocol"], protocol);
        assert_eq!(head["status"], expected_status);
        assert_eq!(head["body"]["kind"], "stream");
        assert_eq!(head["body"]["framing"], "json_document");

        let frames = peer.read_middleware_body_frames().await;
        assert_eq!(frames.len(), 1);
        assert!(frames[0].terminal);
        let body: Value = serde_json::from_slice(&frames[0].payload).unwrap();
        assert_eq!(body["error"]["code"], "key_expired");
        assert_eq!(body["error"]["type"], "authentication_error");
        assert!(
            body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("2023-11-14T22:13:20Z")
        );
    }
}

#[tokio::test]
async fn middleware_rejects_expired_key_on_websocket_and_internal_transports() {
    let expired_ms = 1_700_000_000_000_i64;
    for transport in ["web_socket", "internal"] {
        let mut peer = Peer::start().await;
        let frame = peer
            .call_with(
                "middleware.handle",
                Stage::Request,
                request_head("ck_ws_expired", "openai", transport),
                Vec::new(),
                |method, _, _| match method {
                    "host.state.get" => Ok((
                        json!({
                            "record": {
                                "value": {
                                    "expiresAtMs": expired_ms,
                                    "note": null,
                                    "updatedAtMs": expired_ms - 1000
                                },
                                "version": 1,
                                "schema_version": 1
                            }
                        }),
                        Vec::new(),
                    )),
                    "host.log" => Ok((json!({ "recorded": true }), Vec::new())),
                    "host.middleware.next" => panic!("已过期 Key 不应进入下游 next"),
                    other => panic!("未预期的回调：{other}"),
                },
            )
            .await;

        match frame.message {
            Message::Error { error, .. } => {
                assert_eq!(error.code, ErrorCode::Rejected);
                assert!(error.message.contains("2023-11-14T22:13:20Z"));
            }
            other => panic!("预期 Rejected 错误，实际收到：{other:?}"),
        }
    }
}

#[tokio::test]
async fn middleware_restores_access_immediately_after_extending_or_clearing_expiration() {
    let mut peer = Peer::start().await;
    let expired_ms = 1_700_000_000_000_i64;
    let future_ms = jiff::Timestamp::now().as_millisecond() + 3_600_000;

    // 1. 首次调用已过期 -> 拦截
    let blocked = peer
        .call_with(
            "middleware.handle",
            Stage::Request,
            request_head("ck_restore", "openai", "http_json"),
            Vec::new(),
            |method, _, _| match method {
                "host.state.get" => Ok((
                    json!({
                        "record": {
                            "value": { "expiresAtMs": expired_ms, "note": null, "updatedAtMs": 1000 },
                            "version": 1,
                            "schema_version": 1
                        }
                    }),
                    Vec::new(),
                )),
                "host.log" => Ok((json!({ "recorded": true }), Vec::new())),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(result(&blocked)["status"], 403);
    let _ = peer.read_middleware_body_frames().await;

    // 2. 延期后再次调用 -> 立即放行（无本地过期缓存残留）
    let extended = peer
        .call_with(
            "middleware.handle",
            Stage::Request,
            request_head("ck_restore", "openai", "http_json"),
            Vec::new(),
            |method, _, _| match method {
                "host.state.get" => Ok((
                    json!({
                        "record": {
                            "value": { "expiresAtMs": future_ms, "note": "已续期", "updatedAtMs": 2000 },
                            "version": 2,
                            "schema_version": 1
                        }
                    }),
                    Vec::new(),
                )),
                "host.middleware.next" => Ok((
                    json!({ "response": "resp_ext", "protocol": "openai", "status": 200, "headers": [] }),
                    Vec::new(),
                )),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(result(&extended)["response"], "resp_ext");
    assert!(peer.read_middleware_body_frames().await.is_empty());

    // 3. 清除期限后再次调用 -> 立即放行
    let cleared = peer
        .call_with(
            "middleware.handle",
            Stage::Request,
            request_head("ck_restore", "openai", "http_json"),
            Vec::new(),
            |method, _, _| match method {
                "host.state.get" => Ok((json!({ "record": null }), Vec::new())),
                "host.middleware.next" => Ok((
                    json!({ "response": "resp_clear", "protocol": "openai", "status": 200, "headers": [] }),
                    Vec::new(),
                )),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(result(&cleared)["response"], "resp_clear");
    assert!(peer.read_middleware_body_frames().await.is_empty());
}
