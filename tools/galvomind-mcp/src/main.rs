//! MCP server for LLM-driven show design (stdio transport).
//!
//! Runs on your computer, not on the ESP32: the LLM client launches it, and it
//! talks to the device's REST API on the LAN using the device password. Shows
//! are validated against `show-model` before upload, and every point still
//! goes through the device's safety stage.
//!
//! Status: skeleton. `galvomind-mcp schema` prints the JSON Schema the tools use.
//! TODO(phase-5): implement with the `rmcp` crate; tools below.

/// Planned MCP tools: `(name, description)`.
pub const TOOLS: &[(&str, &str)] = &[
    ("get_status", "Device status: playback, DACs, audio level"),
    ("list_presets", "List presets stored on the device"),
    ("get_preset", "Fetch a preset as show-model JSON"),
    (
        "upsert_preset",
        "Create/replace a preset (validated against the schema)",
    ),
    ("list_shows", "List shows"),
    ("upsert_show", "Create/replace a show timeline"),
    (
        "preview_preset",
        "Render a preset to a PNG (rendered locally with show-engine)",
    ),
    ("play", "Play a preset or show (requires device password)"),
    ("stop", "Stop output"),
];

fn main() {
    if let Some("schema") = std::env::args().nth(1).as_deref() {
        let s = serde_json::to_string_pretty(&show_model::show_schema()).expect("schema json");
        println!("{s}");
    } else {
        eprintln!("galvomind-mcp (skeleton). Planned tools:");
        for (name, desc) in TOOLS {
            eprintln!("  {name:<16} {desc}");
        }
        eprintln!("\nRun `galvomind-mcp schema` to print the show JSON Schema.");
    }
}
