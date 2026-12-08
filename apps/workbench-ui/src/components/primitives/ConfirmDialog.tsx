/**
 * AETHER-CAD · ConfirmDialog
 * ---------------------------------------------------------------------------
 * Blocking confirmation for dangerous operations (delete feature, overwrite,
 * import replacement — 03 §6.4). The primary action is never the destructive
 * one for neutral confirmations; for destructive confirmations it is rendered
 * with the destructive variant and the cancel action keeps initial focus.
 */
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

/** Tone of the confirm action. */
export type ConfirmTone = "default" | "destructive";

/** Props for {@link ConfirmDialog}. */
export interface ConfirmDialogProps {
  readonly open: boolean;
  readonly title: string;
  readonly description?: string;
  readonly confirmLabel?: string;
  readonly cancelLabel?: string;
  readonly tone?: ConfirmTone;
  readonly onConfirm: () => void;
  readonly onCancel: () => void;
  /** Disables the actions and shows the spinner while the action runs. */
  readonly busy?: boolean;
  readonly children?: ReactNode;
}

/** Modal confirmation with explicit confirm/cancel semantics. */
export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel,
  cancelLabel,
  tone = "default",
  onConfirm,
  onCancel,
  busy = false,
  children,
}: ConfirmDialogProps) {
  const t = useT();

  return (
    <Dialog
      open={open}
      onClose={onCancel}
      title={title}
      description={description}
      size="sm"
      footer={
        <>
          <Button variant="secondary" size="md" onClick={onCancel} disabled={busy}>
            {cancelLabel ?? t("common.cancel")}
          </Button>
          <Button
            variant={tone === "destructive" ? "destructive" : "primary"}
            size="md"
            onClick={onConfirm}
            loading={busy}
          >
            {confirmLabel ?? t("common.confirm")}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  );
}
