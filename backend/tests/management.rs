use cpr_key_exp::STATE_NAMESPACE;
use gateway_plugin_sdk::{ErrorCode, PluginFault};
use serde_json::{Value, json};

use crate::support::{Peer, no_callback};

#[tokio::test]
async fn management_lists_keys_merged_with_expirations() {
    let mut peer = Peer::start().await;
    let future_ms = jiff::Timestamp::now().as_millisecond() + 86_400_000;
    let expired_ms = 1_700_000_000_000_i64;

    let (status, body) = peer
        .api(
            "GET",
            "api/keys",
            "limit=20",
            None,
            |method, params, _| match method {
                "host.keys.list" => {
                    assert_eq!(params["limit"], 20);
                    assert!(params["cursor"].is_null());
                    Ok((
                        json!({
                            "keys": [
                                { "id": "ck_1", "name": "长期 Key", "enabled": true },
                                { "id": "ck_2", "name": "试用 Key", "enabled": true },
                                { "id": "ck_3", "name": "过期 Key", "enabled": false }
                            ],
                            "next_cursor": "next_page_token"
                        }),
                        Vec::new(),
                    ))
                }
                "host.state.get" => {
                    assert_eq!(params["namespace"], STATE_NAMESPACE);
                    let record = match params["key"].as_str().unwrap() {
                        "ck_1" => Value::Null,
                        "ck_2" => json!({
                            "value": { "expiresAtMs": future_ms },
                            "version": 3,
                            "schema_version": 1
                        }),
                        "ck_3" => json!({
                            "value": { "expiresAtMs": expired_ms },
                            "version": 5,
                            "schema_version": 1
                        }),
                        other => panic!("未知 key：{other}"),
                    };
                    Ok((json!({ "record": record }), Vec::new()))
                }
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;

    assert_eq!(status, 200);
    assert_eq!(body["nextCursor"], "next_page_token");
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert!(items[0]["expiresAtMs"].is_null());
    assert!(items[0]["version"].is_null());
    assert_eq!(items[1]["expiresAtMs"], future_ms);
    assert_eq!(items[1]["version"], 3);
    assert_eq!(items[2]["expiresAtMs"], expired_ms);
    assert_eq!(items[2]["enabled"], false);
    assert_eq!(items[2]["version"], 5);
}

#[tokio::test]
async fn management_sets_and_clears_expiration_with_cas_and_key_check() {
    let mut peer = Peer::start().await;
    let deadline_ms = jiff::Timestamp::now().as_millisecond() + 3_600_000;

    let (status, body) = peer
        .api(
            "POST",
            "api/expiration/set",
            "",
            Some(json!({
                "clientKeyId": "ck_demo",
                "expiresAtMs": deadline_ms
            })),
            |method, params, payload| match method {
                "host.data.keys.get" => {
                    let query: Value = serde_json::from_slice(payload).unwrap();
                    assert_eq!(query["client_key_id"], "ck_demo");
                    let facts = serde_json::to_vec(&json!({
                        "schema_version": 1,
                        "client_key_id": "ck_demo",
                        "enabled": true,
                        "group_ids": []
                    }))
                    .unwrap();
                    Ok((json!({}), facts))
                }
                "host.state.put" => {
                    assert_eq!(params["namespace"], STATE_NAMESPACE);
                    assert_eq!(params["key"], "ck_demo");
                    assert!(params["expected_version"].is_null());
                    assert_eq!(params["value"], json!({ "expiresAtMs": deadline_ms }));
                    Ok((json!({ "version": 1 }), Vec::new()))
                }
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(body["expiresAtMs"], deadline_ms);
    assert_eq!(body["version"], 1);

    let (status, body) = peer
        .api(
            "POST",
            "api/expiration/set",
            "",
            Some(json!({
                "clientKeyId": "ck_missing",
                "expiresAtMs": deadline_ms
            })),
            |method, _, _| {
                assert_eq!(method, "host.data.keys.get");
                Err(PluginFault::new(ErrorCode::Rejected, "key not found"))
            },
        )
        .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], "not_found");

    let (status, body) = peer
        .api(
            "POST",
            "api/expiration/clear",
            "",
            Some(json!({
                "clientKeyId": "ck_demo",
                "expectedVersion": 1
            })),
            |method, params, _| {
                assert_eq!(method, "host.state.delete");
                assert_eq!(params["namespace"], STATE_NAMESPACE);
                assert_eq!(params["key"], "ck_demo");
                assert_eq!(params["expected_version"], 1);
                Ok((json!({ "deleted": true }), Vec::new()))
            },
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(body["deleted"], true);

    let (status, body) = peer
        .api(
            "POST",
            "api/expiration/clear",
            "",
            Some(json!({
                "clientKeyId": "ck_demo",
                "expectedVersion": 1
            })),
            |method, _, _| {
                assert_eq!(method, "host.state.delete");
                Err(PluginFault::new(ErrorCode::Conflict, "version mismatch"))
            },
        )
        .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["code"], "conflict");

    let (status, body) = peer
        .api(
            "POST",
            "api/expiration/clear",
            "",
            Some(json!({
                "clientKeyId": "ck_demo",
                "expectedVersion": 1
            })),
            |method, _, _| {
                assert_eq!(method, "host.state.delete");
                Err(PluginFault::new(ErrorCode::Timeout, "callback timed out"))
            },
        )
        .await;
    assert_eq!(status, 504);
    assert_eq!(body["error"]["code"], "uncertain");
}

#[tokio::test]
async fn management_rejects_invalid_requests_without_host_calls() {
    let mut peer = Peer::start().await;

    let (status, _) = peer.api("GET", "api/unknown", "", None, no_callback).await;
    assert_eq!(status, 404);

    let (status, _) = peer
        .api("GET", "api/keys", "limit=999", None, no_callback)
        .await;
    assert_eq!(status, 400);

    let (status, _) = peer
        .api("GET", "api/keys", "cursor=bad!", None, no_callback)
        .await;
    assert_eq!(status, 400);

    let (status, _) = peer
        .api(
            "POST",
            "api/expiration/set",
            "",
            Some(json!({ "clientKeyId": "ck_1", "expiresAtMs": 0 })),
            no_callback,
        )
        .await;
    assert_eq!(status, 400);

    let (status, _) = peer
        .api(
            "POST",
            "api/expiration/clear",
            "",
            Some(json!({ "clientKeyId": "ck_1", "expectedVersion": 0 })),
            no_callback,
        )
        .await;
    assert_eq!(status, 400);
}
