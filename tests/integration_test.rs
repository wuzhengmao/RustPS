use std::sync::{Arc, Mutex};

use image::RgbaImage;
use rmcp::ServerHandler;
use rustps::engine::{Crop, Exposure, ImageDocument, ImageOperation, Rotation, WhiteBalance};
use rustps::mcp::RustPsServer;
use rustps::mcp::tools::{CropParams, ExposureParams, RotateParams, WhiteBalanceParams};

fn sample_document() -> ImageDocument {
    ImageDocument::new(RgbaImage::new(4, 3), "sample.png")
}

#[test]
fn document_reports_dimensions() {
    let document = sample_document();
    assert_eq!(document.name, "sample.png");
    assert_eq!(document.width(), 4);
    assert_eq!(document.height(), 3);
    assert_eq!(document.dimensions(), (4, 3));
}

#[test]
fn engine_operations_transform_dimensions() {
    let mut document = sample_document();
    Exposure::new(0.5).apply(&mut document).unwrap();
    assert_eq!(document.dimensions(), (4, 3));
    Crop::new(0, 0, 2, 2).apply(&mut document).unwrap();
    assert_eq!(document.dimensions(), (2, 2));
    Rotation::new(90.0).apply(&mut document).unwrap();
    assert_eq!(document.dimensions(), (2, 2));
    WhiteBalance::new(5000.0, 0.1).apply(&mut document).unwrap();
    assert_eq!(document.dimensions(), (2, 2));
}

#[test]
fn tool_params_convert_to_engine_operations() {
    let exposure = ExposureParams { ev: 1.25 }.into_operation();
    assert_eq!(exposure, Exposure::new(1.25));

    let crop = CropParams {
        x: 1,
        y: 2,
        width: 30,
        height: 40,
    }
    .into_operation();
    assert_eq!(crop, Crop::new(1, 2, 30, 40));

    let rotate = RotateParams { degrees: 90.0 }.into_operation();
    assert_eq!(rotate, Rotation::new(90.0));

    let white_balance = WhiteBalanceParams {
        temperature_k: 5200.0,
        tint: -0.2,
    }
    .into_operation();
    assert_eq!(white_balance, WhiteBalance::new(5200.0, -0.2));
}

#[test]
fn mcp_server_exposes_edit_tools() {
    let server = RustPsServer::new(Arc::new(Mutex::new(None)));

    for name in ["adjust_exposure", "crop", "rotate", "adjust_white_balance"] {
        assert!(
            server.get_tool(name).is_some(),
            "missing MCP tool `{name}`"
        );
    }
    assert!(server.get_tool("does_not_exist").is_none());
}
