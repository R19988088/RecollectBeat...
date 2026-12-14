# RecollectBeat Viewer

网页端谱面预览器。它不是要替代正式游戏，而是把正式游戏计划使用的 **Rust 核心 + wgpu 渲染**路线
先在浏览器里跑通，尽量在正式工程开始前暴露问题。

- 谱面解析、校验、装载、对象路线、等待/生成/消失、60 Hz 步进：直接复用同一 workspace 的
 `rbchart` 与 `rbsim`（Cargo 路径依赖），没有重写。
- 渲染：wgpu 30.0.2，Web 端使用 WebGL2 后端；同一套 WGSL、实例化四边形管线和 768×1360 规则几何
 可以原样搬到 Android 的 Vulkan/GLES surface。
- 贴图：默认加载仓库内自制 SVG 图集（`viewer/www/ui/atlas.svg`）；玩家导入皮肤后优先使用导入图集；
 都缺失时回到规则几何示意。仓库不含任何第三方游戏素材。
- 界面皮肤：`viewer/www/ui/` 有一套手绘自制 SVG（羊皮纸卡片、金饰卷草、难度宝珠、水晶按钮、
 占位曲绘徽章、选曲背景），开箱即是完整外观；导入 UI PNG 时会覆盖 SVG，规格与加载顺序见
 `../docs/assets.md`。
- 曲库：通过页面内导入加载——选择歌曲文件夹或 ZIP（`song.json` + `notes_<难度>.json` +
 可选封面/音频），浏览器本地解析并存入 IndexedDB，刷新不丢；本地开发也可用数据根的
 `library.json` + `fumens/` 目录（见下）。支持搜索、版本/难度筛选与排序。
- 音频：曲包内音频由 WebAudio 解码并作为权威时钟；本地触摸打击音按判定事件即时播放，
  AutoPlay 与对手自动音按同一 AudioContext 时钟提前排程（不等待渲染循环轮询），音源来自导入
  音效包或内置合成音效。音频与打击音可单独开关。
- 时间：浏览器只提供“当前播放时间”（WebAudio 时钟或墙钟）；核心把时间换算为逻辑步，
 不读刷新率、不数渲染帧。换 60/120/165 Hz 只改变采样次数，不改变判定日志。
- 模式：**AutoPlay（默认，双侧全 Perfect，长条/开关长条全程保持）**、Game（真实 `rbsim::Sim`，
 本地输入）、Preview（双侧全谱、无判定）。AutoPlay 复用 `rbsim::Sim::new_autoplay`，正式游戏
 可以直接把它做成练习/演示模式。
- 播放条：重播、播放/暂停、停止、A–B 循环、精确拖动 seek、0.25–2× 调速，以及按对象到达时刻
 计算的密度时间轴（已播放部分高亮）。

复用边界见 [docs/reuse.md](docs/reuse.md)。

## 快速开始

依赖：Rust（带 `wasm32-unknown-unknown` 标准库）、Node 26（浏览器测试）、Python 3、Chromium。
以下命令在 `viewer/` 目录运行。协作者无需任何本机游戏数据即可构建与测试。

```sh
# 安装与 wasm-bindgen 0.2.130 匹配的 CLI（装到用户缓存，不动全局 cargo prefix）
cargo install --root "${XDG_CACHE_HOME:-$HOME/.cache}/recollectbeat/wasm-bindgen" \
 wasm-bindgen-cli --version 0.2.130 --locked
export WASM_BINDGEN="${XDG_CACHE_HOME:-$HOME/.cache}/recollectbeat/wasm-bindgen/bin/wasm-bindgen"

scripts/build.sh # 生成 www/pkg/
scripts/dev.sh # 构建并启动 http://127.0.0.1:8787/
```

`scripts/dev.sh` 会读取：

| 环境变量 | 默认位置 | 内容 |
| ---------------- | ------------------------------------------------------------------------------------------ | --------------------------------------- |
| `RB_DATA_DIR` | 仓库根 `tmp/recollectbeat`（被 `.gitignore` 忽略） | 用户自备的本地数据根（可选） |
| `RB_CHART_VERSION` | `MBR-J-A-A-2019121100` | `charts/` 下的数据版本 |
| `RB_CHART_DIR` | `$RB_DATA_DIR/charts/$RB_CHART_VERSION/community` | 扁平社区谱面语料（可选） |
| `RB_SKIN_DIR` | `$RB_DATA_DIR/skin` | 导入/自备 atlas |
| `RB_LIBRARY_DIR` | `$RB_DATA_DIR` | `library.json` + `fumens/` 曲包 + `sfx/` |
| `RB_FUMENS_DIR` | `$RB_LIBRARY_DIR/fumens` | 歌曲曲包目录 |
| `RB_SFX_DIR` | `$RB_LIBRARY_DIR/sfx` | OGG 打击音目录（可选） |
| `RB_LIBRARY_MANIFEST` | `$RB_LIBRARY_DIR/library.json` | 曲库索引 |
| `RB_SERVER_ROOT` | `www` | 静态网页根目录 |
| `RB_VIEWER_PORT` | `${PORT:-8787}` | 本地服务端口 |

`scripts/dev.sh` 会一次性导出并使用以上变量；没有曲库时仍可用页面内的「导入」按钮或拖放
导入曲包/皮肤/音效，也可用左侧 ＋ 打开单个社区 JSON；没有贴图时使用自绘 SVG 或几何示意。
曲目音频默认跟随曲包音频（WebAudio 解码、播放速率与时间轴一致）；也可以在设置里用文件选择器
临时覆盖成 WAV/OGG/MP3，或关闭自动曲目音频改用 `performance.now` 墙钟。
倒计时期间，播放器按当前倍速和音频偏移提前在 WebAudio 时钟上安排歌曲起点，跨过零点的慢帧不会截掉开头。
暂停会取消已排程的音源，跳转或调速会重新排程。音频结束后，谱面尾段从最近一次回调继续按墙钟推进。

### 曲包导入（页面内）

顶栏「导入」可选择多个 ZIP 或一整个文件夹，内容自动分类（逻辑见 `www/importer.mjs`，
与移动端 `player/.../SongLibrary.kt` 的包契约一致）：

- 曲包：以 `song.json` 为根的目录，仅取包根下的扁平文件（谱面 JSON、音频、封面），
 拒绝不安全路径；损坏的包跳过并报告。
- 皮肤：`atlas.png`/`atlas.json`、`ui/<name>.png`、`anim/**` 等条目进入皮肤覆盖层。
- 音效：`hit/**` 与 `ui/**` 音效树。

导入结果存入浏览器 IndexedDB（`www/import-store.mjs`），并立即合并进曲库列表/皮肤/音效；
数据只留在访问者浏览器，不上传。设置里可清空全部导入内容。

### 本地数据根（可选）

本地开发服务器（`serve.py`）优先使用数据根的 `library.json`，缺失时直接扫描
`fumens/*/song.json`，并按白名单提供曲包内的封面、音频与谱面；`charts` 路径就是曲包内的
`notes_*.json`。布局示例：

```
recollectbeat/（默认仓库根 tmp/recollectbeat/，已被忽略）
 library.json
 fumens/<歌曲>/ song.json cover.png audio.ogg notes_<难度>.json
 sfx/ *.ogg
 skin/atlas.{png,json}、skin/ui/<name>.png
 anim/、charts/<版本>/community/（可选）
```

### 页面链接与调试 API

- `?song=<id>&diff=h&t=30`：直接打开某首歌的 HARD 谱面并 seek 到 30 s。
- `?chart=path/to.json&mode=game`：打开任意谱面路径；`mode` 可取 `auto` / `game` / `preview`。
- `?settings=1`：启动时展开右下角设置面板（截图/排查用）。
- `?q=...&version=6&diffFilter=t4&sort=level`：给曲库预设搜索/筛选/排序。
- `window.__rbViewer`：`loadSong(id, diff)`、`timeline`、`transport`、`setSpeed`、
 `setAbLoop(a,b)`、`audio`、`setSfxSet`、`events`、`tick`、`library`、`songs` 等。
 `tick` 可在无头 Chromium 里手动推进一帧（headless 会节流 rAF，浏览器测试用它验证打击音事件）。

## 部署（静态站点）

站点是纯静态的：构建出 `www/pkg/`（wasm）后，把整个 `viewer/www` 部署到任意静态托管即可，
前端不需要区分本地与线上。部署产物只包含页面、脚本样式与 wasm，不嵌入任何曲库数据；
访问者通过页面内导入自备曲包、皮肤与音效，数据只留在其浏览器（IndexedDB）。

```sh
scripts/build.sh # 先生成 www/pkg/
# 然后把 viewer/www/ 作为静态站点根目录发布到你选择的托管服务
```

本地预览静态部署结果：

```sh
python3 -I scripts/serve.py --root viewer/www --port 8790
```

当前播放器把音频整段读进 `AudioBuffer` 解码，不依赖 Range；静态托管无需特殊配置。
部署后请确认 `/`、`/main.js`、`/pkg/*` 返回 `no-cache` 类响应头，避免旧脚本被长缓存卡住。

## 验证

### 合成谱面（不需要任何外部数据）

```sh
cargo test
node tests/library.mjs
node tests/audio.mjs
node tests/skin.mjs
node tests/viewer.mjs
node tests/timeline.mjs
node tests/options.mjs
node tests/url.mjs
node tests/loop.mjs
node tests/transport.mjs
node tests/difficulty.mjs
node tests/cards.mjs
node tests/keyboard.mjs
node tests/files.mjs
node tests/library-view.mjs
node tests/audio-view.mjs
node tests/options-view.mjs
node tests/layout-view.mjs
node tests/file-input-view.mjs
node tests/playback-view.mjs
node tests/skin-view.mjs
node tests/playback-controls-view.mjs
node tests/visual-settings-view.mjs
node tests/importer.mjs
node tests/import-store.mjs
node tests/architecture.mjs
node tests/browser.mjs
```

合成谱面 [tests/fixtures/synthetic.json](tests/fixtures/synthetic.json) 覆盖四种对象、双侧、顶部槽、
反弹、随机 lane、负 starttime 和 type 4。浏览器测试使用一个单曲测试曲库（1×1 曲绘，不依赖本机
外部数据），核对：

- `tests/library.mjs` 使用注入式 fetch 验证曲库 API、文件列表回退、BPM 缓存、资源 URL 和难度
 可用/回退/循环规则，并检查 `main.js` 不重新拥有曲库端点，曲库模块保持无 DOM 依赖；
- `tests/audio.mjs` 使用 fake AudioContext 验证音频加载、播放时钟、偏移、旧请求淘汰、SFX、
 自动音提前排程（暂停/seek/变速/音频时钟挂起）和 `main.js` 的 WebAudio 状态边界；
- `tests/skin.mjs` 使用注入式 fetch 验证 atlas/UI 资源读取、缓存策略和 `/skin` URL 边界；
- `tests/viewer.mjs` 使用 fake wasm binding 验证 JSON 快照解析、可选导出回退和生成绑定边界；
- `tests/timeline.mjs` 验证谱面密度回退、时间与像素换算、预卷和末端 bin 边界；
- `tests/options.mjs` 验证播放选项的种子解析、模式回退、HI-SPEED 转换和快照回填；
- `tests/url.mjs` 验证 viewer 深链查询参数与歌曲历史 URL 的稳定契约；
- `tests/loop.mjs` 验证 A–B 循环的设置、重设、清除和边界归一规则；
- `tests/transport.mjs` 验证墙钟回退、音频时钟优先级和谱面边界动作；
- `tests/difficulty.mjs` 验证卡片和详情共用的难度族名与等级字形映射；
- `tests/cards.mjs` 验证曲库卡片的显示难度选择规则；
- `tests/keyboard.mjs` 验证快捷键映射、输入控件屏蔽和难度选择 payload；
- `tests/files.mjs` 验证拖放文件的音频扩展名、JSON 谱面和 Files payload 识别；
- `tests/library-view.mjs` 验证曲库视图的筛选归一、结果计数和曲库摘要投影；
- `tests/audio-view.mjs` 验证音频设置视图的 SFX 集合初始化、切换和缺失降级；
- `tests/options-view.mjs` 验证播放选项表单、快照回填、HI-SPEED/对面切换和种子重抽；
- `tests/layout-view.mjs` 验证设置遮罩、曲库/播放条抽屉和播放条高度变量；
- `tests/file-input-view.mjs` 验证文件选择器、拖放遮罩和音频/谱面回调分发；
- `tests/playback-view.mjs` 验证播放时间、时钟、错误摘要格式化、fps 投影和空态提示开关；
- `tests/skin-view.mjs` 验证皮肤 atlas 上传、状态投影和卡片选中态像素降级；
- `tests/playback-controls-view.mjs` 验证播放按钮、时间轴拖拽暂停/恢复、指针取消状态机和调速框回写；
- `tests/visual-settings-view.mjs` 验证对象缩放档位归一和多押特效互斥状态；
- `tests/importer.mjs` 用内存 ZIP（stored + deflate）验证曲包/皮肤/音效分类、路径安全
 与损坏输入报告；
- `tests/import-store.mjs` 验证 IndexedDB 不可用时的内存回落与覆盖语义；
- `tests/architecture.mjs` 集中扫描页面与曲库、音频、皮肤、导入、wasm、时间轴、选项、URL、
 循环、运输、详情和曲库视图模块的源码边界；

- 页面默认模式是 `auto`，双侧默认绘制；
- `/api/library` 返回曲包条目，封面 `/library/cover/<歌曲目录>` 可加载；
- 点击难度从 `fumens/<歌曲>/notes_hard.json` 加载，仍是 AutoPlay，480 个 bin 的密度时间轴非空；
- 曲包音频经 WebAudio 解码为 AudioBuffer（`audio.kind === "song"`），打击音 buffer 粗解码；
 手动 `tick` 推进时间后 `sfxPlayed > 0`（headless 没有 rAF，故用 tick）；
- 播放条 DOM（播放/暂停、时间标签、点击时间轴中点 seek）与 A–B/调速调试 API；
- wasm 哈希与原生哈希完全一致。
- AutoPlay 下双侧对象的头部全部 JUST，长条 tick/尾和开关长条点全部 KEEP，判定日志独立可查。

### 外部夹具测试（可选）

部分原生测试需要本机夹具，通过环境变量指向自备目录；未设置时自动跳过：

```sh
RB_CHART_DIR=/path/to/charts cargo test -p rbviewer-core --test playback
RB_FIXTURE_DIR=/path/to/fixtures cargo test -p rbviewer-core --test arcade -- --nocapture
RB_FIXTURE_DIR=/path/to/fixtures cargo test -p rbviewer-core --test arcade_run1 -- --nocapture
node tests/browser.mjs
```

网页 Game 模式在浏览器提供 `getCoalescedEvents()` 时按时间戳转交合并的移动采样，供尚未执行的逻辑步使用。
浏览器不支持该接口或返回空列表时，使用普通 `pointermove` 的位置。已完成的判定不会因迟到的采样回滚。

浏览器端性能基线在 `viewer/` 下运行。以下命令用合成谱面在内存中生成 2000 个对象，并把重复谱面错开 5 毫秒集中在半秒内，开启对手并从曲首测量；对象会在可见窗口内大量重叠，用于暴露峰值渲染成本，不代表常见谱面密度。

```sh
RB_BENCH_DENSE=1 RB_BENCH_MODE=game RB_BENCH_START=0 RB_BENCH_RAF=300 node tests/performance.mjs
```

`RB_BENCH_MODE` 可选 `preview`（默认）、`auto`、`game`（无触摸）。不设 `RB_BENCH_DENSE` 时可用
`RB_BENCH_CHARTS` 和 `RB_BENCH_CHART` 指定本地目录与谱面。`playback` 统计同步调用耗时与吞吐量，
每次推进约 1/60 秒，最多 `RB_BENCH_CALLS` 次（默认 600），曲终即停。`raf` 单独统计实际播放时的
浏览器回调间隔（默认关闭），采样前先播放最多 60 个回调并回到起点；`slow_ticks` 列出同步推进超过
4.17 毫秒（240Hz 单帧预算）的谱面时刻；两个统计对象都报告超过 240Hz 和 1920Hz 预算的样本数。
1920Hz 预算约为 0.52 毫秒，只代表无节拍压测目标，不代表显示器能呈现该帧率。
设 `RB_UNPACED_RAF=1` 会给 Chromium 加上解除帧率限制和 GPU VSync 的参数；这时 `raf` 只表示本机
渲染吞吐，不代表显示器可呈现的帧率；`slow_raf` 记录此模式下超过 4.17 毫秒的回调及其谱面时刻。
`raf_diagnostics` 记录采样结束时与采样期间峰值的动态渲染实例数，以及实例缓冲容量。默认保持 Chromium 的屏幕节拍。
基准默认使用空曲库，避免隐式加载本机素材。要评估带动画的负载，请在对照两端显式指定同一个 `RB_DATA_DIR`
或 `RB_LIBRARY_DIR`，并保持 `RB_SKIN_DIR`、`RB_SFX_DIR` 等覆盖项一致。两种计时都不测触屏到屏幕或扬声器的延迟。
`determinism` 始终用固定参数在 Game 模式跑完全曲，便于跨版本核对。

## 目录

| 路径 | 内容 |
| ------------------------------------------- | ------------------------------------------------------------------------------------- |
| `crates/rbviewer-core` | 平台无关的播放层：时间→步、场景提取、游戏/AutoPlay/预览模式、密度时间轴 |
| `crates/rbviewer-web` | wasm-bindgen 入口、canvas surface、`timeline_json` |
| `crates/rbrender` | 平台无关的 wgpu 渲染器与 WGSL（web 与 Android 共用，只换 surface） |
| `www/` | 前端：曲库、播放条、设置面板、HUD、WebAudio 时钟、页面内导入 |
| `scripts/` | `build.sh`、`dev.sh`、只读开发服务器 `serve.py` |
| `tests/fixtures/synthetic.json` | 自制测试谱面 |
| `tests/browser.mjs` | 无 npm 依赖的 CDP 端到端测试（含测试曲库） |
| `tests/performance.mjs` | 无 npm 依赖的 CDP 性能基线与 renderer diagnostics |
| `docs/reuse.md` | 与正式 Android 工程的复用边界 |

## 已知边界

- **贴图与曲绘**：仓库不含第三方游戏的贴图/音频/字体/曲绘；曲库内容由玩家在页面/设备内导入，
 或本地开发时由用户自备数据根提供。没有导入时自动回到自绘 SVG 与几何示意。
- **判定后处理**：模拟核心直接移除已判定对象，命中后弹回等表现不在范围内。
- **AutoPlay**：本工具的 AutoPlay 是共享核心的独立实现（到达帧 JUST、长条/开关长条 KEEP）。
- **打击音色**：默认内置合成套装；导入音效可替换。长按期间只播放头部/尾部/开关点。
- **双起音**：手动 Game 模式下，名义到达与本地物件相差 ±13 逻辑帧（约 ±217ms）内的对手源音不播放，
  避免玩家略早/略晚的触摸与完美定时的 CPU 音叠成两次起音；对手独有物件和 AutoPlay 双侧仍照常发声。
  手动模式只在静态时间表预排对手源物件，对手反射目标由实时判定日志动态补发并同帧去重；AutoPlay
  两侧自动音由离线确定性预演生成时间表，并以 `AudioBufferSourceNode.start(when)` 提前提交给音频线程；
  本地触摸音仍即时启动，暂停、seek、循环和变速会取消并重排未来音源。
- Web 端走 WebGL2；正式 Android 工程的 wgpu 后端会是 Vulkan/GLES，渲染器代码可按 surface 替换。
- 真机时序、输入延迟、音频设备延迟和 Android 性能不在本工具的验证范围内。

参考 [jubeat-chart-viewer](https://github.com/Thregren/jubeat-chart-viewer)（MIT）的静态 Web、曲库
浏览、音频时钟与端到端测试思路；本仓库没有复制其代码。
