use gateway_plugin_sdk::{
    PluginFault,
    call::management::{ManagementRequest, ManagementResponse},
    client::{TypedCall, TypedReply},
};

use crate::config::PluginConfig;

use super::{
    keys,
    response::{ApiError, ApiResult},
};

const MAXIMUM_BODY_BYTES: usize = 16 * 1024;

pub(crate) async fn handle(
    config: PluginConfig,
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, PluginFault> {
    route(config, call).await.or_else(ApiError::into_reply)
}

async fn route(config: PluginConfig, call: TypedCall<ManagementRequest>) -> ApiResult {
    if call.payload.len() > MAXIMUM_BODY_BYTES {
        return Err(ApiError::invalid("请求正文超过允许大小"));
    }
    match (call.request.method.as_str(), call.request.path.as_str()) {
        ("GET", "api/keys") => keys::list(config, call).await,
        ("POST", "api/expiration/set") => {
            ensure_empty_query(&call.request.query)?;
            keys::set(call).await
        }
        ("POST", "api/expiration/clear") => {
            ensure_empty_query(&call.request.query)?;
            keys::clear(call).await
        }
        _ => Err(ApiError::not_found("未找到插件管理接口")),
    }
}

fn ensure_empty_query(query: &str) -> Result<(), ApiError> {
    if query.is_empty() {
        Ok(())
    } else {
        Err(ApiError::invalid("此接口不支持查询参数"))
    }
}
