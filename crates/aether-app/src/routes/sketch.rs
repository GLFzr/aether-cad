//! WP-19.1 — `POST /api/sketch/solve`: the WP-20.2 constraint solver behind the HTTP door.
//!
//! ## What this route adds
//!
//! `aether_lang::sketch::solve_sketch_json` already existed but nothing could call it over HTTP, so
//! the interactive sketch workspace had no way to ask the kernel "what does this constraint set
//! imply?". This route is the transport and nothing else: it hands the request JSON to the solver
//! verbatim and returns the solver's document verbatim.
//!
//! ## The timing criterion
//!
//! The plan requires `< 10 ms`. That bound is achievable precisely *because* this module contains no
//! work: no parse of its own, no re-shaping, no allocation of a second copy of the answer. The
//! request body is forwarded as the text the solver wants, and the solver's answer is spliced into
//! the envelope as `data` (a re-parse, not a re-computation).
//!
//! ## Status codes
//!
//! * `200` — the solver answered. Its own `ok`/`status` is passed through **unchanged**, including
//!   `over_constrained` / `not_converged`: those are real answers about the constraint set, not
//!   transport failures, and collapsing them into a 4xx would hide which of the two happened.
//! * `400` — the request was not a JSON object at all (`invalid_request` from the solver), or it was
//!   not JSON. That is a caller bug, and the solver's own `error` sentence is still returned.
//! * `422` — the request parsed but describes something impossible (`invalid_input`), e.g. an
//!   unknown constraint type. Also the solver's sentence.

use serde_json::{json, Value};

use super::{error_response, json_response, Request, Response};
use crate::server::LiveAppBackend;

pub(crate) fn handle(_backend: &LiveAppBackend, request: &Request<'_>) -> Option<Response> {
    match (request.method, request.route) {
        ("POST", "/api/sketch/solve") => Some(solve(request)),
        _ => None,
    }
}

fn solve(request: &Request<'_>) -> Response {
    if request.body.is_empty() {
        return error_response(
            400,
            "POST /api/sketch/solve needs a sketch request body: {points:[…], lines:[…], circles:[…], \
             constraints:[…]} (see aether_lang::sketch::solve_sketch_json)",
        );
    }
    let text = match std::str::from_utf8(request.body) {
        Ok(text) => text,
        Err(error) => return error_response(400, format!("the sketch request must be UTF-8 JSON: {error}")),
    };

    // The solver speaks JSON *text* in and JSON text out; it is the one place that knows the request
    // schema, so this route never re-implements it.
    let started = std::time::Instant::now();
    let answer = aether_lang::sketch::solve_sketch_json(text);
    let elapsed_us = started.elapsed().as_micros();

    let parsed: Value = match serde_json::from_str(&answer) {
        Ok(parsed) => parsed,
        Err(error) => {
            // The solver is contractually returning JSON. If it did not, say so rather than passing a
            // string that a client would have to parse twice.
            return error_response(
                500,
                format!("the sketch solver returned something that is not JSON ({error}): {answer}"),
            );
        }
    };
    let status = parsed.get("status").and_then(Value::as_str).unwrap_or("unknown");
    let http_status = match status {
        "invalid_request" => 400,
        "invalid_input" => 422,
        _ => 200,
    };
    let mut data = parsed;
    data["solver"] = json!("aether_lang::sketch::solve_sketch_json");
    data["elapsed_us"] = json!(elapsed_us);
    json_response(http_status, json!({ "data": data }))
}
