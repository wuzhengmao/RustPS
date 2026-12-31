//! MCP (Model Context Protocol) integration: server, tool registry and executor.

pub mod executor;
pub mod server;
pub mod tools;

pub use executor::{SharedSession, execute_tool};
pub use server::{RustPsServer, SharedImage};
pub use tools::{
    TOOL_APPLY_FILTER, TOOL_NAMES, find_tool, is_known_tool, llm_tools, tool_definitions,
};
