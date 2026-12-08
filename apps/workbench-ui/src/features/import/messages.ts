/**
 * AETHER-CAD · import wizard messages (WP-G6, feature-local i18n)
 *
 * G0 froze `src/i18n/**`; these keys live with the WP-G6 panels until the Lead
 * merges them into the global table (see WP-G6 REPORT §⑪). `en` is a typed full
 * mirror, so a missing translation is a compile error.
 */
import { createFeatureMessages } from "../../lib/featureMessages";

const zh = {
  "import.title": "导入向导",
  "import.choose": "选择文件",
  "import.formats": "接受 .stp / .step / .igs / .iges / .dxf；文件字节直接发送到内核对应导入端点。",
  "import.reading": "正在读取文件…",
  "import.importing": "正在导入 {name}…",
  "import.unknownFormat": "不支持的文件类型：{name}。接受 .stp / .step / .igs / .iges / .dxf。",
  "import.readError": "读取文件失败：{message}",

  "import.format.step": "STEP",
  "import.format.dxf": "DXF",
  "import.format.iges": "IGES",

  "import.result.title": "导入结果",
  "import.result.file": "文件",
  "import.result.format": "格式",
  "import.result.status": "状态",
  "import.result.degradedReason": "降级原因（内核声明）",
  "import.result.schema": "实测 schema",
  "import.result.representation": "表示",
  "import.result.honesty": "导入仅提供摘要：本面板不生成可编辑几何。",
  "import.result.honestyStep":
    "STEP 在 OCCT 构建下产生真实 B-Rep 句柄（可测量/可导出）；但导入会清空源码与构造快照，因此没有可编辑特征树。",
  "import.result.honestyProfile":
    "DXF/IGES 只返回草图 profile 摘要（不分配实体句柄、不替换活动实体），因此不能直接拉伸建模。",
  "import.result.workspace.none": "工作区未修改（仅返回草图 profile 摘要）",
  "import.result.workspace.activated": "已激活为当前实体（构造快照与源码被清空）",
  "import.result.workspace.importedOnly": "已导入句柄但未激活工作区",
  "import.result.unmatched": "未匹配 / 未转换项",
  "import.result.skipped": "跳过项",
  "import.result.copy": "复制原始响应",
  "import.result.copied": "已复制原始响应",
  "import.result.copyFailed": "复制失败（剪贴板不可用）",
  "import.result.reset": "重新选择",

  "import.fields.handle": "句柄",
  "import.fields.payloadBytes": "文件字节",
  "import.fields.schemaDeclaration": "文件声明",
  "import.fields.volume": "体积",
  "import.fields.surfaceArea": "表面积",
  "import.fields.bbox": "包围盒",
  "import.fields.centroid": "质心",
  "import.fields.watertight": "水密",
  "import.fields.faces": "面数",
  "import.fields.edges": "边数",
  "import.fields.edgesUnavailable": "边元数据不可用",
  "import.fields.accuracy": "精度口径",
  "import.fields.activated": "已激活",
  "import.fields.profileCount": "profile 数",
  "import.fields.regionCount": "外区数",
  "import.fields.holeCount": "孔数",
  "import.fields.area": "面积",
  "import.fields.perimeter": "周长",
  "import.fields.extrusionProfiles": "可拉伸 profile 数",
  "import.fields.entityCounts": "实体计数",
  "import.fields.layerCounts": "图层计数",
  "import.fields.acadVersion": "DXF 版本",
  "import.fields.sourceUnits": "源单位",
  "import.fields.lengthScale": "长度换算到 mm",
  "import.fields.curveCount": "曲线数",
  "import.fields.lineCount": "直线",
  "import.fields.arcCount": "圆弧",
  "import.fields.nurbsCount": "B-spline（type 126，计数但不转换）",
  "import.fields.transformed": "应用变换的曲线",
  "import.fields.closedLoops": "闭合环",
  "import.fields.planarProfile": "平面 profile",
  "import.fields.totalLength": "总长度",
  "import.fields.bboxControlPolygon": "包围盒含控制多边形",
  "import.fields.declarationMismatch": "声明不一致",
  "import.fields.outOfPlane": "Z 投影实体数",
  "import.fields.duplicateSegments": "重复线段",

  "import.value.none": "—",
  "import.value.yes": "是",
  "import.value.no": "否",

  "import.refused.title": "内核显式拒绝导入",
  "import.refused.description": "这是「不支持」而不是崩溃：内核给出了原因，工作区未被修改。",
  "import.error.title": "导入失败",
  "import.error.description": "文件无法被读取或解析；原始错误如下（可复制）。",

  "import.toast.success": "导入完成",
  "import.toast.degraded": "导入完成（有降级）",
  "import.toast.refused": "不支持（已说明原因）",
  "import.toast.error": "导入失败",
} as const;

const en: Record<keyof typeof zh, string> = {
  "import.title": "Import wizard",
  "import.choose": "Choose file",
  "import.formats":
    "Accepts .stp / .step / .igs / .iges / .dxf; the file bytes are sent directly to the matching kernel import endpoint.",
  "import.reading": "Reading the file…",
  "import.importing": "Importing {name}…",
  "import.unknownFormat": "Unsupported file type: {name}. Accepts .stp / .step / .igs / .iges / .dxf.",
  "import.readError": "Could not read the file: {message}",

  "import.format.step": "STEP",
  "import.format.dxf": "DXF",
  "import.format.iges": "IGES",

  "import.result.title": "Import result",
  "import.result.file": "File",
  "import.result.format": "Format",
  "import.result.status": "Status",
  "import.result.degradedReason": "Degraded reason (declared by the kernel)",
  "import.result.schema": "Measured schema",
  "import.result.representation": "Representation",
  "import.result.honesty": "Import yields a summary only: this panel does not create editable geometry.",
  "import.result.honestyStep":
    "Under the OCCT build STEP produces a real B-Rep handle (measurable/exportable); but importing clears the source and constructive snapshots, so there is no editable feature tree.",
  "import.result.honestyProfile":
    "DXF/IGES return only a sketch-profile summary (no solid handle, no active-body replacement), so they cannot be extruded directly.",
  "import.result.workspace.none": "Workspace untouched (sketch-profile summary only)",
  "import.result.workspace.activated": "Activated as the current solid (source and snapshots cleared)",
  "import.result.workspace.importedOnly": "Handle imported but the workspace was not activated",
  "import.result.unmatched": "Unmatched / not converted",
  "import.result.skipped": "Skipped",
  "import.result.copy": "Copy raw response",
  "import.result.copied": "Raw response copied",
  "import.result.copyFailed": "Copy failed (clipboard unavailable)",
  "import.result.reset": "Choose another file",

  "import.fields.handle": "Handle",
  "import.fields.payloadBytes": "File bytes",
  "import.fields.schemaDeclaration": "File declaration",
  "import.fields.volume": "Volume",
  "import.fields.surfaceArea": "Surface area",
  "import.fields.bbox": "Bounding box",
  "import.fields.centroid": "Centroid",
  "import.fields.watertight": "Watertight",
  "import.fields.faces": "Faces",
  "import.fields.edges": "Edges",
  "import.fields.edgesUnavailable": "Edge metadata unavailable",
  "import.fields.accuracy": "Accuracy basis",
  "import.fields.activated": "Activated",
  "import.fields.profileCount": "Profile count",
  "import.fields.regionCount": "Outer regions",
  "import.fields.holeCount": "Holes",
  "import.fields.area": "Area",
  "import.fields.perimeter": "Perimeter",
  "import.fields.extrusionProfiles": "Extrudable profiles",
  "import.fields.entityCounts": "Entity counts",
  "import.fields.layerCounts": "Layer counts",
  "import.fields.acadVersion": "DXF version",
  "import.fields.sourceUnits": "Source units",
  "import.fields.lengthScale": "Length scale to mm",
  "import.fields.curveCount": "Curves",
  "import.fields.lineCount": "Lines",
  "import.fields.arcCount": "Arcs",
  "import.fields.nurbsCount": "B-splines (type 126, counted but not converted)",
  "import.fields.transformed": "Transformed curves",
  "import.fields.closedLoops": "Closed loops",
  "import.fields.planarProfile": "Planar profile",
  "import.fields.totalLength": "Total length",
  "import.fields.bboxControlPolygon": "Bounding box includes control polygons",
  "import.fields.declarationMismatch": "Declaration mismatch",
  "import.fields.outOfPlane": "Z-projected entities",
  "import.fields.duplicateSegments": "Duplicate segments",

  "import.value.none": "—",
  "import.value.yes": "yes",
  "import.value.no": "no",

  "import.refused.title": "The kernel explicitly refused the import",
  "import.refused.description":
    "This is 'unsupported', not a crash: the kernel gave a reason and the workspace was not modified.",
  "import.error.title": "Import failed",
  "import.error.description": "The file could not be read or parsed; the original error is shown below (copyable).",

  "import.toast.success": "Import complete",
  "import.toast.degraded": "Import complete (with a disclosed degradation)",
  "import.toast.refused": "Unsupported (reason given)",
  "import.toast.error": "Import failed",
};

export const { useMessages: useImportMessages, messageFor: importMessageFor } =
  createFeatureMessages(zh, en);

/** Message keys of the import wizard. */
export type ImportMessageKey = keyof typeof zh;
