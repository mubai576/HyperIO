# HyperIO 架构总览

更新时间：2026-03-21
版本：`1.0.0`

## 总体结构
- `crates/core`
  负责发现、配对、会话、输入路由、持久化与协议模型。
- `apps/desktop`
  负责 Tauri 命令桥接、Windows 系统能力接入、托盘与应用生命周期。
- `apps/ui`
  负责控制端、被控端、设置页与控制端屏幕布局编辑界面。

## 运行时拓扑
```mermaid
flowchart LR
  subgraph UI[apps/ui]
    U1[控制端页面]
    U2[被控端页面]
    U3[设置页面]
  end

  subgraph TAURI[apps/desktop]
    T1[Tauri Commands]
    T2[Windows Runtime]
  end

  subgraph CORE[crates/core]
    C1[Discovery]
    C2[SessionManager]
    C3[Controller Layout]
    C4[Storage]
  end

  U1 -->|invoke| T1
  U2 -->|invoke| T1
  U3 -->|invoke| T1
  T1 --> T2
  T1 --> C2
  T2 --> C2
  C1 --> C2
  C2 --> C3
  C2 --> C4
```

## 关键模块
### Core
- 发现层
  基于局域网广播与单播补充发现对端。
- 会话层
  管理握手、授权、在线状态、重试与连接状态。
- 控制端布局
  保存控制端维护的虚拟显示器布局，并为鼠标路由提供命中目标。
- 存储层
  负责配置、信任关系与运行时数据持久化。

### Desktop
- Tauri 命令
  将前端操作映射到 Rust 后端。
- Windows 输入运行时
  捕获本地输入、执行远端注入，并在跨屏时根据虚拟布局选择目标设备。
- 平台集成
  包括托盘、权限检测、开机自启和日志入口。

### UI
- 控制端页面
  展示设备列表、布局编辑器和连接操作。
- 被控端页面
  展示授权请求与历史连接信息。
- 设置页
  展示权限、管理员模式、开机自启、静默启动和日志入口。

## 当前关键数据
- `data/config.json`
  本地设备配置与系统设置。
- `data/trust.json`
  信任设备记录。
- `data/console.log`
  控制台与后端日志。
- `localStorage`
  控制端屏幕布局编辑状态，包含布局位置与吸附结果。

## 当前实现重点
- 控制端屏幕编辑修改的是虚拟显示器布局，而不是单纯的画布缩略图位置。
- 每次吸附计算后会写回布局存储，保证刷新后仍能恢复。
- 鼠标跨屏命中逻辑基于虚拟显示器矩形，而不是旧的固定边界规则。

## 已知边界
- 当前以 Windows 为主要运行平台。
- 远端输入、权限和管理员窗口控制仍受 Windows 系统权限模型约束。
- 文档归档区中的 M0 / 旧版计划文档不再视为当前实现说明。
