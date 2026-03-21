# HyperIO 发布说明

更新时间：2026-03-21
版本：`1.0.0`

## 目标
使用 GitHub Actions 手动触发桌面端打包，并下载生成的 Windows 产物。

## 手动打包
1. 打开 GitHub 仓库的 `Actions` 页面。
2. 选择 `Build Desktop` 工作流。
3. 点击 `Run workflow`。
4. 等待工作流执行完成。

## 产物
工作流完成后会上传两个 artifact：
- `hyperio-windows-exe`
  包含 Windows 可执行文件。
- `hyperio-windows-bundle`
  包含 NSIS 安装包等 Tauri bundle 输出。

## 当前流水线位置
- `.github/workflows/build-desktop.yml`

## 本地打包
如果需要在本地生成桌面包：

```powershell
cd apps/ui
npm ci

cd ../..
cargo tauri build
```

建议始终从仓库根目录执行 `cargo tauri build`。当前 Tauri 配置里的前端构建路径按仓库根目录解析 `apps/ui`。
建议始终从仓库根目录执行 `cargo tauri build`。当前 Tauri 配置中的 `beforeBuildCommand` 会以 `apps/` 为基准目录解析前端路径，因此使用的是 `ui`，对应实际目录 `apps/ui`。

如果希望本地同时生成安装包，使用：

```powershell
cargo tauri build --bundles nsis --no-sign
```

## 发布前建议检查
- `apps/desktop/Cargo.toml` 版本号
- `crates/core/Cargo.toml` 版本号
- `apps/desktop/tauri.conf.json` 版本号
- `apps/ui/package.json` 版本号
- `README.md` 与 `docs/STATUS.md` 是否已同步当前版本状态
