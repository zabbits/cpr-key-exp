mod management;
mod state;

use gateway_plugin_sdk::{
    Manifest, ManifestError,
    client::{AuthorError, ComposedPlugin, PluginBuilder},
};

/// 稳定的插件唯一标识（`publisher.name`）
pub const PLUGIN_ID: &str = "zabbits.cpr-key-exp";

/// 存储各 Client Key 过期时间的私有状态命名空间
pub const STATE_NAMESPACE: &str = "key_expirations";

const MANIFEST_JSON: &[u8] = include_bytes!("../../plugin.json");

/// 解析并规范化作者清单
///
/// # Errors
///
/// 清单不符合 SDK 合同时返回错误
pub fn manifest() -> Result<Manifest, ManifestError> {
    Manifest::from_author_slice(MANIFEST_JSON)
}

/// 组合最小能力集：仅提供内部管理页面与路由
///
/// # Errors
///
/// 清单与处理器声明不一致时返回错误
pub fn plugin() -> Result<ComposedPlugin, AuthorError> {
    let handler = management::Handler::new();
    PluginBuilder::from_json(MANIFEST_JSON)?
        .management(management::registration(), move |call| {
            let handler = handler.clone();
            async move { handler.handle(call).await }
        })?
        .build()
}
