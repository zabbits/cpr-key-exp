use gateway_plugin_sdk::{Manifest, ManifestError};

/// 稳定的插件唯一标识（`publisher.name`）
pub const PLUGIN_ID: &str = "zabbits.cpr-key-exp";

/// 存储各 Client Key 过期期限的私有状态命名空间
pub const STATE_NAMESPACE: &str = "key_expirations";

/// 解析并规范化作者清单，与打包 CLI 使用同一份源清单
///
/// # Errors
///
/// 清单格式或声明不符合 SDK 合同时返回错误
pub fn manifest() -> Result<Manifest, ManifestError> {
    Manifest::from_author_slice(include_bytes!("../../plugin.json"))
}
