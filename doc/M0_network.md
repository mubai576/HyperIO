# HyperIO 网络拓扑与协议草案（M0）

## 拓扑
- 局域网内多点 P2P。
- 发现层：UDP 广播。
- 连接层：QUIC（TLS）。
- 业务通道：多路复用（输入/剪贴板/文件/流化）。

## 发现（UDP 广播）
- Broadcast Address: 255.255.255.255:PORT（或子网广播）
- 广播周期：1s~3s
- 广播包内容（示例）：
    - device_id
    - device_name
    - platform
    - version
    - pair_code_hash (SHA256 of 6-digit code)
    - capabilities (bitflags)
- 过滤：只有 pair_code_hash 匹配者显示“可配对”。

## 握手与信任（QUIC + TLS）
1. 设备 A 在 UI 输入 6 位配对码，开始监听 + 广播哈希。
2. 设备 B 发现 A（哈希匹配）并发起 QUIC 连接。
3. QUIC 握手完成后，交换 DeviceInfo 与功能集。
4. B 发送配对确认请求，A 本地弹窗确认。
5. 确认后，双方生成并保存 Trust Record：
    - peer_id
    - peer_pubkey 或证书指纹
    - trust_level
    - allowed_caps
6. 后续自动连接直接基于 trust record。

## 安全策略
- 广播仅含配对码哈希，不泄露明文。
- QUIC/TLS 端到端加密。
- 本地白名单授权，支持撤销。

## 通道划分（建议）
- ch:input（最高优先级，低延迟）
- ch:clipboard
- ch:file
- ch:stream

## 公网扩展预留
- 接口保留 `transport=lan|wan` 模式参数。
- 允许 future: relay / punch-through 插件化接入。
