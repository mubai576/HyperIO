# HyperIO 杩愯鍛戒护涓庣幆澧冨彉閲?
鏇存柊鏃堕棿锛?026-03-21
鐗堟湰锛歚1.0.0`

## 鏈湴寮€鍙戝懡浠?### 鍓嶇
- `# from repo root`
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

### 妗岄潰绔墦鍖?- `npm run tauri build`

## GitHub Actions
- `CI`
  鑷姩鎵ц鍓嶇妫€鏌ャ€丷ust 妫€鏌ヤ笌娴嬭瘯銆?- `Build Desktop`
  鎵嬪姩鎵ц锛岀敓鎴?Windows `exe` 涓?`bundle` artifact銆?
## 杩愯鏃舵帶鍒跺彴鍛戒护
- `code 123456`
  璁剧疆 6 浣嶉厤瀵圭爜锛屽苟骞挎挱鍏跺搱甯屻€?- `code`
  娓呯┖閰嶅鐮併€?- `allow <peer_id>`
  鍏佽鎸囧畾璁惧銆?- `deny <peer_id>`
  鎷掔粷鎸囧畾璁惧銆?- `discover <ip>`
  鍚戞寚瀹?IP 鍙戦€佷竴娆″彂鐜板崟鎾€?- `peers`
  杈撳嚭褰撳墠宸插彂鐜板拰宸叉巿鏉冭澶囥€?- `rx handshake`
  璋冭瘯鐢紝妯℃嫙鎺ユ敹鎻℃墜娑堟伅銆?- `rx auth_request`
  璋冭瘯鐢紝妯℃嫙鎺ユ敹鎺堟潈璇锋眰銆?- `rx auth_response`
  璋冭瘯鐢紝妯℃嫙鎺ユ敹鎺堟潈鍝嶅簲銆?
## 鐜鍙橀噺
- `HYPERIO_PAIR_CODE`
  鍚姩鏃惰缃?6 浣嶉厤瀵圭爜銆?- `HYPERIO_CODEC`
  娑堟伅缂栫爜鏍煎紡锛屽彲閫?`bincode` 鎴?`json`銆?- `HYPERIO_DEVICE_ID_PREFIX`
  璁惧 ID 鍓嶇紑锛屽彲鐢ㄤ簬璋冭瘯鎴栧吋瀹规爣璁般€?
## 鎸佷箙鍖栨枃浠?- `data/config.json`
  淇濆瓨 `device_id`銆乣device_name`銆乣run_as_admin`銆乣launch_on_boot`銆乣silent_start` 绛夐厤缃€?- `data/trust.json`
  淇濆瓨鍙椾俊浠昏澶囧垪琛ㄣ€?- `data/console.log`
  淇濆瓨妗岄潰绔笌鏍稿績搴撴棩蹇椼€?
## 鍓嶇鏈湴瀛樺偍
- `hyperio.controller.positions.v1`
  鍏煎鏃х増鐨勬帶鍒剁甯冨眬浣嶇疆閿€?- `hyperio.controller.layout.v2`
  褰撳墠浣跨敤鐨勬帶鍒剁甯冨眬閿紝淇濆瓨铏氭嫙鏄剧ず鍣?`positions` 涓?`snaps`銆?



