# HyperIO 1.1.0 绐楀彛娴佸寲瀹炴柦娓呭崟

鏇存柊鏃堕棿锛?026-03-22  
鍏宠仈鏂囨。锛歔1.1.0 绐楀彛娴佸寲涓庣粺涓€铏氭嫙妗岄潰鏂规](./window-streaming-1.1.0.md)

## 鐩爣
灏?`1.1.0` 涓绘柟妗堟媶鎴愬彲鎵ц鐨勬ā鍧椾换鍔°€侀噷绋嬬鍜岄獙鏀堕」锛屼綔涓虹増鏈紑鍙戜富绾裤€?
## 浜や粯杈圭晫
`1.1.0` 鐨勬渶缁堜氦浠樹互鈥滃崟绐楀彛娴佸寲 + 缁熶竴铏氭嫙妗岄潰 + 铏氭嫙鍏夋爣 + 杈撳叆浠茶 + 璺ㄥ睆鍗婄獥娓叉煋鈥濊窇閫氫负鍑嗐€?
涓嶄互浠ヤ笅鑳藉姏涓哄彂甯冨墠缃細
- 浠绘剰搴旂敤绯荤粺绾ц法璁惧鎷栨斁
- 澶氭帶鍒惰€呭崗浣?- 闈?Windows 骞冲彴鏀寔
- 瀹屾暣澶氱獥鍙ｇ獥鍙ｇ鐞嗗櫒

## 浠诲姟鎬昏

### P0 鏍稿績閾捐矾
- 寤虹珛绐楀彛娴佸寲妯″紡鐨勭嫭绔嬭緭鍏ユā鍨?- 寮曞叆 `virtual_cursor_pos`
- 绂佺敤绐楀彛娴佸寲妯″紡涓嬬殑 `(1,1)` 鍏夋爣閿佸畾
- 寤虹珛 `InputArbiter`
- 寤虹珛 `WindowSurface` 妯″瀷
- 鎵撻€氬崟绐楀彛鎹曡幏涓庢樉绀?- 鎵撻€氳法绔鍓覆鏌?- 鎵撻€氭嫋鍔ㄧ姸鎬佹満

### P1 绋冲畾鎬?- 鏂繛涓庤秴鏃跺洖婊?- DPI 涓庡鏄剧ず鍣ㄦ牎姝?- 杈撳叆娉ㄥ叆鍥炵幆闅旂
- 鏃ュ織銆佽皟璇曢潰鏉垮拰璇婃柇淇℃伅

### P2 浣撻獙琛ラ綈
- 闊抽闅忔祦
- 鏁村睆娴佸寲鍥為€€
- 浼氳瘽鎭㈠鎻愮ず
- 鏇寸粏鐨勭獥鍙ｇ姸鎬佸悓姝?
## 妯″潡鎷嗗垎

## `crates/core`

### 1. `net/protocol.rs`
鏂板鎴栨墿灞曠殑鍗忚娑堟伅锛?- `WindowList`
- `WindowOpen`
- `WindowClose`
- `WindowFrame`
- `WindowSurfaceUpdate`
- `VirtualCursorState`
- `InputOwnershipState`
- `DragSessionState`

楠屾敹鏍囧噯锛?- 娑堟伅缁撴瀯鍙簭鍒楀寲
- 娑堟伅甯︾増鏈瓧娈垫垨鍙吋瀹规墿灞曞瓧娈?- 鍗曞厓娴嬭瘯瑕嗙洊缂栫爜鍜岃В鐮?
### 2. `net/session/mod.rs`
鏂板鑱岃矗锛?- 缁存姢绐楀彛娴佸寲浼氳瘽鐢熷懡鍛ㄦ湡
- 缁存姢鎺у埗鏉冨綊灞炲拰鎷栧姩鐘舵€?- 缁存姢绐楀彛 surface 涓庤澶囪鍙ｆ槧灏?
寤鸿鏂板鏁版嵁缁撴瀯锛?- `WindowSession`
- `WindowSurface`
- `VirtualCursorState`
- `InputOwnership`
- `DragSession`

寤鸿鏂板鑳藉姏锛?- `request_window_stream(window_id)`
- `close_window_stream(window_id)`
- `update_virtual_cursor(...)`
- `begin_drag_session(...)`
- `update_drag_session(...)`
- `end_drag_session(...)`

楠屾敹鏍囧噯锛?- 浼氳瘽绠＄悊涓嶇牬鍧忕幇鏈?peer/session 鍩虹閫昏緫
- 杈撳叆鎺у埗鏉冨拰鎷栧姩鐘舵€佸彲浠ョ嫭绔嬫煡璇?- 鏂繛鏃跺彲瑙﹀彂鎺у埗鏉冨洖鏀?
### 3. `input/mod.rs`
鐜扮姸锛?- 褰撳墠宸叉敮鎸?`mouse_move_rel`銆乣mouse_move_abs`銆乣cursor_visible`銆乣cursor_lock`
- 褰撳墠 `cursor_lock` 閫氳繃 `ClipCursor` 灏嗗厜鏍囬攣鍒板浐瀹氬尯鍩?
`1.1.0` 璋冩暣锛?- 淇濈暀鏃ц繙鎺ц矾寰?- 涓虹獥鍙ｆ祦鍖栨ā寮忔柊澧炵嫭绔嬭緭鍏ユā寮?- 涓嶅啀璁╃獥鍙ｆ祦鍖栭€昏緫渚濊禆绯荤粺鍏夋爣缁濆浣嶇疆

寤鸿鏂板鍐呭锛?- `InputMode::RemoteControl`
- `InputMode::WindowStreaming`
- `InputSource`
- 杈撳叆浜嬩欢鏉ユ簮鏍囪锛岄伩鍏嶆敞鍏ュ洖鐜?
楠屾敹鏍囧噯锛?- 绐楀彛娴佸寲妯″紡涓嬩笉鍐嶈皟鐢ㄦ棫鐨勫浐瀹氱偣閿佸畾绛栫暐
- 鐜版湁杩滄帶妯″紡琛屼负涓嶅洖褰?
### 4. `stream/mod.rs`
鐜扮姸锛?- 浠嶆槸 stub

`1.1.0` 鐩爣锛?- 鎻愪緵鍗曠獥鍙ｆ祦鐨勬娊璞″叆鍙?
寤鸿鏈€灏忔帴鍙ｏ細
- `start_window_stream(window_id, session_id)`
- `stop_window_stream(window_id, session_id)`
- `publish_frame(window_id, frame_meta, bytes)`

楠屾敹鏍囧噯锛?- 鑳芥壙杞藉崟绐楀彛甯ф祦
- 鍏佽鍚庣画鏇挎崲缂栫爜瀹炵幇

## `src-tauri`

### 1. 骞冲彴绐楀彛鑳藉姏
寤鸿鎵╁睍浣嶇疆锛?- [platform.rs](C:/Users/s1973/RustroverProjects/HyperIO/src-tauri/src/platform.rs)
- 鏂板 `window_streaming` 瀛愭ā鍧?
浠诲姟锛?- 鏋氫妇椤跺眰绐楀彛
- 杩囨护涓嶅彲娴佸寲绐楀彛
- 鑾峰彇绐楀彛鏍囬銆佸彞鏌勩€佺煩褰€佹渶灏忓寲鐘舵€?- 鐩戝惉绐楀彛鐢熷懡鍛ㄦ湡

寤鸿鏁版嵁缁撴瀯锛?- `PlatformWindowInfo`
- `PlatformWindowHandle`

楠屾敹鏍囧噯锛?- 鑳藉垪鍑虹ǔ瀹氱殑绐楀彛娓呭崟
- 鑳芥嬁鍒扮獥鍙ｇ煩褰㈠彉鍖?
### 2. 鍗曠獥鍙ｆ崟鑾?浠诲姟锛?- 涓烘寚瀹氱獥鍙ｅ缓绔嬫崟鑾蜂細璇?- 杈撳嚭缁熶竴甯ф牸寮忔垨甯у厓淇℃伅
- 澶勭悊绐楀彛鏈€灏忓寲銆侀伄鎸°€佸叧闂?
楠屾敹鏍囧噯锛?- 鑳藉鍗曠獥鍙ｆ寔缁緭鍑哄抚
- 绐楀彛鍏抽棴鍚庝細璇濊嚜鍔ㄧ粨鏉?
### 3. 鍘熷杈撳叆閲囬泦
寤鸿浣嶇疆锛?- [raw_input/windows/mod.rs](C:/Users/s1973/RustroverProjects/HyperIO/src-tauri/src/raw_input/windows/mod.rs)
- [raw_input/windows/runtime.rs](C:/Users/s1973/RustroverProjects/HyperIO/src-tauri/src/raw_input/windows/runtime.rs)

浠诲姟锛?- 缁熶竴杈撳嚭 `dx/dy` 鍜屾寜閿簨浠?- 鏍囪杈撳叆鏉ユ簮
- 涓虹獥鍙ｆ祦鍖栨ā寮忔彁渚涚ǔ瀹氱殑鐩稿绉诲姩璇箟

楠屾敹鏍囧噯锛?- 閲囬泦灞傚彲浠ョ嫭绔嬭緭鍑虹粺涓€浜嬩欢
- 涓嶇洿鎺ユ妸绯荤粺鍧愭爣鏆撮湶涓轰笟鍔＄湡鐩?
### 4. 绯荤粺鍏夋爣闅愯棌
浠诲姟锛?- 涓虹獥鍙ｆ祦鍖栨ā寮忔彁渚涒€滈殣钘忕郴缁熷厜鏍団€濊兘鍔?- 淇濇寔鏃ц繙鎺фā寮忓吋瀹?- 閬垮厤 `ShowCursor` 璁℃暟澶辨帶

寤鸿绛栫暐锛?- 绗竴浼樺厛绾ф槸璁╃獥鍙ｆ祦鍖栨ā寮忎笉渚濊禆绯荤粺绠ご
- 鑻ョ户缁娇鐢?`ShowCursor`锛屽繀椤诲皝瑁呮垚鍗曠偣鎺у埗
- 鍚庣画鍙垏鍒伴€忔槑 cursor 鏂规

楠屾敹鏍囧噯锛?- 绐楀彛娴佸寲妯″紡涓嬬郴缁熷厜鏍囧彲闅愯棌
- 涓嶅奖鍝嶈櫄鎷熷厜鏍囨樉绀?
### 5. Tauri Commands
寤鸿鎵╁睍浣嶇疆锛?- [commands/peer.rs](C:/Users/s1973/RustroverProjects/HyperIO/src-tauri/src/commands/peer.rs)
- 鏂板 `commands/window_streaming.rs`

寤鸿鍛戒护锛?- `list_streamable_windows`
- `open_window_stream`
- `close_window_stream`
- `get_virtual_cursor_state`
- `set_window_streaming_mode`
- `move_window_surface`

楠屾敹鏍囧噯锛?- 鍓嶇鍙互瀹屾暣椹卞姩绐楀彛娴佸寲閾捐矾
- 鍛戒护杈圭晫娓呮櫚锛屼笉鎶婂ぇ閲忓钩鍙扮粏鑺傛毚闇茬粰 UI

## `.`

### 1. 娴佸寲妯″紡鐘舵€佺鐞?寤鸿鏂板 hook锛?- `useWindowStreamingState`
- `useVirtualCursor`
- `useInputOwnership`

鑱岃矗锛?- 绠＄悊绐楀彛娴佸寲浼氳瘽鍒楄〃
- 璁㈤槄铏氭嫙鍏夋爣鐘舵€?- 绠＄悊鎺у埗鏉冪姸鎬佸睍绀?
楠屾敹鏍囧噯锛?- 鍓嶇鐘舵€佷笌鍚庣浼氳瘽淇濇寔鍚屾
- 涓嶆妸澶嶆潅鏃跺簭鍐欒繘鍗曚釜椤甸潰缁勪欢

### 2. 铏氭嫙鍏夋爣鍙犲姞灞?寤鸿鏂板缁勪欢锛?- `CursorOverlay`

鑱岃矗锛?- 鎸?`virtual_cursor_pos` 缁樺埗鍏夋爣
- 鍦ㄧ獥鍙ｆ祦鍖栨ā寮忕敓鏁?- 涓嶆嫤鎴紶鏍囦簨浠?
楠屾敹鏍囧噯锛?- 鑳藉湪鎺у埗绔纭樉绀鸿櫄鎷熷厜鏍?- 鎷栧姩鏃跺厜鏍囦綅缃ǔ瀹?
### 3. 绐楀彛 surface 瑙嗗浘
寤鸿鏂板缁勪欢锛?- `WindowSurfaceLayer`
- `WindowStreamViewport`

鑱岃矗锛?- 鎸?`window_surface_rect` 鍜?`device_viewport_rect` 璁＄畻瑁佸壀
- 灞曠ず鏈鍙閮ㄥ垎
- 鏀寔鎷栧姩鍙嶉鍜岄€変腑鎬?
楠屾敹鏍囧噯锛?- 鍚屼竴涓獥鍙ｅ彲鍦ㄤ袱涓鍚屾椂鏄剧ず涓嶅悓瑁佺墖
- 榧犳爣鏉惧紑鍚庤法绔崐绐椾粛淇濇寔鏄剧ず

### 4. 鎺у埗绔搷浣滃叆鍙?寤鸿鎵╁睍椤甸潰锛?- [ControllerPage.tsx](C:/Users/s1973/RustroverProjects/HyperIO/src/components/ControllerPage.tsx)

浠诲姟锛?- 澧炲姞鈥滃彲娴佸寲绐楀彛鍒楄〃鈥?- 澧炲姞鎵撳紑绐楀彛娴佷細璇濆叆鍙?- 澧炲姞绐楀彛娴佷細璇濈姸鎬佸睍绀?
楠屾敹鏍囧噯锛?- 鎺у埗绔彲鍙戠幇骞舵墦寮€琚帶绔獥鍙?- 浼氳瘽鐘舵€佸彲瑙傚療

## 鐘舵€佹満浠诲姟

### 1. Pointer Ownership
鐘舵€侊細
- `Idle`
- `Hover`
- `Pressed`
- `Dragging`
- `Released`
- `Cancelled`

浠诲姟锛?- 瀹氫箟杩佺Щ鏉′欢
- 瀹氫箟鎶㈠崰瑙勫垯
- 瀹氫箟瓒呮椂閲婃斁瑙勫垯

楠屾敹鏍囧噯锛?- 琚帶绔疄浣撻紶鏍囦笉浼氭墦鏂帶鍒剁鎷栧姩
- 鎷栧姩缁撴潫鍚庢帶鍒舵潈鍙仮澶嶅垏鎹?
### 2. Drag Session
浠诲姟锛?- 鍦?`mouse_down` 鏃跺垱寤?session
- 绉诲姩鏃舵洿鏂?`current_virtual_pos`
- `mouse_up` 鏃舵彁浜ゆ渶缁堢獥鍙ｄ綅缃?- 鏂繛鏃惰Е鍙戝洖婊氭垨鍙栨秷

楠屾敹鏍囧噯锛?- 鎷栧姩璺ㄧ杩炵画
- 绐楀彛鏈€缁堜綅缃ǔ瀹?
## 鎺ㄨ崘瀹炴柦椤哄簭

### 闃舵 1锛氳緭鍏ユā鍨嬪垏鎹?- 瀹氫箟 `InputMode`
- 寮曞叆 `virtual_cursor_pos`
- 鍦ㄧ獥鍙ｆ祦鍖栨ā寮忎笅鍘婚櫎 `(1,1)` 閿佸畾渚濊禆
- 鍓嶇澧炲姞 `CursorOverlay`

瀹屾垚鏍囧織锛?- 鍦ㄦ病鏈夌獥鍙ｆ祦鍖栫殑鍓嶆彁涓嬶紝铏氭嫙鍏夋爣宸插彲鐙珛宸ヤ綔

### 闃舵 2锛氱獥鍙ｆ灇涓句笌鍗曠獥鍙ｆ祦
- 鍚庣鍙灇涓剧獥鍙?- 鍙墦寮€鍗曠獥鍙ｆ祦
- 鍓嶇鍙湅鍒拌繙绋嬬獥鍙ｅ唴瀹?
瀹屾垚鏍囧織锛?- 鎺у埗绔兘鎵撳紑涓€涓鎺х绐楀彛骞剁湅鍒版寔缁洿鏂扮敾闈?
### 闃舵 3锛氱粺涓€铏氭嫙妗岄潰涓嬬殑绐楀彛 surface
- 寮曞叆 `window_surface_rect`
- 鍏佽绐楀彛鍦ㄥ叏灞€鍧愭爣绯讳腑绉诲姩
- 鏈鍙寜瑁佸壀缁撴灉鏄剧ず绐楀彛灞€閮?
瀹屾垚鏍囧織锛?- 鍗曚釜绐楀彛鍙湪铏氭嫙妗岄潰鍐呭畾浣嶅苟鏄剧ず

### 闃舵 4锛氭嫋鍔ㄤ笌杈撳叆浠茶
- 寮曞叆 `InputArbiter`
- 寮曞叆 `DragSession`
- 澶勭悊琚帶绔疄浣撻紶鏍囩珵浜?
瀹屾垚鏍囧織锛?- 鎺у埗绔嫋鍔ㄧ獥鍙ｈ法绔椂涓嶄細琚鎺х鏈湴榧犳爣鎵撴柇

### 闃舵 5锛氬崐绐楀垎绔寔缁覆鏌?- 涓ょ閮芥牴鎹氦闆嗚鍓覆鏌?- 榧犳爣鏉惧紑鍚庣户缁繚鎸佸垎鍗婃樉绀?
瀹屾垚鏍囧織锛?- 鐩爣鍦烘櫙瀹屾暣闂幆

## 鍙戝竷鍓嶉獙鏀舵竻鍗?- 鎺у埗绔彲鍒楀嚭琚帶绔獥鍙?- 鎺у埗绔彲鎵撳紑琚帶绔崟绐楀彛娴?- 绐楀彛鍙繘鍏ョ粺涓€铏氭嫙妗岄潰鍧愭爣绯?- 绐楀彛鎷栬繃璁惧杈圭晫鍚庡彲鍒嗙娓叉煋
- 榧犳爣鏉惧紑鍚庤法绔崐绐楁寔缁樉绀?- 琚帶绔彃鏈夐紶鏍囨椂锛屾嫋鍔ㄨ繃绋嬩笉琚墦鏂?- 鏂繛鍚庢帶鍒舵潈鍜屽厜鏍囩姸鎬佽兘鍥炴敹
- 鏃ц繙鎺фā寮忎笉鍥炲綊

## 寤鸿鐨勫紑鍙戣妭濂?- 绗竴鍛細杈撳叆妯″瀷銆佽櫄鎷熷厜鏍囥€佹ā寮忓垏鎹?- 绗簩鍛細绐楀彛鏋氫妇銆佺獥鍙ｆ崟鑾枫€佸崟绐楀彛娴?- 绗笁鍛細surface 绠＄悊銆佽鍓樉绀?- 绗洓鍛細杈撳叆浠茶銆佹嫋鍔ㄧ姸鎬佹満銆佸紓甯稿洖鏀?- 绗簲鍛細鑱旇皟銆佹€ц兘鍜屽洖褰掓祴璇?
## 褰撳墠寤鸿
瀹炵幇鏃朵笉瑕佸苟琛屾帹杩涙墍鏈夎兘鍔涳紝鍏堝畧浣忎竴鏉℃渶鐭棴鐜細
1. 鍗曠獥鍙ｆ祦
2. 铏氭嫙鍏夋爣
3. 绐楀彛鐭╁舰鍏ㄥ眬鍖?4. 鎷栧姩鐘舵€佹満
5. 鍗婄獥鍒嗙娓叉煋

鍙杩欐潯閾捐矾鎵撻€氾紝`1.1.0` 鐨勭増鏈环鍊煎氨宸茬粡鎴愮珛銆?

