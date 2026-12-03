//! MCP server manager: connected, signing in, failing and turned off servers with the one action each needs; then
//! no servers, and a server connecting.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{McpServer, McpServerManagerProps, McpServerStatus, McpTransport, mcp_server_manager};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

fn tools(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

fn servers() -> Vec<McpServer> {
    vec![
        McpServer::new("code", "Code host", "https://mcp.example.dev/code")
            .tools(tools(&["search_code", "open_pr", "read_file", "list_issues"]))
            .latency_ms(Some(84)),
        McpServer::new("analytics", "Analytics", "npx @tidewater/postgres-mcp --readonly")
            .transport(McpTransport::Stdio)
            .tools(tools(&["query", "describe_table"]))
            .latency_ms(Some(12)),
        McpServer::new("calendar", "Calendar", "https://mcp.example.dev/calendar/sse")
            .transport(McpTransport::Sse)
            .status(McpServerStatus::NeedsAuth),
        McpServer::new("drive", "Shared drive", "https://drive.example.dev/mcp")
            .status(McpServerStatus::Error)
            .tools(tools(&["list_files", "read_file"]))
            .error(Some(
                "The server answered 401: its token expired. Rotate the token in your secrets, then retry.".to_owned(),
            )),
        McpServer::new("chat", "Team chat", "https://chat.example.dev/mcp")
            .status(McpServerStatus::Disabled)
            .tools(tools(&["post_message", "search_messages"])),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let list = Signal::new(servers());
        let set = move |id: String, status: McpServerStatus| {
            list.update(|v| {
                if let Some(s) = v.iter_mut().find(|s| s.id == id) {
                    s.status = status;
                }
            });
        };
        let live = stack(672.0, 0.0).child(mcp_server_manager(move || {
            McpServerManagerProps::new(list.get())
                .on_add(|| ())
                .on_authenticate(move |id| set(id, McpServerStatus::Connected))
                .on_reconnect(move |id| set(id, McpServerStatus::Connecting))
                .on_enabled_change(move |id, on| {
                    set(
                        id,
                        if on {
                            McpServerStatus::Connecting
                        } else {
                            McpServerStatus::Disabled
                        },
                    );
                })
                .on_remove(move |id| list.update(|v| v.retain(|s| s.id != id)))
        }));
        let states = stack(672.0, 24.0)
            .child(mcp_server_manager(McpServerManagerProps::new(Vec::new()).on_add(|| ())))
            .child(mcp_server_manager(McpServerManagerProps::new(vec![
                McpServer::new("search", "Web search", "https://search.example.dev/mcp")
                    .status(McpServerStatus::Connecting),
            ])));
        page_frame(
            "MCP server manager",
            "Connected MCP servers with transport, sign in and connection state in words, tool lists, latency and \
             the one action each state needs.",
            [example("MCP server manager", live), example("States", states)],
        )
    })
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
