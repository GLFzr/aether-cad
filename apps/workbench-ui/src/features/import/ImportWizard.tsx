/**
 * AETHER-CAD · ImportWizard (WP-G6)
 * ============================================================================
 * File → matching kernel import endpoint → honest result summary.
 *
 * What the UI promises (and what it refuses to promise):
 *  - the four formats route to their real endpoints (`/api/import/stp|step`,
 *    `/api/import/dxf`, `/api/import/igs|iges`); the file bytes are the body,
 *  - a successful answer is a *summary*: STEP lands a real B-Rep handle (and
 *    clears the workspace source/snapshots, so there is **no editable feature
 *    tree**), DXF/IGES only produce a sketch-profile summary (`workspace_effect:
 *    none`) — both facts are stated in the result, per the 05 report,
 *  - a degraded answer keeps the kernel's `degraded_reason` verbatim (Z
 *    projection, type-126 not converted, bbox hull, ...),
 *  - a 422 refusal (non-OCCT STEP build / unsupported payload) is shown as
 *    "unsupported (reason)" with the workspace-unchanged guarantee — not as a
 *    crash; a genuinely unreadable file shows a copyable error.
 * ============================================================================
 */

import { useCallback, useMemo, useRef, useState } from "react";
import { Upload } from "lucide-react";
import {
  Badge,
  Button,
  ErrorState,
  Icon,
  Spinner,
  StatusPill,
  useToast,
} from "../../components/primitives";
import { cn } from "../../components/primitives/cn";
import {
  AetherError,
  describeAetherError,
  normalizeAetherError,
} from "../../api/errors";
import {
  createAetherApi,
  type AetherApi,
  type ImportDxfResult,
  type ImportIgesResult,
  type ImportStepResult,
} from "../../api/endpoints";
import { copyTextToClipboard } from "../../lib/clipboard";
import { useCadStore } from "../../store/cadStore";
import { recordDiagnostic } from "../diagnostics";
import { detectImportFormat, IMPORT_ACCEPT, type ImportFormat } from "./detect";
import { useImportMessages } from "./messages";
import { summarizeImport, type ImportSummary } from "./summarize";

/** Props of {@link ImportWizard}. */
export interface ImportWizardProps {
  /** Injected HTTP client (tests / embedders); defaults to the connected kernel. */
  readonly api?: AetherApi;
  readonly className?: string;
  /** Injected file reader (tests); defaults to `File.arrayBuffer()`. */
  readonly readFile?: (file: File) => Promise<Uint8Array>;
  /** Called after a successful import so the shell can refresh its workspace. */
  readonly onImported?: (
    format: ImportFormat,
    result: ImportStepResult | ImportDxfResult | ImportIgesResult
  ) => void;
}

type ImportPhase = "idle" | "reading" | "importing" | "success" | "refused" | "error";

interface ImportFailure {
  readonly error: AetherError;
  /** Raw response / reader detail, shown verbatim and copyable. */
  readonly detail: string;
  /** True for local validation/read errors (no kernel response exists). */
  readonly local: boolean;
}

interface ImportSuccess {
  readonly summary: ImportSummary;
  readonly fileName: string;
  readonly format: ImportFormat;
}

type ImportResult = ImportStepResult | ImportDxfResult | ImportIgesResult;

const FORMAT_LABEL: Readonly<Record<ImportFormat, "import.format.step" | "import.format.dxf" | "import.format.iges">> = {
  step: "import.format.step",
  dxf: "import.format.dxf",
  iges: "import.format.iges",
};

/** Read a browser `File` into bytes (FileReader fallback for older/jsdom). */
async function defaultReadFile(file: File): Promise<Uint8Array> {
  if (typeof file.arrayBuffer === "function") {
    return new Uint8Array(await file.arrayBuffer());
  }
  return new Promise<Uint8Array>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(new Uint8Array(reader.result as ArrayBuffer));
    reader.onerror = () => reject(reader.error ?? new Error("FileReader failed"));
    reader.readAsArrayBuffer(file);
  });
}

function localError(message: string, detail?: string): AetherError {
  return new AetherError({
    kind: "transport",
    message,
    detail,
    retryable: false,
    userMessageKey: "error.unknown",
    source: "feature",
  });
}

/** Three-step import surface: choose → read/send → honest summary. */
export function ImportWizard({ api, className, readFile, onImported }: ImportWizardProps) {
  const t = useImportMessages();
  const { toast } = useToast();
  const backendUrl = useCadStore((state) => state.backendUrl);
  const apiClient = useMemo(() => api ?? createAetherApi({ baseUrl: backendUrl }), [api, backendUrl]);
  const reader = readFile ?? defaultReadFile;

  const [phase, setPhase] = useState<ImportPhase>("idle");
  const [fileName, setFileName] = useState<string>("");
  const [success, setSuccess] = useState<ImportSuccess | null>(null);
  const [failure, setFailure] = useState<ImportFailure | null>(null);
  const [copied, setCopied] = useState(false);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const lastBytes = useRef<{ format: ImportFormat; bytes: Uint8Array; fileName: string } | null>(null);

  const reset = useCallback(() => {
    setPhase("idle");
    setSuccess(null);
    setFailure(null);
    setFileName("");
    setCopied(false);
    lastBytes.current = null;
    if (inputRef.current) inputRef.current.value = "";
  }, []);

  const runImport = useCallback(
    async (format: ImportFormat, bytes: Uint8Array, name: string) => {
      lastBytes.current = { format, bytes, fileName: name };
      setPhase("importing");
      setFailure(null);
      try {
        let result: ImportResult;
        if (format === "step") result = await apiClient.importStep(bytes);
        else if (format === "dxf") result = await apiClient.importDxf(bytes);
        else result = await apiClient.importIges(bytes);

        const summary = summarizeImport(format, result, t);
        setSuccess({ summary, fileName: name, format });
        setPhase("success");
        recordDiagnostic({
          source: "import",
          status: summary.status,
          severity: summary.status === "degraded" ? "warning" : "info",
          kind: "receipt",
          summary: `${t(FORMAT_LABEL[format])} · ${name}`,
          detail: summary.degradedReason
            ? `${t("import.result.degradedReason")}: ${summary.degradedReason}`
            : undefined,
          payload: {
            format,
            fileName: name,
            degraded: summary.degradedReason !== null,
            fields: summary.fields.map((item) => ({ key: item.key, value: item.value })),
            workspaceNote: summary.workspaceNote,
          },
        });
        toast({
          kind: summary.status === "degraded" ? "warning" : "success",
          title:
            summary.status === "degraded"
              ? t("import.toast.degraded")
              : t("import.toast.success"),
          description: name,
        });
        onImported?.(format, result);
      } catch (thrown) {
        const error = normalizeAetherError(thrown);
        setFailure({ error, detail: describeAetherError(error), local: false });
        setPhase(error.kind === "refused" ? "refused" : "error");
        toast({
          kind: error.kind === "refused" ? "warning" : "error",
          title:
            error.kind === "refused" ? t("import.toast.refused") : t("import.toast.error"),
          description: error.reason ?? error.message,
        });
      }
    },
    [apiClient, onImported, t, toast]
  );

  const handleFileChange = useCallback(
    async (file: File | null) => {
      setCopied(false);
      setSuccess(null);
      setFailure(null);
      if (!file) return;
      setFileName(file.name);
      const format = detectImportFormat(file.name);
      if (!format) {
        setPhase("error");
        setFailure({
          error: localError(t("import.unknownFormat", { name: file.name })),
          detail: t("import.unknownFormat", { name: file.name }),
          local: true,
        });
        toast({ kind: "error", title: t("import.toast.error"), description: file.name });
        return;
      }
      setPhase("reading");
      let bytes: Uint8Array;
      try {
        bytes = await reader(file);
      } catch (thrown) {
        const message = thrown instanceof Error ? thrown.message : String(thrown);
        const error = localError(t("import.readError", { message }));
        setPhase("error");
        setFailure({ error, detail: message, local: true });
        toast({ kind: "error", title: t("import.toast.error"), description: message });
        return;
      }
      await runImport(format, bytes, file.name);
    },
    [reader, runImport, t, toast]
  );

  const retryLastImport = useCallback(() => {
    const last = lastBytes.current;
    if (!last) {
      reset();
      return;
    }
    void runImport(last.format, last.bytes, last.fileName);
  }, [reset, runImport]);

  const handleCopy = useCallback(async () => {
    const payload =
      success !== null
        ? JSON.stringify(success.summary.raw, null, 2)
        : failure !== null
          ? failure.detail
          : "";
    const ok = await copyTextToClipboard(payload);
    setCopied(ok);
    toast({
      kind: ok ? "success" : "error",
      title: ok ? t("import.result.copied") : t("import.result.copyFailed"),
      description: fileName,
    });
  }, [success, failure, fileName, t, toast]);

  const busy = phase === "reading" || phase === "importing";

  return (
    <div
      data-testid="import-wizard"
      className={cn("flex h-full min-h-0 flex-col bg-surface-1", className)}
    >
      <div className="flex flex-col gap-1.5 px-5 py-2 hairline-b">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="text-headline text-ink">{t("import.title")}</h2>
          <span className="text-caption2 text-ink-3">{t("import.formats")}</span>
          <span className="flex-1" />
          <label
            className={cn(
              "hit-area relative inline-flex h-control items-center gap-1.5 rounded-control bg-fill px-2.5",
              "text-body text-ink shadow-control ring-1 ring-inset ring-border",
              "hover:bg-fill-hover active:bg-fill-press",
              busy ? "pointer-events-none opacity-40" : "cursor-pointer"
            )}
          >
            <Icon icon={Upload} size={16} />
            {t("import.choose")}
            <input
              ref={inputRef}
              type="file"
              accept={IMPORT_ACCEPT}
              data-testid="import-file-input"
              onChange={(event) => {
                const file = event.target.files?.[0] ?? null;
                // Allow choosing the same file twice.
                event.target.value = "";
                void handleFileChange(file);
              }}
              className="sr-only"
            />
          </label>
          {fileName.length > 0 ? (
            <span className="break-all font-mono text-caption text-ink-2">{fileName}</span>
          ) : null}
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-auto p-5">
        {phase === "idle" ? (
          <p className="text-footnote text-ink-3">{t("import.formats")}</p>
        ) : null}

        {busy ? (
          <div className="flex items-center gap-2" data-testid="import-busy">
            <Spinner label={phase === "reading" ? t("import.reading") : t("import.importing", { name: fileName })} />
            <span className="text-footnote text-ink-2">
              {phase === "reading" ? t("import.reading") : t("import.importing", { name: fileName })}
            </span>
          </div>
        ) : null}

        {phase === "refused" && failure ? (
          <div
            role="status"
            data-testid="import-refused"
            className="flex flex-col gap-1 rounded-panel bg-status-red/10 p-5"
          >
            <StatusPill
              status="refused"
              text={t("import.refused.title")}
              detail={failure.error.reason ?? failure.error.message}
            />
            <p className="text-footnote text-ink-2">{t("import.refused.description")}</p>
            <pre className="max-h-40 overflow-auto whitespace-pre-wrap break-words rounded-control bg-surface-3 p-2 font-mono text-caption2 text-ink-2">
              {failure.error.reason ?? failure.error.message}
              {failure.error.hint ? `\n${failure.error.hint}` : ""}
            </pre>
            <div className="flex items-center gap-2">
              <Button size="sm" variant="secondary" onClick={reset} data-testid="import-reset">
                {t("import.result.reset")}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void handleCopy()} data-testid="import-copy">
                {copied ? t("import.result.copied") : t("import.result.copy")}
              </Button>
            </div>
          </div>
        ) : null}

        {phase === "error" && failure ? (
          <ErrorState
            title={failure.local ? t("import.toast.error") : t("import.error.title")}
            description={t("import.error.description")}
            details={failure.detail}
            onRetry={lastBytes.current ? retryLastImport : undefined}
            actions={
              <>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => void handleCopy()}
                  data-testid="import-copy"
                >
                  {copied ? t("import.result.copied") : t("import.result.copy")}
                </Button>
                <Button size="sm" variant="ghost" onClick={reset} data-testid="import-reset">
                  {t("import.result.reset")}
                </Button>
              </>
            }
          />
        ) : null}

        {phase === "success" && success ? (
          <section className="flex flex-col gap-2" data-testid="import-result">
            <div className="flex flex-wrap items-center gap-2">
              <StatusPill
                status={success.summary.status}
                text={
                  success.summary.status === "degraded"
                    ? t("import.toast.degraded")
                    : t("import.toast.success")
                }
                detail={success.summary.degradedReason ?? undefined}
              />
              <Badge variant="accent" size="sm">
                {t(FORMAT_LABEL[success.format])}
              </Badge>
              <span className="break-all font-mono text-caption text-ink-2">{success.fileName}</span>
            </div>

            {success.summary.degradedReason ? (
              <div
                className="rounded-card bg-status-orange/10 p-2"
                data-testid="import-degraded-reason"
              >
                <p className="text-caption text-status-orange">
                  {t("import.result.degradedReason")}
                </p>
                <p className="break-words text-caption text-ink-2">
                  {success.summary.degradedReason}
                </p>
              </div>
            ) : null}

            {success.summary.workspaceNote ? (
              <p className="text-caption text-ink-2" data-testid="import-workspace-effect">
                {t(`import.result.workspace.${success.summary.workspaceNote}`)}
              </p>
            ) : null}

            <dl className="grid grid-cols-2 gap-x-3 gap-y-1" data-testid="import-fields">
              {success.summary.fields.map((item) => (
                <div key={item.key} className="min-w-0">
                  <dt className="text-caption2 text-ink-3">{t(item.labelKey)}</dt>
                  <dd
                    className="break-words font-mono text-caption text-ink"
                    data-testid={`import-field-${item.key}`}
                  >
                    {item.value}
                  </dd>
                </div>
              ))}
            </dl>

            {success.summary.skipped.length > 0 ? (
              <div data-testid="import-skipped">
                <p className="text-caption text-ink-3">{t("import.result.skipped")}</p>
                <ul className="list-disc pl-5">
                  {success.summary.skipped.map((item) => (
                    <li key={item} className="break-words text-caption text-ink-2">
                      {item}
                    </li>
                  ))}
                </ul>
              </div>
            ) : null}

            {success.summary.notes.map((note) => (
              <p key={note} className="text-caption2 text-ink-3">
                {t(note)}
              </p>
            ))}

            <div className="flex items-center gap-2">
              <Button size="sm" variant="secondary" onClick={reset} data-testid="import-reset">
                {t("import.result.reset")}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void handleCopy()} data-testid="import-copy">
                {copied ? t("import.result.copied") : t("import.result.copy")}
              </Button>
            </div>
          </section>
        ) : null}
      </div>
    </div>
  );
}

/** Detect + summarize are exported for integration tests of the wizard flow. */
export { detectImportFormat, summarizeImport };
