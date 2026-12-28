# 升级说明：行为与接口变化

对照基线：`d8bafd6`。这里只列使用者能看到的变化。行为变化的依据都是 ECharts 6.1.0：同一份 option 和同一串操作下，逐元素与 echarts.js 的结果比较。

## 1. 行为变化

### 状态、选中与事件

- 图表在屏幕上时，`highlight`、`select`、`downplay` 等动作在下一帧生效，与 Web 相同。没有显示、已停止或无窗口的图表仍在调用时立即生效。
- 点击选中按过滤后的数据取索引。图例隐藏了部分数据时，不再选中别的扇区；点击关系图的边选中的是边。
- `selectchanged` 事件携带 `selected`、`isFromClick`、`fromAction` 和 `fromActionPayload`，不再是动作自身的字段。`select`、`unselect`、`toggleselect` 以及旧的 `pieselectchanged` 等事件也会发出。
- 标记（markPoint、markLine、markArea）的鼠标事件的 `componentType` 是标记自己的类型。
- `series.silent`、`series.blendMode` 生效。
- 仪表盘、热力图和桑基图的元素在 `setOption` 后不再保持高亮，指针移开再移入后恢复。选中状态保留。
- 触摸带 `selectedMode` 的地图区域不再触发悬停高亮，鼠标仍会触发。SVG 地图的区域悬停时不再提到最上层。
- 数据区域滑块平移一次，结束时只发出一个 `datazoom` 事件；拖动时间轴指针一次，结束时只发出一个 `timelinechanged` 事件。
- 通过 `echarts.use` 注册的数据处理器会执行。

### 尺寸、输入与绘制

- `resize()` 忽略不变、为零、为负或非有限的尺寸；明确指定过的宽高会被记住。
- 图表不在窗口里时不产生帧。指针移动每帧派发一次。滚轮增量换算成浏览器的数值。右键在按下时触发 `contextmenu`。
- 内置缩放和刷选拖动期间，提示框跟随指针。
- 阴影按像素比例缩放，与浏览器一致。`shadowBlur` 很大时重绘变慢。
- 直角坐标系的轴线、标线和关系图的边对齐到半像素。
- 没有变化的元素不再重复绘制。直接改写 `pathStyle`、`shape` 等属性后要调用 `dirty()`、`dirtyStyle()` 或 `dirtyShape()`，与 zrender 相同；通过 `attr`、`setStyle`、`setShape` 修改时会自动标记。重绘较慢的图表会多占一张位图的内存。
- 折线、面积、滑块阴影和地图轮廓略过屏幕上极短的线段，与 zrender 相同。轮廓很密时线条略细，虚线的分段位置会变。
- 像素比例参与 `sampling` 和贴花（decal）的计算：在 2x、3x 屏幕上，折线采样保留的点相应变多。只改变像素比例的 `resize` 也会更新图表。

### 系列与组件

- `getOption()` 和 `datazoom` 事件里的整数选项以 `Double` 返回。
- 开关类选项按 JavaScript 的真假值判断，`1` 和 `0` 与 `true` 和 `false` 等效。上游严格比较的选项除外。
- 坐标轴、分隔线、分隔区域、坐标轴指示器和断点区域支持渐变、图案和虚线。`axisLabel.color` 可以是闭包，`axis.tooltip` 生效。
- 矩阵坐标系的虚线边框可见，超出单元格的文字会被裁剪。
- 滑块、视觉映射和时间轴的手柄与指示器支持 `image://` 图标、渐变和图案。
- 视觉映射指定的 `symbol`、`symbolSize` 优先于系列的回调函数，数据项自己的设置仍然最优先。
- 矩形树图只有深层设置颜色时，其余色块没有填充。`setOption` 之后、第一帧之前，色块已经是最终的几何位置。
- 雷达图的标记、和弦图的弦带、矩形树图的节点支持渐变。箱线图上的标线取系列的颜色。
- 图例：散点系列的图标占满 `itemWidth`；折线系列的图标与 echarts.js 相同；支持 `image://` 图标。
- 工具箱：`showTitle: false` 生效；激活的工具保持高亮；`getOption()` 的工具箱包含 `iconStatus`。
- 工具箱的 `magicType`：切换类型时保留系列的全部选项，支持 `option` 和 `seriesIndex`。取消堆叠后图标恢复，系列的 `stack` 为空字符串。
- 工具箱支持以 `my` 开头的自定义工具。没有 `onclick` 时图标照常显示，并写一条日志。
- 平均值标线的数值按 JavaScript 的方式取整。
- 视觉映射：带透明度时颜色不再每次不同；数值类别有标签。
- 折线图设置 `clip: false` 并开启动画时，标记能正常显示。
- 自定义系列：
  - `clip`、`$mergeChildren: 'byName'`、`compoundPath`、`registerShape` 注册的图形和 ECharts 4 的文字写法可用。
  - 更新时没写的 `shape` 字段保留原值，`style` 则整体替换。
  - `polyline`、`arc`、`bezierCurve` 的 `style` 没写 `fill` 时填充为黑色。不需要填充时写 `"fill": NSNull()` 或 `"none"`。
  - `api.style()` 包含标签的文字样式；`api.visual("color")` 返回字符串；`setOption` 引起的渲染中 `params.actionType` 为 `nil`。
- 关系图缩放和平移时不再重新布局，与 echarts.js 相同：节点、边和边标签按视图整体变换。同时设置了 `labelLayout` 时，边标签会随视图比例缩小，这也与 echarts.js 相同。
- 图形组件：支持 `arc` 类型。未知类型写日志并跳过，调试版本不再中断。
- 主题河流忽略 `label.formatter`，与 echarts.js 相同。同一层在同一时间有多个值时写日志并跳过该系列，不再中断。

### 标签

- 高亮、淡出和选中状态的标签样式随 `stateAnimation` 过渡。
- 引导线默认取数据项的颜色。
- `backgroundColor` 或主题是深色时，没有指定颜色的标签为浅色，不再有白色描边，与 echarts.js 相同。支持 `darkMode`。
- `color: 'inherit'` 遇到渐变或图案时文字为黑色，`backgroundColor: 'inherit'` 则使用该渐变。桑基图标签的 `'inherit'` 得到默认文字颜色。
- `labelLayout` 的百分比、`hideOverlap` 和 `moveOverlap` 按 echarts.js 计算。
- `position` 是未知名称时，标签放在图形左上角，不再当作 `inside`。极坐标柱图支持数组形式的 `position`。

## 2. 接口变化

### 需要应用自己处理

- `Element.setTextConfig(_:)` 合并已有配置，与 zrender 相同。要重置某个字段，把名称放进 `nullKeys`，或直接把 `textConfig` 里的字段设为 `nil`。
- `useStyle(_:)` 替换整个样式；`setStyle(_:)` 和 `attr("style", …)` 合并。
- `Animator.getTarget()` 返回可选值。
- 以下引用改为弱引用，需要自己持有对象：`SeriesData.hostModel`、`Axis.model`、`Geo.model`、`Cartesian2D.model`、`Cartesian2D.master`、`Tree.hostModel`、`TreeNode.parentNode`、`Element.__hostTarget`、`Animator.animation`，以及各坐标轴指向坐标系的属性。
- `SeriesData.getLinkedData(_:)` 返回可选值，`getLinkedDataAll()` 的 `data` 也是可选值。原来没有关联数据时会中断。
- `Symbol.getSymbolPath()` 返回 `Displayable?`，因为图标可以是图片。需要 `Path` 的成员时用 `as? Path`。
- `UserDefinedToolboxFeature` 原为没有用到的协议，现在是类。自定义工具写在 `toolbox.feature` 里，名称以 `my` 开头，`onclick` 的类型为 `UserDefinedToolboxFeatureOnclick`。

### 移除或改名

| 模块 | 原来 | 现在 |
|---|---|---|
| ApplePainterSupport | `makeShadow(_:)` | 移除，阴影由 `CGRenderer` 处理 |
| ApplePainterSupport | `drawDisplayListRespectingIncrementalLayers(_:into:drawOne:)` | `drawDisplayList(_:into:drawIncremental:)` |
| NativePainter | `CALayerPainter.render(_:)`、`renderComposite(_:)`、`surfaceSize` 的 setter | 移除，用 `refresh()` 和 `resize` |
| NativePainter | `renderToImage(group:size:dpr:backgroundColor:)` | ApplePainterSupport 的同名函数，`NativePainter` 会一并导出 |
| EChartsKit | `GraphViewBox`、`GraphViewCoordSys.init(_:_:_:_:_:)`、`applyRoamPayload`、`roamCenter`、`roamZoom`、`overallScaleX` | `GraphViewCoordSys.init(_ view: View)`，状态在 `View` 里 |
| EChartsKit | `register{Geo,Graph,Sankey,Tree,ViewGroup}RoamAction` | `registerRoamActionSimply` |
| EChartsKit | `update{Geo,Graph,Sankey,Tree,ViewGroup}RoamControllerSimply` | `updateRoamControllerSimply` |
| EChartsKit | `viewCoordSysSetRoamOption` | `viewCoordSysSetRoamOptionFromModel` |
| EChartsKit | `TooltipView.init(zr:ecModel:)`、`tryShow`、`hide`、`setModel`、`clearAxisTooltipMemo` | 按 `ComponentView` 的方式使用，或发送 `showTip`、`hideTip` 动作 |
| EChartsKit | `TooltipView.manuallyShowTip`、`manuallyHideTip` | 参数改为 `(tooltipModel, ecModel, api, payload)` |
| EChartsKit | `EffectLine`（枚举） | 类，与上游相同 |
| EChartsKit | `states.SelectedIndicesItem` | `SelectedItem` |
| EChartsKit | `BaseAxisPointer.hide()`、`ScatterSeriesModel.getLegendIcon(_:)` | 移除 |
| EChartsKit | `CandlestickSeriesModel.getWhiskerBoxesLayout()` | 由协议 `WhiskerBoxCommonMixin` 提供，仍可调用，不能再重写 |
| EChartsKit | `globalListener.register`、`unregister` | 第二个参数改为 `ExtensionAPI` |
| EChartsKit | `Parallel.create`、`installPolarAxisModels`、`installParallelAxisModel`、各标尺的 `registerScaleClass`、`BaseBarSeriesModel` 和 `CandlestickSeriesModel` 的 `registerSeriesModelClass` | 移除，内置类型自动注册 |
| EChartsKit | `Tree.designatedVisualModel` | 移除 |
| EChartsKit | `LineDraw.updateData(_:_:)`、`updateLayout(_:_:_:)` 的 `toPixel` 参数，`LineDrawSeriesScope.toPixel` | 移除。关系图的线用数据坐标，由父容器变换 |
| EChartsKit | `LabelManager.runLabelLayoutStage(_:_:)`（静态方法） | 实例方法 |
| EChartsKit | `DataIndexMap` 的值类型 `Any` | 枚举 `DataIndexMapValue` |
| EChartsKit | `computeMagicTypeOption` 的 `"tiled"` 类型 | 移除，再次传入 `"stack"` 即取消堆叠 |

以下辅助函数随重构移除：`createIsInSelfByGraphRect`、`viewGroupRoamPointerRect`、`viewCoordSysApplyRoamPayloadSyncBack`、`CandlestickSeriesModel._hasEncodeRule`、`EffectLine.add`，以及 `TooltipView` 里以下划线开头的方法。

其余变化只涉及类型：`RoamPayload` 的 `dx`、`dy`、`zoom`、`originX`、`originY` 为可选值；`Geo.convertToPixel`、`convertFromPixel` 多一个参数并返回 `Any?`；`LegendModel.isSelected` 接受 `Any?`；坐标轴指示器收集结果中的字典改为 `HashMap`，以保持顺序；`SetLabelStyleOpt` 和 `TextCommonParams` 的 `inheritColor` 为 `Any?`；`TextBackgroundColor` 多一个 `.gradient`；`SliderZoomDisplayables` 的手柄为 `Displayable?`；`SliderTimelineView` 的指针和刻度为 `TimelineSymbol`；`PRIORITY.PROCESSOR.AXIS_STATISTICS` 为 920；`Path.pathStyle` 不能再重写。

`setOption(_:notMerge:silent:)`、`resize(width:height:silent:animation:)` 等新增参数都有默认值，原来的调用不用改。

## 3. 仍未支持

渐进渲染、`connect` / `disconnect`、`showLoading`、`replaceMerge`、`lazyUpdate`、坐标轴断点的展开与折叠、平行坐标轴的拖动刷选、标题的 `link`，以及 `itemStyle.normal` 这类旧写法（饼图和仪表盘除外）。代码中对应位置都有 `TODO`。工具箱的 `saveAsImage` 仍需要应用设置 `ec.getRenderedImage`。
