use gateway_plugin_sdk::client::{AuthorError, ComposedPlugin, PluginBuilder};

use crate::{command, config::PluginConfig, management, middleware};

/// 按作者清单组合最小能力集：请求中间件、管理页面/路由与 CLI 命令
///
/// # Errors
///
/// 清单与处理器声明不一致时返回错误
pub fn plugin(config: PluginConfig) -> Result<ComposedPlugin, AuthorError> {
    PluginBuilder::from_json(include_bytes!("../../plugin.json"))?
        .middleware(move |call| middleware::handle(config, call))?
        .management(management::registration(), move |call| {
            management::handle(config, call)
        })?
        .command_line(command::registration(), command::execute)?
        .build()
}
