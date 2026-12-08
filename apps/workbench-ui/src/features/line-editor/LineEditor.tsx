/**
 * AETHER-CAD · Viewport command line (WP-G2, Rhino trimmed to one 22px line)
 * ============================================================================
 * Placement is the shell's job: the component is self-contained and renders a
 * single 22px row; G1 drops it bottom-left inside the viewport container
 * (`<LineEditor className="absolute bottom-2 left-2 w-[min(560px,100%)]" />`).
 *
 * Three inputs (03 §2.5):
 *  ① mode commands (`style shaded`, `section on|off|flip`, `units mm|in`,
 *    `filter face|edge`, `fit`, `view front|top|…`) → dispatched through the
 *    registry, so a pending command explains its missing wiring in the line,
 *  ② DSL direct write (`box(…)`, `fillet(…)`, …) → validated against the real
 *    operator table, then appended to `cadStore.sourceCode` and evaluated;
 *    unknown or explicitly refused operators are rejected with a red in-line
 *    reason and NOTHING is inserted,
 *  ③ parameter follow-up — a pending command answers "该命令尚未接线：<原因>".
 *
 * Tab completes command/operator/parameter names, ↑/↓ walk history, Esc clears.
 * Errors are shown above the line in red (`role="alert"`), never sent.
 */
import { useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { cn } from "../../components/primitives";
import { useCadStore } from "../../store/cadStore";
import { commandRegistry, useCommandVersion } from "../../commands/registry";
import { commandText, useCommandText } from "../../commands/messages";
import { lookupOperator, operatorCompletionNames } from "../../commands/dsl";
import { insertRawDslLine } from "../../commands/apply";
import { useShortcutScope } from "../../shortcuts/useShortcuts";
import {
  LINE_MODES,
  getLineCompletions,
  parseLine,
  type LineCompletionData,
} from "./parse";

/** One in-line message (info = success/hint, error = red + not sent). */
interface LineMessage {
  readonly kind: "info" | "error";
  readonly text: string;
}

/** Props for {@link LineEditor}. */
export interface LineEditorProps {
  /** Placement/size classes from the shell (the component adds none of its own layout). */
  readonly className?: string;
  /** Called after a successful dispatch/insert (shell can echo to the status bar). */
  readonly onExecuted?: (message: string) => void;
}

/**
 * The viewport command line. Lives at the bottom-left of the viewport; it never
 * imports viewport internals (the G3 engine wires itself through the command
 * host like every other channel).
 */
export function LineEditor({ className, onExecuted }: LineEditorProps) {
  const t = useCommandText();
  const version = useCommandVersion();
  const sourceCode = useCadStore((state) => state.sourceCode);
  const stepIndex = useCadStore((state) => state.activeStepIndex);

  const [value, setValue] = useState("");
  const [message, setMessage] = useState<LineMessage | null>(null);
  const [history, setHistory] = useState<readonly string[]>([]);
  const [historyIndex, setHistoryIndex] = useState(-1);
  const [completion, setCompletion] = useState<{ contextKey: string; index: number } | null>(null);
  const [focused, setFocused] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);

  // The command line owns single-key input while focused (suppresses viewport
  // shortcuts even if the event target were not a text field).
  useShortcutScope("line-editor", focused);

  const parseOptions = useMemo(() => {
    const commands = commandRegistry.list();
    const aliases: Record<string, string> = {};
    for (const command of commands) {
      for (const alias of command.aliases ?? []) aliases[alias.toLowerCase()] = command.id;
    }
    return { commandIds: commands.map((command) => command.id), aliases };
  }, [version]);

  const completionData = useMemo<LineCompletionData>(
    () => ({
      modeNames: LINE_MODES.map((mode) => mode.name),
      commandTokens: commandRegistry
        .list()
        .flatMap((command) => [command.id, ...(command.aliases ?? [])]),
      dslOperators: operatorCompletionNames(),
      paramsForOperator: (operator: string) => lookupOperator(operator)?.params ?? [],
    }),
    [version]
  );

  const lineCount = useMemo(
    () => sourceCode.split("\n").filter((line) => line.trim().length > 0).length,
    [sourceCode]
  );

  const pushHistory = (line: string) => {
    setHistory((current) => {
      if (current[current.length - 1] === line) return current;
      return [...current, line].slice(-50);
    });
  };

  const showError = (text: string) => setMessage({ kind: "error", text });
  const showInfo = (text: string) => setMessage({ kind: "info", text });

  const submit = async () => {
    const raw = value.trim();
    if (raw.length === 0) return;
    pushHistory(raw);
    const parsed = parseLine(raw, parseOptions);

    if (parsed.kind === "empty") return;
    if (parsed.kind === "error") {
      showError(commandText(parsed.messageKey, parsed.vars));
      return;
    }

    if (parsed.kind === "dispatch") {
      const result = await commandRegistry.dispatch(parsed.commandId, { source: "line-editor" });
      const command = commandRegistry.get(parsed.commandId);
      const title = command ? commandText(command.titleKey) : parsed.commandId;
      if (result.outcome === "executed") {
        setValue("");
        showInfo(commandText("cmd.line.executed", { title }));
        onExecuted?.(commandText("cmd.line.executed", { title }));
      } else if (result.outcome === "pending") {
        showError(commandText("cmd.line.pending", { reason: result.reason ?? "" }));
      } else if (result.outcome === "disabled") {
        showError(commandText("cmd.line.disabled", { reason: result.reason ?? "" }));
      } else {
        showError(commandText("cmd.line.failed", { reason: result.reason ?? result.error ?? "" }));
      }
      return;
    }

    // DSL direct write — the planner refuses unknown/refused operators; the
    // source is only touched when the plan is valid.
    const outcome = await insertRawDslLine(raw);
    if (!outcome.ok) {
      showError(outcome.message ?? "");
      return;
    }
    const handle = outcome.plan?.handle ?? "";
    const operator = outcome.plan?.operator ?? parsed.operator;
    setValue("");
    const text = outcome.applied?.mock
      ? commandText("cmd.line.insertedMock", { handle, op: operator })
      : commandText("cmd.line.inserted", { handle, op: operator });
    showInfo(text);
    onExecuted?.(text);
  };

  const complete = () => {
    const result = getLineCompletions(value, completionData);
    if (result.candidates.length === 0) return;
    const sameContext = completion?.contextKey === result.contextKey;
    const index = sameContext ? (completion.index + 1) % result.candidates.length : 0;
    const nextValue = result.candidates[index];
    setValue(nextValue);
    setCompletion({ contextKey: result.contextKey, index });
    const more =
      result.candidates.length > 1
        ? commandText("cmd.line.completionMore", {
            index: index + 1,
            total: result.candidates.length,
          })
        : "";
    showInfo(`${commandText("cmd.line.completion", { value: result.labels[index] })}${more}`);
  };

  const walkHistory = (direction: -1 | 1) => {
    if (history.length === 0) return;
    const nextIndex =
      historyIndex < 0
        ? direction === -1
          ? history.length - 1
          : -1
        : Math.min(history.length - 1, Math.max(0, historyIndex + direction));
    if (nextIndex < 0) {
      setHistoryIndex(-1);
      setValue("");
      return;
    }
    setHistoryIndex(nextIndex);
    setValue(history[nextIndex]);
    showInfo(
      commandText("cmd.line.history", {
        index: nextIndex + 1,
        total: history.length,
        value: history[nextIndex],
      })
    );
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    switch (event.key) {
      case "Enter":
        event.preventDefault();
        void submit();
        return;
      case "Tab":
        event.preventDefault();
        complete();
        return;
      case "ArrowUp":
        event.preventDefault();
        walkHistory(-1);
        return;
      case "ArrowDown":
        event.preventDefault();
        walkHistory(1);
        return;
      case "Escape":
        event.preventDefault();
        setValue("");
        setMessage(null);
        setCompletion(null);
        setHistoryIndex(-1);
        return;
      default:
    }
  };

  const messageId = "line-editor-message";
  const stepLabel = commandText("cmd.line.stepLabel", { step: stepIndex + 1 });

  return (
    <div
      className={cn("pointer-events-auto relative w-[min(560px,100%)]", className)}
      data-testid="line-editor"
    >
      {message ? (
        <div
          id={messageId}
          role={message.kind === "error" ? "alert" : "status"}
          data-testid="line-editor-message"
          data-kind={message.kind}
          className={cn(
            "absolute bottom-full left-0 mb-1 max-w-full rounded-control border px-2 py-0.5",
            "text-caption2 shadow-popover",
            message.kind === "error"
              ? "border-status-red/40 bg-surface-1 text-status-red"
              : "border-separator bg-surface-1 text-ink-2"
          )}
        >
          {message.text}
        </div>
      ) : null}
      <div
        className={cn(
          "flex h-control-sm items-center gap-2 rounded-control border bg-surface-1/95 px-2",
          "shadow-control",
          focused ? "border-accent" : "border-border-strong"
        )}
      >
        <span aria-hidden className="font-mono text-caption2 text-ink-3">
          ›
        </span>
        <input
          ref={inputRef}
          type="text"
          value={value}
          aria-label={t("cmd.line.a11y")}
          aria-describedby={message ? messageId : undefined}
          placeholder={t("cmd.line.placeholder")}
          data-testid="line-editor-input"
          autoComplete="off"
          spellCheck={false}
          className="h-full min-w-0 flex-1 bg-transparent font-mono text-caption text-ink outline-none placeholder:text-ink-4"
          onChange={(event) => {
            setValue(event.target.value);
            setCompletion(null);
            setMessage(null);
          }}
          onKeyDown={onKeyDown}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
        />
        <span
          className="shrink-0 font-mono text-caption2 text-ink-3"
          data-testid="line-editor-meta"
        >
          {commandText("cmd.line.lines", { lines: lineCount })} · {stepLabel}
        </span>
      </div>
    </div>
  );
}
