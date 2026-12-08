/**
 * AETHER-CAD · delivery centre messages (WP-G6, feature-local i18n)
 *
 * G0 froze `src/i18n/**`; these keys live with the WP-G6 panels until the Lead
 * merges them into the global table (see WP-G6 REPORT §⑪). `en` is a typed full
 * mirror, so a missing translation is a compile error.
 */
import { createFeatureMessages } from "../../lib/featureMessages";

const zh = {
  "delivery.title": "导出中心",
  "delivery.source.bundle": "数据来源：MCP aether_export_manufacturing_bundle",
  "delivery.source.drawing": "图纸前置：POST /api/drawing/summary",
  "delivery.probing": "正在探测导出通道与句柄归属…",
  "delivery.refresh": "重新探测",
  "delivery.probedAt": "探测时间 {time}",
  "delivery.probe.cached": "本会话记忆：几何与参数未变化，复用上次探测结果。",
  "delivery.sessionMemory": "探测结果按几何版本记忆在本次会话内；几何变化（求值/导入）会自动重新探测。",
  "delivery.legend": "四态口径：可用 / 已降级 / 不支持（带原因）/ 未探测。不支持不是崩溃，按钮会禁用并显示内核原因。",

  "delivery.probe.error.title": "导出可用性探测失败",
  "delivery.probe.error.description": "无法从内核读取导出通道状态；不做乐观启用，失败就显示失败。",
  "delivery.probe.error.retry": "重试探测",

  "delivery.blocked.noSolid": "当前没有已求值实体：先求值或导入一个模型，再导出。",
  "delivery.blocked.mock": "离线 Mock 模式：没有内核导出通道，导出不可用（本面板不伪造文件）。",
  "delivery.blocked.transport": "内核不可达：{message}",
  "delivery.blocked.kernel": "内核拒绝该操作",
  "delivery.unknown.emptyChannel": "内核未返回该通道字节，也未说明原因（状态按未知处理）。",
  "delivery.unknown.channel": "该通道尚未探测",

  "delivery.params.title": "导出参数",
  "delivery.params.source": "参数来自 tools/list 的 inputSchema（真实请求字段）",
  "delivery.params.toolSchemaUnavailable": "tools/list 不可用：参数区只显示接口已知字段，不编造 schema。",
  "delivery.params.partName": "零件名 / 文件名前缀",
  "delivery.params.partNameHint": "只影响导出文件命名（part_name 字段），不改变几何。",
  "delivery.params.ap242": "请求 AP242（use_ap242）",
  "delivery.params.ap242Hint": "只是请求：回执显示文件自身实测的 FILE_SCHEMA；请求与实测不一致会显式标注。",
  "delivery.params.precision": "精度",
  "delivery.params.precisionNotDeclared":
    "导出接口的 inputSchema 未声明精度参数，因此在 UI 中不可调（不提供假精度滑杆）。",
  "delivery.params.precisionUnwired":
    "inputSchema 声明了 precision 参数，但本面板尚未接线：不显示、不伪装已生效。",

  "delivery.item.export": "导出",
  "delivery.item.exporting": "导出中…",
  "delivery.reason.kernel": "内核原因：{reason}",
  "delivery.reason.hint": "建议：{hint}",

  "delivery.receipt.title": "导出回执",
  "delivery.receipt.empty": "本次会话还没有导出回执。",
  "delivery.receipt.latest": "最近回执",
  "delivery.receipt.history": "本次会话回执（{count}）",
  "delivery.receipt.filename": "文件名",
  "delivery.receipt.bytes": "字节数",
  "delivery.receipt.schema": "实测 schema",
  "delivery.receipt.schemaNone": "无（该格式没有 schema 声明）",
  "delivery.receipt.schemaError": "schema 无法实测",
  "delivery.receipt.channel": "通道",
  "delivery.receipt.duration": "耗时",
  "delivery.receipt.partName": "零件名",
  "delivery.receipt.requested": "schema 请求",
  "delivery.receipt.requestedAp242": "AP242（use_ap242=true）",
  "delivery.receipt.requestedNotApplicable": "该路由不接受 schema 请求",
  "delivery.receipt.mismatch": "请求的 schema ≠ 文件实测 schema",
  "delivery.receipt.mismatchDetail": "请求 AP242，实测 {schema}",
  "delivery.receipt.source.mcp": "MCP 工具回执",
  "delivery.receipt.source.http": "HTTP 路由（客户端实测字节）",
  "delivery.receipt.pmi": "PMI 实体",
  "delivery.receipt.downloaded": "已触发浏览器下载",
  "delivery.receipt.downloadUnavailable": "当前环境不支持浏览器下载（回执仍然有效）",
  "delivery.receipt.copy": "复制回执",
  "delivery.receipt.copied": "已复制回执",
  "delivery.receipt.copyFailed": "复制失败（剪贴板不可用）",

  "delivery.toast.success": "导出完成",
  "delivery.toast.refused": "不支持（已说明原因）",
  "delivery.toast.error": "导出失败",
  "delivery.toast.probeFailed": "导出通道探测失败",

  "delivery.error.title": "导出失败",
  "delivery.error.description": "内核给出的错误原文如下；refused（不支持）不会作为崩溃对待。",

  "delivery.kind.stp": "STEP",
  "delivery.kind.igs": "IGES",
  "delivery.kind.stl": "STL",
  "delivery.kind.drawing_dxf": "图纸 DXF",
  "delivery.preview.label": "预览",
  "delivery.preview.aria": "预览内核返回的 SVG 图纸",
  "delivery.preview.note": "预览即内核返回的 SVG 原始字节（与下载文件一致，未做二次渲染）。",
  "delivery.preview.alt": "图纸预览",
  "delivery.preview.loading": "正在从内核读取 SVG…",
  "delivery.kind.drawing_svg": "图纸 SVG",
  "delivery.kind.hlr_svg": "HLR SVG",
  "delivery.kind.hlr_dxf": "HLR DXF",
  "delivery.kind.drawing_summary": "图纸摘要 JSON",
  "delivery.kindDesc.stp": "STEP 文件；回执展示文件实测 FILE_SCHEMA",
  "delivery.kindDesc.igs": "仅 analytic 句柄可用；OCCT 句柄会返回拒绝原因",
  "delivery.kindDesc.stl": "ASCII STL，来自交付网格",
  "delivery.kindDesc.drawing_dxf": "参数化工程图 DXF（需 @param / 草图尺寸源）",
  "delivery.kindDesc.drawing_svg": "参数化工程图 SVG（同图纸前置条件）",
  "delivery.kindDesc.hlr_svg": "HLR 三视图 SVG（仅 analytic 句柄）",
  "delivery.kindDesc.hlr_dxf": "HLR 三视图 DXF（仅 analytic 句柄）",
  "delivery.kindDesc.drawing_summary": "图纸元数据 JSON（尺寸残差 / 未匹配项）",
} as const;

const en: Record<keyof typeof zh, string> = {
  "delivery.title": "Export centre",
  "delivery.source.bundle": "Source: MCP aether_export_manufacturing_bundle",
  "delivery.source.drawing": "Drawing preconditions: POST /api/drawing/summary",
  "delivery.probing": "Probing export channels and handle ownership…",
  "delivery.refresh": "Probe again",
  "delivery.probedAt": "Probed at {time}",
  "delivery.probe.cached": "Session memory: geometry and parameters unchanged; reusing the last probe.",
  "delivery.sessionMemory":
    "Probe results are remembered for this session per geometry revision; a geometry change (evaluate/import) re-probes automatically.",
  "delivery.legend":
    "Four-state vocabulary: available / degraded / unsupported (with reason) / not probed. Unsupported is not a crash — the button is disabled and the kernel's reason is shown.",

  "delivery.probe.error.title": "Export availability probe failed",
  "delivery.probe.error.description":
    "The export channel state could not be read from the kernel. Nothing is optimistically enabled; a failure is shown as a failure.",
  "delivery.probe.error.retry": "Retry probe",

  "delivery.blocked.noSolid": "There is no evaluated solid yet: evaluate or import a model before exporting.",
  "delivery.blocked.mock":
    "Offline mock mode: there is no kernel export channel, so exporting is unavailable (this panel does not fabricate files).",
  "delivery.blocked.transport": "Kernel unreachable: {message}",
  "delivery.blocked.kernel": "The kernel refused this operation",
  "delivery.unknown.emptyChannel":
    "The kernel returned no bytes for this channel and gave no reason (reported as unknown).",
  "delivery.unknown.channel": "This channel has not been probed yet",

  "delivery.params.title": "Export parameters",
  "delivery.params.source": "Parameters come from the tools/list inputSchema (real request fields)",
  "delivery.params.toolSchemaUnavailable":
    "tools/list unavailable: only the known interface fields are shown; no schema is invented.",
  "delivery.params.partName": "Part name / filename prefix",
  "delivery.params.partNameHint": "Only affects the exported file naming (part_name); it never changes geometry.",
  "delivery.params.ap242": "Request AP242 (use_ap242)",
  "delivery.params.ap242Hint":
    "This is only a request: the receipt shows the FILE_SCHEMA the file really declares, and a mismatch is labelled explicitly.",
  "delivery.params.precision": "Precision",
  "delivery.params.precisionNotDeclared":
    "The export tool's inputSchema declares no precision parameter, so it is not adjustable here (no fake precision slider).",
  "delivery.params.precisionUnwired":
    "The inputSchema declares a precision parameter, but this panel has not wired it: it is neither shown nor pretended to be applied.",

  "delivery.item.export": "Export",
  "delivery.item.exporting": "Exporting…",
  "delivery.reason.kernel": "Kernel reason: {reason}",
  "delivery.reason.hint": "Hint: {hint}",

  "delivery.receipt.title": "Export receipt",
  "delivery.receipt.empty": "No export receipts in this session yet.",
  "delivery.receipt.latest": "Latest receipt",
  "delivery.receipt.history": "Receipts this session ({count})",
  "delivery.receipt.filename": "Filename",
  "delivery.receipt.bytes": "Bytes",
  "delivery.receipt.schema": "Measured schema",
  "delivery.receipt.schemaNone": "none (this format declares no schema)",
  "delivery.receipt.schemaError": "schema could not be measured",
  "delivery.receipt.channel": "Channel",
  "delivery.receipt.duration": "Duration",
  "delivery.receipt.partName": "Part name",
  "delivery.receipt.requested": "Schema request",
  "delivery.receipt.requestedAp242": "AP242 (use_ap242=true)",
  "delivery.receipt.requestedNotApplicable": "this route takes no schema request",
  "delivery.receipt.mismatch": "Requested schema ≠ measured file schema",
  "delivery.receipt.mismatchDetail": "requested AP242, file declares {schema}",
  "delivery.receipt.source.mcp": "MCP tool receipt",
  "delivery.receipt.source.http": "HTTP route (client-measured bytes)",
  "delivery.receipt.pmi": "PMI entities",
  "delivery.receipt.downloaded": "Browser download triggered",
  "delivery.receipt.downloadUnavailable": "This environment cannot trigger a browser download (the receipt is still valid)",
  "delivery.receipt.copy": "Copy receipt",
  "delivery.receipt.copied": "Receipt copied",
  "delivery.receipt.copyFailed": "Copy failed (clipboard unavailable)",

  "delivery.toast.success": "Export complete",
  "delivery.toast.refused": "Unsupported (reason given)",
  "delivery.toast.error": "Export failed",
  "delivery.toast.probeFailed": "Export channel probe failed",

  "delivery.error.title": "Export failed",
  "delivery.error.description":
    "The kernel's own error text is quoted below; a refused (unsupported) answer is not treated as a crash.",

  "delivery.kind.stp": "STEP",
  "delivery.kind.igs": "IGES",
  "delivery.kind.stl": "STL",
  "delivery.kind.drawing_dxf": "Drawing DXF",
  "delivery.preview.label": "Preview",
  "delivery.preview.aria": "Preview the SVG drawing returned by the kernel",
  "delivery.preview.note": "The preview is the kernel's own SVG bytes (identical to the download, no re-rendering).",
  "delivery.preview.alt": "Drawing preview",
  "delivery.preview.loading": "Reading SVG from the kernel…",
  "delivery.kind.drawing_svg": "Drawing SVG",
  "delivery.kind.hlr_svg": "HLR SVG",
  "delivery.kind.hlr_dxf": "HLR DXF",
  "delivery.kind.drawing_summary": "Drawing summary JSON",
  "delivery.kindDesc.stp": "STEP file; the receipt shows the measured FILE_SCHEMA",
  "delivery.kindDesc.igs": "Analytic-owned handles only; an OCCT handle returns a refusal reason",
  "delivery.kindDesc.stl": "ASCII STL from the delivery mesh",
  "delivery.kindDesc.drawing_dxf": "Parametric drawing DXF (needs a @param / sketch dimension source)",
  "delivery.kindDesc.drawing_svg": "Parametric drawing SVG (same preconditions)",
  "delivery.kindDesc.hlr_svg": "HLR three-view SVG (analytic-owned handles only)",
  "delivery.kindDesc.hlr_dxf": "HLR three-view DXF (analytic-owned handles only)",
  "delivery.kindDesc.drawing_summary": "Drawing metadata JSON (dimension residuals / unmatched seeds)",
};

export const { useMessages: useDeliveryMessages, messageFor: deliveryMessageFor } =
  createFeatureMessages(zh, en);

/** Message keys of the delivery centre. */
export type DeliveryMessageKey = keyof typeof zh;
