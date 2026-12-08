/**
 * AETHER-CAD · Shell icon registry (WP-G1)
 * ============================================================================
 * The frozen contracts describe icons **by lucide name** (`PanelSlot.icon`,
 * `CommandDescriptor.icon`) so design-system types never import a concrete icon
 * component. The shell owns the name → component lookup here.
 *
 * Only icons that the shell actually needs are registered; an unknown name
 * resolves to `undefined` (callers render no icon rather than a wrong one).
 * ============================================================================
 */
import {
  Activity,
  AlignJustify,
  Box,
  Boxes,
  ChevronDown,
  ChevronUp,
  CircleDot,
  CircleHelp,
  ClipboardPaste,
  Cog,
  Command,
  Combine,
  Copy,
  CornerUpRight,
  Factory,
  FileOutput,
  FilePlus2,
  FileText,
  FileUp,
  FlipHorizontal2,
  FolderOpen,
  Gauge,
  Grid3X3,
  Info,
  Keyboard,
  Layers,
  ListTree,
  Maximize2,
  Monitor,
  Moon,
  MoreHorizontal,
  PackageOpen,
  PanelLeft,
  PanelLeftClose,
  PanelRight,
  PanelRightClose,
  Radius,
  RefreshCw,
  Ruler,
  Save,
  Scan,
  ScanSearch,
  Scissors,
  Search,
  Settings2,
  SlidersHorizontal,
  Spline,
  Sun,
  Undo2,
  Redo2,
  Waves,
  ZoomIn,
  ZoomOut,
  type LucideIcon,
} from "lucide-react";

/**
 * Name → component table. Keys are the lucide export names used in
 * `PanelSlot.icon` / `CommandDescriptor.icon` / the shell's own command catalog.
 */
const ICON_REGISTRY: Readonly<Record<string, LucideIcon>> = {
  Activity,
  AlignJustify,
  Box,
  Boxes,
  ChevronDown,
  ChevronUp,
  CircleDot,
  CircleHelp,
  ClipboardPaste,
  Cog,
  Command,
  Combine,
  Copy,
  CornerUpRight,
  Factory,
  FileOutput,
  FilePlus2,
  FileText,
  FileUp,
  FlipHorizontal2,
  FolderOpen,
  Gauge,
  Grid3X3,
  Info,
  Keyboard,
  Layers,
  ListTree,
  Maximize2,
  Monitor,
  Moon,
  MoreHorizontal,
  PackageOpen,
  PanelLeft,
  PanelLeftClose,
  PanelRight,
  PanelRightClose,
  Radius,
  RefreshCw,
  Ruler,
  Save,
  Scan,
  ScanSearch,
  Scissors,
  Search,
  Settings2,
  SlidersHorizontal,
  Spline,
  Sun,
  Undo2,
  Redo2,
  Waves,
  ZoomIn,
  ZoomOut,
};

/** Resolve a lucide name from a frozen contract descriptor. */
export function resolveIcon(name?: string): LucideIcon | undefined {
  if (!name) return undefined;
  return ICON_REGISTRY[name];
}

/** Every name the shell can resolve (tests / REPORT completeness). */
export function registeredIconNames(): readonly string[] {
  return Object.keys(ICON_REGISTRY);
}
