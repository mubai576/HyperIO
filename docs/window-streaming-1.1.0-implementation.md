# HyperIO 1.1.0 窗口流化实施清单

更新时间：2026-03-22  
关联文档：[1.1.0 窗口流化与统一虚拟桌面方案](./window-streaming-1.1.0.md)

## 目标
将 `1.1.0` 主方案拆成可执行的模块任务、里程碑和验收项，作为版本开发主线。

## 交付边界
`1.1.0` 的最终交付以“单窗口流化 + 统一虚拟桌面 + 虚拟光标 + 输入仲裁 + 跨屏半窗渲染”跑通为准。

不以以下能力为发布前置：
- 任意应用系统级跨设备拖放
- 多控制者协作
- 非 Windows 平台支持
- 完整多窗口窗口管理器

## 任务总览

### P0 核心链路
- 建立窗口流化模式的独立输入模型
- 引入 `virtual_cursor_pos`
- 禁用窗口流化模式下的 `(1,1)` 光标锁定
- 建立 `InputArbiter`
- 建立 `WindowSurface` 模型
- 打通单窗口捕获与显示
- 打通跨端裁剪渲染
- 打通拖动状态机

### P1 稳定性
- 断连与超时回滚
- DPI 与多显示器校正
- 输入注入回环隔离
- 日志、调试面板和诊断信息

### P2 体验补齐
- 音频随流
- 整屏流化回退
- 会话恢复提示
- 更细的窗口状态同步

## 模块拆分

## `crates/core`

### 1. `net/protocol.rs`
新增或扩展的协议消息：
- `WindowList`
- `WindowOpen`
- `WindowClose`
- `WindowFrame`
- `WindowSurfaceUpdate`
- `VirtualCursorState`
- `InputOwnershipState`
- `DragSessionState`

验收标准：
- 消息结构可序列化
- 消息带版本字段或可兼容扩展字段
- 单元测试覆盖编码和解码

### 2. `net/session/mod.rs`
新增职责：
- 维护窗口流化会话生命周期
- 维护控制权归属和拖动状态
- 维护窗口 surface 与设备视口映射

建议新增数据结构：
- `WindowSession`
- `WindowSurface`
- `VirtualCursorState`
- `InputOwnership`
- `DragSession`

建议新增能力：
- `request_window_stream(window_id)`
- `close_window_stream(window_id)`
- `update_virtual_cursor(...)`
- `begin_drag_session(...)`
- `update_drag_session(...)`
- `end_drag_session(...)`

验收标准：
- 会话管理不破坏现有 peer/session 基础逻辑
- 输入控制权和拖动状态可以独立查询
- 断连时可触发控制权回收

### 3. `input/mod.rs`
现状：
- 当前已支持 `mouse_move_rel`、`mouse_move_abs`、`cursor_visible`、`cursor_lock`
- 当前 `cursor_lock` 通过 `ClipCursor` 将光标锁到固定区域

`1.1.0` 调整：
- 保留旧远控路径
- 为窗口流化模式新增独立输入模式
- 不再让窗口流化逻辑依赖系统光标绝对位置

建议新增内容：
- `InputMode::RemoteControl`
- `InputMode::WindowStreaming`
- `InputSource`
- 输入事件来源标记，避免注入回环

验收标准：
- 窗口流化模式下不再调用旧的固定点锁定策略
- 现有远控模式行为不回归

### 4. `stream/mod.rs`
现状：
- 仍是 stub

`1.1.0` 目标：
- 提供单窗口流的抽象入口

建议最小接口：
- `start_window_stream(window_id, session_id)`
- `stop_window_stream(window_id, session_id)`
- `publish_frame(window_id, frame_meta, bytes)`

验收标准：
- 能承载单窗口帧流
- 允许后续替换编码实现

## `apps/desktop`

### 1. 平台窗口能力
建议扩展位置：
- [platform.rs](C:/Users/s1973/RustroverProjects/HyperIO/apps/desktop/src/platform.rs)
- 新增 `window_streaming` 子模块

任务：
- 枚举顶层窗口
- 过滤不可流化窗口
- 获取窗口标题、句柄、矩形、最小化状态
- 监听窗口生命周期

建议数据结构：
- `PlatformWindowInfo`
- `PlatformWindowHandle`

验收标准：
- 能列出稳定的窗口清单
- 能拿到窗口矩形变化

### 2. 单窗口捕获
任务：
- 为指定窗口建立捕获会话
- 输出统一帧格式或帧元信息
- 处理窗口最小化、遮挡、关闭

验收标准：
- 能对单窗口持续输出帧
- 窗口关闭后会话自动结束

### 3. 原始输入采集
建议位置：
- [raw_input/windows/mod.rs](C:/Users/s1973/RustroverProjects/HyperIO/apps/desktop/src/raw_input/windows/mod.rs)
- [raw_input/windows/runtime.rs](C:/Users/s1973/RustroverProjects/HyperIO/apps/desktop/src/raw_input/windows/runtime.rs)

任务：
- 统一输出 `dx/dy` 和按键事件
- 标记输入来源
- 为窗口流化模式提供稳定的相对移动语义

验收标准：
- 采集层可以独立输出统一事件
- 不直接把系统坐标暴露为业务真相

### 4. 系统光标隐藏
任务：
- 为窗口流化模式提供“隐藏系统光标”能力
- 保持旧远控模式兼容
- 避免 `ShowCursor` 计数失控

建议策略：
- 第一优先级是让窗口流化模式不依赖系统箭头
- 若继续使用 `ShowCursor`，必须封装成单点控制
- 后续可切到透明 cursor 方案

验收标准：
- 窗口流化模式下系统光标可隐藏
- 不影响虚拟光标显示

### 5. Tauri Commands
建议扩展位置：
- [commands/peer.rs](C:/Users/s1973/RustroverProjects/HyperIO/apps/desktop/src/commands/peer.rs)
- 新增 `commands/window_streaming.rs`

建议命令：
- `list_streamable_windows`
- `open_window_stream`
- `close_window_stream`
- `get_virtual_cursor_state`
- `set_window_streaming_mode`
- `move_window_surface`

验收标准：
- 前端可以完整驱动窗口流化链路
- 命令边界清晰，不把大量平台细节暴露给 UI

## `apps/ui`

### 1. 流化模式状态管理
建议新增 hook：
- `useWindowStreamingState`
- `useVirtualCursor`
- `useInputOwnership`

职责：
- 管理窗口流化会话列表
- 订阅虚拟光标状态
- 管理控制权状态展示

验收标准：
- 前端状态与后端会话保持同步
- 不把复杂时序写进单个页面组件

### 2. 虚拟光标叠加层
建议新增组件：
- `CursorOverlay`

职责：
- 按 `virtual_cursor_pos` 绘制光标
- 在窗口流化模式生效
- 不拦截鼠标事件

验收标准：
- 能在控制端正确显示虚拟光标
- 拖动时光标位置稳定

### 3. 窗口 surface 视图
建议新增组件：
- `WindowSurfaceLayer`
- `WindowStreamViewport`

职责：
- 按 `window_surface_rect` 和 `device_viewport_rect` 计算裁剪
- 展示本端可见部分
- 支持拖动反馈和选中态

验收标准：
- 同一个窗口可在两个端同时显示不同裁片
- 鼠标松开后跨端半窗仍保持显示

### 4. 控制端操作入口
建议扩展页面：
- [ControllerPage.tsx](C:/Users/s1973/RustroverProjects/HyperIO/apps/ui/src/components/ControllerPage.tsx)

任务：
- 增加“可流化窗口列表”
- 增加打开窗口流会话入口
- 增加窗口流会话状态展示

验收标准：
- 控制端可发现并打开被控端窗口
- 会话状态可观察

## 状态机任务

### 1. Pointer Ownership
状态：
- `Idle`
- `Hover`
- `Pressed`
- `Dragging`
- `Released`
- `Cancelled`

任务：
- 定义迁移条件
- 定义抢占规则
- 定义超时释放规则

验收标准：
- 被控端实体鼠标不会打断控制端拖动
- 拖动结束后控制权可恢复切换

### 2. Drag Session
任务：
- 在 `mouse_down` 时创建 session
- 移动时更新 `current_virtual_pos`
- `mouse_up` 时提交最终窗口位置
- 断连时触发回滚或取消

验收标准：
- 拖动跨端连续
- 窗口最终位置稳定

## 推荐实施顺序

### 阶段 1：输入模型切换
- 定义 `InputMode`
- 引入 `virtual_cursor_pos`
- 在窗口流化模式下去除 `(1,1)` 锁定依赖
- 前端增加 `CursorOverlay`

完成标志：
- 在没有窗口流化的前提下，虚拟光标已可独立工作

### 阶段 2：窗口枚举与单窗口流
- 后端可枚举窗口
- 可打开单窗口流
- 前端可看到远程窗口内容

完成标志：
- 控制端能打开一个被控端窗口并看到持续更新画面

### 阶段 3：统一虚拟桌面下的窗口 surface
- 引入 `window_surface_rect`
- 允许窗口在全局坐标系中移动
- 本端可按裁剪结果显示窗口局部

完成标志：
- 单个窗口可在虚拟桌面内定位并显示

### 阶段 4：拖动与输入仲裁
- 引入 `InputArbiter`
- 引入 `DragSession`
- 处理被控端实体鼠标竞争

完成标志：
- 控制端拖动窗口跨端时不会被被控端本地鼠标打断

### 阶段 5：半窗分端持续渲染
- 两端都根据交集裁剪渲染
- 鼠标松开后继续保持分半显示

完成标志：
- 目标场景完整闭环

## 发布前验收清单
- 控制端可列出被控端窗口
- 控制端可打开被控端单窗口流
- 窗口可进入统一虚拟桌面坐标系
- 窗口拖过设备边界后可分端渲染
- 鼠标松开后跨端半窗持续显示
- 被控端插有鼠标时，拖动过程不被打断
- 断连后控制权和光标状态能回收
- 旧远控模式不回归

## 建议的开发节奏
- 第一周：输入模型、虚拟光标、模式切换
- 第二周：窗口枚举、窗口捕获、单窗口流
- 第三周：surface 管理、裁剪显示
- 第四周：输入仲裁、拖动状态机、异常回收
- 第五周：联调、性能和回归测试

## 当前建议
实现时不要并行推进所有能力，先守住一条最短闭环：
1. 单窗口流
2. 虚拟光标
3. 窗口矩形全局化
4. 拖动状态机
5. 半窗分端渲染

只要这条链路打通，`1.1.0` 的版本价值就已经成立。
