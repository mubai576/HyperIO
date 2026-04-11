# HyperIO 鍙戝竷璇存槑

鏇存柊鏃堕棿锛?026-03-21
鐗堟湰锛歚1.0.0`

## 鐩爣
浣跨敤 GitHub Actions 鎵嬪姩瑙﹀彂妗岄潰绔墦鍖咃紝骞朵笅杞界敓鎴愮殑 Windows 浜х墿銆?
## 鎵嬪姩鎵撳寘
1. 鎵撳紑 GitHub 浠撳簱鐨?`Actions` 椤甸潰銆?2. 閫夋嫨 `Build Desktop` 宸ヤ綔娴併€?3. 鐐瑰嚮 `Run workflow`銆?4. 绛夊緟宸ヤ綔娴佹墽琛屽畬鎴愩€?
## 浜х墿
宸ヤ綔娴佸畬鎴愬悗浼氫笂浼犱袱涓?artifact锛?- `hyperio-windows-exe`
  鍖呭惈 Windows 鍙墽琛屾枃浠躲€?- `hyperio-windows-bundle`
  鍖呭惈 NSIS 瀹夎鍖呯瓑 Tauri bundle 杈撳嚭銆?
## 褰撳墠娴佹按绾夸綅缃?- `.github/workflows/build-desktop.yml`

## 鏈湴鎵撳寘
濡傛灉闇€瑕佸湪鏈湴鐢熸垚妗岄潰鍖咃細

```powershell
cd HyperIO
npm ci
npm run tauri build
```

建议始终从仓库根目录执行 `npm run tauri build`。当前 `beforeBuildCommand` 在仓库根目录运行，前端目录也是仓库根目录。
濡傛灉甯屾湜鏈湴鍚屾椂鐢熸垚瀹夎鍖咃紝浣跨敤锛?
```powershell
npm run tauri build -- --bundles nsis --no-sign
```

褰撳墠椤圭洰鐨?NSIS 瀹夎鍣ㄥ凡閰嶇疆涓虹畝浣撲腑鏂囷紝骞跺叧闂瑷€閫夋嫨寮圭獥銆?
濡傛灉閲嶆柊鎵撳寘鏃跺嚭鐜?`鎷掔粷璁块棶銆?(os error 5)`锛屼紭鍏堟鏌ユ槸鍚︽湁鏃х殑瀹夎鍖呮垨搴旂敤杩涚▼浠嶅湪杩愯銆傚父瑙佹儏鍐垫槸涓婁竴娆＄敓鎴愮殑 `HyperIO_1.0.0_x64-setup.exe` 姝ｅ湪琚郴缁熷崰鐢紝瀵艰嚧 NSIS 鏃犳硶瑕嗙洊杈撳嚭鏂囦欢銆?
## 鍙戝竷鍓嶅缓璁鏌?- `src-tauri/Cargo.toml` 鐗堟湰鍙?- `crates/core/Cargo.toml` 鐗堟湰鍙?- `src-tauri/tauri.conf.json` 鐗堟湰鍙?- `package.json` 鐗堟湰鍙?- `README.md` 涓?`docs/STATUS.md` 鏄惁宸插悓姝ュ綋鍓嶇増鏈姸鎬?





