# HyperIO 架构梳理（v0.1.0）

更新时间：2026-03-18

## 架构总览
- Core 后端（Rust）：发现、握手、授权、心跳、信任持久化、剪贴板文本同步
- 传输层：QUIC/TLS（自签证书 + 指纹钉扎）
- Tauri 后端（Rust）：UI 入口与命令桥接
- 前端（Vite + React）：连接页面 UI
- 数据持久化：`data/` 保存 `config.json`（含 `device_id` / `device_name`）与 `trust.json`

## 运行时拓扑（Mermaid）
```mermaid
flowchart LR
  subgraph UI[Vite + React]
    UI1[连接页面\n配对码输入\n设备列表]
  end

  subgraph TAURI[Tauri 后端]
    T1[Commands\nset_pair_code/list_peers]
    T2[AppState]
  end

  subgraph CORE[Core 后端]
    C1[Discovery UDP]
    C2[SessionManager]
    C3[QUIC Stub/UDP]
    C4[Storage\ntrust.json/config.json]
  end

  UI1 -->|invoke| T1 --> T2
  T2 --> C2
  C1 --> C2
  C2 <--> C3
  C2 --> C4
  C3 -->|UDP| NET[(LAN)]

  NET --> C1
  NET --> C3
```

## 关键流程（简述）
1. `start_backend()` 启动 discovery + quic + heartbeat。
2. Discovery 发现对端后触发握手，进入授权流程。
3. 授权通过后写入 `data/trust.json`，下次自动授权。
4. UI 每秒轮询 `list_peers` 刷新设备状态。
5. UI 输入配对码调用 `set_pair_code`，更新过滤规则。

## 文件结构（核心路径）

### 仓库根
- `Cargo.toml`：workspace + 核心库定义
- `crates/`：Rust 核心库
- `apps/`：桌面端与前端
- `doc/`：文档
- `data/`：运行时数据

### Core（Rust）
- `crates/core/lib.rs`：`start_backend()`、`AppState`
- `crates/core/net/discovery/mod.rs`：UDP 发现
- `crates/core/net/session/mod.rs`：会话状态机 + 授权 + 心跳 + 剪贴板同步
- `crates/core/net/quic/mod.rs`：UDP stub 通道（QUIC/TLS 待接入）
- `crates/core/net/protocol.rs`：消息结构与编解码
- `crates/core/storage/mod.rs`：信任列表、`device_id` 与 `device_name` 持久化
- `crates/core/core/*`：配置/日志/加密/ID

### Desktop（Tauri 后端）
- `apps/desktop/src/main.rs`：命令桥接
- `apps/desktop/tauri.conf.json`：Tauri 配置
- `apps/desktop/build.rs`：build 脚本
- `apps/desktop/icons/icon.ico`：Windows icon

### UI（Vite + React）
- `apps/ui/src/App.tsx`：连接页面
- `apps/ui/src/styles.css`：样式

## 当前能力范围
- 发现/握手/授权/信任持久化（支持清信任与重新授权）
- 心跳与超时降级 + 自动重试（仅用户发起）
- QUIC/TLS 自签证书 + 指纹钉扎校验
- UI 角色切换（控制端/被控端）、授权、移除设备、错误提示
- 发现在线与连接在线分离展示
- 剪贴板文本同步（文本）
- 键鼠事件捕获与远端注入（Windows Raw Input + Enigo）
- 单屏跨屏边界与鼠标锁定/释放

## 已知限制
- QUIC/TLS 已接入，但证书变更仍需手动重新授权
- 多显示器映射与 DPI/速度一致性未接入
