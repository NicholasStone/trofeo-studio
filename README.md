[简体中文](README.md) | [English](README.en.md) | [Bahasa Indonesia](README.id.md)

> **说明：** `README.id.md` 为保留的上游驱动文档，尚未涵盖 Trofeo Studio 新功能。

# Trofeo Studio

**本项目 100% 由 AI 编写，未经过人工代码审查（review）。**

**版本：** `0.18.6` ｜ **许可证：** `GPL-3.0-or-later`

0.18.3：新增摇摆舞、吹笛子和小提琴，内置宠物共25动作、2,866帧。默认开启 `follow_music` 并使用 `media_state → media.state`；播放音乐时待机按权重选择五段动作，完整播放且不连续重复。旧项目需显式升级草稿，在界面启用媒体输入绑定并自行应用。

0.18.4：订阅用量 mini/normal/large/4×4采用参考 Apple Watch 的双圆环，外环为最长窗口、内环为最短窗口；nano、余额和六个开关语义沿用0.18.1。见[圆环布局合同](docs/subscription-usage-v1.md#0184-圆环布局合同)。

0.18.5：高窄天气卡按剩余高度自上而下补齐体感温度、湿度、风速、3–5日逐日预报与日出日落等详情行，放不下的行整行省略、不溢出画布，底部保留来源或更新延迟状态。数据未就绪时仅留温度与描述；日出日落宽度不足时自动拆为两行。

0.18.6：订阅余额可选手填「下次充值日期」，按具体日期或距今时间差显示（默认留空关闭，normal 起余额卡与 large 页脚展示）。17 个设计型内置组件在逻辑网格下使用固定档位足迹，密度阶梯改为小格 48×12、中格 40×10、大格 32×8，旧实例尺寸不迁移。像素网格入口退役但保留旧项目读取兼容，图片与未声明足迹的自定义 Lua 保留自由缩放。

0.18.0：内置宠物全量12fps、默认12，保持片段时长和5秒定格。旧项目脚本/素材与显式FPS不自动改写。

0.17.1新增CodexBar专属Kimi、OpenCode Go、DeepSeek；DeepSeek使用严格人民币余额合同，不伪造百分比。

v0.17 在订阅用量中增加 CodexBar 官方CLI适配（CLI可能刷新，凭证与缓存由CodexBar管理），透明宠物增加默认contain／可选cover图片适配。继承22动作／845帧统一主体视窗；cover是用户主动选择的裁切方式。

v0.16 新增可选「订阅用量」Lua 组件：从组件库手动添加，显示套餐、动态额度窗口、剩余/已用比例、重置、更新时间和 stale。Codex 通过官方 CLI app-server 只读查询；可选 OpenUsage 只读 v2 缓存，不刷新或登录。仅已应用且正在播放的启用组件采集，不自动添加、保存或应用场景；没有 Claude/Kimi 原生额度支持。见[使用与数据合同](docs/subscription-usage-v1.md)。

v0.14 新增本机第三方类型化数据推送：独立应用凭证、HTTP/CLI（含离线投递）、TTL三态、四个通用展示组件和管理调试面板。推送仅更新运行时数据，不编辑项目、切换场景或控制USB。使用方法见[接入文档](docs/external-api-v1.md)。

v0.13 支持多场景项目、预览与LCD播放分离、手动保持及时间/媒体/Agent自动切换规则。Lua与资源按项目共享，保存和应用仍处理整个项目。使用方式和兼容边界见 [Studio说明](STUDIO_README.md#v013-多场景与自动切换)。


---

## 项目简介

**Trofeo Studio** 是面向 **利民（Thermalright）Trofeo Vision 9.16 LCD 副屏** 的跨平台 Rust 驱动与可视化布局编辑器。

- **设备与协议**：基于 USB `0416:5408` 与 **LY 协议** 通信，目标分辨率 `1920×462`。
- **渲染与传输链路**：图像渲染 → JPEG 编码 → USB 传输。
- **设备定位**：该副屏通过专用 USB 协议接收图像帧，**不是系统识别的 HDMI 显示器**。

## 界面预览（模拟数据）

以下截图均基于 `--demo` 模拟数据生成，仅用于展示编辑器界面与渲染效果：

| Trofeo Studio 编辑器（模拟数据） | 模拟 LCD 输出画面 |
| --- | --- |
| ![Trofeo Studio 编辑器模拟截图](docs/screenshots/studio-demo.png) | ![模拟 LCD 画面](docs/screenshots/lcd-demo.png) |

## 核心功能

### 可视化编辑与组件系统

- **编辑画布**：基于 Vue 与 Konva 的可视化画布，支持**草稿 / 保存 / 应用**工作流。
- **Lua 组件与数据绑定**：内置并支持 Lua 组件与动态数据绑定。
- **内置组件类型**：CPU、内存、时钟、表盘、月历、天气、音乐、歌词、Agent 状态、音频频谱、订阅用量、自定义图文。
- **订阅用量**：从组件库手动添加；normal、large 与 4×4 默认在右侧按窗口时长逐项显示额度周期与本地绝对重置时间（周期未知/时间未知如实显示，左侧圆环不变），mini 只保留紧凑读数，nano 维持纯文本；余额可选手填「下次充值日期」（具体日期或倒计时）。仅只读展示，不登录上游或托管凭证（Codex/OpenUsage 只读，CodexBar 由官方 CLI 管理刷新）。

### 布局、主题与显示控制

- **布局与适配**：支持宽高比自适应、歌词多行显示、四向旋转与逻辑网格布局（像素网格入口已退役，保留旧项目读取兼容）。内置设计型组件按逻辑网格使用固定档位足迹，密度阶梯为小格 48×12、中格 40×10、大格 32×8，换密度时按锚定像素向上取整；图片与未声明足迹的自定义 Lua 保持自由缩放；旧实例尺寸不迁移。
- **渲染加速**：macOS 可使用硬件 JPEG 和 GPU 毛玻璃；独立本机开关，硬件失败自动回退软件，界面显示原因。
- **视觉主题与效果**：提供 macOS 圆角与简约磁贴风格、离线终端色板、独立于画面主题的 Studio 亮/暗 UI 切换，以及 macOS 全分辨率 GPU 毛玻璃与软件缓存回退。
- **屏幕与渲染控制**：支持手动/定时黑屏、软件亮度调节与帧率设置。
  - **注意**：软件黑屏仅输出纯黑画面，**屏幕背光依然保持开启**。
- **渲染管线现状**：当前主渲染仍为 `tiny-skia` / `fontdue`，macOS 可选 VideoToolbox 硬件 JPEG 编码（失败自动回退 CPU），毛玻璃提供 GPU 与软件缓存两条路径，**完整 GPU 渲染器迁移尚未实施**；透明宠物与第三方数据推送已分别于 v0.15 / v0.14 成为正式功能。

## Agent 集成

- 支持接收 **Codex / Claude Hook** 事件，并提供客户端 Hook 配置安装功能。
- 支持读取 **Kimi / Cursor / DSH** 的本地会话状态。
- 当用户在界面中**主动点击安装 Hook** 时，程序会自动备份并合并现有客户端配置。
- 详细说明请参阅 [AGENT_HOOKS.md](AGENT_HOOKS.md)。

## 运行模式与平台状态

### 三种运行模式

1. **Studio 原生窗口模式**：通过桌面原生窗口运行。
2. **Web Server 模式**：启动仅监听本机的 HTTP 认证服务，通过浏览器使用。
3. **`simple` 模式**：仅后台渲染与输出，不开放 HTTP 服务。

关闭原生窗口后后台引擎会继续运行；浏览器界面需由用户主动从菜单打开。

### 平台验证状态

- **macOS**：Studio 原生宿主已完成本机构建验证，核心CI编译与离线测试通过。
- **Linux**：核心CI编译与离线测试通过；Studio与USB硬件功能尚未实机验证。
- **Windows**：保留驱动路径，当前Studio编译被`src/studio/now_playing/windows.rs:101`的WinRT封面读取接口类型转换错误（E0308）阻塞；尚未实机验证。

## 传感器、媒体、天气与歌词说明

### 媒体与系统音频（macOS）

- macOS 媒体信息读取与系统音频（process tap）要求 **macOS 14.2+**。
- 系统音频采集需要授予相应系统权限，且必须在 UI 中显式开启。

### 天气

- 通过 **Open-Meteo** 接入多气象源，提供可选的设备定位。
- **原生 App**：用户点击授权后，支持在后台按需每小时单次更新。
- **CLI / 浏览器模式**：仅进行单次定位。
- **竖向卡片**：突出天气图标和大温度读数，高低温、体感与湿度分层呈现；次要信息按剩余高度显示，底部保留来源或更新延迟状态。

### 歌词

- 读取本地 Apple Music 缓存及多个公开歌词来源，按曲目元数据查询。
- 模拟模式（`--demo`）下**不查询歌词**。

### 硬件传感器

- **macOS 新增传感器**：硬盘 Data 卷使用比例、`en*` 网络接口实时速率（B/s）、HID/SMC 温度与风扇转速、`IOAccelerator` GPU 占用。
- **状态标识**：传感器数据支持 `ok` / `unavailable` / `stale` 状态，数据缺失时显示 `--`。
- **Windows / Linux**：这批新传感器在 Windows 与 Linux 上当前仅包含接口骨架。
- **模拟数据**：使用模拟模式时，界面与输出中的模拟数据会明确标注。

## 构建、运行与验证

以下命令均在仓库根目录下执行。

### 1. 环境依赖

- **通用工具**：Rust `stable`、Node.js `22+`、`npm`。
- **Linux**：需安装 `pkg-config`、`libudev-dev`、`libpulse-dev`（以 Debian/Ubuntu 为例可执行 `sudo apt-get install pkg-config libudev-dev libpulse-dev`）；USB 设备权限需配置 udev 规则 `99-trofeo-lcd.rules`。
- **Windows**：使用 MSVC 工具链（原生 Studio 打包未验证）。
- **macOS**：需要 Xcode Command Line Tools 以及 **macOS 14.2+**。

### 2. 构建前端与引擎

```bash
npm --prefix studio-web ci
npm --prefix studio-web run build
cargo build --release --features studio --bin trofeo-studio
```

### 3. 安全的模拟预览（不操作 USB）

使用独立的数据目录运行模拟模式：
```bash
./target/release/trofeo-studio serve --data-dir .studio-demo --demo --no-usb
```
运行后打开终端输出的完整本机认证链接。

> [!IMPORTANT]
> `--demo` 仅用于模拟编辑预览，请保持 `--no-usb`，不要在界面中点击切换至实时/USB 模式去接管已有屏幕输出。

### 4. 离线生成 PNG 渲染图

```bash
./target/release/trofeo-studio render --data-dir .studio-demo --demo --output lcd-demo.png
```

### 5. 实际使用（独立数据目录）

```bash
./target/release/trofeo-studio serve --data-dir .studio-local
```
启动后在 UI 中完成验证、保存并应用布局，然后主动开启 USB 输出（如需频谱可显式开启系统音频）。默认仅监听 `127.0.0.1` 本机认证服务，不对外公开监听。

### 6. 构建 macOS 原生应用

```bash
npm --prefix studio-app ci
npm --prefix studio-app run build
```
构建产物位于：`studio-app/src-tauri/target/release/bundle/macos/Trofeo Studio.app`。

> 当前仅使用本地 ad-hoc 签名，**不宣称**已通过 Apple 公证（Notarization）或上架 App Store；GitHub Release 提供预编译包，但同样未公证，首次打开需在系统设置中允许。

### 7. 前端开发模式

```bash
npm --prefix studio-web run dev
```
开发服务器会连接已运行引擎生成的发现文件，详见 [STUDIO_README.md](STUDIO_README.md)。

### 8. 测试与验证

```bash
npm --prefix studio-web test
cargo test --features studio -- --test-threads=1
```

- 依赖真实硬件或联网的测试默认标记为 `ignored`。
- 隔离 API 测试（默认调用 `target/release/trofeo-studio` 并使用禁 USB 的临时目录）：
```bash
python3 scripts/test_studio_api.py
```

## 保留程序与相关文档

- 仓库保留了旧版 `trofeo_lcd` 与 `trofeo_screen` 程序。
- `trofeo_screen` 的屏幕采集与虚拟显示器配置指南见 [GUIDE_SECOND_MONITOR.md](GUIDE_SECOND_MONITOR.md)。
- **警告**：请勿同时启动多个向 USB 副屏输出画面的程序。
- 工程与开发详情：[STUDIO_README.md](STUDIO_README.md)
- Agent Hook 接入说明：[AGENT_HOOKS.md](AGENT_HOOKS.md)
- 版本更新记录：[CHANGELOG.md](CHANGELOG.md)

## 许可证与致谢

- 本项目采用 **GPL-3.0-or-later** 许可证发布，完整条款见根目录 [LICENSE](LICENSE)。
- **上游与协议参考**：
  - 上游驱动项目：[sukualam/trofeo-lcd](https://github.com/sukualam/trofeo-lcd)
  - 协议逆向参考：[Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux)
- **致谢项目与资源**：MacTR、apple_sensors、tiny-skia、fontdue、mlua、MediaRemoteAdapter、MiSans、NotoSC。第三方组件与字体资源的各自许可说明见 [NOTICE.md](NOTICE.md) 及对应资源目录。

透明宠物（v0.15）：App 默认提供 DSH-PET 25段12fps透明动画（2,866帧），手动添加「透明宠物」即可使用，无需导入。默认 `dsh` 优先使用用户显式导入的同名项目素材；选择「内置 DSH（固定）」可恢复内置版并保留导入素材。七个状态均有多动作随机池，另有三段音乐动作，完整播放后切换；统一源坐标视窗保持动作间人物尺度、中轴与落脚一致，保留完整画面。支持现有 Agent 状态、最小mini及主题，旧nano实例保留渲染；素材 CC BY-NC-SA 4.0，署名、仅非商业、相同方式共享。动画作者 PC2005-cloud/dsh-pet 贡献者，原型上善无形，DeepSeek 版设计 ZipZipPipe；来源、许可链接、转换说明及 NOTICE 随源码和 App 保留。来源与用法：[透明宠物文档](docs/pet-animation-v1.md)、[原作者仓库](https://github.com/PC2005-cloud/dsh-pet)。
