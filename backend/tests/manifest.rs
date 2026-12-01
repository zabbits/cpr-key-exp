use std::collections::BTreeSet;

use cpr_key_exp::{PLUGIN_ID, PluginConfig, STATE_NAMESPACE, manifest};
use gateway_plugin_sdk::{Capability, Stage};
use serde_json::{Value, json};

use crate::support::{Peer, result};

#[test]
fn author_manifest_follows_minimal_exposure_contract() {
    let manifest = manifest().expect("作者清单应通过 SDK 校验");
    assert_eq!(manifest.plugin_id().unwrap(), PLUGIN_ID);

    let capabilities: BTreeSet<Capability> = manifest.contributes.keys().copied().collect();
    assert_eq!(
        capabilities,
        BTreeSet::from([
            Capability::Middleware,
            Capability::Management,
            Capability::CommandLine,
        ])
    );

    let middleware = manifest.contributes.get(&Capability::Middleware).unwrap();
    assert_eq!(middleware.version, 6);
    assert_eq!(middleware.stages, vec![Stage::Request]);
    assert_eq!(middleware.omit_body_at, BTreeSet::from([Stage::Request]));
    assert!(middleware.websocket_error_codes.is_empty());

    assert_eq!(manifest.state.len(), 1);
    assert_eq!(manifest.state[0].namespace, STATE_NAMESPACE);
    assert_eq!(manifest.state[0].schema_version, 1);
}

#[test]
fn plugin_config_validates_reject_status_code() {
    assert_eq!(
        PluginConfig::from_value(&json!({}))
            .unwrap()
            .reject_status_code,
        403
    );
    assert_eq!(
        PluginConfig::from_value(&json!({"rejectStatusCode": 401}))
            .unwrap()
            .reject_status_code,
        401
    );
    assert_eq!(
        PluginConfig::from_value(&json!({"rejectStatusCode": 403}))
            .unwrap()
            .reject_status_code,
        403
    );
    assert!(PluginConfig::from_value(&json!({"rejectStatusCode": 200})).is_err());
    assert!(PluginConfig::from_value(&json!({"rejectStatusCode": "403"})).is_err());
    assert!(PluginConfig::from_value(&json!({"unknown": true})).is_err());
    assert!(PluginConfig::from_value(&json!(null)).is_err());
}

#[tokio::test]
async fn registrations_match_manifest_and_keep_resources_private() {
    let mut peer = Peer::start().await;

    let register = peer
        .call(
            "plugin.register",
            Stage::Registration,
            json!({}),
            Vec::new(),
        )
        .await;
    assert_eq!(
        result(&register)["contributes"],
        serde_json::to_value(manifest().unwrap().contributes).unwrap()
    );

    let mgmt = peer
        .call(
            "management.register",
            Stage::Registration,
            json!({}),
            Vec::new(),
        )
        .await;
    let mgmt_reg: Value = serde_json::from_slice(&mgmt.payload).unwrap();
    assert_eq!(mgmt_reg["routes"].as_array().unwrap().len(), 3);
    assert!(mgmt_reg["callbacks"].as_array().unwrap().is_empty());
    let resources = mgmt_reg["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 3);
    assert!(
        resources
            .iter()
            .all(|resource| resource["public"] == Value::Bool(false))
    );
    assert_eq!(mgmt_reg["pages"][0]["id"], "cpr-key-exp");

    let cli = peer
        .call(
            "command_line.register",
            Stage::Registration,
            json!({}),
            Vec::new(),
        )
        .await;
    let cli_reg: Value = serde_json::from_slice(&cli.payload).unwrap();
    let names: Vec<&str> = cli_reg["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| command["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["list", "get", "set", "clear"]);
}

#[tokio::test]
async fn binary_process_completes_stdio_handshake_and_registration() {
    use gateway_plugin_sdk::{
        CallContext, Frame, Handshake, Message, PROTOCOL_VERSION,
        client::{read_frame, write_frame},
    };
    use std::process::Stdio;
    use tokio::process::Command;

    let mut child = Command::new(env!("CARGO_BIN_EXE_cpr-key-exp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("启动插件二进制失败");

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let manifest = manifest().unwrap();

    write_frame(
        &mut stdin,
        &Frame::control(Message::Hello {
            handshake: Handshake {
                protocol_version: PROTOCOL_VERSION,
                artifact_sha256: "b".repeat(64),
                plugin_id: PLUGIN_ID.to_owned(),
                instance_id: "bin-test".to_owned(),
                generation: 1,
                incarnation: "bin-incarnation".to_owned(),
                configuration: json!({ "rejectStatusCode": 403 }),
                contributes: manifest.contributes.clone(),
            },
        }),
    )
    .await
    .unwrap();

    let ready = read_frame(&mut stdout).await.unwrap();
    assert!(matches!(ready.message, Message::Ready { .. }));

    write_frame(
        &mut stdin,
        &Frame::control(Message::Call {
            id: 1,
            method: "plugin.register".to_owned(),
            context: CallContext {
                request: None,
                call_id: 1,
                instance_id: "bin-test".to_owned(),
                generation: 1,
                incarnation: "bin-incarnation".to_owned(),
                stage: Stage::Registration,
                timeout_ms: 5_000,
                resource_stream: false,
                resource_scope_id: "bin-scope".to_owned(),
                request_id: None,
                attempt_id: None,
                account_id: None,
                credential_revision: None,
            },
            params: json!({}),
        }),
    )
    .await
    .unwrap();

    let registered = read_frame(&mut stdout).await.unwrap();
    assert_eq!(
        result(&registered)["contributes"],
        serde_json::to_value(manifest.contributes).unwrap()
    );

    write_frame(&mut stdin, &Frame::control(Message::Shutdown))
        .await
        .unwrap();
    drop(stdin);
    let status = child.wait().await.unwrap();
    assert!(status.success());
}
