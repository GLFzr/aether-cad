//! W10.3 — the AI tool surface must be *generated*, *honest* and *stable*.
//!
//! Every test drives the shipped entry point `aether_app::cli::run_with_io` with in-memory writers,
//! so what is asserted is exactly what a process writes to stdout. Three of them compare the CLI
//! against the MCP server **directly** (`aether_mcp::server::AetherMcpServer`) instead of against a
//! literal:
//!
//! * `capabilities` must emit the same tool names (and, with `--schema`, the same schemas) as
//!   `aether_mcp::tools::list_mcp_tools()` — the function the MCP `tools/list` answer is built from.
//!   A hardcoded 29 here would let the two surfaces drift silently;
//! * `mcp-call`'s `data` must equal the JSON-RPC `result` the MCP server itself produces for the same
//!   frame — byte-for-byte through `serde_json::Value` — so the CLI provably neither reshapes nor
//!   summarises the tool's answer;
//! * an unknown tool's `error.reason` must equal the MCP server's own `error.message` sentence, which
//!   is the only way to prove the CLI does not substitute a self-invented "unknown error".
//!
//! Exit codes are the frozen §5.3 API: 0 ok, 2 usage, 3 kernel refusal, 4 kernel fault, 5 io. A
//! malformed *command line* is 2 (nothing reached the kernel); a *tool-level* problem is 3.

use serde_json::{json, Value};

use aether_app::cli;
use aether_mcp::server::AetherMcpServer;
use aether_mcp::tools::list_mcp_tools;

/// A read-only tool: it reports the host-registered spatial anchors and mutates nothing, so calling
/// it in a test cannot leak state into a later one. Verified against `list_mcp_tools()` at the start
/// of every test that uses it, so a rename fails here loudly instead of silently testing nothing.
const QUERY_TOOL: &str = "aether_get_spatial_anchors";

struct Run {
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

impl Run {
    /// stdout as the one JSON document it is contractually required to be (§5.4).
    fn json(&self) -> Value {
        serde_json::from_slice(&self.stdout).unwrap_or_else(|error| {
            panic!(
                "stdout must be one JSON document ({error}); got {:?} (stderr: {:?})",
                String::from_utf8_lossy(&self.stdout),
                self.stderr
            )
        })
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

fn invoke(args: &[&str]) -> Run {
    let owned: Vec<String> = args.iter().map(|argument| argument.to_string()).collect();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let code = cli::run_with_io(&owned, &mut stdout, &mut stderr);
    Run {
        code,
        stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}

/// The JSON-RPC answer the MCP server itself gives for one `tools/call` frame, produced on a fresh
/// server so the comparison is against the shipped machinery, not against a remembered literal.
fn direct_tools_call(tool: &str, arguments: Value) -> Value {
    let mut server = AetherMcpServer::new();
    server
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        }))
        .unwrap_or_else(|| panic!("the MCP server returned no response for a tools/call frame"))
}

fn tool_names() -> Vec<String> {
    list_mcp_tools().iter().map(|spec| spec.name.to_string()).collect()
}

fn assert_query_tool_exists() {
    assert!(
        tool_names().iter().any(|name| name == QUERY_TOOL),
        "{QUERY_TOOL} is not in list_mcp_tools(); the query-tool tests must be re-pointed at a real \
         read-only tool instead of silently asserting nothing"
    );
}

// ---------------------------------------------------------------------------
// 1. capabilities is generated from the MCP tool menu
// ---------------------------------------------------------------------------

#[test]
fn capabilities_reports_exactly_the_mcp_tool_menu() {
    let run = invoke(&["capabilities", "--json"]);
    assert_eq!(run.code, 0, "capabilities must succeed; stderr: {}", run.stderr);

    let envelope = run.json();
    assert_eq!(envelope["ok"], true);
    assert_eq!(envelope["schema_version"], "1.0");
    assert_eq!(envelope["command"], "capabilities");
    assert_eq!(envelope["status"], 200);

    let data = &envelope["data"];
    let expected = tool_names();
    assert!(!expected.is_empty(), "list_mcp_tools() must not be empty");

    // Count: measured against the same function the MCP `tools/list` answer reads.
    assert_eq!(
        data["tool_count"].as_u64(),
        Some(expected.len() as u64),
        "tool_count must equal list_mcp_tools().len() ({}), got {:?}",
        expected.len(),
        data["tool_count"]
    );

    let tools = data["tools"].as_array().expect("data.tools must be an array");
    assert_eq!(
        tools.len(),
        expected.len(),
        "one entry per tool, no duplicates and no extras"
    );

    // Name set: equal after sorting, which is what "逐字相等" means here.
    let mut declared: Vec<String> = tools
        .iter()
        .map(|tool| {
            tool["name"]
                .as_str()
                .expect("every tool entry must carry a string name")
                .to_string()
        })
        .collect();
    let mut sorted_expected = expected.clone();
    sorted_expected.sort();
    declared.sort();
    assert_eq!(declared, sorted_expected);

    for tool in tools {
        assert!(
            tool["description"].as_str().is_some_and(|text| !text.trim().is_empty()),
            "tool {:?} carries no description",
            tool["name"]
        );
        // Without --schema the payload stays lean, and the absence is explicit (the key is missing
        // rather than present-and-null, which would read like a tool with no schema).
        assert!(
            tool.get("input_schema").is_none(),
            "capabilities without --schema must not ship input_schema ({:?})",
            tool["name"]
        );
    }
}

// ---------------------------------------------------------------------------
// 2. --schema adds the real input_schema objects
// ---------------------------------------------------------------------------

#[test]
fn capabilities_schema_carries_every_tools_input_schema() {
    let run = invoke(&["capabilities", "--schema"]);
    assert_eq!(
        run.code, 0,
        "capabilities --schema must succeed; stderr: {}",
        run.stderr
    );

    let envelope = run.json();
    let data = &envelope["data"];
    assert_eq!(data["schema_included"], true);

    // Same source: the schema for a name must be the schema list_mcp_tools() declares for it.
    let source: Vec<(String, Value)> = list_mcp_tools()
        .into_iter()
        .map(|spec| (spec.name.to_string(), spec.input_schema))
        .collect();
    let tools = data["tools"].as_array().expect("data.tools must be an array");
    assert_eq!(tools.len(), source.len());

    for tool in tools {
        let name = tool["name"].as_str().expect("string name");
        let schema = tool
            .get("input_schema")
            .unwrap_or_else(|| panic!("{name} is missing input_schema under --schema"));
        assert!(
            schema.is_object(),
            "{name}'s input_schema must be a JSON object, got {schema:?}"
        );
        let expected = source
            .iter()
            .find(|(source_name, _)| source_name == name)
            .unwrap_or_else(|| panic!("{name} is not in list_mcp_tools()"))
            .1
            .clone();
        assert_eq!(
            schema, &expected,
            "{name}'s input_schema must come from list_mcp_tools() verbatim"
        );
    }
}

// ---------------------------------------------------------------------------
// 3. mcp-call returns the JSON-RPC result verbatim
// ---------------------------------------------------------------------------

#[test]
fn mcp_call_returns_the_json_rpc_result_verbatim() {
    assert_query_tool_exists();
    let run = invoke(&["mcp-call", QUERY_TOOL, "{}"]);
    assert_eq!(run.code, 0, "a real query tool must succeed; stderr: {}", run.stderr);

    let envelope = run.json();
    assert_eq!(envelope["ok"], true);
    assert_eq!(envelope["command"], "mcp-call");
    assert_eq!(envelope["status"], 200);

    let reference = direct_tools_call(QUERY_TOOL, json!({}));
    assert!(
        reference.get("error").is_none(),
        "{QUERY_TOOL} must not error on an empty argument object: {reference}"
    );
    // The whole point: `data` *is* the JSON-RPC `result`, not a re-description of it.
    assert_eq!(
        &envelope["data"], &reference["result"],
        "data must be the JSON-RPC result object verbatim"
    );

    let data = &envelope["data"];
    // ... and it is a real answer: a text content block plus the tool's structured fields.
    let content = data["content"]
        .as_array()
        .expect("a tool result carries a content array");
    assert!(!content.is_empty(), "content must not be empty");
    assert_eq!(content[0]["type"], "text");
    assert!(content[0]["text"].as_str().is_some_and(|text| !text.trim().is_empty()));
    assert_eq!(data["tool"], QUERY_TOOL);
    assert_eq!(data["supported"], true);
    assert!(
        data["anchor_count"].is_u64(),
        "the tool's own structured field must survive the CLI"
    );
}

// ---------------------------------------------------------------------------
// 4. a malformed payload is a usage error, not a refusal
// ---------------------------------------------------------------------------

#[test]
fn mcp_call_with_malformed_json_is_a_usage_error() {
    assert_query_tool_exists();
    let run = invoke(&["mcp-call", QUERY_TOOL, "{bad json"]);
    assert_eq!(
        run.code, 2,
        "an unparseable json-args payload never reaches the kernel, so it is exit 2; stderr: {}",
        run.stderr
    );

    let envelope = run.json();
    assert_eq!(envelope["ok"], false);
    assert_eq!(envelope["error"]["kind"], "usage");
    let reason = envelope["error"]["reason"]
        .as_str()
        .expect("a usage failure carries a reason");
    assert!(
        reason.contains("json-args"),
        "the reason must name the offending input: {reason}"
    );
    assert!(
        reason.contains("not valid JSON"),
        "the reason must say the payload is not JSON: {reason}"
    );
    // An empty data slot: nothing was sent, so there is no kernel answer to show.
    assert!(envelope.get("data").is_none(), "a usage error carries no kernel data");
}

// ---------------------------------------------------------------------------
// 5. an unknown tool is a refusal with the kernel's own sentence
// ---------------------------------------------------------------------------

#[test]
fn mcp_call_unknown_tool_is_refused_with_the_kernels_own_sentence() {
    let run = invoke(&["mcp-call", "aether_no_such_tool", "{}"]);
    assert_eq!(
        run.code, 3,
        "a JSON-RPC tool error maps to exit 3; stderr: {}",
        run.stderr
    );

    let envelope = run.json();
    assert_eq!(envelope["ok"], false);
    assert_eq!(envelope["error"]["kind"], "refused");

    let reason = envelope["error"]["reason"]
        .as_str()
        .expect("a refusal carries a reason")
        .to_string();
    assert!(!reason.is_empty(), "a refusal reason must never be an empty string");

    // Verbatim: byte-equal to the sentence the MCP server itself produces for this frame.
    let reference = direct_tools_call("aether_no_such_tool", json!({}));
    let expected = reference["error"]["message"]
        .as_str()
        .expect("the MCP server answers an unknown tool with a JSON-RPC error message");
    assert_eq!(reason, expected, "error.reason must be the kernel's sentence verbatim");
    assert!(
        reason.contains("aether_no_such_tool"),
        "the sentence must name the tool that does not exist: {reason}"
    );

    // Not a self-invented placeholder: the specific phrasings a dishonest wrapper would fall back to.
    let lowered = reason.to_lowercase();
    for invented in [
        "unknown error",
        "unknown failure",
        "something went wrong",
        "tool call failed",
    ] {
        assert!(
            !lowered.contains(invented),
            "error.reason looks self-invented ({invented:?}): {reason}"
        );
    }

    // The JSON-RPC error code travels in `detail`, so an AI can tell -32000 from -32601.
    assert_eq!(
        envelope["error"]["detail"],
        "jsonrpc_error_code=-32000; http_status=200"
    );
    // The envelope keeps the whole JSON-RPC frame: the evidence behind the refusal is not dropped.
    assert_eq!(envelope["data"]["error"]["code"], -32000);
}

// ---------------------------------------------------------------------------
// 6. discovery: help --json knows the AI commands
// ---------------------------------------------------------------------------

#[test]
fn help_json_lists_the_ai_commands() {
    let run = invoke(&["help", "--json"]);
    assert_eq!(run.code, 0, "help --json must succeed; stderr: {}", run.stderr);

    let envelope = run.json();
    let commands = envelope["data"]["commands"]
        .as_array()
        .expect("help --json carries a commands array");
    let names: Vec<&str> = commands.iter().filter_map(|command| command["name"].as_str()).collect();

    for expected in ["capabilities", "mcp-call", "mcp-stdio"] {
        let entry = commands
            .iter()
            .find(|command| command["name"] == expected)
            .unwrap_or_else(|| panic!("`help --json` must list '{expected}'; it lists {names:?}"));
        assert_eq!(entry["phase"], 3, "'{expected}' belongs to Phase 3");
        assert!(
            entry["usage"].as_str().is_some_and(|usage| usage.contains(expected)),
            "'{expected}' needs a usable usage line: {:?}",
            entry["usage"]
        );
        let flags: Vec<&str> = entry["flags"]
            .as_array()
            .expect("flags array")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(!flags.is_empty(), "'{expected}' must publish its flags");
    }

    // The catalogue is what `is_cli_command` answers from: an entry that does not route is a defect.
    for expected in ["capabilities", "mcp-call", "mcp-stdio"] {
        assert!(cli::is_cli_command(expected), "'{expected}' must be routable");
    }
}

// ---------------------------------------------------------------------------
// 7. compact is one line, pretty is not (Q3: compact is the default)
// ---------------------------------------------------------------------------

#[test]
fn compact_is_one_line_and_pretty_is_multi_line() {
    let compact = invoke(&["capabilities", "--compact"]);
    let pretty = invoke(&["capabilities", "--pretty"]);
    let default = invoke(&["capabilities"]);

    assert_eq!(compact.code, 0, "stderr: {}", compact.stderr);
    assert_eq!(pretty.code, 0, "stderr: {}", pretty.stderr);
    assert_eq!(default.code, 0, "stderr: {}", default.stderr);

    // One JSON document per line: no raw newline byte anywhere in the compact document.
    assert!(
        !compact.text().contains('\n'),
        "compact output must be exactly one line, got {:?}",
        compact.text()
    );
    assert_eq!(
        compact.text().trim_end().lines().count(),
        1,
        "compact output must be exactly one line: {:?}",
        compact.text()
    );
    assert!(
        pretty.text().trim_end().lines().count() > 5,
        "pretty output must be indented over several lines, got {:?}",
        pretty.text()
    );
    assert!(
        pretty.text().ends_with('\n'),
        "pretty output ends with one newline for the shell prompt"
    );

    // Same information, different wire form (Q3: the default *is* compact).
    assert_eq!(compact.text(), default.text(), "compact must be the default wire form");
    assert_eq!(compact.json(), pretty.json());
    let ascending = invoke(&["capabilities", "--pretty", "--compact"]);
    assert_eq!(ascending.code, 0);
    assert_eq!(
        ascending.text(),
        compact.text(),
        "--compact must win when both are given"
    );
}

// ---------------------------------------------------------------------------
// 8. mcp-stdio --help answers without starting the blocking stdio loop
// ---------------------------------------------------------------------------

#[test]
fn mcp_stdio_help_does_not_start_the_blocking_loop() {
    // If `--help` were ignored this call would block on stdin forever, so a returned exit code is
    // itself the proof that the transport never started.
    let run = invoke(&["mcp-stdio", "--help"]);
    assert_eq!(run.code, 0, "mcp-stdio --help must succeed; stderr: {}", run.stderr);

    let text = run.text();
    assert!(
        text.contains("mcp-stdio"),
        "the help text must name the command: {text:?}"
    );
    assert!(
        text.contains("run_stdio_loop"),
        "the help text must say what the command runs: {text:?}"
    );
    assert!(
        serde_json::from_str::<Value>(&text).is_err(),
        "help is the documented non-JSON stdout channel, not an envelope: {text:?}"
    );
}

// ---------------------------------------------------------------------------
// 9. --args-file is read, parsed, and mutually exclusive with an inline payload
// ---------------------------------------------------------------------------

#[test]
fn mcp_call_reads_args_file_and_rejects_two_payloads() {
    assert_query_tool_exists();
    let directory = std::env::temp_dir();
    let stamp = format!("{}-{:?}", std::process::id(), std::thread::current().id());
    let good = directory.join(format!("aether-w10-ai-args-{stamp}.json"));
    let bad = directory.join(format!("aether-w10-ai-bad-{stamp}.json"));
    std::fs::write(&good, "{}").expect("write the args fixture");
    std::fs::write(&bad, "{\"broken\": ").expect("write the broken args fixture");
    let good_path = good.to_string_lossy().into_owned();
    let bad_path = bad.to_string_lossy().into_owned();
    let missing_path = directory
        .join(format!("aether-w10-ai-absent-{stamp}.json"))
        .to_string_lossy()
        .into_owned();

    // Same tool, same arguments, delivered through a file instead of argv.
    let via_file = invoke(&["mcp-call", QUERY_TOOL, "--args-file", &good_path]);
    let via_positional = invoke(&["mcp-call", QUERY_TOOL, "{}"]);
    assert_eq!(via_file.code, 0, "stderr: {}", via_file.stderr);
    let file_envelope = via_file.json();
    let positional_envelope = via_positional.json();
    assert_eq!(file_envelope["data"], positional_envelope["data"]);

    // A file whose content is not JSON proves the file is actually read and parsed.
    let broken = invoke(&["mcp-call", QUERY_TOOL, "--args-file", &bad_path]);
    assert_eq!(broken.code, 2, "stderr: {}", broken.stderr);
    let envelope = broken.json();
    assert_eq!(envelope["error"]["kind"], "usage");
    let reason = envelope["error"]["reason"].as_str().unwrap_or_default().to_string();
    assert!(
        reason.contains(&bad_path),
        "the reason must name the file that could not be parsed: {reason}"
    );

    // Two payloads is a command-line defect: nothing was sent, so exit 2 and no kernel data.
    let both = invoke(&["mcp-call", QUERY_TOOL, "{}", "--args-file", &good_path]);
    assert_eq!(both.code, 2);
    assert_eq!(both.json()["error"]["kind"], "usage");

    // A missing file is a usage error too (§5.3 lists a non-existent file under usage).
    let absent = invoke(&["mcp-call", QUERY_TOOL, "--args-file", &missing_path]);
    assert_eq!(absent.code, 2);
    assert_eq!(absent.json()["error"]["kind"], "usage");

    let _ = std::fs::remove_file(&good);
    let _ = std::fs::remove_file(&bad);
}
