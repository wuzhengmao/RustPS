//! rmcp server exposing the RustPS editing engine as MCP tools.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::model::{
    CallToolResult, ContentBlock, ImageContent, Implementation, ServerCapabilities, ServerConfig,
    Tool,
};
use rmcp::{ServerHandler, ServiceExt, tool_handler};

use crate::engine::ImageDocument;
use crate::mcp::executor::{SharedSession, execute_tool};
use crate::mcp::tools::tool_definitions;

/// Handle to the image document shared between the GPUI app and the MCP server.
pub type SharedImage = Arc<Mutex<Option<ImageDocument>>>;

fn response_from_result(result: serde_json::Value) -> CallToolResult {
    let ok = result.get("ok").and_then(serde_json::Value::as_bool).unwrap_or(false);
    if ok {
        if let Some(base64) = result.get("image_base64").and_then(serde_json::Value::as_str) {
            let media_type = result
                .get("media_type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("image/jpeg");
            let mut for_text = result.clone();
            if let Some(object) = for_text.as_object_mut() {
                object.remove("image_base64");
            }
            let text = for_text.to_string();
            return CallToolResult::success(vec![
                ContentBlock::text(text),
                ContentBlock::Image(ImageContent::new(base64.to_string(), media_type)),
            ]);
        }
        CallToolResult::success(vec![ContentBlock::text(result.to_string())])
    } else {
        CallToolResult::error(vec![ContentBlock::text(result.to_string())])
    }
}

/// MCP server that exposes the photo-editing engine to an AI client.
#[derive(Clone)]
pub struct RustPsServer {
    session: SharedSession,
    tool_router: ToolRouter<Self>,
}

impl RustPsServer {
    pub fn new(session: SharedSession) -> Self {
        Self {
            session,
            tool_router: build_tool_router(),
        }
    }

    /// Run the MCP server over stdio until the client disconnects.
    pub async fn serve_stdio(self) -> Result<()> {
        let service = self.serve(rmcp::transport::stdio()).await?;
        service.waiting().await?;
        Ok(())
    }
}

fn build_tool_router() -> ToolRouter<RustPsServer> {
    let mut router = ToolRouter::new();
    for definition in tool_definitions() {
        let tool = Tool::new(
            definition.name,
            definition.description,
            rmcp::model::object(definition.parameters.clone()),
        );
        let tool_name = definition.name;
        router.add_route(ToolRoute::new_dyn(
            tool,
            move |context: rmcp::handler::server::tool::ToolCallContext<'_, RustPsServer>| {
                let session = Arc::clone(&context.service.session);
                let arguments = context
                    .arguments
                    .map(serde_json::Value::Object)
                    .unwrap_or(serde_json::Value::Null);
                Box::pin(async move {
                    let result = execute_tool(&session, tool_name, &arguments);
                    Ok(response_from_result(result).into())
                })
            },
        ));
    }
    router
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for RustPsServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rustps", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "RustPS 修图服务：可通过工具打开/保存图片、查询图片状态，并以绝对参数调整曝光、旋转、裁剪与白平衡。",
            )
    }
}
