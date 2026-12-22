# 素材清单与契约

本文档是素材体系的单一真相源：仓库里有什么、玩家能导入什么、运行时按什么顺序加载、
缺了什么降级成什么。

## 1. 仓库内自制素材（可公开分发）

仓库不包含任何第三方游戏的原始贴图、音频或字体。入库素材全部可溯源：

| 类别 | 位置 | 来源 |
|---|---|---|
| 游玩区皮肤图集 | `assets/skin/`（`scripts/art/gen_skin_sprites.py` 生成 `sprites/*.svg`，`pack.py` 生成 `atlas.png`/`atlas.json`/`preview.png` 并同步 `viewer/www/ui/atlas.{svg,json}`） | 原创 MD3E × Reflesia 矢量与程序化粒子，确定性打包 |
| 界面皮肤 PNG（Web 内置） | `viewer/www/ui/*.png`（当前 214 张，官方 6 代皮肤，像素与 Android 2x 贴图一致）+ `viewer/www/ui/atlas.svg` / `atlas.json` | 官方皮肤由 `player/scripts/import-official-skin.py` 同步；`atlas.*` 仍为游玩区图集。原 `viewer/www/ui/*.svg` 开源自绘（`scripts/art/gen_ui_skin.py` 生成）已移除，可用同版本源码包恢复 |
| 界面皮肤 PNG（当前内置） | `player/app/src/main/assets/ui/*.png` | **官方 6 代（悠久のリフレシア）皮肤**：由 `player/scripts/import-official-skin.py` 从 `skin-source/official/` 的官方 1x 贴图按 `(w-2)*2` 契约转换（清单 `assets/ui-select/MANIFEST.json` v2，216 条；`main_change_bt_00/01` 含基础名 zh-CN 与 `_en`/`_ja` 共 6 张；`atlas.png` 与 `difficulty_light.png` 保留开源版本）。详见 [official-skin.md](official-skin.md) |
| 界面皮肤 PNG（原开源备份清单） | `assets/ui-select/MANIFEST.open-source.json` | 替换前的开源自绘清单（215 条，来源为 `viewer/www/ui/*.svg` + `player/scripts/rasterize-ui.py`），仅作记录 |
| 判定字素材 | `crates/rbrender/assets/lettering.{svg,png}`、`ready.{svg,png}` | 由 `scripts/art/gen_lettering.py` 按 `DESIGN.md` 生成与栅格化 |
| 游戏图标 | `player/app/src/main/res/drawable/ic_launcher_*.xml`、`viewer/www/favicon.svg` | 原创星穹夜幕自适应图标与 Web 图标 |
| 游戏内合成音效 | `assets/sfx/game/*.wav` | `assets/sfx/synth.py` 确定性合成，配方与哈希见 `MANIFEST.json` |
| 界面音效 | `assets/sfx/ui/*.ogg` | Kenney 素材包（CC0-1.0），见 `assets/sfx/CREDITS.md` 与 `MANIFEST.json` |
| 界面衬线字体 | `player/app/src/main/res/font/game_serif*.ttf` | 霞鹜新致宋（LXGW Neo ZhiSong）子集，IPA Font License 1.0；完整许可文本见 `player/app/src/main/assets/fonts/IPA-LXGWNeoZhiSong.txt`，子集化脚本 `player/scripts/subset-font.py` |

全局视觉设计准则与色板/形状规范见 [DESIGN.md](../DESIGN.md)；皮肤精灵的独立绘制说明见 `assets/skin/CREDITS.md`。

多语言皮肤字形只覆盖 `main_change_bt_00/01`（基础名为 zh-CN，`_en` / `_ja` 为英文/日文变体），
生成链路与加载回退顺序见 [i18n.md](i18n.md) §4。当前内置的官方皮肤里：`_ja` 直接使用官方日文成品，
zh-CN 基础名与 `_en` 由官方空白底板 `main_change_bt_*_clean.png` 叠加文字生成（`import-official-skin.py`）。
当前界面衬线字体子集 `game_serif*.ttf` 未因本地化改动，也未新增字体；
`player/scripts/rasterize-ui.py` 只服务于旧的开源自绘 SVG（现仅剩 `atlas.svg`）。

## 2. 玩家导入素材（运行时由用户提供，仓库不分发）

游戏内容（谱面、皮肤、音效、动画）一律由玩家在设备上导入，网页端在浏览器本地导入；
服务端不预置任何曲库数据。

### 2.1 曲包

一个包就是一个目录（或 ZIP 中的一个目录），结构与 `crates/rbchart` 的
`SongManifest` 一致：

```
<包目录>/
 song.json            可选元数据：id/title/artist/version/levels/charts 等；缺失时由扫描/导入自动生成
 notes_<难度>.json    谱面文件，规范名固定五档（basic/medium/hard/special/white_hard，见下）
 audio.<ext>          可选，song.json 的 audio 字段引用（原生解码支持 .ogg / .wav / .m4a）
 cover.<ext>          可选，song.json 的 cover 字段引用（.png / .jpg / .jpeg / .webp）
```

`song.json` 不是导入的硬性要求：一个目录只要直接含有至少一个规范名 `notes_*.json`
就算曲包。扫描（Android 曲库扫描 `scanLibrary` / 网页端导入分类 `classifyEntries` / 本地服务
`scan_packages`）会按目录现状合成 `song.json` 并补进包里——Android 写回包目录，网页端写入导入
包的文件集合，本地服务只在内存索引、不写盘；已有 `song.json` 永不覆盖（损坏的照旧跳过）。

- 合成规则（两端一致）：`format` 1、`id` 与 `title` 取目录名、`artist` 空、`version` 0；
  `charts` 取目录中实际存在的规范谱面文件（`b/m/h/s/w` ↔ `notes_basic.json` / `notes_medium.json` /
  `notes_hard.json` / `notes_special.json` / `notes_white_hard.json`）；
  `audio` 取第一个 `.ogg`/`.wav`（名为 `audio.*` 的优先，其余按文件名排序）；
  `cover` 取第一张图片（名为 `cover.*` 的优先）。
- 不猜未知项：合成的 `song.json` 不带 `levels` / `type4` / `bpm` / `tags`；BPM 仍由扫描从谱面头
  `startbpm` 读取（`SongEntry.bpm`）。

校验规则（与移动端导入一致）：`charts` 至少一项；谱面/音频/封面文件名不得含路径
分隔符或 `..`，且文件必须真实存在；ZIP 导入只取包根目录下的扁平文件，拒绝不安全路径；
包根是 `song.json` 或规范 `notes_*.json` 所在的目录，嵌套在另一个包根里的目录不算独立曲包。
网页端导入入口支持文件夹与 ZIP（见 `viewer/www/importer.mjs`），移动端支持 SAF 文件夹与 ZIP
（`player/.../SongLibrary.kt`），两端语义相同。

### 2.2 皮肤包（ZIP）

接受的条目（与移动端 `importSkinZip` 一致）：

- `atlas.png`、`atlas.json`、`assets-manifest.json`
- `ui/<name>.png`（界面贴图平铺命名空间；可覆盖内置界面贴图，也包含多语言变体名如
  `main_change_bt_00_en.png`、`main_change_bt_01_ja.png`。语言为 `en` / `ja` 时先按变体名走
  「皮肤覆盖 → 内置素材」查找，未命中再用基础名（zh-CN 基础名）重复同一查找顺序，详见
  [i18n.md](i18n.md) §4）
- `anim/<name>.anim.json` 与 `anim/textures/<name>/*.png`（外部动画，见 `docs/anim-format.md`）

### 2.3 音效包（ZIP）

接受的条目：`hit/<家族>/<名>.ogg`（或 `.wav/.mp3/.flac/.m4a/.aac`）与 `ui/<名>.ogg` 两棵树（允许整体包一层外目录）。家族内槽位：`just / great / good / rival`（`rival` 缺省回退 `just`），以及可选的 `long_on / long_loop / long_end`（缺省回退 `default1`）。

内置官方打击音：APK 自带 ReflecBeat Next 的 33 套官方 shot（`assets/sfx/rbnext/<SET>/{just,great,good,rival}.ogg`，来源 `skin-source/rbnext/shots/` 的官方 m4a，已转码为 ogg 供 SoundPool 解码）。首次运行或进入设置时展开到 `files/sfx/hit/RBplus <SET>/`，与导入家族一起列在「打击音」选项里；全新安装默认使用 `RBplus DEFAULT1`（`hitSound` 为空串时也解析为它）。

## 3. 运行时加载顺序

两端一致，每一级缺失落下一级：

1. 玩家导入的素材（设备私有目录 / 浏览器 IndexedDB）；
2. 仓库内置自绘素材；
3. 程序化几何兜底（纯色块/圆环等），不整片失败。

游玩区图集统一用 `atlas.json` 的角色名寻址（`tap_local`、`long_body_local`、`hud_digits`
等），导入图集与自绘图集共享同一契约。角色 `bg_playfield`（内置指向 `bg_classic`，
= ReflecBeatNext `gm_bg_classic_default.png` 720×1024）存在时，`rbrender` 的背景通道会画
整张场地背景并跳过纯色底板与程序化车道线；缺省时保持原有程序化背景。

## 4. 本地开发数据根（可选，只写本机）

`viewer/scripts/serve.py` 在本地服务时可把一个用户自备目录当作只读数据根（环境变量
`RB_DATA_DIR`，默认仓库根的 `tmp/recollectbeat/`，该目录已被 `.gitignore` 忽略）：

```
<数据根>/
 library.json 曲库索引（song 列表、sfx 清单）
 fumens/<歌曲>/ song.json（可省略，扫描时合成）+ notes_*.json + cover + audio
 skin/atlas.{png,json}、skin/ui/<name>.png
 sfx/ 打击音
 anim/ 外部动画归档
 charts/<版本>/community/ 扁平谱面 JSON 列表（可选）
```

没有数据根时本地服务照常启动，对应功能降级（网页端主要靠页面内导入）。数据根内容
不入库、不要打包分享整个仓库目录。

## 5. 缺失降级矩阵

| 缺失项 | 降级行为 |
|---|---|
| 未导入任何曲包 | 只有合成测试谱面与单文件打开（网页）；Android 曲库为空列表 |
| 未导入皮肤 | 仓库自绘图集/界面 SVG |
| 皮肤角色缺失 | 程序化几何对象 |
| 未导入音效包 | 内置合成音效（游戏内）/ Kenney 界面音效 |
| 字体子集未覆盖字符 | 系统字体回落（Android）；替换字体子集需重跑 `subset-font.py` |

## 6. 分发边界

- 仓库与发布产物只包含：MIT 代码、自绘素材、CC0 音效、IPA 授权字体子集、合成音效。
- 任何玩家导入内容都只在玩家设备上，项目不托管、不分发。
- 静态网页部署只发布 `viewer/www`（含构建出的 wasm `pkg/`），不嵌入任何曲库数据；
 内容由访问者在浏览器内导入。
