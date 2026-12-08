/**
 * AETHER-CAD · WP-G4 · Timeline copy (zh-CN)
 * ---------------------------------------------------------------------------
 * Shared words come from the G0 dictionary. G4-specific strings live here
 * because `i18n/*.ts` is outside this work package's write scope; the REPORT
 * lists the `timeline.*` keys the Lead must merge.
 */

/** G4 timeline-drawer strings. */
export const TIMELINE_COPY = {
  title: "时间线",
  subtitle: "构造快照链回放",
  collapse: "收起时间线",
  expand: "展开时间线",
  expandedHeight: "时间线抽屉（展开 88px）",
  collapsedHeight: "时间线轨道条（折叠 22px）",
  play: "播放",
  pause: "暂停",
  prevStep: "上一步",
  nextStep: "下一步",
  speed: "播放速度",
  speedLabel: (speed: number) => `${speed}×`,
  progressLabel: "当前步生长进度",
  stepLabel: (index: number, total: number) => `第 ${index + 1} / ${total} 步`,
  stepChipLabel: (index: number, name: string, line: string, delta: string) =>
    `第 ${index + 1} 步 ${name} · ${line} · ${delta}`,
  honestNote: "UI 播放（基于快照的动画）",
  honestTitle:
    "这是基于已返回快照的 UI 动画：内核没有实时 4D 播放通道（aether_play_constructive_animation 只是状态位），画面不来自后端逐帧构建。",
  exportStep: "导出当前步",
  exportStepPending:
    "按步导出暂无真实通道：/api/export/* 导出的是内核当前活动实体（整份文档），/api/mcp 的 aether_rollback_to_feature 仅 MCP 且会改变工作区状态。需 G6 接线后启用；本按钮不伪造文件。",
  exportStepPendingShort: "按步导出待接线（G6）",
  noSteps: "没有可回放的步骤",
  emptyHint: "内核求值成功后，每一步快照会出现在时间线上。",
  stepDelta: (delta: string) => delta,
  trackLabel: "步骤轨道",
  keyboardHint: "Space 播放/暂停 · ←/→ 步进 · Home/End 首尾",
  wrappedNote: "循环播放：到达最后一步后回到第 1 步",
  loading: "预览/求值中…",
  pendingSyncShort: "内核同步中",
} as const;
