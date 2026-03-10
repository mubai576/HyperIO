# HyperIO 协议字段与数据结构草案（M0）

默认编码：bincode
备选编码：serde_json（调试与互通）

## 版本与兼容性
- protocol_version: u16
- min_compatible_version: u16
- versioning 规则
  - 主版本变更: 不兼容
  - 次版本变更: 向后兼容

## 统一消息外壳（Envelope）
- msg_type: String
- protocol_version: u16
- seq: u64
- ts_ms: u64
- payload: bytes (bincode/json)

## 设备标识
- device_id: String (UUIDv4 or stable id)
- device_name: String
- platform: "windows"
- version: semver
- capabilities: bitflags (u32)

## 发现广播（UDP）
- msg_type: "discovery"
- device_id
- device_name
- platform
- version
- pair_code_hash: SHA256(6-digit)
- capabilities
- listen_port: u16
- protocol_version

## 连接握手（QUIC 内部）
- msg_type: "handshake"
- device_id
- device_name
- platform
- version
- capabilities
- nonce: [u8;16]
- protocol_version

## 授权请求
- msg_type: "auth_request"
- requester_id
- requester_name
- requested_caps
- request_time

## 授权响应
- msg_type: "auth_response"
- accept: bool
- allowed_caps
- reason (optional)

## 心跳
- msg_type: "heartbeat"
- device_id
- ts_ms

## 断连
- msg_type: "goodbye"
- device_id
- reason

## 信任记录（本地持久化）
- peer_id
- peer_name
- peer_pubkey_fingerprint
- allowed_caps
- trust_level
- last_seen

## 通道类型
- input
- clipboard
- file
- stream

## 编码约定
- 默认使用 bincode 序列化
- 在 debug 模式或兼容需求下可切换为 json
- envelope.payload 包含具体消息结构
