/**
 * AETHER-CAD · WP-G4 · Feature-tree copy (zh-CN)
 * ---------------------------------------------------------------------------
 * The shared vocabulary (设计历史 / 过滤 / 展开 / 收起 / 体积) comes from the
 * G0 i18n dictionary through `useT()`. G4-specific strings live here because
 * `i18n/zh-CN.ts` and `i18n/en.ts` are outside this work package's write scope;
 * the REPORT lists the keys the Lead must merge (`tree.*`).
 */

/** G4 feature-tree strings — keys mirror the future `tree.<name>` i18n keys. */
export const TREE_COPY = {
  title: "设计历史",
  titleHint: "构造快照链（内核每步一条快照）",
  filterPlaceholder: "过滤特征 / 算子 / 行号",
  filterLabel: "过滤特征树",
  clearFilter: "清除过滤",
  noMatchTitle: "没有匹配的特征",
  noMatchDescription: "当前过滤条件下没有行。清除过滤可看到全部特征。",
  emptyTitle: "还没有构造历史",
  emptyDescription: "载入示例或打开文件后，内核返回的每一步快照都会出现在这里。",
  emptyLoadMock: "载入示例数据",
  emptyLoadMockReason: "当前构建没有离线示例数据（需以 VITE_USE_MOCK=1 构建）",
  emptyOpenFile: "打开文件…",
  emptyOpenFileReason: "打开文件由 G6 导入向导接线（本 WP 未实现文件选择）",
  loadMockBusy: "正在载入示例…",
  readOnlyBadge: "只读",
  readOnlyTitle:
    "只读历史：新增/删除/重命名/抑制需要写回 DSL 并重新求值的事务层，当前版本不提供这些编辑动作，面板不会伪造编辑。",
  failureTitle: "未建成（求值失败）",
  failureRetry: "重试求值",
  failureRollback: "回退到最后成功步",
  failureHint: "这次求值没有产出新快照；已有的构造历史保持不变，可重试或回退。",
  readOnlyNote: "只读 · 编辑功能未开放",
  pendingActionReason: "该编辑需要写回 DSL 并重新求值，当前版本尚未开放",
  addFeature: "新增特征",
  renameFeature: "重命名",
  suppressFeature: "抑制",
  deleteFeature: "删除",
  expandAll: "展开全部",
  collapseAll: "折叠全部",
  baseGroup: "基准/原点",
  baseOrigin: "原点",
  baseFrontPlane: "前视基准面",
  baseTopPlane: "上视基准面",
  baseRightPlane: "右视基准面",
  baseNodeTitle: "静态基准节点：本版本没有几何选择入口，仅作定位参考",
  rollbackLabel: "回滚点",
  rollbackValueText: (step: number, total: number) => `第 ${step} / ${total} 步（仅查看回放）`,
  rollbackToHere: "回滚到此处",
  rollbackHint: "把查看位置移到该步：只切换视口快照，不修改文档",
  previewAction: "回滚到此处（预览）",
  previewHint:
    "把源码截断到该步后交给内核重新求值（真实重算，不是前端假动画）；不修改文档，可随时退出。",
  previewRunning: "预览重算中…",
  previewActive: "预览中（未修改文档）",
  previewActiveDetail: (target: number, method: string) =>
    `内核已按第 ${target} 步截断源码重算（${method}截断）·编辑框仍是完整原文`,
  previewByteMethod: "字节",
  previewLineMethod: "行",
  previewExit: "退出预览",
  previewExitHint: "恢复预览前的快照链（文档从未被修改）",
  previewCannotAtLast: "已在最后一步：截断后无新增内容",
  previewFailed: "预览失败（已保留原快照）",
  previewNoSpan:
    "无法安全截断：该步快照的 source_span 与当前源码不匹配（mock 提供方 span 为伪造值），预览已取消",
  previewStale: "预览已结束：源码发生变化，内核状态以新求值为准",
  previewWindow: "预览期间：树与视口显示截断后的快照链；源码未改动。",
  stepMeta: (line: string, time: string) => `${line} · ${time}`,
  nonWatertight: "非水密",
  nonWatertightTitle: "内核报告 is_watertight=false：该步实体非水密",
  afterRollbackTitle: "位于回滚点之后：当前视口显示的是回滚点那一步的快照",
  cursorLineTitle: "编辑器光标位于该步源码区间",
  statusNormal: "正常",
  degradedCount: (n: number) => `降级 ${n}`,
  unknownCount: (n: number) => `未结算 ${n}`,
  nonWatertightCount: (n: number) => `非水密 ${n}`,
  totalCount: (n: number) => `${n} 步`,
} as const;
