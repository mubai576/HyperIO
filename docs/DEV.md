# HyperIO 开发说明

更新时间：2026-03-21
版本：`1.0.0`

## 环境要求
- Node.js 20+
- npm 10+
- Rust stable
- Windows 10/11

## 常用命令
```powershell
# 前端
cd apps/ui
npm ci
npm run dev
npm run typecheck
npm run lint
npm run test
npm run build

# Rust
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
```

## 本地 hooks
```powershell
.\scripts\setup-hooks.bat
# 或
powershell -ExecutionPolicy Bypass -File .\scripts\setup-hooks.ps1
```

## 提交门禁
- `pre-commit`
  检查已暂存前端文件的 Prettier 与 ESLint。
- `pre-push`
  执行 `npm run typecheck` 和 `cargo test`。

## 打包
```powershell
cd apps/desktop
cargo tauri build
```

## GitHub Actions
- `CI`
  执行前端检查、Rust 检查与测试。
- `Build Desktop`
  手动触发，生成 Windows `exe` 与 `bundle` artifact。
