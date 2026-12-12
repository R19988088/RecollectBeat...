# RecollectBeat 视觉设计准则（DESIGN.md）

本文档定义 RecollectBeat 的全局美术与贴图设计规范。所有游玩区精灵（`assets/skin/sprites/`）、内置字形与量表（`crates/rbrender/assets/`）、选曲与结算界面贴图（`viewer/www/ui/` 与 `player/app/src/main/assets/ui/`）以及游戏启动图标，均以此文档及 `scripts/art/tokens.py` 为单一视觉真相源。

---

## 一、设计哲学：MD3E × Reflesia 表现主义秘仪圣匣

RecollectBeat 将 **Material 3 Expressive（MD3E）** 的现代结构秩序与原版游戏（Reflesia of Eternity 街机视觉母题，仅作只读风格参考，不提取或复用任何第三方原始素材字节）的奇幻浪漫美学深度融合：

1. **MD3E 结构骨架**：
   - **色调层级嵌套（Tonal Nesting）**：在选曲与结算界面以五级温润羊皮纸表面阶梯（`SurfaceContainerLowest` → `SurfaceContainerHighest`）区分数据槽、卡片主体、大面板与结构线，彻底淘汰粗糙虚线框与生硬黑影；
   - **表达性形状系统（Expressive Shapes）**：大圆角卡片（`rx=10..14`）、全胶囊行动钮、正圆水晶宝珠、四芒星（4-point Sparkle）、晶面菱形与弧形光轨；
   - **高对比度与可读性纪律**：保证文本、数字、音符边缘在移动端与高刷新率下清晰锐利，功能区（判定线、音符头、长按条）绝对优先于装饰纹理。
2. **原版独特美学灵魂**：
   - **双重光影世界观**：
     - **选曲 / 结算层（白昼手账圣匣）**：高原晴空奇幻峡谷（层叠钴蓝天幕、雕塑感流云、暖光雪峰、青翠山谷与蜿蜒金土小径）之上，悬浮温润的羊皮纸卡片，配以流金双线框、对称收尖植物卷草角花、水晶难度宝珠、紫晶/蓝宝石翼纹胶囊钮与古典衬线花体首字母；
     - **游玩区层（星穹夜幕演奏台）**：深邃夜空之下，绯红玫瑰（Local）与苍穹天蓝（Opponent）琉璃宝石光球在双侧霓虹判定线间对撞反弹，炽金圣环标注同押与 Switch-ON，翡翠星芒标记 TOP 跳越点，中心蚀刻原创 *"R"* 丝带徽记，以干净的加法四芒星芒释放击打回响。

> **语义约定**：谱面 `side` 仅为谱面半侧标识，不等于屏幕侧或固定颜色；本地色与对手色由运行时 `player_side` 决定，精灵命名中的 `local`/`opponent` 仅对应皮肤角色契约名。

---

## 二、颜色系统（Color Tokens）

所有 hex 色值与 `scripts/art/tokens.py` 保持逐字一致。

### 2.1 羊皮纸表面与文字层级（Surface & On-Surface）

| Token | Hex | 用途 |
|---|---|---|
| `surface_lowest` | `#FDF9EE` | 封面底衬、BPM/曲名/曲师数据槽内底、成绩单浅色行 |
| `surface_low` | `#F6EED8` | 曲目卡片主体、成绩单交替行、次级按钮底托 |
| `surface` | `#EFE2BE` | 详情大面板（`main_base`）、结算主板（`result_base`）主面 |
| `surface_high` | `#E3D1A0` | 面板边缘过渡、暗衬区、内嵌标题底托 |
| `surface_highest` | `#D2BC84` | 细分割线、低饱和装饰底托 |
| `on_surface` | `#2E2012` | 主正文深咖墨（强可读性） |
| `on_surface_variant` | `#6B5335` | 字段标签（`BPM`/`MUSIC`/`ARTIST`/`RANK`） |
| `ink_forest` | `#27471C` | 古典草木墨绿（Web 主体文字 `--ink` 呼应） |

### 2.2 圣匣流金（Primary — Burnished Gold）

| Token | Hex | 用途 |
|---|---|---|
| `gold_98` | `#FFF9E6` | 金属倒角最亮高光、四芒星白金芯 |
| `gold_80` | `#F5D98E` | 金属中亮面、卷草藤蔓亮段、光环主色 |
| `gold_60` | `#C99B3B` | 流金基准色、内边框、角花主笔触 |
| `gold_40` | `#8C651D` | 金属转折暗面、外框线、衬线描边 |
| `gold_20` | `#47300A` | 最深古铜金阴影、高对比金属外轮廓 |

### 2.3 行动焦点与辅助宝石（Tertiary & Action Gems）

| Token | Hex | 用途 |
|---|---|---|
| `amethyst_90` | `#F3CCFF` | 紫晶按钮顶部高光、选中框扫描光晕 |
| `amethyst_60` | `#A43CE0` | 主行动胶囊（`main_decide_bt_base`）、`card_select` 主色 |
| `amethyst_40` | `#65199A` | 紫晶折射暗部 |
| `amethyst_20` | `#330952` | 紫晶深腔底色 |
| `sapphire_90` | `#B8E4FF` | 蓝宝石关闭钮顶部高光 |
| `sapphire_60` | `#2472D8` | 返回/关闭胶囊（`select_close_bt`）主色 |
| `sapphire_20` | `#0E3270` | 蓝宝石深腔底色 |

### 2.4 游玩区语义色（Playfield Gems & Beams）

| 语义角色 | Specular | Light | Core | Rim | Deep |
|---|---|---|---|---|---|
| **Local / Red（绯红琉璃）** | `#FFE0F0` | `#FF78BA` | `#F22B8E` | `#A60D5A` | `#4A0428` |
| **Opponent / Blue（苍穹琉璃）** | `#DCF7FF` | `#6BD2FF` | `#1898F0` | `#0B56B3` | `#052254` |
| **Top / Emerald（翡翠星芒）** | `#E0FFD9` | `#82F26B` | `#34C749` | `#147824` | `#083A12` |
| **Gold / Douji / Switch-ON（炽金圣环）** | `#FFF8CF` | `#FFE066` | `#F2AE1C` | `#9E6308` | `#4D2C02` |
| **Switch-OFF / Miss（紫晶暗芒）** | `#F5DCFF` | `#CE7AFF` | `#8E34D6` | `#4D1480` | `#260745` |
| **Playfield Nocturne（星穹夜幕）** | — | `#1E264D` | `#1A2142` | `#121730` | `#0D1124` |

### 2.5 难度语义色（Difficulty Gems）

| 难度键 | Light | Core | Deep | Stroke |
|---|---|---|---|---|
| `b` (BASIC) | `#98F0A4` | `#2EA346` | `#0E541E` | `#0A3D15` |
| `m` (MEDIUM) | `#FFE08A` | `#E38D1C` | `#7D4204` | `#542A02` |
| `h` (HARD) | `#FFA3A3` | `#DC3538` | `#7A1016` | `#4D080C` |
| `wh` (WHITE HARD / 紫系家族) | `#EAB8FF` | `#9B3BD6` | `#4A1073` | `#2E084A` |

---

## 三、形状、材质与排版纪律

### 3.1 MD3E 形状阶梯与禁止事项

- **大面板**（`main_base`, `result_base`, `result_base_01`）：圆角 `rx=14`，双层流金边框（外框深金 `gold_40` + 内嵌细亮金丝 `gold_60`/`gold_80`）。
- **曲目卡片**（`card_base_*`）：圆角 `rx=10`，左侧封面槽圆角 `rx=6`。
- **数据嵌套槽**（`BPM` / `MUSIC` / `ARTIST` / `DIFFICULTY` / `RANK`）：圆角 `rx=4..6`，采用 `surface_lowest` 实底 + `1px` `gold_60` 细描边（**严格禁止**使用虚线 `stroke-dasharray` 作为占位边框）。
- **按钮与徽章**：全胶囊圆角（`rx = height / 2`），主按钮外翼配对称流金藤蔓金属扣件。
- **藤蔓角花规范**：四角采用平滑二阶/三阶贝塞尔曲线，起笔厚实、收尖纤细并在卷曲末端落一枚小金珠，仅作角部收边，**绝不**入侵文字或封面有效区。

### 3.2 材质与光影

- **琉璃宝石（Gems & Notes）**：遵循单一左上主光源（约 `cx=0.35, cy=0.28`），由四层构成：① 冷银或炽金双层金属戒托；② 饱和度饱满的径向核心渐变；③ 左上清脆月牙形高光弧；④ 右下柔和边缘反光。
- **金属字形（Bevelled Serif & Script）**：采用垂直分段金属渐变（顶亮 `98` → 中亮 `80` → 中腰急转折暗带 `40` → 底反光 `80`），外加高对比深色外描边（`paint-order="stroke fill"`），确保在明亮羊皮纸和暗色星穹背景上均有极佳辨识度。

### 3.3 字体与字符契约

- 界面正文与标签使用古典衬线家族（`DejaVu Serif, Georgia, "Times New Roman", serif`）；
- 重大演出标题（`ARE YOU READY?`、`FULL COMBO`、`EXCELLENT`、`CLEAR`、`FAILED`、`DANGER!`）保留大号倾斜花体首字母（Swash Initial）与紧致古典衬线主体；
- `wide_big` / `wide_small` 胶囊中央统一蚀刻衬线 *"Recollect Beat"*，其中 `wide_small` 须缩窄字号与字距以留出充分左右边距，绝不与两侧端花碰撞。

---

## 四、五大资产域契约

### 4.1 游玩区精灵图集（83 张 SVG / 81 角色）

- 源文件位于 `assets/skin/sprites/*.svg`，由 `scripts/art/gen_skin_sprites.py` 生成，经 `assets/skin/pack.py` 确定性打包为：
  - `assets/skin/atlas.png` + `assets/skin/atlas.json` + `assets/skin/preview.png`（Android / 原生共享）；
  - `viewer/www/ui/atlas.svg` + `viewer/www/ui/atlas.json`（Web 端共享，与 Android 共享同一份 83 精灵 / 81 角色契约，且对各子精灵 `id` 进行前缀命名空间隔离）。
- 精灵帧表必须严格遵守 `crates/rbrender` 的网格划分：
  - `hud_digits` (`840×424`): `10×4`（行 0=红, 行 1=蓝, 行 2=白, 行 3=金）
  - `hud_labels` (`384×48`): `3×2`
  - `life_labels` (`400×14`): `4×1`
  - `hit_sparks` (`720×228`): `10×3`
  - `hold_loop_sparks` (`600×500`): `6×5`
  - `slide_sparks` (`640×144`): `10×6`
  - `slide_burst_orbit` (`448×128`): `7×2`
  - `slide_burst_embers` (`240×128`): `6×2`
  - `miss_sparks` (`784×224`): `7×2`

### 4.2 内置字形与量表（`crates/rbrender/assets/`）

- `lettering.svg` / `lettering.png` (`1024×432`) 与 `ready.svg` / `ready.png` (`448×512`) 由 `scripts/art/gen_lettering.py` 生成并通过 `rsvg-convert` 栅格化。
- 所有切割块矩形位置必须与 `crates/rbrender/src/renderer/{judgement,finish_text,finish_burst,gauges,ready}.rs` 完全一致，不得位移哪怕 1 px。

### 4.3 界面 / 选曲 / 结算贴图（211 张 UI SVG + `difficulty_light.png`）

- 全部 211 张界面 SVG 位于 `viewer/www/ui/`（不含 `atlas.svg`），由 `scripts/art/gen_ui_skin.py` 生成，保持每张图的精确 `width`/`height`/`viewBox` 与Compose/Web 控件坐标契约；
- 索引注意事项：
  - `main_difas_<fam>_00..15.svg` 依次对应等级文字 `"1".."16"`；
  - `main_skillas_{a,b}_<fam>_00..09.svg` 依次对应数字 `"0".."9"`；
  - `match_card_rank_00..06.svg` (`38×20`) 与 `result_rank_l_00..06.svg` (`140×70`) 依次对应 `C, B, A, AA, AAA, AAA+, S`；
- `player/scripts/difficulty-light.py` 生成 56 帧（`368×322` RGB 加法贴图）的 `difficulty_light.png`；
- `player/scripts/rasterize-ui.py` 将 `viewer/www/ui/*.svg` 栅格化为 `player/app/src/main/assets/ui/*.png` 并刷新 `assets/ui-select/MANIFEST.json`。

### 4.4 游戏启动图标（Android 自适应图标 + Web Favicon）

- **星穹夜幕底板**（`ic_launcher_background.xml` + `colors.xml` `#121730`）：深蓝星夜径向渐变 + 克制的同心流金星盘细弧与四角微星点；
- **前景徽记**（`ic_launcher_foreground.xml`，核心内容集中于 `66×66dp` 安全圆内）：对称双侧霓虹光轨（上苍穹天蓝 `#38B6FF`、下绯红玫瑰 `#FF4FA3`）夹持中央炽金圣环与秘仪紫晶菱球，球心浮现流光 *"R"* 与锐利 MD3E 四芒星；
- **单色主题图标**（`ic_launcher_monochrome.xml`）：供 Android 13+ Material You 主题染色使用；
- **Web 图标**（`viewer/www/favicon.svg`）：与 Android 图标同构的圆角矢量图标，挂接于 `viewer/www/index.html`。

---

## 五、全量资产再生与校验流水线

执行以下命令即可从源码确定性重建所有贴图资产并完成校验（确保生成器脚本位于 `scripts/art/`，勿放入 `assets/` 根目录）：

```sh
# 1. 生成全部 83 张游玩区精灵 SVG，并打包 Android PNG 图集 + 同步 Web SVG 图集
python3 scripts/art/gen_skin_sprites.py
python3 assets/skin/pack.py

# 2. 生成并栅格化内置判定字、演出标题与量表
python3 scripts/art/gen_lettering.py

# 3. 生成全部 211 张界面贴图 SVG，栅格化至 Android assets 并刷新难度光环帧表
python3 scripts/art/gen_ui_skin.py
python3 player/scripts/rasterize-ui.py
python3 player/scripts/difficulty-light.py

# 4. 验证渲染引擎、架构规则与 Web 皮肤测试
cargo test -p rbrender -p rbchart
node viewer/tests/skin.mjs
node viewer/tests/skin-view.mjs
node viewer/tests/architecture.mjs
```
