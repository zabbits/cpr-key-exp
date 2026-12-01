use cpr_key_exp::STATE_NAMESPACE;
use gateway_plugin_sdk::{ErrorCode, PluginFault};
use serde_json::{Value, json};

use crate::support::{Peer, no_callback};

#[tokio::test]
async fn cli_list_get_set_and_clear_work_end_to_end() {
    let mut peer = Peer::start().await;

    // 1. list
    let list_res = peer
        .command(
            "list",
            json!({ "limit": { "type": "int", "value": 50 } }),
            |method, _, _| match method {
                "host.keys.list" => Ok((
                    json!({
                        "keys": [{ "id": "ck_cli", "name": "CLI Key", "enabled": true }],
                        "next_cursor": null
                    }),
                    Vec::new(),
                )),
                "host.state.get" => Ok((json!({ "record": null }), Vec::new())),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(list_res["exit_code"], 0);
    assert!(
        list_res["stdout"]
            .as_str()
            .unwrap()
            .contains("ck_cli\tCLI Key\tenabled\tunlimited\t-")
    );

    // 2. set with RFC 3339 (with non-UTC timezone offset)
    let set_res = peer
        .command(
            "set",
            json!({
                "key-id": { "type": "string", "value": "ck_cli" },
                "expires-at": { "type": "string", "value": "2030-01-01T08:00:00+08:00" },
                "note": { "type": "string", "value": "年度 Key" }
            }),
            |method, params, payload| match method {
                "host.data.keys.get" => {
                    let query: Value = serde_json::from_slice(payload).unwrap();
                    assert_eq!(query["client_key_id"], "ck_cli");
                    let facts = serde_json::to_vec(&json!({
                        "schema_version": 1,
                        "client_key_id": "ck_cli",
                        "enabled": true,
                        "group_ids": []
                    }))
                    .unwrap();
                    Ok((json!({}), facts))
                }
                "host.state.get" => Ok((json!({ "record": null }), Vec::new())),
                "host.state.put" => {
                    assert_eq!(params["namespace"], STATE_NAMESPACE);
                    assert_eq!(params["key"], "ck_cli");
                    assert_eq!(params["value"]["expiresAtMs"], 1_893_456_000_000_i64);
                    assert_eq!(params["value"]["note"], "年度 Key");
                    Ok((json!({ "version": 1 }), Vec::new()))
                }
                "host.log" => Ok((json!({ "recorded": true }), Vec::new())),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(set_res["exit_code"], 0);
    assert!(
        set_res["stdout"]
            .as_str()
            .unwrap()
            .contains("2030-01-01T00:00:00Z")
    );

    // 3. set with --ttl duration (2 hours in nanoseconds)
    let ttl_res = peer
        .command(
            "set",
            json!({
                "key-id": { "type": "string", "value": "ck_cli" },
                "ttl": { "type": "duration", "value": 7_200_000_000_000_i64 }
            }),
            |method, params, _| match method {
                "host.data.keys.get" => {
                    let facts = serde_json::to_vec(&json!({
                        "schema_version": 1,
                        "client_key_id": "ck_cli",
                        "enabled": true,
                        "group_ids": []
                    }))
                    .unwrap();
                    Ok((json!({}), facts))
                }
                "host.state.get" => Ok((
                    json!({
                        "record": {
                            "value": { "expiresAtMs": 1_893_456_000_000_i64, "note": null, "updatedAtMs": 1000 },
                            "version": 1,
                            "schema_version": 1
                        }
                    }),
                    Vec::new(),
                )),
                "host.state.put" => {
                    assert_eq!(params["expected_version"], 1);
                    Ok((json!({ "version": 2 }), Vec::new()))
                }
                "host.log" => Ok((json!({ "recorded": true }), Vec::new())),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(ttl_res["exit_code"], 0);

    // 4. get missing key -> exit 1
    let missing_res = peer
        .command(
            "get",
            json!({ "key-id": { "type": "string", "value": "ck_missing" } }),
            |method, _, _| {
                assert_eq!(method, "host.data.keys.get");
                Err(PluginFault::new(ErrorCode::Rejected, "missing"))
            },
        )
        .await;
    assert_eq!(missing_res["exit_code"], 1);

    // 5. clear existing expiration
    let clear_res = peer
        .command(
            "clear",
            json!({ "key-id": { "type": "string", "value": "ck_cli" } }),
            |method, params, _| match method {
                "host.state.get" => Ok((
                    json!({
                        "record": {
                            "value": { "expiresAtMs": 1_893_456_000_000_i64, "note": null, "updatedAtMs": 1000 },
                            "version": 2,
                            "schema_version": 1
                        }
                    }),
                    Vec::new(),
                )),
                "host.state.delete" => {
                    assert_eq!(params["expected_version"], 2);
                    Ok((json!({ "deleted": true }), Vec::new()))
                }
                "host.log" => Ok((json!({ "recorded": true }), Vec::new())),
                other => panic!("未预期的回调：{other}"),
            },
        )
        .await;
    assert_eq!(clear_res["exit_code"], 0);
}

#[tokio::test]
async fn cli_rejects_invalid_arguments_without_host_calls() {
    let mut peer = Peer::start().await;

    // Missing both --expires-at and --ttl
    let res = peer
        .command(
            "set",
            json!({ "key-id": { "type": "string", "value": "ck_1" } }),
            no_callback,
        )
        .await;
    assert_eq!(res["exit_code"], 2);

    // Both --expires-at and --ttl supplied
    let res = peer
        .command(
            "set",
            json!({
                "key-id": { "type": "string", "value": "ck_1" },
                "expires-at": { "type": "string", "value": "2030-01-01T00:00:00Z" },
                "ttl": { "type": "duration", "value": 60_000_000_000_i64 }
            }),
            no_callback,
        )
        .await;
    assert_eq!(res["exit_code"], 2);
}
