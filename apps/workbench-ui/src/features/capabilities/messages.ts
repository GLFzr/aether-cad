/**
 * AETHER-CAD · capabilities panel messages (WP-G6, feature-local i18n)
 *
 * G0 froze `src/i18n/**`; these keys live with the WP-G6 panels until the Lead
 * merges them into the global table (see WP-G6 REPORT §⑪). `en` is a typed full
 * mirror, so a missing translation is a compile error.
 */
import { createFeatureMessages } from "../../lib/featureMessages";

const zh = {
  "capabilities.title": "能力清单",
  "capabilities.subtitle": "把内核真实能做的事接进来：工具清单来自服务端实时响应，不做本地硬编码。",

  "capabilities.source.live": "服务端实时 tools/list",
  "capabilities.source.detail": "协议 {protocol} · 服务端 {server}",
  "capabilities.source.count": "{count} 个工具",

  "capabilities.health.label": "内核健康",
  "capabilities.health.ok": "status {status} · kernel {kernel}",
  "capabilities.health.failed": "健康探测失败（工具清单仍以 tools/list 为准）",

  "capabilities.build.note":
    "构建语义（静态说明，非实时探测）：产品默认构建为 OCCT；analytic 是 --no-default-features 的库级路径，二者能力不可混用（CAPABILITY_SCOPE.md）。/api/health 只返回 status 与 kernel，不携带构建类型或版本，因此本面板不推断「当前是哪种构建」。",
  "capabilities.declared": "仅声明",
  "capabilities.declared.detail": "tools/list 声明该工具存在；单项运行时能力未逐项调用，状态为未知。",
  "capabilities.legend":
    "六态口径（plan C12 / 05 §0.1）：live 实测可用 / degraded 有降级 / refused 不支持（带原因）/ library-only 仅库级（产品不可达）/ absent 未实现 / unknown 未结算。本面板只实测了连接与清单，单项工具状态为 unknown；下方静态边界条目为 library-only / absent。",
  "capabilities.boundary.title": "已知能力边界（静态说明）",
  "capabilities.boundary.note":
    "来源：docs/evidence/gui_research/05_kernel_capability_matrix.md §4–§6 的静态调研证据（非 tools/list 实时响应）。这些条目不是 MCP 工具，不会被调用。",
  "capabilities.boundary.layer.library-only": "仅库级：有实现与测试，但产品 HTTP / MCP 不可达。",
  "capabilities.boundary.layer.absent": "未实现：代码层不存在，不得用 refused / unknown 冒充。",
  "capabilities.boundary.evidence": "依据：{evidence}",
  "capabilities.boundary.fea.detail":
    "aether-fea 未链接进 app/mcp，且 D-044 禁止产品 FEA 入口；真 B-Rep 网格 FEA 只能库级使用。",
  "capabilities.boundary.assembly.detail":
    "build_assembly / generate_bom / interference_report / dof_solver 均在 aether-assembly 库内；/api/evaluate 显式拒绝装配声明，产品无装配/BOM/干涉入口。",
  "capabilities.boundary.standards.detail":
    "aether-standards 库有 63 行标准件；产品 MCP 目录只有 29 行（aether_search_standard_parts），库未接入。",
  "capabilities.boundary.sheetmetal.detail":
    "钣金展开/折弯仅有库 API 且限定单直折弯；/api/export/dxf 的 sheetmetal_dxf 通道恒为空，产品不可达。",
  "capabilities.boundary.mcp-resources.detail":
    "MCP server 只实现 resources/list 与 prompts/list；全仓无 resources/read 与 prompts/get 分支，声明了却读不到。",
  "capabilities.boundary.3dxml.detail": "3DXML / Parasolid / JT / OBJ 在仓库中没有任何实现，不做按钮。",
  "capabilities.boundary.measure.detail":
    "kernel trait 没有面/边测量 API（仅 MCP 点对点距离 aether_measure_spatial_distance）；面-面距离、夹角、半径测量未实现。",

  "capabilities.search.placeholder": "搜索工具名 / 描述 / 参数",
  "capabilities.search.label": "搜索工具",
  "capabilities.category.all": "全部",
  "capabilities.category.modeling": "建模",
  "capabilities.category.inspection": "检查",
  "capabilities.category.delivery": "交付",
  "capabilities.category.assembly": "装配",
  "capabilities.category.reverse": "逆向",
  "capabilities.category.utility": "辅助",

  "capabilities.group.count": "{count} 个",
  "capabilities.tool.required": "必填",
  "capabilities.tool.noRequired": "无必填参数",
  "capabilities.tool.expand": "展开参数表",
  "capabilities.tool.collapse": "收起参数表",
  "capabilities.tool.paramsTitle": "参数表（只读，来自 inputSchema）",
  "capabilities.tool.schemaSource": "inputSchema 来源：服务端 tools/list；本面板不推导、不补全参数。",
  "capabilities.column.param": "参数",
  "capabilities.column.type": "类型",
  "capabilities.column.required": "必填",
  "capabilities.column.description": "说明",
  "capabilities.param.yes": "是",
  "capabilities.param.no": "否",
  "capabilities.param.noDescription": "（服务端未提供说明）",

  "capabilities.empty.title": "没有匹配的工具",
  "capabilities.empty.description": "调整搜索词或分面筛选。",
  "capabilities.error.title": "能力清单加载失败",
  "capabilities.error.description": "无法从 /api/mcp 读取 tools/list。能力清单不做本地硬编码回退，失败就显示失败。",
  "capabilities.error.retry": "重试",
  "capabilities.refresh": "刷新清单",
  "capabilities.loading": "正在读取服务端能力清单…",
} as const;

const en: Record<keyof typeof zh, string> = {
  "capabilities.title": "Capabilities",
  "capabilities.subtitle":
    "Wire the UI to what the kernel really does: the tool list comes from the live server response, never a hardcoded table.",

  "capabilities.source.live": "Live server tools/list",
  "capabilities.source.detail": "protocol {protocol} · server {server}",
  "capabilities.source.count": "{count} tools",

  "capabilities.health.label": "Kernel health",
  "capabilities.health.ok": "status {status} · kernel {kernel}",
  "capabilities.health.failed": "Health probe failed (the tool list still comes from tools/list)",

  "capabilities.build.note":
    "Build semantics (static note, not a live probe): the product default build is OCCT; analytic is the library-level --no-default-features path and the two capability sets must not be mixed (CAPABILITY_SCOPE.md). /api/health returns only status and kernel — no build type or version — so this panel does not infer which build is running.",
  "capabilities.declared": "Declared",
  "capabilities.declared.detail":
    "tools/list declares this tool; per-tool runtime capability was not invoked, so its state is unknown.",
  "capabilities.legend":
    "Six-state vocabulary (plan C12 / 05 §0.1): live = measured available / degraded = disclosed fallback / refused = unsupported (with reason) / library-only = implemented in a crate but unreachable from the product / absent = not implemented / unknown = not settled. This panel measured the connection and inventory only; per-tool state is unknown, and the static boundary rows below are library-only / absent.",
  "capabilities.boundary.title": "Known capability boundaries (static)",
  "capabilities.boundary.note":
    "Source: static evidence in docs/evidence/gui_research/05_kernel_capability_matrix.md §4–§6 (not a live tools/list response). These rows are not MCP tools and are never invoked.",
  "capabilities.boundary.layer.library-only":
    "Library-only: implemented and tested in a crate, but unreachable from the product HTTP / MCP surface.",
  "capabilities.boundary.layer.absent":
    "Not implemented: no code exists; must not be disguised as refused / unknown.",
  "capabilities.boundary.evidence": "Evidence: {evidence}",
  "capabilities.boundary.fea.detail":
    "aether-fea is not linked into app/mcp and D-044 forbids a product FEA entry; true B-Rep mesh FEA is library-level only.",
  "capabilities.boundary.assembly.detail":
    "build_assembly / generate_bom / interference_report / dof_solver live in the aether-assembly crate; /api/evaluate explicitly rejects assembly declarations, so the product has no assembly/BOM/interference entry.",
  "capabilities.boundary.standards.detail":
    "The aether-standards crate holds 63 catalogue rows; the product MCP catalogue exposes 29 rows (aether_search_standard_parts) and the crate is not linked.",
  "capabilities.boundary.sheetmetal.detail":
    "Sheet-metal unfold/bend exists only as a library API limited to a single straight bend; the sheetmetal_dxf export channel is always empty in the product.",
  "capabilities.boundary.mcp-resources.detail":
    "The MCP server implements resources/list and prompts/list only; there is no resources/read or prompts/get branch anywhere, so declared resources cannot be read.",
  "capabilities.boundary.3dxml.detail":
    "3DXML / Parasolid / JT / OBJ have no implementation in the repository; no button is offered.",
  "capabilities.boundary.measure.detail":
    "The kernel trait has no face/edge measurement API (only MCP point-to-point distance aether_measure_spatial_distance); face-face distance, angle and radius measurement are not implemented.",

  "capabilities.search.placeholder": "Search tool name / description / parameters",
  "capabilities.search.label": "Search tools",
  "capabilities.category.all": "All",
  "capabilities.category.modeling": "Modeling",
  "capabilities.category.inspection": "Inspection",
  "capabilities.category.delivery": "Delivery",
  "capabilities.category.assembly": "Assembly",
  "capabilities.category.reverse": "Reverse",
  "capabilities.category.utility": "Utility",

  "capabilities.group.count": "{count}",
  "capabilities.tool.required": "required",
  "capabilities.tool.noRequired": "no required parameters",
  "capabilities.tool.expand": "Expand parameter table",
  "capabilities.tool.collapse": "Collapse parameter table",
  "capabilities.tool.paramsTitle": "Parameter table (read-only, from inputSchema)",
  "capabilities.tool.schemaSource":
    "inputSchema source: server tools/list; this panel derives nothing and fills in no parameters.",
  "capabilities.column.param": "Parameter",
  "capabilities.column.type": "Type",
  "capabilities.column.required": "Required",
  "capabilities.column.description": "Description",
  "capabilities.param.yes": "yes",
  "capabilities.param.no": "no",
  "capabilities.param.noDescription": "(the server provided no description)",

  "capabilities.empty.title": "No matching tools",
  "capabilities.empty.description": "Adjust the search text or the facet filter.",
  "capabilities.error.title": "Could not load capabilities",
  "capabilities.error.description":
    "tools/list could not be read from /api/mcp. The panel does not fall back to a hardcoded list; a failure is shown as a failure.",
  "capabilities.error.retry": "Retry",
  "capabilities.refresh": "Refresh inventory",
  "capabilities.loading": "Reading the server-side capability inventory…",
};

export const { useMessages: useCapabilityMessages, messageFor: capabilityMessageFor } =
  createFeatureMessages(zh, en);

/** Message keys of the capabilities panel. */
export type CapabilitiesMessageKey = keyof typeof zh;
