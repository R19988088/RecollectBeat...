# RecollectBeat

**[English](README.md) · [简体中文](README.zh-CN.md)**

面向自制谱社区的开源节奏游戏玩法模拟器：导入你自己的曲包，在手机或浏览器里随时开打。
对标 AstroDX 之于 maimai：自带皮肤与选曲层，六道弹射节奏玩法，导入即玩。

## 它能做什么

- **手感还原**——判定、计分、物件运动与对战 CPU 按确定性固定步长核心重写，
 以合成谱面与逐帧步进测试验证。
- **你的谱面，随身带走**——谱面采用自制谱社区 JSON 格式，手机或浏览器里直接导入
 歌曲目录或压缩包，导入即玩。
- **Android 原生触摸体验**——纳秒级触摸时间戳直通判定引擎，另有上下半屏双人模式。
- **网页端谱面预览器**——把谱面拖进浏览器即可检视物件运动与渲染：AutoPlay、播放条、
 A–B 循环、变速。网页版是静态构建：按 `viewer/README.md` 自行构建后部署到任意静态托管，
 曲包、皮肤与音效包在页面内本地导入，不上传服务器。
- **皮肤可换**——视觉布局内置自绘素材兜底；导入皮肤压缩包即刻换肤，无需重启。
- **手感微调**——HI-SPEED 按 0.1 步进，判定字幕大小与位置滑杆，打击音家族与判定音、
 每设备音频偏移校准。

## 获取

- **Android**：自行构建，或到 [GitHub releases](https://github.com/ShineBreaker/RecollectBeat/releases)
 下载 APK（Android 12+，API 31）。进 设置 → 导入 导入曲包。
- **网页**：构建静态预览器（`viewer/scripts/build.sh`）并把 `viewer/www` 部署到任意静态托管，
 免安装免注册；在页面内导入你的曲包。

游戏本体**不包含任何原版版权素材**：没有原版贴图、曲绘、音频或字体。谱面、皮肤与音效包
由玩家自行导入；缺失的部分全部用内置自绘素材兜底。

## 开发者

Android 客户端与浏览器预览器共用同一份 Rust 核心（`rbsim` 模拟核心 + `rbrender` wgpu
管线），两端行为逐位一致。构建说明、素材契约与动画格式都在文档里：

| 文档 | 内容 |
|---|---|
| [AGENTS.md](AGENTS.md) | 仓库结构、构建与测试命令、贡献约定 |
| [docs/assets.md](docs/assets.md) | 素材清单、规格与缺失降级契约 |
| [docs/anim-format.md](docs/anim-format.md) | 导入动画归档格式 |
| [docs/ui-design.md](docs/ui-design.md) | 客户端界面设计决策 |
| [viewer/README.md](viewer/README.md) | 网页预览器：构建、本地服务、部署 |

协作只用 Git：全新克隆即可构建与测试，不依赖任何本机私有数据——谱面、皮肤与音效内容
一律运行时由用户导入（见素材契约）。

## 许可

代码以 [MIT](LICENSE) 发布。内置第三方素材保持其各自许可（`assets/sfx/` 下的 CC0 音效；
`player/app/src/main/assets/fonts/` 下的 IPA 授权字体子集）。本项目为非官方同人作品，
与 KONAMI 无关联，且不分发任何其素材。
