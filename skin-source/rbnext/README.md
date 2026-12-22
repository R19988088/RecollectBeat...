# ReflecBeatNext 皮肤素材源（`skin-source/rbnext/`）

来源：`ReflecBeatNext-v1.2.3-20261221.apk`（包名 `com.reflectbeat`）。接入状态（v1.5.1 起）：

- `official_skin/`：`scripts/art/rbnext_atlas.py` 把 8 个同名精灵覆盖进 `assets/skin/atlas.png`（bigbang 4 张、swich 头 2 张、swich 长条 2 张），并把 `gm_bg_classic_default.png` 作为 `bg_classic` 附到图集底部（角色 `bg_playfield`，游玩区整屏背景）；其余对象/判定字环/HUD 角色与对象帧表未接。
- `shots/`：33 套打击音已打包进 `assets/sfx/rbnext/<SET>/{just,great,good,rival}.m4a`，运行时展开为 `RBplus <SET>` 可选家族，默认 `RBplus DEFAULT1`；主题 SE/VOICE 未接。
- `colette_ui/` 与 `res/`：未接（界面代码重写）。

## 目录

| 目录 | 文件 | 内容 |
| --- | --- | --- |
| `official_skin/` | 22 张 PNG（6.0 MB） | 游戏区官方贴图：`gm_bg_classic_default/clear`、`gm_bg_colette_allseasons`、`gm_bg_limelight_default`、`gm_bg_clear_eff(_colette)`（720×1024）；`gm_red/blue_{classic,colette,limelight}`（1024×512 对象帧表）；`gm_parts1.png`、`gm_parts2.png`（2048×2048 图集：RO 按钮、判定环、箭头、HUD 数字、量表等）；`obj_bigbang_big/small_{red,blue}`；`swich_long_body_{off,on}`、`swich_off_00`、`swich_on` |
| `colette_ui/` | `skin.json` + `ui/` 90 张 PNG（2.1 MB） | ReflecBeatNext 自带 Compose 界面皮肤包 `colette_ui.rbskin`（`skinId=colette-default-ui`，`theme=03_Colette`）：`sky_backdrop`、`sky_arc_*`、`sky_ring_*`、`capsule_*`、`card`、`jacket_*`、`chip_*`、`slider`、`toggle_*`、`ribbon_*`、`result_*`、`result_parts.png` 等。`skin.json` 中 `ui.assets` 用 `slice: threeSlice` + `insets` 描述九宫格 |
| `shots/` | `skin.json` + 167 个 `.m4a`（3.1 MB） | `rbplus_shots.rbskin`：`Sounds/00_Share/SHOT/SD_SHOT_<33 套>_{JUST,GREAT,GOOD,RIVAL}.m4a`，以及 Classic / Limelight / Colette 三套主题的 `SE` 与 `VOICE` |
| `res/` | 71 张 PNG（0.55 MB） | APK `res/` 里的 Compose 位图资源（`as.png`、`pu.png`、`Lf.png`、`Em.png`、`Gc.png` 等） |

## 与 RecollectBeat 现有契约的关系（调研结论）

- **游玩区**：ReflecBeatNext 的 22 张官方贴图由 native C++ 引擎（`libandroid_platform.so` 的 `rbplatform::RenderEngine`）按硬编码几何/帧动画绘制；APK 内**没有**布局元数据（无 `.anim.json`、无图集矩形表）。RecollectBeat 走的是另一套契约：`assets/skin/atlas.png + atlas.json`（83 个语义角色，手绘 SVG 打包）+ 可选 `anim/<name>.anim.json`（AFP 导出动画）。两者不能直接互换；`obj_bigbang_big/small_*`、`swich_*` 等与官方同名但尺寸/用法只有 `atlas.json` 角色表的一小部分。
- **界面**：`colette_ui` 是 ReflecBeatNext 自己 Compose 界面用的素材命名（胶囊九宫格、天空弧线、卡片等），与 RecollectBeat 现有 `assets/ui/*.png`（216 张 6 代官方界面贴图，`SelectScreen.kt` 等按原名/几何引用）完全不同，接入需要按其设计重写各屏的绘制代码，不能只替换文件。
- **音效**：`shots` 的 33 套打击音 4 个槽位（JUST/GREAT/GOOD/RIVAL）可以直接对齐 RecollectBeat 的音效包契约（`hit/<家族>/<名>`，见 `docs/assets.md` §2.3）；RecollectBeat 原生解码现已支持 `.m4a`（在 1.5.0 加入）。