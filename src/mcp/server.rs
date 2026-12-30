//! rmcp server exposing the RustPS editing engine as MCP tools.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};

use crate::engine::{ImageDocument, ImageOperation};
use crate::mcp::tools::{CropParams, ExposureParams, RotateParams, WhiteBalanceParams};

/// Handle to the image document shared between the GPUI app and the MCP server.
pub type SharedImage = Arc<Mutex<Option<ImageDocument>>>;

/// MCP server that exposes the photo-editing engine to an AI client.
#[derive(Clone)]
pub struct RustPsServer {
    image: SharedImage,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

impl RustPsServer {
    pub fn new(image: SharedImage) -> Self {
        Self {
            image,
            tool_router: Self::tool_router(),
        }
    }

    /// Run the MCP server over stdio until the client disconnects.
    pub async fn serve_stdio(self) -> Result<()> {
        let service = self.serve(rmcp::transport::stdio()).await?;
        service.waiting().await?;
        Ok(())
    }

    fn apply_operation(&self, operation: impl ImageOperation) -> String {
        let mut guard = self
            .image
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(image) = guard.as_mut() else {
            return format!(
                "cannot apply `{}`: no image is loaded",
                operation.name()
            );
        };
        match operation.apply(image) {
            Ok(()) => format!("applied `{}`", operation.name()),
            Err(error) => format!("failed to apply `{}`: {error:#}", operation.name()),
        }
    }
}

#[tool_router]
impl RustPsServer {
    #[tool(
        description = "Adjust image exposure in stops (EV). Positive values brighten the image, negative values darken it."
    )]
    async fn adjust_exposure(&self, Parameters(params): Parameters<ExposureParams>) -> String {
        self.apply_operation(params.into_operation())
    }

    #[tool(
        description = "Crop the image to the rectangle (x, y, width, height) given in pixels."
    )]
    async fn crop(&self, Parameters(params): Parameters<CropParams>) -> String {
        self.apply_operation(params.into_operation())
    }

    #[tool(description = "Rotate the image clockwise by the given angle in degrees.")]
    async fn rotate(&self, Parameters(params): Parameters<RotateParams>) -> String {
        self.apply_operation(params.into_operation())
    }

    #[tool(
        description = "Adjust white balance using colour temperature in kelvin (6500 = neutral) and tint (0 = neutral)."
    )]
    async fn adjust_white_balance(
        &self,
        Parameters(params): Parameters<WhiteBalanceParams>,
    ) -> String {
        self.apply_operation(params.into_operation())
    }
}

#[tool_handler]
impl ServerHandler for RustPsServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("rustps", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "RustPS photo editor. Use the tools to adjust exposure, crop, rotate and change the white balance of the image open in the app.",
            )
    }
}
