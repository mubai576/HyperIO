# 输入映射与虚拟显示器布局

更新时间：2026-03-21
版本：`1.0.0`

## 目标
- 让控制端屏幕编辑直接维护虚拟显示器布局。
- 让鼠标跨屏目标选择基于虚拟显示器矩形，而不是固定单边规则。
- 让布局吸附后的结果立即持久化，避免刷新后丢失。

## 当前实现
### 控制端布局编辑
- 画布中的每块屏幕对应一个虚拟显示器。
- 用户拖拽、吸附、重置时，修改的是虚拟显示器位置。
- 画布缩放只用于显示，不应改变实际布局数据。

### 吸附与持久化
- 每次完成吸附计算后，都会写回本地存储。
- 当前主存储键为 `hyperio.controller.layout.v2`。
- 数据结构包含：
  - `positions`
  - `snaps`

### 鼠标目标选择
- 后端维护控制端当前虚拟布局。
- 鼠标越过边界后，通过命中测试选择所在虚拟显示器。
- 目标设备、虚拟矩形和相对坐标共同决定远端注入位置。

## 当前约束
- 当前重点是 Windows 桌面端。
- 多显示器布局已按虚拟显示器模型处理，但仍需持续打磨 DPI、速度一致性和更复杂拓扑。

## 相关位置
- `apps/ui/src/hooks/useControllerLayout.ts`
- `apps/ui/src/components/controller/ControllerLayoutCanvas.tsx`
- `apps/desktop/src/commands/peer.rs`
- `apps/desktop/src/raw_input/windows/`
- `crates/core/lib.rs`
