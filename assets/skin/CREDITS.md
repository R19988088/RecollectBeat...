# 皮肤精灵来源说明

`assets/skin/sprites/*.svg` 为本项目手绘的程序化精灵（几何路径、渐变与合成纹理），
`pack.py` 将其确定性打包为 `atlas.png` / `atlas.json` / `preview.png`。
每个精灵文件头注释记录其绘制方式；部分精灵内嵌由参数化脚本生成的位图带，
其生成方式见文件头说明。仓库内不包含任何第三方游戏的原始贴图字节。

界面皮肤 SVG（`viewer/www/ui/`）同为手绘，栅格化清单见 `assets/ui-select/MANIFEST.json`。
