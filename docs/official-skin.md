# 官方 6 代（悠久のリフレシア）皮肤接入

本仓库的默认界面皮肤已从「开源自绘（MD3E × Reflesia）」替换为
**ReflecBeat 6 代（悠久のリフレシア）官方界面贴图**。开源自绘皮肤不删除：
`assets/ui-select/MANIFEST.open-source.json` 保留了原 215 条清单（文件名/尺寸/哈希），
`viewer/www/ui/*.svg` 的原始 SVG 仅需从上游 `RecollectBeat-main.zip` 重新解包即可恢复。

## 1. 数据流与目录结构

```
skin-source/official/            ← 官方 1x 贴图源（212 个源文件 + index.json）
├─ index.json                    ← 216 个目标槽位 ↔ 官方来源/转换方式/哈希
├─ ui/                           ← 204 张与目标同名的官方 6 代 1x 原图
└─ extras/                       ← 8 张补位源（bg_select / record_word / 标题字 / 按钮底板）

player/scripts/collect-official-skin.py   ← 从 RB_悠久/assets 与 matching/characard_select
                                            IFS 解包目录收集官方源 → skin-source/official
player/scripts/import-official-skin.py    ← 官方 1x → 2x 契约，写 Android/Web 贴图 + MANIFEST
player/scripts/restore-sfx-from-apk.py    ← 从 release APK 恢复 assets/sfx 的 28 个 LFS 指针

player/app/src/main/assets/ui/*.png       ← Android 内置界面贴图（214 张官方 + atlas/difficulty_light 保留）
viewer/www/ui/*.png                       ← Web 内置界面贴图（同一批像素；atlas.svg/atlas.json 保留）
assets/ui-select/MANIFEST.json            ← v2 清单（216 条，含转换方式/sha256/bytes）
assets/ui-select/MANIFEST.open-source.json← 替换前的开源清单备份
assets/skin/*、viewer/www/ui/atlas.svg、viewer/www/ui/atlas.json
                                          ← 游玩区图集与玩法精灵：保留开源原创（未替换）
```

## 2. 尺寸契约（与原自绘贴图逐张对齐）

官方 1x 贴图四周各有 1px 画布留边；开源自绘贴图按同一几何布局以 2x 栅格化：

```
目标尺寸 = (官方宽 - 2) × 2 , (官方高 - 2) × 2
match_card_rank_* 例外：scale = 1（(宽-2) × (高-2)，如 40×22 → 38×20）
```

`import-official-skin.py` 对 216 个目标逐张断言输出尺寸与原槽位尺寸相等（0 失败），
转换方式（`index.json` 的 `mode`）：

| mode | 处理 |
|---|---|
| `trim-scale` | 裁掉 1px 边 → LANCZOS 放大 2×（195 张同名贴图 + 9 张归档补齐 + bg_select/record_word/result_title_clear + 日文按钮） |
| `trim-scale-1x` | 裁掉 1px 边、不放大（`match_card_rank_00..06`、`match_card_rank_base`） |
| `pad-232x96-trim-scale` | 官方 `failed_font_all.png` (218×74) 居中放入 232×96 透明画布再按 2× 契约转换（460×188） |
| `clean+text` | 官方 `main_change_bt_*_clean.png` 底板 2× 后叠加白字 + 官方色描边：zh-CN 基础名（切至技巧系数 / 切至等级，微软雅黑粗体）、`_en`（Switch to Skill Rate / Switch to Level，Georgia Bold） |
| `keep-open-source` | `atlas.png`（游玩区图集）、`difficulty_light.png`（56 帧闪光条）保持开源版本 |

19 张非同名槽位的官方来源：

| 槽位 | 官方来源 | 原尺寸 → 目标尺寸 |
|---|---|---|
| `bg_select.png` | `bg/bg_00.png` | 770×1362 → 1536×2720 |
| `record_word.png` | `result/sc_newrecord_00.png`（NEW RECORD） | 134×26 → 264×48 |
| `result_title_clear.png` | `result/clear_font_all.png` | 232×96 → 460×188 |
| `result_title_failed.png` | `result/failed_font_all.png` 居中 232×96 | 218×74 → 460×188 |
| `match_card_rank_00..06.png` | `matching.ifs` | 40×22 → 38×20（1x） |
| `match_card_rank_base.png` | `matching.ifs` | 94×26 → 92×24（1x） |
| `select_close_bt.png` | `characard_select.ifs` | 226×76 → 448×148 |
| `main_change_bt_00_ja / 01_ja` | `music/main_change_bt_00/01.png`（官方日文成品） | 104×22 → 204×40 |
| `main_change_bt_00/01`（zh-CN）`/ _en` | `music/main_change_bt_00/01_clean.png` + 文字 | 104×22 → 204×40 |

同名贴图若在多个 IFS 中重复（84 个），按 `game/gmvs` → `music` → `result` → … 的优先级取用；
其中 82 个各副本逐字节相同，`main_base.png` / `friend_card_waku_00.png` 的 music 与 result 版本不同，
按尺寸契约分别取 `music/main_base.png`（1504×540）与 `result/friend_card_waku_00.png`（356×516）。

## 3. 保留未替换的内容

- `assets/skin/atlas.png`、`assets/skin/atlas.json`、`viewer/www/ui/atlas.svg`、`viewer/www/ui/atlas.json`：
  游玩区皮肤图集（83 个语义角色：tap/long/swich/线/特效/HUD 数字）。官方原版游玩区由多套
  AFP 动画与着色器组成，与 `rbrender` 的角色契约不同，不在本次「界面皮肤」替换范围内。
- `player/app/src/main/assets/ui/difficulty_light.png`：56 帧 46×46 难度球闪光条（程序生成）。
- 判定字 `crates/rbrender/assets/lettering.*`、`ready.*`，图标 `ic_launcher_*`、`favicon.svg`，字体等。
- 仓库自带的开源界面 SVG 已从 `viewer/www/ui/` 移除（214 个），仅保留 `atlas.svg`；
  恢复方法：用同一版本的 `RecollectBeat-main.zip` 覆盖 `viewer/www/ui/` 并按
  `player/scripts/rasterize-ui.py` 重新栅格化。

## 4. Web 端同步

`viewer/www/ui/` 的 214 个自绘 `*.svg` 已替换为同名 `*.png`（像素与 Android 2x 贴图一致），
同时修改了引用：

- `viewer/www/style.css`：20 处 `/ui/<name>.svg` → `/ui/<name>.png`
- `viewer/www/skin.mjs`、`viewer/www/detail.mjs`：`<img>` 加载失败时的回退后缀 `.svg` → `.png`
- `viewer/www/ui/atlas.svg` / `atlas.json` 与 `skin.mjs` 的 `readBuiltinAtlas()` 保持不变

## 5. 音效补齐（完整版 APK 资源）

`RecollectBeat-main.zip`（GitHub 源码包）里 `assets/sfx/game/*.wav`（8 个）与 `assets/sfx/ui/*.ogg`（20 个）
是 130 字节的 Git-LFS 指针。已用 `player/scripts/restore-sfx-from-apk.py` 从
`recollectbeat-v1.4.1-release.apk` 解出真实音频并按指针里的 `oid sha256` 校验后覆盖（28 个文件）。

## 6. 重新生成 / 校验

```powershell
# 1) 收集官方源（需要本机的 RB_悠久/assets 与 IFS 解包目录，可用 --yu-assets 等参数改路径）
python player/scripts/collect-official-skin.py

# 2) 官方 1x → 2x 契约，写 player/.../assets/ui、viewer/www/ui、MANIFEST
python player/scripts/import-official-skin.py

# 3) 只校验不改写（应输出：check ok: 216 targets, 214 identical）
python player/scripts/import-official-skin.py --check

# 4) 恢复 LFS 音效（仅首次）
python player/scripts/restore-sfx-from-apk.py <recollectbeat-release.apk>
```

依赖：Python 3 + Pillow；`clean+text` 使用 Windows 自带 `msyhbd.ttc`（中文）与 `georgiab.ttf`（英文），
其他平台可改 `import-official-skin.py` 顶部的 `FONT_ZH` / `FONT_EN`。

## 7. 构建 APK

原仓库的 `player/scripts/build-apk.sh` 是 Linux/Guix 脚本（bash + NDK linux 预编译工具链 + JDK 25）。
在 Windows 上可以直接复用 Gradle 工程（本次实测步骤）：

1. Rust 安卓库（arm64-v8a）：
   - `rustup target add aarch64-linux-android`
   - 设置 `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=<ndk>/toolchains/llvm/prebuilt/windows-x86_64/bin/aarch64-linux-android31-clang.cmd`
   - `CARGO_PROFILE_RELEASE_PANIC=abort`
   - `cargo build -p rbandroid --target aarch64-linux-android --profile release`
   - 把 `target/aarch64-linux-android/release/librecollectbeat_player.so` 复制到
     `player/app/build/generated/jniLibs/arm64-v8a/librecollectbeat_player.so`（可用 NDK `llvm-strip` 瘦身）
2. JDK 25（`JAVA_HOME` 指向 Temurin 25），`ANDROID_HOME` 指向本机 Android SDK（含 `android-37.2` 平台）
3. `cd player && gradlew.bat :app:assembleRelease -PskipRust=true`
   （`-PskipRust=true` 跳过 `build-rust.sh`，直接使用第 1 步手工放入的 `.so`）
4. 未配置签名密钥时产物为 `player/app/build/outputs/apk/release/app-release-unsigned.apk`，
   用 `apksigner` + 本地 keystore 签名（或直接 `assembleDebug` 用调试签名安装）。

本次实测已产出：`dist/recollectbeat-v1.4.1-official-skin-arm64.apk`（arm64-v8a，72.2 MB，本地密钥签名，
`apksigner verify` 通过；APK 内 `assets/ui/*.png` 216 张与本仓库 `player/app/src/main/assets/ui/` 哈希一致）。
## 附：ReflecBeatNext v1.2.3 皮肤接入（v1.5.1 起）

素材源：`skin-source/rbnext/`（从 `ReflecBeatNext-v1.2.3-20261221.apk` 抽出，清单见该目录 `README.md`）。

已接入：

- **游玩区官方贴图（逐张同名替换）**：`scripts/art/rbnext_atlas.py` 在 `assets/skin/pack.py`
  之后运行，把 `official_skin/` 里与现有图集角色像素契约一致的 8 个精灵直接覆盖进
  `assets/skin/atlas.png`（`wide_big_local/opponent` ← `obj_bigbang_big_red/blue`，
  `wide_small_*` ← `obj_bigbang_small_*`，`switch_head_on/off` ← `swich_on/swich_off_00`，
  `switch_body_on/off` ← `swich_long_body_on/off`（48×312 居中贴进 92×312 槽位））。
  其余角色（tap/top/long/slide 圆钮、判定字环、HUD 等）在 APK 里由 C++ 引擎按
  `gm_parts1/2`、`gm_red/blue_*` 帧表硬编码绘制，没有矩形表可循，仍保留原自绘。
- **官方打击音 33 套**：`assets/sfx/rbnext/<SET>/{just,great,good,rival}.ogg`
  （来自 `shots/Sounds/00_Share/SHOT` 的官方 m4a，经 ffmpeg 转 ogg——SoundPool 在设备上解码
  m4a/AAC 不可靠、失败会静默回落合成音），由 `PlayerSettings.seedBundledHitSounds` 展开到
  `files/sfx/hit/RBplus <SET>/`，默认 `RBplus DEFAULT1`（见 `docs/assets.md` §2.3）。

### v1.5.3–v1.5.6 已追加接入

- **圆钮与比例**（`gm_parts1.png` 是 2x 素材，对应 768×1024 场地）：普通 1P/2P 粉/蓝 Ro
  192→96（刚好占满一条 96 px 车道）；金球对方侧用金环蓝芯 (200,184)；**TOP（绿球）**用绿色
  环+粉/蓝三角 (789,185)/(789,381)；slide 用粉/蓝三角钮 (5,1505)/(593,1505)；长条头同色。
  判定字环 294×321→147×160、同时押环 308→154、MISS 109×37→55×19（`rbrender judgement.rs`）。
- **判定字**：`gm_parts1` 的 JUST×4 / GREAT / GOOD 与 `gm_parts2` 的 MISS 已切图。
- **官方语音**：`assets/sfx/ui/{countdown,decide,result_in}.ogg`（Classic 主题
  `SD_CV_BATTLESTART` / `SD_CV_DECIDE` / `SD_CV_RESULT`）；开始语音在音乐起播前 2.04 s 播，
  时机由 native `song_start_ms`（lead − `client_lead_ms`）决定。

### v1.5.7 已追加接入

- **命中爆炸帧表**：`gm_red_classic.png`（本地）/ `gm_blue_classic.png`（对方）作为
  `hit_burst_local` / `hit_burst_opponent` 整张 1024×512 进 atlas（不透明黑底，additive
  混合）。12×6 网格里是三段 24 帧动画：柔光环扩散（0–23）、星芒爆闪（24–47）、大闪点
  （48–71）。`rbrender hit.rs`：普通 Hit 播第 0 段，KEEP 播第 1 段，每帧 85×85（cell 85 px），
  按 `impact.upper` 选红/蓝表；命中爆炸存在时由它独占该判定特效（不再叠加旧的 `hit_sparks`
  或程序化射线），阶段仍限 `age < 30`。
- **CLEAR 场地背景**：`gm_bg_classic_clear.png`（角色 `bg_playfield_clear`）与
  `gm_bg_clear_eff.png`（角色 `bg_clear_eff`，additive 金色光晕）接入 `background.rs`：场景
  跨过 70% gauge 阈值（`Scene.background_change_tick` 为 Some）后背景切为 clear 版并叠光晕；
  阈值以下仍是 `bg_playfield`。
- **未接入（核对后确认缺素材）**：`gm_parts2.png` 顶部粉/青两排是纯色圆角条，不是分数数字
  字形；表内只有小号白/金数字（18×25，`0-9`、`MAX`、`.`、`%`）与 `JUST/GREAT/GOOD/MISS`
  文字标签、RESUME/RESTART/QUIT 按钮、CLEAR GAUGE 等界面件。HUD 分数/连击仍用内置
  `hud_digits`/`hud_labels`（官方无对应大字模）。

未接入（需要重写代码，非换图）：

- **界面**：`colette_ui.rbskin`（天空弧线/胶囊九宫格/卡片/缎带等 90 张 + `skin.json`）是
  ReflecBeatNext 自己 Compose 界面的素材，几何与现有 216 张 ui 槽位对不上；接入=按它的设计
  重写选曲/设置/结算各屏。
- **游玩区其余角色**（`gm_parts1/2` 的 Ro 圆钮、判定字环、HUD）与 `gm_red/blue_*` 对象帧表：同样需要按其引擎布局重写。`gm_bg_classic_default.png` 已于 v1.5.2 作为 `bg_playfield` 接入背景通道（`rbrender` `background.rs`，整屏 720×1024，替代纯色底板与程序化车道线）。
