| id | 标题 | 分类 | 显示组 | 快捷键(mac) | 状态(空工作区) | 依赖 WP |
|---|---|---|---|---|---|---|
| `view.fit` | 适配视图 | view | view | F | pending | G3 |
| `view.reset` | 重置视图 | view | view | — | pending | G3 |
| `view.zoomIn` | 放大 | view | view | — | pending | G3 |
| `view.zoomOut` | 缩小 | view | view | — | pending | G3 |
| `view.front` | 前视 | view | view | 1 | pending | G3 |
| `view.top` | 顶视 | view | view | 2 | pending | G3 |
| `view.right` | 右视 | view | view | 3 | pending | G3 |
| `view.iso` | 等轴测 | view | view | 4 | pending | G3 |
| `view.back` | 后视 | view | view | 5 | pending | G3 |
| `view.left` | 左视 | view | view | 6 | pending | G3 |
| `view.bottom` | 底视 | view | view | 7 | pending | G3 |
| `view.display.cycle` | 循环显示样式 | view | view | W | pending | G3 |
| `view.display.shaded` | 显示样式：着色 | view | view | — | pending | G3 |
| `view.display.edges` | 显示样式：着色 + 边 | view | view | — | pending | G3 |
| `view.display.wire` | 显示样式：线框 | view | view | — | pending | G3 |
| `view.display.transparent` | 显示样式：透明 | view | view | — | pending | G3 |
| `view.section.toggle` | 剖切开关 | view | view | X | pending | G3 |
| `view.section.flip` | 剖切：翻转侧 | view | view | ⇧X | pending | G3 |
| `view.section.on` | 剖切：开 | view | view | — | pending | G3 |
| `view.section.off` | 剖切：关 | view | view | — | pending | G3 |
| `view.viewcube.toggle` | 视图立方显隐 | view | view | V | pending | G3 |
| `view.units.mm` | 显示单位：毫米 | view | view | — | pending | G1 |
| `view.units.in` | 显示单位：英寸 | view | view | — | pending | G1 |
| `view.filter.face` | 拾取过滤：面 | view | view | — | pending | G3 |
| `view.filter.edge` | 拾取过滤：边 | view | view | — | pending | G3 |
| `view.fullscreen` | 全屏 | view | view | — | live | — |
| `panel.left.toggle` | 面板：设计历史（左） | view | panel | — | pending | G1 |
| `panel.right.toggle` | 面板：属性检查器（右） | view | panel | — | pending | G1 |
| `panel.timeline.toggle` | 时间线抽屉 | view | panel | ⌘J | pending | G4 |
| `panel.commandbar.toggle` | 命令区 | view | panel | ⇧⌘T | pending | G1 |
| `file.open` | 打开 .aether… | file | file | ⌘O | live | — |
| `file.saveCopy` | 保存 .aether 副本 | file | file | ⌘S | live | — |
| `settings.preferences` | 设置… | file | file | — | pending | G1 |
| `edit.undo` | 撤销 | edit | edit | ⌘Z | pending | G4 |
| `edit.redo` | 重做 | edit | edit | ⇧⌘Z | pending | G4 |
| `edit.deleteFeature` | 删除选中特征 | edit | edit | ⌫ | pending | G4 |
| `edit.rollback` | 回滚到选中步 | edit | edit | ⇧R | pending | G4 |
| `model.boolean` | 布尔…（并/减/交） | model | model | B | live | — |
| `model.boolean.union` | 并集 | model | model | — | disabled | — |
| `model.boolean.subtract` | 差集 | model | model | — | disabled | — |
| `model.boolean.intersect` | 交集 | model | model | — | disabled | — |
| `model.hole` | 打孔 | model | model | H | disabled | — |
| `model.counterbore` | 沉头孔（counterbore） | model | model | — | disabled | — |
| `model.shell` | 抽壳 | model | model | ⇧S | disabled | — |
| `model.fillet` | 圆角 | model | model | R | disabled | — |
| `model.chamfer` | 倒角 | model | model | C | disabled | — |
| `model.pattern` | 阵列…（线性/圆周） | model | model | P | live | — |
| `model.pattern.linear` | 线性阵列（linear_pattern） | model | model | — | disabled | — |
| `model.pattern.circular` | 圆周阵列（pattern_circular） | model | model | — | disabled | — |
| `model.mirror` | 镜像 | model | model | M | disabled | — |
| `model.nurbs` | NURBS 曲面（nurbs_patch） | model | model | N | live | — |
| `model.gear` | 齿轮（标准渐开线 gear） | model | model | ⇧G | live | — |
| `model.thread` | 螺纹（真螺旋牙 thread） | model | model | ⇧T | live | — |
| `model.helix` | 螺旋扫掠（helix） | model | model | — | live | — |
| `model.box` | 长方体（box） | model | model | — | live | — |
| `model.cylinder` | 圆柱（cylinder） | model | model | — | live | — |
| `model.sphere` | 球（sphere） | model | model | — | live | — |
| `model.extrude` | 拉伸 | model | model | — | live | — |
| `model.revolve` | 旋转 | model | model | — | live | — |
| `model.sweep` | 扫掠（sweep，L 形固定路径） | model | model | — | live | — |
| `model.loft` | 放样（loft_g3，3 段固定截面） | model | model | — | live | — |
| `model.rib` | 筋板（rib） | model | model | — | disabled | — |
| `model.rebuild` | 重新求值（重建） | model | model | — | live | — |
| `model.mate` | 装配约束（mate） | model | model | A | disabled | — |
| `model.insertComponent` | 插入组件 | model | model | ⇧A | disabled | — |
| `inspect.measure` | 测量 | inspect | inspect | ⇧M | pending | G3 |
| `inspect.dfm` | DFM 可制造性检查 | inspect | inspect | D | pending | G6 |
| `inspect.massProperties` | 质量属性（体积/面积/质心） | inspect | inspect | — | disabled | — |
| `inspect.watertight` | 水密检查（快照标志） | inspect | inspect | — | disabled | — |
| `inspect.parameters` | 参数 | inspect | inspect | — | pending | G5 |
| `inspect.material` | 材料与密度 | inspect | inspect | — | pending | G5 |
| `inspect.tolerance` | 公差与检验计划 | inspect | inspect | — | pending | G5 |
| `inspect.tree` | 设计历史 | inspect | inspect | — | pending | G4 |
| `inspect.designTable` | 设计表 / 参数扫描 | inspect | inspect | ⇧⌘P | pending | G6 |
| `inspect.interference` | 干涉检查 | inspect | inspect | I | disabled | — |
| `deliver.export.stp` | 导出 STEP（.stp） | deliver | deliver | E | disabled | — |
| `deliver.export.stl` | 导出 STL（ASCII） | deliver | deliver | — | disabled | — |
| `deliver.export.igs` | 导出 IGES（.igs） | deliver | deliver | — | disabled | — |
| `deliver.export.panel` | 导出面板（真实探测） | deliver | deliver | ⌘E | pending | G6 |
| `deliver.drawing` | 导出图纸（DXF / SVG） | deliver | deliver | ⇧E | pending | G6 |
| `deliver.import` | 导入… | deliver | deliver | — | pending | G6 |
| `deliver.diagnostics` | 诊断中心 | deliver | deliver | — | pending | G6 |
| `deliver.capabilities` | 能力清单（tools/list 实时） | deliver | deliver | — | pending | G6 |
| `help.palette` | 命令面板 | help | help | ⌘K | live | — |
| `help.shortcuts` | 键盘快捷键 | help | help | F1 | live | — |
| `help.about` | 关于 AETHER-CAD | help | help | — | live | — |
