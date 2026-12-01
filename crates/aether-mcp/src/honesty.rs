//! Honesty envelope for MCP tool results.
//!
//! Every tool result produced by [`crate::tools::dispatch_mcp_tool`] carries an explicit
//! provenance envelope:
//!
//! * `tool`      – the dispatched tool name (so cached/forwarded payloads stay attributable);
//! * `supported` – `true` only when the tool actually performed the computation it advertises;
//! * `status`    – `"ok"`, `"degraded"` or `"unsupported"`;
//! * `source`    – where the numbers came from (`"kernel"`, `"workspace"`, `"catalog"`, `"mock"`).
//!
//! Results derived from a placeholder/mock kernel MUST use [`tool_mock`], which stamps
//! `source: "mock"`, `degraded: true` and a human-readable `reason`. Results a tool cannot
//! produce at all MUST use [`tool_unsupported`] and must not contain invented geometry.

use serde_json::{json, Map, Value};

/// Geometry produced by the real in-process kernel (`HybridGeometryKernel` / exact B-Rep).
pub const SOURCE_KERNEL: &str = "kernel";
/// Data read back from the MCP workspace state (source code, snapshots, branches, ...).
pub const SOURCE_WORKSPACE: &str = "workspace";
/// Data from the built-in, explicitly-provenanced standard-parts table.
pub const SOURCE_CATALOG: &str = "catalog";
/// Data produced by a placeholder/mock implementation. Always accompanied by `degraded`/`reason`.
pub const SOURCE_MOCK: &str = "mock";

/// Build an MCP `content` array holding a single text item.
pub fn text_content(text: impl Into<String>) -> Value {
    json!([{ "type": "text", "text": text.into() }])
}

/// Build a successful, honest tool result.
///
/// `payload` must be a JSON object; it is merged into the result envelope. When
/// `content_text` is `None` the pretty-printed payload (without the `content` field) is
/// used as the MCP text content.
pub fn tool_ok(tool: &str, source: &str, payload: Value, content_text: Option<String>) -> Value {
    let mut map = match payload {
        Value::Object(map) => map,
        other => {
            let mut map = Map::new();
            map.insert("payload".to_string(), other);
            map
        }
    };
    map.insert("tool".to_string(), json!(tool));
    map.insert("supported".to_string(), json!(true));
    map.insert("status".to_string(), json!("ok"));
    map.insert("source".to_string(), json!(source));
    let text = content_text.unwrap_or_else(|| {
        let mut preview = map.clone();
        preview.remove("content");
        serde_json::to_string_pretty(&Value::Object(preview)).unwrap_or_default()
    });
    map.insert("content".to_string(), text_content(text));
    Value::Object(map)
}

/// Build a result that is explicitly derived from a mock/placeholder implementation.
///
/// This is the *only* sanctioned way to return mock-derived data. Callers must provide the
/// reason the real computation was unavailable.
pub fn tool_mock(tool: &str, reason: &str, payload: Value, content_text: String) -> Value {
    let mut result = tool_ok(tool, SOURCE_MOCK, payload, Some(content_text));
    if let Some(map) = result.as_object_mut() {
        map.insert("status".to_string(), json!("degraded"));
        map.insert("degraded".to_string(), json!(true));
        map.insert("reason".to_string(), json!(reason));
    }
    result
}

/// Build an explicit "this tool cannot do that" result.
///
/// The payload never contains computed geometry, verdicts or success flags: only `tool`,
/// `supported: false`, `status: "unsupported"`, a `reason` and an actionable `hint`.
pub fn tool_unsupported(tool: &str, reason: impl AsRef<str>, hint: impl AsRef<str>) -> Value {
    let reason = reason.as_ref();
    let hint = hint.as_ref();
    json!({
        "tool": tool,
        "supported": false,
        "status": "unsupported",
        "reason": reason,
        "hint": hint,
        "content": text_content(format!(
            "{} is unsupported here: {}. Hint: {}",
            tool, reason, hint
        )),
    })
}

/// Convenience accessor used by tests: does this result claim support?
pub fn is_supported(value: &Value) -> bool {
    value.get("supported").and_then(Value::as_bool).unwrap_or(false)
}

/// Convenience accessor used by tests: provenance tag of a result, if any.
pub fn source_of(value: &Value) -> Option<&str> {
    value.get("source").and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_ok_marks_source_and_content() {
        let result = tool_ok(
            "demo_tool",
            SOURCE_KERNEL,
            json!({ "answer": 42 }),
            Some("the answer is 42".into()),
        );
        assert_eq!(result["tool"], "demo_tool");
        assert_eq!(result["supported"], true);
        assert_eq!(result["status"], "ok");
        assert_eq!(result["source"], "kernel");
        assert_eq!(result["answer"], 42);
        assert_eq!(result["content"][0]["type"], "text");
        assert_eq!(result["content"][0]["text"], "the answer is 42");
        assert!(is_supported(&result));
        assert_eq!(source_of(&result), Some("kernel"));
    }

    #[test]
    fn generated_content_excludes_itself() {
        let result = tool_ok("demo_tool", SOURCE_WORKSPACE, json!({ "n": 1 }), None);
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("\"n\": 1"));
        assert!(!text.contains("content"));
    }

    #[test]
    fn unsupported_shape_is_explicit() {
        let result = tool_unsupported("demo_tool", "requires X", "do Y");
        assert_eq!(result["supported"], false);
        assert_eq!(result["status"], "unsupported");
        assert_eq!(result["reason"], "requires X");
        assert_eq!(result["hint"], "do Y");
        assert!(result.get("source").is_none());
        assert!(result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("unsupported"));
    }

    #[test]
    fn mock_results_are_always_marked_degraded() {
        let result = tool_mock(
            "demo_tool",
            "no geometry",
            json!({ "placeholder": true }),
            "placeholder render".into(),
        );
        assert_eq!(result["source"], "mock");
        assert_eq!(result["degraded"], true);
        assert_eq!(result["status"], "degraded");
        assert_eq!(result["reason"], "no geometry");
    }
}
