/**
 * AETHER-CAD · Source-edit application + DSL insertion (WP-G2)
 * ============================================================================
 * The one place where a modeling command touches the document:
 *
 *   plan (pure, `commands/dsl.ts`) → `setSourceCode` → `syncWithBackend`
 *
 * Store semantics we must respect (`store/cadStore.ts`, read-only for this WP):
 *  - mock mode: `setSourceCode` rebuilds the deterministic local scenario; there
 *    is no network call to make,
 *  - live mode: `setSourceCode` itself fires `syncWithBackend(code)` when the
 *    backend status is `live` (status flips to `syncing` synchronously),
 *  - offline / error: nothing is synced automatically, so we call
 *    `syncWithBackend(code)` explicitly (this is the "trigger a rebuild" step
 *    the command contract requires).
 *
 * Errors from the kernel are surfaced, never swallowed: the source is kept
 * (the user's text is not thrown away) and the caller shows the backend reason.
 */
import { useCadStore } from "../store/cadStore";
import {
  planOperatorInsert,
  planRawStatement,
  type DslInsertFailure,
  type DslInsertPlan,
  type DslInsertSuccess,
} from "./dsl";
import { commandText } from "./messages";
import { notifyCommand } from "./feedback";

/** What a source edit did to the backend. */
export interface ApplySourceResult {
  /** True when the store rebuilt the local mock scenario instead of evaluating. */
  readonly mock: boolean;
  /** True when an evaluate request is in flight. */
  readonly syncing: boolean;
  /** Backend error after the edit, when the kernel refused the change. */
  readonly error: string | null;
}

/**
 * Write `nextSource` to the store and trigger a rebuild.
 * See the module doc for why the explicit `syncWithBackend` is conditional.
 */
export async function applySourceEdit(nextSource: string): Promise<ApplySourceResult> {
  const store = useCadStore.getState();
  const mock = store.mockMode;
  store.setSourceCode(nextSource);

  const afterSet = useCadStore.getState();
  let explicitSync = false;
  // `setSourceCode` already called `syncWithBackend` when the backend was live
  // (its status is `syncing` now). Everywhere else we must ask explicitly.
  if (!mock && afterSet.backendStatus !== "syncing") {
    await afterSet.syncWithBackend(nextSource);
    explicitSync = true;
  }

  const finalState = useCadStore.getState();
  return {
    mock,
    syncing: explicitSync || finalState.backendStatus === "syncing",
    error: finalState.lastError,
  };
}

/** Localized explanation of a refused DSL insertion (includes "did you mean"). */
export function describeInsertFailure(failure: DslInsertFailure): string {
  let text = commandText(failure.reasonKey, failure.vars);
  if (failure.suggestion) {
    text += commandText("cmd.line.suggestion", { suggestion: failure.suggestion });
  }
  return text;
}

/** Outcome of an insertion attempt (used by the line editor + catalog tests). */
export interface InsertOutcome {
  readonly ok: boolean;
  readonly plan?: DslInsertSuccess;
  /** Localized failure/backend message. */
  readonly message?: string;
  readonly applied?: ApplySourceResult;
}

async function commitPlan(plan: DslInsertPlan, successDescriptionKey: string): Promise<InsertOutcome> {
  if (!plan.ok) {
    const message = describeInsertFailure(plan);
    notifyCommand({ kind: "warning", title: commandText("cmd.toast.pending.title"), description: message });
    return { ok: false, message };
  }
  const applied = await applySourceEdit(plan.source);
  const baseDescription = commandText(successDescriptionKey, {
    handle: plan.handle,
    op: plan.operator,
  });
  const note = plan.noteKey ? commandText(plan.noteKey) : null;
  notifyCommand({
    kind: applied.error ? "warning" : "success",
    title: commandText("cmd.toast.inserted.title"),
    description: note ? `${baseDescription} · ${note}` : baseDescription,
  });
  if (applied.error) {
    const message = commandText("cmd.line.backendError", { reason: applied.error });
    notifyCommand({
      kind: "error",
      title: commandText("cmd.toast.exportFailed.title"),
      description: message,
    });
    return { ok: false, plan, message, applied };
  }
  return { ok: true, plan, applied };
}

/**
 * Insert the default statement for a catalog modeling command.
 * Reads the current source from the store, plans a real `let …;` statement and
 * commits it. Never inserts an unknown/refused operator (the planner refuses).
 */
export async function insertOperatorStatement(operatorName: string): Promise<InsertOutcome> {
  const { sourceCode } = useCadStore.getState();
  const plan = planOperatorInsert(sourceCode, operatorName);
  if (!plan.ok) {
    const message = describeInsertFailure(plan);
    notifyCommand({
      kind: "warning",
      title: commandText("cmd.toast.pending.title"),
      description: message,
    });
    return { ok: false, message };
  }
  return commitPlan(plan, "cmd.line.inserted");
}

/**
 * Insert a free-form DSL line typed into the viewport command line.
 * `line` must be a single operator call; brackets are validated first.
 */
export async function insertRawDslLine(line: string): Promise<InsertOutcome> {
  const { sourceCode } = useCadStore.getState();
  const plan = planRawStatement(sourceCode, line);
  if (!plan.ok) {
    const message = describeInsertFailure(plan);
    return { ok: false, message };
  }
  return commitPlan(plan, "cmd.line.inserted");
}
