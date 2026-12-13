//! WP-19.1 — `POST /api/edit`: the WP-20.3 lossless AST rewriter behind the HTTP door.
//!
//! ## Why this is a route and not an MCP tool
//!
//! The rewriter is a *source* operation, not a geometry one: it splices bytes into the program the
//! document holds. Exposing it as a kernel tool would have meant teaching the tool layer about
//! documents, so it lives here where the document already is.
//!
//! ## The contract
//!
//! * The source is the request's `source_code`, or — when omitted — the **document's own** source.
//!   An edit on an empty document is a `409`, not an edit of the empty string.
//! * Every operation delegates to [`aether_lang::rewriter::BidirectionalAstRewriter`], which
//!   re-parses its own output before returning it. This module never formats DSL by hand, so a
//!   rewrite cannot drift from the parser.
//! * The rewritten program is then **evaluated** ([`super::apply_source`]). `validated` in the
//!   receipt means exactly that: the kernel accepted the new source. If it did not, the answer is a
//!   `422` carrying the kernel's sentence and the document is left untouched — a rewrite that cannot
//!   be built is a refusal, not a new document state.
//! * `delete-feature` refuses to orphan dependants (the rewriter lists them), and that refusal keeps
//!   its own status `409` because it is about the document's shape rather than about geometry.

use serde_json::{json, Value};

use super::{apply_source, doc_id_of, error_response, json_response, Request, Response};
use crate::server::LiveAppBackend;

pub(crate) fn handle(backend: &LiveAppBackend, request: &Request<'_>) -> Option<Response> {
    match (request.method, request.route) {
        ("POST", "/api/edit") => Some(edit(backend, request)),
        _ => None,
    }
}

/// One rewrite the caller asked for.
enum Operation {
    DeleteFeature { step: usize },
    Suppress { step: usize },
    Unsuppress { step: usize },
    SetArgument { step: usize, name: String, value: f64 },
    SetParameter { name: String, value: f64 },
    Reorder { var: String, order: Vec<usize> },
    UpsertFeatureArgs { step: usize, args: Vec<(String, String)> },
    UpsertSketch { name: String, block: String },
}

impl Operation {
    fn label(&self) -> String {
        match self {
            Self::DeleteFeature { step } => format!("edit delete-feature {step}"),
            Self::Suppress { step } => format!("edit suppress {step}"),
            Self::Unsuppress { step } => format!("edit unsuppress {step}"),
            Self::SetArgument { step, name, value } => format!("edit set-arg {step}.{name}={value}"),
            Self::SetParameter { name, value } => format!("edit set-param {name}={value}"),
            Self::Reorder { var, order } => format!("edit reorder {var} {order:?}"),
            Self::UpsertFeatureArgs { step, .. } => format!("edit upsert-args {step}"),
            Self::UpsertSketch { name, .. } => format!("edit upsert-sketch {name}"),
        }
    }

    /// The `op` spellings this route accepts. Both the camelCase the UI catalogue uses
    /// (`edit.deleteFeature`) and the kebab-case the CLI uses are accepted, so the two surfaces
    /// cannot disagree about what an operation is called.
    fn parse(body: &Value) -> Result<Self, Response> {
        let Some(raw) = body.get("op").and_then(Value::as_str) else {
            return Err(error_response(
                400,
                "POST /api/edit needs a string field 'op' (delete-feature / suppress / unsuppress / \
                 set-arg / set-param / reorder / upsert-args / upsert-sketch)",
            ));
        };
        let step = || -> Result<usize, Response> {
            let Some(value) = body.get("step") else {
                return Err(error_response(
                    400,
                    format!("op '{raw}' needs the integer field 'step' (the 0-based constructive step index)"),
                ));
            };
            value
                .as_u64()
                .map(|step| step as usize)
                .ok_or_else(|| error_response(400, format!("'step' must be a non-negative integer, got {value}")))
        };
        let number = |field: &str| -> Result<f64, Response> {
            let Some(value) = body.get(field) else {
                return Err(error_response(
                    400,
                    format!("op '{raw}' needs the numeric field '{field}'"),
                ));
            };
            match value.as_f64() {
                Some(number) if number.is_finite() => Ok(number),
                _ => Err(error_response(
                    400,
                    format!("'{field}' must be a finite number, got {value}"),
                )),
            }
        };
        let text = |field: &str| -> Result<String, Response> {
            body.get(field)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| error_response(400, format!("op '{raw}' needs the string field '{field}'")))
        };
        match raw {
            "delete-feature" | "deleteFeature" | "delete_feature" => Ok(Self::DeleteFeature { step: step()? }),
            "suppress" => Ok(Self::Suppress { step: step()? }),
            "unsuppress" => Ok(Self::Unsuppress { step: step()? }),
            "set-arg" | "setArgument" => Ok(Self::SetArgument {
                step: step()?,
                name: text("name")?,
                value: number("value")?,
            }),
            "set-param" | "setParameter" => Ok(Self::SetParameter {
                name: text("name")?,
                value: number("value")?,
            }),
            "reorder" => {
                let var = text("var")?;
                let Some(order) = body.get("order").and_then(Value::as_array) else {
                    return Err(error_response(
                        400,
                        "op 'reorder' needs the array field 'order' (a permutation of the step indexes)",
                    ));
                };
                let mut parsed = Vec::with_capacity(order.len());
                for entry in order {
                    let Some(index) = entry.as_u64() else {
                        return Err(error_response(400, "'order' must contain only non-negative integers"));
                    };
                    parsed.push(index as usize);
                }
                Ok(Self::Reorder { var, order: parsed })
            }
            "upsert-args" | "upsertFeatureArgs" => {
                let Some(args) = body.get("args").and_then(Value::as_array) else {
                    return Err(error_response(
                        400,
                        "op 'upsert-args' needs the array field 'args' of [name, value] pairs",
                    ));
                };
                let mut pairs = Vec::with_capacity(args.len());
                for entry in args {
                    let Some(pair) = entry.as_array().filter(|pair| pair.len() == 2) else {
                        return Err(error_response(400, "each 'args' entry must be a [name, value] pair"));
                    };
                    let (Some(name), Some(value)) = (pair[0].as_str(), pair[1].as_str()) else {
                        return Err(error_response(400, "each 'args' entry must be two strings"));
                    };
                    pairs.push((name.to_string(), value.to_string()));
                }
                Ok(Self::UpsertFeatureArgs {
                    step: step()?,
                    args: pairs,
                })
            }
            "upsert-sketch" | "upsertSketch" => Ok(Self::UpsertSketch {
                name: text("name")?,
                block: text("block")?,
            }),
            other => Err(error_response(
                400,
                format!(
                    "'{other}' is not an edit operation; supported: delete-feature, suppress, \
                     unsuppress, set-arg, set-param, reorder, upsert-args, upsert-sketch"
                ),
            )),
        }
    }
}

fn edit(backend: &LiveAppBackend, request: &Request<'_>) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let operation = match Operation::parse(&body) {
        Ok(operation) => operation,
        Err(response) => return response,
    };
    let doc_id = doc_id_of(&backend.hub, &body);

    // The source: the caller's, or the document's own. An empty either way is a 409 — there is
    // nothing to edit, and answering "done" would be a lie about a change that never happened.
    let source = match body.get("source_code").and_then(Value::as_str) {
        Some(source) if !source.trim().is_empty() => source.to_string(),
        Some(_) => return error_response(409, "the 'source_code' you sent is empty; there is no program to edit"),
        None => match backend.hub.document(&doc_id) {
            Some(document) if !document.source_code.trim().is_empty() => document.source_code,
            _ => {
                return error_response(
                    409,
                    format!(
                        "document '{doc_id}' holds no program yet: evaluate one first (`POST \
                         /api/evaluate`) or pass 'source_code' with this edit"
                    ),
                )
            }
        },
    };

    let module = match aether_lang::parser::parse_aether_module(&source) {
        Ok(module) => module,
        Err(error) => {
            return error_response(
                422,
                format!("the program to edit does not parse, so no edit can be described on it: {error}"),
            )
        }
    };
    use aether_lang::rewriter::BidirectionalAstRewriter as Rewriter;

    let (rewritten, rewriter_validated) = match &operation {
        Operation::DeleteFeature { step } => match Rewriter::delete_feature_step(&source, &module, *step) {
            Ok(source) => (source, true),
            Err(reason) => return error_response(409, reason),
        },
        Operation::Suppress { step } => match Rewriter::suppress_feature_step(&source, &module, *step) {
            Ok(source) => (source, true),
            Err(reason) => return error_response(409, reason),
        },
        Operation::Unsuppress { step } => match Rewriter::unsuppress_feature_step(&source, &module, *step) {
            Ok(source) => (source, true),
            Err(reason) => return error_response(409, reason),
        },
        Operation::SetArgument { step, name, value } => {
            match Rewriter::rewrite_step_argument_checked(&source, &module, *step, name, *value) {
                Ok(outcome) => (outcome.source, outcome.validated),
                Err(reason) => return error_response(409, reason),
            }
        }
        Operation::SetParameter { name, value } => {
            match Rewriter::rewrite_param_value_checked(&source, &module, name, *value) {
                Ok(outcome) => (outcome.source, outcome.validated),
                Err(reason) => return error_response(409, reason),
            }
        }
        Operation::Reorder { var, order } => match Rewriter::reorder_feature_steps(&source, &module, var, order) {
            Ok(source) => (source, true),
            Err(reason) => return error_response(409, reason),
        },
        Operation::UpsertFeatureArgs { step, args } => {
            let pairs: Vec<(&str, &str)> = args
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            match Rewriter::upsert_feature_args_checked(&source, &module, *step, &pairs) {
                Ok(outcome) => (outcome.source, outcome.validated),
                Err(reason) => return error_response(409, reason),
            }
        }
        Operation::UpsertSketch { name, block } => {
            match Rewriter::upsert_sketch_block_checked(&source, &module, name, block) {
                Ok(outcome) => (outcome.source, outcome.validated),
                Err(reason) => return error_response(409, reason),
            }
        }
    };

    let origin = body.get("origin").and_then(Value::as_str).unwrap_or("http");
    let label = body
        .get("label")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| operation.label());

    let applied = match apply_source(backend, &backend.hub, &doc_id, &rewritten, origin, &label) {
        Ok(applied) => applied,
        Err(response) => return response,
    };

    let mut data = applied.to_json();
    data["op"] = json!(body.get("op").cloned().unwrap_or(Value::Null));
    data["label"] = json!(label);
    // Two independent verdicts, both reported: the rewriter's own ("did the value it wrote
    // evaluate?") and the kernel's ("did the whole rewritten program build?").
    data["rewriter_validated"] = json!(rewriter_validated);
    data["validated"] = json!(true);
    data["validated_by"] = json!("the rewritten program was re-evaluated by the kernel and accepted");
    data["bytes_before"] = json!(source.len());
    data["bytes_after"] = json!(rewritten.len());
    json_response(200, json!({ "data": data }))
}
