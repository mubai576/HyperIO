# HyperIO 运行命令与环境变量

更新时间：2026-03-21
版本：`1.0.0`

## 本地开发命令
### 前端
- `cd apps/ui`
- `npm ci`
- `npm run dev`
- `npm run typecheck`
- `npm run lint`
- `npm run test`
- `npm run build`

### Rust
- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test`

### 桌面端打包
- `cd apps/desktop`
- `cargo tauri build`

## GitHub Actions
- `CI`
  自动执行前端检查、Rust 检查与测试。
- `Build Desktop`
  手动执行，生成 Windows `exe` 与 `bundle` artifact。

## 运行时控制台命令
- `code 123456`
  设置 6 位配对码，并广播其哈希。
- `code`
  清空配对码。
- `allow <peer_id>`
  允许指定设备。
- `deny <peer_id>`
  拒绝指定设备。
- `discover <ip>`
  向指定 IP 发送一次发现单播。
- `peers`
  输出当前已发现和已授权设备。
- `rx handshake`
  调试用，模拟接收握手消息。
- `rx auth_request`
  调试用，模拟接收授权请求。
- `rx auth_response`
  调试用，模拟接收授权响应。

## 环境变量
- `HYPERIO_PAIR_CODE`
  启动时设置 6 位配对码。
- `HYPERIO_CODEC`
  消息编码格式，可选 `bincode` 或 `json`。
- `HYPERIO_DEVICE_ID_PREFIX`
  设备 ID 前缀，可用于调试或兼容标记。

## 持久化文件
- `data/config.json`
  保存 `device_id`、`device_name`、`run_as_admin`、`launch_on_boot`、`silent_start` 等配置。
- `data/trust.json`
  保存受信任设备列表。
- `data/console.log`
  保存桌面端与核心库日志。

## 前端本地存储
- `hyperio.controller.positions.v1`
  兼容旧版的控制端布局位置键。
- `hyperio.controller.layout.v2`
  当前使用的控制端布局键，保存虚拟显示器 `positions` 与 `snaps`。
