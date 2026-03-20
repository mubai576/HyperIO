# HyperIO 运行命令与环境变量

此文档用于记录当前支持的命令与环境变量。
更新规则：任何新增/修改/删除命令或环境变量时，必须同步更新此文档。

## 命令（运行中控制台输入）
- `code 123456`
  - 设置 6 位配对码（会计算 SHA256 并广播哈希）
- `code`
  - 清空配对码
- `allow <peer_id>`
  - 允许指定设备
- `deny <peer_id>`
  - 拒绝指定设备
- `rx handshake`
  - 模拟接收 handshake（调试）
- `rx auth_request`
  - 模拟接收 auth_request（调试）
- `rx auth_response`
  - 模拟接收 auth_response（调试）
- `discover <ip>`
  - 向指定 IP 的 38600 端口发送一次 discovery 单播
- `peers`
  - 输出已发现/已授权设备列表

## 环境变量
- `HYPERIO_PAIR_CODE`
  - 启动时设置 6 位配对码
  - 无效值会忽略并输出警告
- `HYPERIO_CODEC`
  - 编码格式：`bincode`（默认）或 `json`
  - 例：`set HYPERIO_CODEC=json`
- `HYPERIO_DEVICE_ID_PREFIX`
  - 设备 ID 前缀（可用作版本位/兼容标记）
  - 例：`set HYPERIO_DEVICE_ID_PREFIX=v1`
 
## 持久化
- 信任列表：`data/trust.json`
- 配置文件：`data/config.json`
  - 当前保存 `device_id`、`device_name`、`run_as_admin`、`launch_on_boot` 与 `silent_start`
  - 旧版 `data/device_id`、`data/settings.json` 会在读取后迁移写回到该文件
  - Windows 下启用开机自启时，会同步写入当前用户的 `Run` 注册表项
- 控制台日志：`data/console.log`
  - 核心库的 `logln!` 输出和桌面端输入诊断日志都会写入这一份文件
