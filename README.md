# HyperIO

HyperIO 是一个面向局域网场景的跨设备协同工具，当前以 Windows 桌面端为主。项目使用 Rust + Tauri 构建，目标是提供低延迟、可控、安全的跨屏控制体验。

当前版本：`1.0.0`

## 当前能力
- 局域网设备发现与配对码过滤
- 基于 QUIC/TLS 的安全连接与信任持久化
- 控制端 / 被控端 / 设置 三态桌面界面
- 控制端虚拟显示器布局编辑
- 基于虚拟显示器布局的鼠标跨屏路由
- 键鼠输入转发与远端注入
- 剪贴板同步基础能力
- Windows 权限检测、管理员模式、开机自启、静默启动

## 仓库结构
- `crates/core`
  Rust 核心库，负责发现、会话、协议、存储与输入路由。
- `apps/desktop`
  Tauri 桌面端后端与系统集成。
- `apps/ui`
  React + Vite 前端界面。
- `docs`
  当前维护中的项目文档。
- `docs/archive`
  历史设计稿、阶段性计划与归档资料。

## GitHub Actions
- `CI`
  执行前端检查、Rust 检查与测试。
- `Build Desktop`
  支持手动触发，生成 Windows 可执行文件与 Tauri bundle artifact。

## 文档导航
- [文档索引](./docs/INDEX.md)
- [功能状态](./docs/STATUS.md)
- [开发说明](./docs/DEV.md)
- [架构总览](./docs/architecture/overview.md)
- [运行命令与环境变量](./docs/COMMANDS_ENV.md)
- [输入映射与虚拟显示器布局](./docs/input-mapping.md)
- [Windows 权限说明](./docs/windows-permissions.md)
