/**
 * AETHER-CAD · Primitive library barrel
 * ============================================================================
 * Single import surface for every work package (G1…G6):
 *
 *   import { Button, Panel, NumberInput, StatusPill } from
 *     "../components/primitives";
 *
 * Rules:
 *  - feature code must not reach into individual primitive files,
 *  - every primitive here is controlled, keyboard operable and token-styled,
 *  - the contract types re-exported below are frozen (see design/contracts.ts).
 * ============================================================================
 */

/* ── foundations ─────────────────────────────────────────────────────────── */
export { Icon, ICON_SIZES } from "./Icon";
export type { IconProps, IconSize } from "./Icon";
export { Kbd } from "./Kbd";
export type { KbdProps } from "./Kbd";
export { cn } from "./cn";
export type { ClassValue } from "./cn";

/* ── actions ─────────────────────────────────────────────────────────────── */
export { Button } from "./Button";
export type { ButtonProps, ButtonSize, ButtonVariant } from "./Button";
export { IconButton } from "./IconButton";
export type { IconButtonProps, IconButtonSize, IconButtonVariant } from "./IconButton";
export { ToggleButton } from "./ToggleButton";
export type { ToggleButtonProps } from "./ToggleButton";

/* ── layout / chrome ─────────────────────────────────────────────────────── */
export { Panel } from "./Panel";
export type { PanelProps, PanelMaterial } from "./Panel";
export { SplitPane, ResizablePanel, ResizeHandle } from "./SplitPane";
export type {
  SplitPaneProps,
  SplitOrientation,
  ResizablePanelProps,
  ResizeHandleProps,
  PanelSide,
} from "./SplitPane";
export { Menu, MenuItem } from "./Menu";
export type { MenuProps, MenuItemDescriptor, MenuTriggerProps, MenuItemProps } from "./Menu";
export { Tabs, TabPanel } from "./Tabs";
export type { TabsProps, TabItem, TabPanelProps } from "./Tabs";

/* ── forms ───────────────────────────────────────────────────────────────── */
export { Field, describedBy } from "./Field";
export type { FieldProps } from "./Field";
export { NumberInput } from "./NumberInput";
export type { NumberInputProps } from "./NumberInput";
export { SliderField } from "./SliderField";
export type { SliderFieldProps } from "./SliderField";
export { Select } from "./Select";
export type { SelectProps, SelectOption } from "./Select";
export { Checkbox } from "./Checkbox";
export type { CheckboxProps } from "./Checkbox";
export { SegmentedControl } from "./SegmentedControl";
export type { SegmentedControlProps, SegmentedOption } from "./SegmentedControl";

/* ── floating layers ─────────────────────────────────────────────────────── */
export { Tooltip } from "./Tooltip";
export type { TooltipProps } from "./Tooltip";
export { Popover } from "./Popover";
export type { PopoverProps, PopoverTriggerProps } from "./Popover";
export { Dialog } from "./Dialog";
export type { DialogProps, DialogVariant, DialogSize } from "./Dialog";
export { ConfirmDialog } from "./ConfirmDialog";
export type { ConfirmDialogProps, ConfirmTone } from "./ConfirmDialog";

/* ── status / feedback ───────────────────────────────────────────────────── */
export { Badge } from "./Badge";
export type { BadgeProps, BadgeVariant } from "./Badge";
export { StatusPill } from "./StatusPill";
export type { StatusPillProps } from "./StatusPill";
export { Spinner } from "./Spinner";
export type { SpinnerProps } from "./Spinner";
export { Skeleton, SkeletonText } from "./Skeleton";
export type { SkeletonProps, SkeletonTextProps } from "./Skeleton";
export { EmptyState } from "./EmptyState";
export type { EmptyStateProps } from "./EmptyState";
export { ErrorState } from "./ErrorState";
export type { ErrorStateProps, ErrorStateTone } from "./ErrorState";
export { ToastProvider, ToastViewport, useToast } from "./Toast";
export type {
  ToastOptions,
  ToastRecord,
  ToastApi,
  ToastAction,
  ToastProviderProps,
  ToastViewportProps,
} from "./Toast";

/* ── data ────────────────────────────────────────────────────────────────── */
export { Table } from "./Table";
export type { TableProps, TableColumn, TableSort, SortDirection } from "./Table";
export { VirtualList } from "./VirtualList";
export type { VirtualListProps } from "./VirtualList";

/* ── formatting (frozen NumberFormatSpec entry point) ────────────────────── */
export {
  formatNumber,
  parseNumericInput,
  stepNumber,
  clampNumber,
  roundToPrecision,
  quantizeToStep,
  resolveNumberFormatSpec,
} from "./format";

/* ── re-exported frozen contracts (no redefinition allowed) ──────────────── */
export type {
  Density,
  Locale,
  NumberFormatSpec,
  NumberFormatter,
  ResolvedTheme,
  StatusKind,
  ThemeMode,
  ToastKind,
} from "../../design/contracts";
