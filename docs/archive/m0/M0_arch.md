# HyperIO 模块结构（M0）

## Rust 侧模块
- core: config / ids / time / errors / crypto
- net:
    - discovery (udp)
    - quic (quinn)
    - session (handshake, trust)
- input:
    - capture (rdev)
    - inject (enigo)
- clipboard:
    - sync (arboard)
    - dedup / loop-prevent
- fs:
    - virtual-share
    - transfer (chunked, resume, hash)
- stream:
    - capture (WGC)
    - encode (H.264)
    - transport
- ui: Tauri bindings / events
- metrics: latency/throughput/health
- storage: trust/db/log

## 代码结构建议
- src/lib.rs: 核心库入口
- src/bin/hyperio.rs: CLI/daemon 入口
- src/tauri.rs: UI 桥接入口（后续）

## 运行形态
- UI 进程：负责用户交互与授权提示。
- 后台进程（daemon）：常驻发现/连接/数据通道。
