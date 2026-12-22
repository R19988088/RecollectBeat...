# AGENTS.md — RecollectBeat Viewer

## 概述

RecollectBeat 的网页端谱面预览与播放验证器。正式游戏的计划栈是 Rust + wgpu；viewer 用
同一份 `rbchart` / `rbsim` 核心和同一套 wgpu 渲染管线，在浏览器里验证谱面解析、装载、对象运动、
60 Hz 步进与帧率无关性。网页端默认 AutoPlay，带密度时间轴与 A–B/调速播放条；设置收在右下角
悬浮面板里。曲包按 `fumens/<歌曲>/{song.json, notes_<难度>.json, cover, audio}` 排布（导入格式，
见根 `docs/assets.md` §2.1；`song.json` 可省略，缺失时导入/扫描按目录现状合成），网页端通过页面内
导入（文件夹/ZIP → IndexedDB）或本地服务数据根加载。

## 依赖边界

- `rbchart`、`rbsim` 与 `rbviewer-*` 同属根 workspace，通过路径依赖引用。核心
 变更应在 `crates/` 完成并跑根 workspace 测试；viewer 不复制它们的实现。
- 仓库不得出现第三方游戏的原始贴图/音频/字体/反编译产物，也不得复制无许可证项目的代码。
- `viewer/www/ui/` 的 SVG 是手绘自制界面皮肤（羊皮纸/金饰/宝珠/按钮），不含任何第三方字节，
 按 `docs/assets.md` 的命名映射与导入 PNG 一一对应，可以入库；导入的 PNG 只从玩家本机加载，
 叠在 SVG 之上。
- 需要外部谱面夹具的测试一律通过环境变量指向本机目录（如 `RB_FIXTURE_DIR`、`RB_CHART_DIR`）；
 没有数据时测试跳过。`tests/fixtures/synthetic.json` 是自制合成谱面，协作者无需任何本机数据即可跑通。
- 本地服务（`scripts/serve.py`）的数据根默认是仓库内被忽略的 `tmp/recollectbeat/`，或由
 `RB_DATA_DIR` / `RB_LIBRARY_DIR` / `RB_SKIN_DIR` 指向用户自备目录；没有数据根时只提供内置素材与导入功能。
- 不执行 `sudo`；不做 `rm -rf` / `git clean -fd` / `git checkout HEAD --.` 这类全量破坏操作
 （单文件回滚除外）。

## 构建与测试

以下命令在 `viewer/` 目录运行（cargo 会向上找到根 workspace）：

```sh
cargo fmt --all --check
cargo clippy -p rbviewer-core --all-targets -- -D warnings
cargo clippy -p rbviewer-web --target wasm32-unknown-unknown -- -D warnings
cargo test

# 需要外部夹具的测试（无环境变量指向时自动跳过）
RB_CHART_DIR=/path/to/charts cargo test -p rbviewer-core --test playback
RB_FIXTURE_DIR=/path/to/fixtures cargo test -p rbviewer-core --test arcade -- --nocapture

scripts/build.sh
RB_FIXTURE_DIR=/path/to/fixtures node tests/browser.mjs

# 动画场景检查器（服务端归档或页面内导入的.anim.json + PNG）
scripts/dev.sh
# 打开 http://127.0.0.1:8787/anim.html
node tests/anim-preview.mjs
```

修改 `rbviewer-core` 的播放、场景或比对逻辑后，必须重跑原生与浏览器测试；数字变化要查明原因。

## 代码约定

- `rbviewer-core` 不读墙钟、不碰设备、不依赖 wasm；时间由调用方传入。
- 平台相关依赖（wasm-bindgen、web-sys）只放在 `target.'cfg(target_arch = "wasm32")'` 下；wgpu 管线在
 `rbrender` 里平台无关（web 用 webgl feature，原生用 vulkan/gles），`cargo test` 在主机会原生编译它。
- 谱面 `side` 是谱面半侧；本地侧由 `player_side` 决定，不要写死。
- Web 默认 AutoPlay 是前端默认值；`rbviewer-core` 的 `Options::default` 仍是 Game，不要为了
 页面默认值改核心默认值（原生 helper 和夹具测试依赖 Game）。
- 游玩区默认用仓库内自制 SVG atlas（`viewer/www/ui/atlas.svg`）；玩家导入的贴图优先。
 界面皮肤用仓库内自制 SVG（`viewer/www/ui/`），不要把它改回纯色降级。几何色块只是
 atlas 都缺失时的兜底。
- 曲库的谱面路径相对 `fumens/`，封面/音频按 `library.json` 的 `dir` 白名单提供；没有索引时由
 各包目录（有 `song.json` 读清单，缺失时按目录现状合成）生成同样的白名单；不要允许任意 `/library/` 路径读取。音频用 WebAudio `AudioBuffer` +
 `AudioContext.currentTime` 做权威时钟，不要退回 `<audio>.currentTime`（headless/无声设备会停住）。
- `song.json` 的结构与校验以 `crates/rbchart/src/package.rs` 为准；曲包里的谱面文件名固定为 `notes_<难度>.json`。
  `song.json` 可省略：`importer.mjs` 的 `inferManifest` 与 `serve.py` 的 `infer_package_manifest` 按目录现状合成，
  规则与 Android `SongLibrary.kt` 的 `inferManifest` 保持一致（改一处要同步另外两处）。
- `scripts/serve.py` 只做本地静态服务与数据根白名单映射；静态部署不嵌入数据根，
 内容由页面内导入提供（见 `viewer/README.md` 部署一节）。改前端请求路径时要同步 `serve.py`。
- 浏览器测试用 Node 自带 WebSocket/fetch，不引入 npm 依赖；默认 ANGLE/SwiftShader 跑 WebGL2；
 SwiftShader 拿不到上下文时加 `RB_ANGLE=gl`。
- 每完成一个可独立验收的功能板块即单独提交，提交前按根目录要求运行检查。

## 参考

复用边界见 `docs/reuse.md`；素材与导入契约见仓库根 `docs/assets.md`。
