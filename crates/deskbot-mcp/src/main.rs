//! MCP stdio adapter binary.

#[tokio::main]
async fn main() {
    if let Err(error) = deskbot_mcp::serve_stdio().await {
        eprintln!("deskbot-mcp: {error}");
        std::process::exit(1);
    }
}
