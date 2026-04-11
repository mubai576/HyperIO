# HyperIO 寮€鍙戣鏄?
鏇存柊鏃堕棿锛?026-03-21
鐗堟湰锛歚1.0.0`

## 鐜瑕佹眰
- Node.js 20+
- npm 10+
- Rust stable
- Windows 10/11

## 甯哥敤鍛戒护
```powershell
# 鍓嶇
# from repo root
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

## 鏈湴 hooks
```powershell
.\scripts\setup-hooks.bat
# 鎴?powershell -ExecutionPolicy Bypass -File .\scripts\setup-hooks.ps1
```

## 鎻愪氦闂ㄧ
- `pre-commit`
  妫€鏌ュ凡鏆傚瓨鍓嶇鏂囦欢鐨?Prettier 涓?ESLint銆?- `pre-push`
  鎵ц `npm run typecheck` 鍜?`cargo test`銆?
## 鎵撳寘
```powershell
npm run tauri build
```

## GitHub Actions
- `CI`
  鎵ц鍓嶇妫€鏌ャ€丷ust 妫€鏌ヤ笌娴嬭瘯銆?- `Build Desktop`
  鎵嬪姩瑙﹀彂锛岀敓鎴?Windows `exe` 涓?`bundle` artifact銆?



