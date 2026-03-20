# HyperIO

分布式跨设备协同工具（Rust + Tauri）。在同一局域网内实现多设备对等互联：无主从、无中心服务器，支持无缝键鼠跨屏、全局剪贴板、虚拟共享区（本地存储 + 按需传输）与窗口流化远程显示。强调丝滑体验、安全可控、低资源占用。

**产品定位**
1. 局域网内的 P2P 协同工具，所有设备地位平等。
2. 一套键鼠控制多设备，跨屏无感。
3. 数据不出本机：文件默认只展示元信息，按需传输。
4. 以体验为核心：低延迟、高可靠、可视化友好。

**核心能力**
1. 组网与发现：UDP 广播自动发现 + 配对码组网 + 设备信任。
2. QUIC/TLS：自签证书 + 指纹钉扎，局域网端到端加密。
3. 键鼠跨屏：多显示器自动对齐，DPI 与分辨率适配，优先级最高的输入通道。
4. 剪贴板共享：文本与图片实时同步，去重与防循环。
5. 虚拟共享区：本地存储，按需拉取，断点续传与哈希秒传。
6. 窗口流化：应用不迁移，仅流化显示与交互，硬件编解码加速。

**安全与权限**
1. 配对码仅广播哈希，防止误连与泄露。
2. QUIC + TLS 端到端加密，指纹钉扎防中间人。
3. 设备接入需用户确认，可设置功能开关与白名单。

**技术栈**
1. Rust
2. Tauri
3. QUIC(quinn) + UDP 广播
4. rdev + enigo
5. arboard
6. Windows Graphics Capture / macOS ScreenCaptureKit
7. H.264 + 硬件编解码
8. serde + bincode
9. SHA256 + TLS

**仓库结构（当前）**
1. `crates/core`：Rust 核心库
2. `apps/desktop`：Tauri 后端
3. `apps/ui`：Vite 前端

**开发环境**
1. Node.js 20+
2. npm 10+
3. Rust stable
4. Windows 用于桌面端本地运行与完整测试

**常用命令**
1. 前端开发：`cd apps/ui && npm run dev`
2. 前端类型检查：`cd apps/ui && npm run typecheck`
3. 前端静态检查：`cd apps/ui && npm run lint`
4. 前端构建：`cd apps/ui && npm run build`
5. 前端格式化：`cd apps/ui && npm run format`
6. 前端格式检查：`cd apps/ui && npm run format:check`
7. Rust 格式检查：`cargo fmt --check`
8. Rust 静态检查：`cargo clippy --workspace --all-targets -- -D warnings`
9. Rust 测试：`cargo test`

**本地提交门禁**
1. 启用 hooks：
   `.\scripts\setup-hooks.bat`
   或
   `powershell -ExecutionPolicy Bypass -File .\scripts\setup-hooks.ps1`
2. `pre-commit` 会执行：
   对已暂存的前端文件执行 `prettier --check`
   对已暂存的前端文件执行 `eslint`
3. `pre-push` 会执行：
   `cd apps/ui && npm run typecheck`
   `cargo test`

**CI 覆盖**
1. 前端：`typecheck`、`lint`、`build`
2. Rust：`fmt --check`、`clippy -D warnings`、`cargo test`
3. 工作流文件：`.github/workflows/ci.yml`

**里程碑概览**
1. M0 需求冻结与架构设计
2. M1 组网发现 + 连接握手可用
3. M2 键鼠跨屏与剪贴板同步可用
4. M3 虚拟共享区与传输可用
5. M4 窗口流化可用
6. M5 体验优化与稳定性

**下一步**
1. 详见 `docs/TODO.md`
2. 命令与环境变量参见 `docs/COMMANDS_ENV.md`
3. 架构梳理参见 `docs/architecture/overview.md`
