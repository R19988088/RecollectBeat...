# skin-source/official

ReflecBeat 6 代（悠久のリフレシア）官方界面贴图的 **1x 原图仓库**，由
`player/scripts/collect-official-skin.py` 从本机的 6 代离线数据解包产物收集而来
（`RB_悠久/assets`，以及 `matching.ifs` / `characard_select.ifs` 的 tex 解包目录）。

- `ui/`：204 张与 `player/app/src/main/assets/ui` 同名的官方原图
  （195 张直接同名 + `match_card_rank_00..06`、`match_card_rank_base`、`select_close_bt`）。
- `extras/`：8 张补位源 —— `bg_select.png`（← `bg/bg_00.png`）、`record_word.png`
  （← `result/sc_newrecord_00.png`）、`result_title_clear.png`（← `result/clear_font_all.png`）、
  `result_title_failed.png`（← `result/failed_font_all.png`）、以及 4 张按钮底板
  `main_change_bt_00/01_clean.png`（去日文的空白底板）与 `main_change_bt_00/01_jp.png`（官方日文成品）。
- `index.json`：216 个目标槽位 → 来源文件、`mode`（转换方式）、原尺寸、sha256。

这里存的是 1x 原图，尺寸是官方原始的「含 1px 留边」尺寸；
`player/scripts/import-official-skin.py` 会把它们按 `(w-2)*2 × (h-2)*2`（`match_card_rank_*` 为 1x）
转成 RecollectBeat 的 2x 契约，写入 Android/Web 内置皮肤并刷新 `assets/ui-select/MANIFEST.json`。
说明与映射表见 `docs/official-skin.md`。

> 该目录是第三方商业游戏素材，仅用于本机学习/还原用途，不随开源仓库分发。