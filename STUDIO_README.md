# Trofeo Studio

本地运行的 LCD 可视化编辑器：Vue 编辑器、Lua 组件、TOML 布局、Rust 离屏渲染和 USB 输出。

## v0.17 订阅用量

“下次充值日期”由用户手填（YYYY-MM-DD），默认留空关闭，可选择日期或时间差显示：同年显示 MM-DD，跨年显示完整日期；时间差按 UTC 日粒度显示今天、明天、N天后或已到期。normal 起的余额卡显示一次，large 的额度窗口显示在 footer，nano/mini 不显示；附加行消耗高度，按空间减少卡片数。

从组件库选择「订阅用量 / usage.subscription」手动添加，选择 Codex 原生、OpenUsage 或 CodexBar、额度提供方、60–3600秒刷新间隔（默认300）、强调色及剩余/已用。添加时复制可编辑Lua；打开旧项目只提供库入口，保留原始项目字节和实例。没有自动保存/应用；确认场景后由用户按通常流程应用。

只有已应用且正在播放场景内的可见、启用、绑定组件才采集。未应用草稿不查询账号。nano/mini显示最紧迫窗口，normal显示前两个窗口及重置，large显示最多8窗口、更新时间和明确stale；所有档位支持亮暗主题、旋转、多场景及ZIP快照。刷新失败保留成功值与原采集时间，没有有效窗口时显示配置提示。

Codex 原生需要单独安装CLI并用ChatGPT订阅登录，只调用官方app-server读取额度，不发模型请求。OpenUsage 0.8需自行安装CLI（设置 → Advanced → Command Line）；只读其上次抓取的`openusage.limits.v2`缓存，不刷新、不登录、不读凭证、不启动App。本机未安装OpenUsage，实际缺失提示已验收；不宣称已连接真实账号。CodexBar需在其Settings → Advanced → Install CLI安装CLI并自行配置提供方；官方CLI可能刷新数据并复用其配置/凭证/缓存，Studio不启动其App或直接读取这些文件。Claude等可通过OpenUsage或CodexBar展示，Kimi/Claude原生额度未实现。

默认绑定`usage.providers`数组。账号ID、邮箱及OpenUsage/CodexBar账号键与显示标签在解析边界丢弃，不进入页面/项目/日志；属性不接收命令、路径、URL或凭证。稳定字段、限额、子进程生命周期、跨平台边界与验收命令见[数据合同](docs/subscription-usage-v1.md)。

CodexBar另支持已核实的`kimi`、`opencodego`、`deepseek`（共16项）；OpenUsage保持原13项。DeepSeek显示严格提取的人民币余额，不显示虚构的“剩余100%”；明细与账号标签丢弃，多账号仅匿名编号，失败保留金额并标STALE。已有项目复制的自定义Lua保持原样。

## v0.9–v0.10 新功能

- 天气支持图标、3–5 日预报与日出日落，新增独立月历和表盘时钟，均支持四档尺寸。
- 新项目默认逻辑格网（48×12 / 24×6 / 12×3），位置和跨度以格输入。预设默认组件间隔 8px，屏幕四周也留 8px；跨多格的同一组件内部连续，信息档位按逻辑占格保持。逻辑模式的 gap 同时控制间隔与四周边距；“进阶 / 自定义像素网格”保留原吸附行为。旧项目按原像素模式打开；切换先预览换算，确认后备份至数据目录 backups/pre-logical-*.zip，点击保存才保存项目。备份可作为项目 ZIP 导入恢复。
- 未选中组件时，属性栏可设置四向渲染方向；90/270 度使用竖向逻辑画布。布局/设置需要应用后才用于屏幕播放。
- 顶部“LCD 组件主题”控制屏幕画面：选择原始配色／亮色／暗色，再选择对应配色及 macOS 圆角／简约磁贴风格；预览后点击“应用到屏幕”发送到 LCD。切换保持布局和绑定；选择原始配色恢复项目原颜色。Zen 搭配位于未选中组件时的属性栏。
- 组件内部也随主题变化：CPU 核条和频谱使用主副色，内存参数、天气温度/今天预报、音乐状态和 Agent 任务区使用轻染色底面；圆环及进度轨道采用主题色。自定义 Lua 可读取 `ctx.theme.roles.secondary/surface/border/radius`，原始配色模式没有 roles。
- Agent 状态紧贴标题下方，任务区与底部辅助信息分区；右上角显示 Codex、Kimi、Claude Code 或 Cursor 的离线 Logo，随亮暗主题选用对应资源；其他来源使用终端标记。资源及来源见 studio-assets/agents/README.md。
- 歌词组件跟随系统正在播放，当前句高亮、前后句淡化，支持长句滚动、暂停/跳播、同时间译文及提前/延后调整；后台按歌曲获取和缓存，适配组件主题。
- “Studio 外观”独立控制编辑器的跟随系统／明亮／暗黑，保存到 ui.json；LCD 组件主题随项目保存，两者互不切换。

## 使用

当前定版版本为0.18.4。默认用户数据位置见下文。macOS已构建验证，Windows/Linux的新传感器目前仅保留接口。日常界面开发可使用下文Vite热更新。


macOS App：打开 `Trofeo Studio.app`。窗口与浏览器访问同一服务，关闭窗口会切至 Web Server 模式并保持静默，菜单栏和屏幕播放继续运行；从菜单栏选择“退出 Trofeo Studio”结束运行。首次 Studio/Web Server 只预览，依次点击“应用到屏幕”和“开始输出”后才占用 LCD。需要先退出正在使用设备的旧 `zen` / MacTR 程序。

### 放弃现在草稿，恢复成已应用

顶部点击“放弃现在草稿，恢复成已应用”，核对确认框后继续。此操作会丢弃所有场景、脚本、资源、绑定及编辑器内尚未验证的改动，用当前已应用的**整个项目**替换草稿，同时覆盖已保存项目。恢复后显示“与屏幕版本一致”；页面原地更新，撤销历史及待确认的网格/规则编辑一并清空，不能通过撤销取回被放弃的草稿。尚无已应用版本时按钮禁用。

恢复保留已应用项目原有的预览/默认场景，LCD 仍按当前播放场景、手动保持或自动规则继续。操作不执行 apply，不重建播放 Lua VM，不改写 `applied.zip`，不改变 USB、音频、显示、黑屏或运行模式。需要保留草稿时，请先导出项目 ZIP；编辑器内未验证的源码需先验证才会进入导出内容。

管理 API：`POST /api/v1/discard-draft`，JSON 请求为 `{"revision":当前草稿版本号}`，沿用 Studio 管理会话或管理 Bearer、Host/Origin 检查，第三方数据凭证无权调用。revision 必须为非负整数，缺失/类型错误/未知字段返回 422；并发修改返回 409（`REVISION_CONFLICT`）；无已应用版本或已应用项目任一场景校验失败返回 422。这些拒绝路径均不修改内存草稿、工作区或三个项目快照。失败信息由响应 `error` 提供，磁盘写入错误沿用既有保存错误处理。

成功返回与 `GET /api/v1/project` 相同的完整视图，revision 增加 1，`saved_revision`、`valid_revision`、`applied_revision` 均指向该 revision。此处 applied_revision 表示内容与已应用项目相同；持续播放的 Frame 保留原生成版本。`project.zip`、`draft.zip` 和工作区写入恢复后的完整 Bundle，移除资源沿用 `.studio/removed/` 规则。自动草稿恢复、保存、应用和恢复操作共用项目 I/O 锁。校验只使用临时 VM，播放 VM 不受影响。

隔离验收：`cargo test --offline --features studio --test studio_discard_draft -- --test-threads=1` 与 `node scripts/test_studio_discard.mjs [隔离CLI路径]`。后者创建临时数据/空 Agent home/全新 Chrome profile，并强制 `--demo --no-usb`；只操作自行启动的实例。

### 三种运行模式

在页面右上角或菜单栏“运行模式”选择：

| 模式 | USB/数据采集 | HTTP 服务 | Studio 独立窗口 |
|---|---|---|---|
| 简洁 | 按原开关继续 | 关闭，断开已有预览连接 | 销毁，释放 WebContent 前端 |
| Web Server | 按原开关继续 | 开启，只用浏览器编辑 | 销毁 |
| Studio | 按原开关继续 | 开启，也能用浏览器 | 开启 |

模式切换保留同一个引擎和正在播放的版本，不自动保存或应用项目。页面/菜单切换时先将编辑器源码提交到恢复草稿；模式、当时音频和输出开关单独写入 runtime.json，下次启动恢复。简洁模式释放草稿 Lua VM、预览 JPEG 和像素缓存，保留播放、黑屏保活、定时、实时数据及音频采集。App 只保留轻量菜单栏入口；从菜单栏选择 Studio/Web Server，或重新打开同一个 App，即可回来。浏览器切入简洁后会停止轮询/预览，可以关闭该标签页。

macOS 在销毁窗口后可能缓存 WebKit GPU/Networking 辅助进程；实机已验证 WebContent 页面进程退出。需要从启动开始就没有 WebKit 进程，可直接用 CLI 纯后端模式：

```sh
# 不启动 HTTP 或独立窗口，播放上次已应用画面；按需启用音频
./target/release/trofeo-studio serve --mode simple --audio

# 仅浏览器服务，可按需恢复 USB 输出与音频
./target/release/trofeo-studio serve --mode webserver --start-output --audio
```

CLI 简洁启动会请求 USB；已有 applied.zip 时始终播放该快照，保留尚未应用的草稿；首次没有播放快照时自动验证/应用指定项目或 Zen。CLI 没有 Studio 窗口宿主，页面会禁用 Studio 选项；要返回 Web Server，Ctrl+C 退出后以 --mode webserver 重启。原生 App 支持 --mode simple/webserver/studio 启动覆盖；不指定时恢复已选择模式。CLI 的 --no-usb 用于隔离测试，所有模式均不能请求设备。

系统音频默认关闭。“启用采集”开启 Core Audio tap；系统可能要求音频采集授权。切到“实时数据”查看实际频谱。应用不保存或上传音频。

### 编辑流程

1. 打开 Zen 模板或空白项目，在左侧添加组件。
2. 点击画布组件，在右侧调整位置、尺寸、颜色和文字；数据绑定页选择输入。
3. 拖动和缩放操作作用于组件外框。Shift 可多选，支持多选移动、缩放、对齐和水平分布。
4. 在开发面板修改 TOML 或 Lua，点击“验证草稿”。新建 Lua 组件验证通过后出现在组件库。
5. “保存”写入本机项目；“应用”切换播放版本。草稿编辑和模拟数据不会替换正在播放的版本。
6. 导出 ZIP 可以迁移整个项目；图片通过资源页导入。导出 PNG 用于检查渲染效果。

键盘：Cmd/Ctrl+S 保存，Cmd/Ctrl+Z 撤销布局，Shift+Cmd/Ctrl+Z 重做，方向键移动选中的未锁定组件一个网格，Shift+方向键移动五个网格。

## 网格、尺寸与图层（v0.18.6）

逻辑网格提供小格 48×12、中格 40×10、大格 32×8 三档。工具栏可直接切换密度；“网格设置”中先选择密度预览，再应用到草稿。列数和行数只读，格间距可设 0–64px，默认 8px，四周留白与组件间距一致。网格显示可单独隐藏，布局操作可撤销。

17 个设计型内置组件按内容提供 nano、mini、normal、large 中的适用档位，每档固定一个格足迹。例如天气 mini 为 5×8，月历 mini 为 5×5，宠物从 mini 的 5×5 起步。组件库与右侧档位按钮显示实际格数；新建、切档和主动换密度时使用足迹。固定足迹组件保留拖动、X/Y 输入和方向键移动，隐藏缩放锚点与 W/H 输入；多选可一起移动，只有全部为自由组件时才可整体缩放。

足迹表由 Rust 按组件 id 注入，锚定小格 48×12。先按画布和 gap 换算小格的整数像素边界，再按当前密度的 pitch 向上取整到整格，物理尺寸只增不减；满高 12 行在中格/大格分别为 10/8 行。1920×462、gap 8 时三档满高均为 446px。调整 gap 后重新按相同规则换算。像素模式的选择入口和创建代码已注释退役，Rust 仍可读取并渲染旧 `mode="pixel"` 项目。

`basic.image` 和未声明 `footprints` 的自定义 Lua 保持自由缩放，档位为快捷尺寸（默认 80×40、160×80、320×160、480×320px，随后可拖角调整）。自定义 Lua 可在模块 return 表中声明足迹，只有列出的档位可选，例如：

```lua
return {
 api_version=1, id="custom.card", name="自定义卡片",
 footprints={mini={columns=4,rows=3},normal={columns=8,rows=6}},
 render=function(c) return {{type="text",x=0,y=0,width=c.size.width,text="你好",font_size=24}} end
}
```

已有实例打开、渲染和保存均保持原尺寸，不迁移数据、不增加保存校验；Lua 的自适应布局仍用于旧尺寸。切档、新建或主动换密度才落固定足迹。宠物旧 nano 保留渲染，编辑仍需选择 mini 或更大档位。

新组件优先寻找满足间距的空位，画布已满时允许重叠。跨格组件覆盖内部间距。图层列表越靠上显示越靠前，支持置顶、置底、逐层移动、隐藏与锁定。

公共背景接受 `#RRGGBB` / `#RRGGBBAA`，透明背景为 `#00000000`。整体透明度控制整个组件。Lua 自己绘制的实色节点仍保留其颜色，需要透明内容时应在脚本中省略该节点或设置节点 alpha。

旧版项目第一次打开会先备份到 `backups/pre-upgrade-*.zip`，再转换编辑草稿的网格；仅未改动的默认 Lua 会升级到新组件。自定义脚本、已应用快照保持原样，转换后需要保存并应用才能切换屏幕画面。未改动的 v0.5 正在播放脚本会升级为带滚动和双列信息的版本。

## 开发与构建

需要 Rust、Node.js 与对应平台的本地构建工具。Lua 解释器和默认中文字体随二进制打包，最终用户无需安装开发工具。

日常 Vue/CSS 开发：先打开 App 或启动 CLI 引擎，再在仓库根目录运行：

```sh
npm --prefix studio-web run dev
# 等价入口：npm --prefix studio-app run dev:web
```

开发页位于 http://127.0.0.1:5173/，会自动读取当前数据目录的 instance.json、打开认证页面并连接 API/实时预览；不输出启动凭据。它与 App 共用当前项目和 USB 引擎，保存/应用作用于同一画面。Vue/CSS 保存后通过 Vite 热更新，页面底部标明“开发模式 · 热更新”；网格仅显示淡细线，不再用色带覆盖组件。界面开发无需重新编译 Rust 或打包 App。运行终端按 Ctrl+C 结束前端服务，App/USB 引擎继续运行；已有开发服务时直接使用该页面。

Lua/TOML 可在 Studio 源码面板验证并应用。也可用 CLI 的 --project 指定开发项目目录：引擎每秒检测文件变化；没有未保存草稿时加载为草稿，有未保存草稿则显示磁盘冲突供用户选择，播放版本仍由“应用”切换。

Rust 引擎开发使用 cargo run 增量编译，无需生成 App 包。需要独立项目时，在一个终端运行：

```sh
TROFEO_STUDIO_DATA="$PWD/.studio-dev" cargo run --features studio --bin trofeo-studio -- serve --project studio-templates/zen --demo --no-usb
```

另一个终端连接这个独立引擎（先结束已有的 5173 前端服务）：

```sh
TROFEO_STUDIO_DATA="$PWD/.studio-dev" npm --prefix studio-web run dev
```

Rust 改动后重新运行 cargo run，再重启前端命令以读取引擎新端口/会话。BROWSER=none 可只启动开发服务而不自动打开浏览器。修改原生窗口/菜单可用 npm --prefix studio-app run dev 运行 Tauri 调试程序；界面热更新仍使用上述浏览器入口。以下为发行构建命令：

```sh
npm --prefix studio-web ci
npm --prefix studio-web run build
cargo build --release --features studio --bin trofeo-studio

./target/release/trofeo-studio serve
./target/release/trofeo-studio serve --demo --no-usb --data-dir /tmp/trofeo-studio-dev
./target/release/trofeo-studio serve --project /path/to/project
./target/release/trofeo-studio render --demo --output preview.png
```

打开终端打印的完整链接，其中启动凭据会在进入页面后移除。服务仅监听 `127.0.0.1`，支持 `--port PORT`；默认自动选择端口。

Tauri App：

```sh
npm --prefix studio-app ci
cd studio-app
npm run build
```

生成目录为 `studio-app/src-tauri/target/release/bundle/macos/`，设置 `CARGO_TARGET_DIR` 时位于该目标目录的 `release/bundle/macos/`。本版本使用 ad-hoc 本地签名，未做对外发布的 notarization。App 最低 macOS 14.2，当前验收目标为 Apple Silicon。

旧程序构建不需要 Studio feature、前端或 Tauri：

```sh
cargo build --release --bin zen
```

## 本机数据

默认路径：macOS `~/Library/Application Support/Trofeo Studio/`；Windows `%LOCALAPPDATA%/Trofeo Studio/`；Linux `$XDG_DATA_HOME/trofeo-studio/` 或 `~/.local/share/trofeo-studio/`。

- `project.zip`：用户保存的项目。
- `draft.zip`：自动恢复草稿，约每两秒写入变化后的草稿。
- `applied.zip`：独立的已应用快照，包含脚本与资源。
- `workspace/`：可用外部编辑器修改的 TOML、Lua 和图片资源。显式 `--project` 时使用给定目录。
- `instance.json`：当前服务地址，权限限制为本机用户。

服务检测工作目录文件变化；没有未保存修改时重载，有冲突时要求选择保存草稿或从磁盘重载。重新启动恢复草稿和已应用快照，物理输出仍需手动启用。

保存时已不再使用的托管资源移入项目 `.studio/removed/`，可从该目录取回；不会直接永久删除。

可以通过 `--data-dir DIR` 或环境变量 `TROFEO_STUDIO_DATA` 为开发、测试与 App 指定独立目录。不要让两个进程同时写同一数据目录。

## 默认数据绑定

新添加的 CPU、内存、时钟、频谱、Agent 组件自动使用默认数据源。数据绑定页提供“默认 · 数据源”选项和“使用默认绑定”按钮，可随时切换为手动数据源或“未绑定”。Agent 默认自动选择需要处理的会话，也可在“监控 Agent”中指定 Kimi、Codex、Claude Code、Cursor、DSH；“按数据绑定”保留手动字符串绑定方式。

TOML 的绑定值 `"@default"` 表示使用组件输入声明的默认源；缺省或空值仍表示未绑定，旧项目的手动选择和已应用版本保持原有含义。旧内置脚本也会获得推荐默认选项；已有组件需要主动选择默认或点击“使用默认绑定”。

## Lua API v1

组件样例在 `studio-templates/zen/components/`。脚本返回 `api_version=1`、唯一 `id`、`name`、`properties`、可选 `inputs` 及 `render(ctx)`。输入可声明 `default_binding="system.cpu.usage_percent"`，供编辑器的默认选项和 `@default` 使用；实例的手动选择优先。参数类型支持 string、number、boolean、color、enum、asset、pet。

- `ctx.props`：含默认值的组件参数。
- `ctx.data`：按实例 bindings 注入的数据，不可用值为 nil。
- `ctx.status`：输入的 ok/unavailable 状态。
- `ctx.size.width/height`：实例尺寸。
- `ctx.variant`：nano / mini / normal / large；未指定时按矩形短边和宽度推断。
- `ctx.style.background/opacity`：已解析的公共背景与整体透明度。
- `ctx.time.elapsed/dt`：单调时间与帧间隔。
- `ctx.state`：独立实例状态，可选 `init(state, props)` 初始化，`update(ctx)` 更新。

描述符可提供 `default_background="#121217"`；Rust 在节点之前绘制背景，因此切换透明背景无需修改 Lua。可选 `sizes={nano={width=80,height=40},mini={width=160,height=80},normal={width=320,height=160},large={width=480,height=320}}` 定制四档尺寸，省略时采用默认值。

TOML 使用 `[canvas.grid] enabled=true, size=40, gap=8, fit=true`，每个 `[[components]]` 可配置 `variant="normal"`、`background="#00000000"`、`opacity=0.8`；组件数组顺序从底到顶。源码中的离网格坐标会提示诊断，可视化接口则会自动吸附。

组件属性“背景与叠加”提供独立背景透明度百分比：滑块或直接输入 0–100，0% 不透明、100% 完全透明，只修改背景 RGBA 的 alpha；原文、图标和组件内部绘制保持。更换颜色保留透明度，RGBA 文本与百分比同步；0.10.3 已移除冗余“透明背景”复选框，直接设置 100% 即全透明。“整体不透明度”仍控制整个组件，数值 100% 为完全不透明。已有项目沿用原 alpha，升级不会改变画面。 “显示边框”开关控制主题绘制的组件外轮廓，取消后隐藏边线，圆角和背景仍保留；Lua 自绘内部线条按脚本显示。开关随保存/应用持久化，旧项目默认开启。TOML 可设置 `show_border=false`，省略时为true。

同一区域提供“统一圆角”和左上、右上、左下、右下四个输入，单位px，支持0–4096；0为直角。数字输入在编辑期间保留，界面刷新不会覆盖正在输入的内容，可先清空再重输；完成后点击其他位置或按Tab失去焦点即提交。未修改时跟随主题，点击“恢复主题默认圆角”可恢复；也可给简约磁贴或没有主题的组件设置圆角。半径超过可用尺寸时，所有角按比例缩小，避免相邻圆角重叠。圆角裁切背景及内容，主题外边框沿同一轮廓绘制，设置随保存/应用和复制保留。TOML可设置 `corner_radii=[左上, 右上, 右下, 左下]`，省略时继承主题；不会修改Lua节点自身的圆角属性。

`render` 返回节点数组。支持 rect、circle、ring、text、image、line/path（折线点数组）、group（children 与局部偏移）。坐标以组件左上角为原点，组件边界自动裁剪。

text 支持 font_size、color、width、align、wrap；单行可设置 `overflow="marquee"`、`scroll_elapsed`（秒）、`scroll_speed`（8–120px/s，默认 32）和 `scroll_pause`（0–10s，默认 2），超宽内容会在节点宽度内裁切并往返滚动。滚动组件应声明 `animated=true`，并由 Lua state 在内容改变时重置计时；wrap=true 时优先换行。ring 支持 fraction、thickness、track_color；image 支持 asset、contain/cover。颜色为 `#RRGGBB` / `#RRGGBBAA`。当前使用内置 MiSans Regular；缺字时自动回退到内置 Noto Sans SC，测宽、换行、省略号、居中和滚动绘制使用相同字形。补充字体按需加载，同一进程的多个渲染器共享；无需安装系统字体。导入自定义字体和复杂变换留待后续。

text 节点设置 `height` 与 `valign="middle"` 可按实际字形边界垂直居中；同时 `align="center"` 可用于环形图中央数值。image 支持内嵌 `data_uri` PNG/JPEG（最多 256KiB），只解码图片，不请求网络地址。

Lua 禁用文件、系统命令和动态模块入口，设置内存、指令及节点预算。用于运行自己开发的主题；不是不可信第三方代码的强隔离容器。

版本约定：每次小修复发布将第三位 +1（例如0.12.0 → 0.12.1）。Studio 界面从包版本读取完整版本号；前端/原生包及相应锁文件同步，更新记录见 `CHANGELOG.md`。

## 仪表字体与占用率颜色

默认字体为 MiSans Regular，缺字回退到 Noto Sans SC，已验证日文间隔点 `・`（U+30FB）和音乐符号 `♪`。CPU / 内存环形图中央百分比按实际字形边界水平、垂直居中，包含个位数、三位数以及不可用的 `--`。

“按占用率变色”（`auto_color`）默认开启：低于 70% 使用“默认颜色”（accent），70%–89.9% 为黄色，90% 及以上为红色；关闭后全部使用所选默认颜色。CPU 总环按总负载、每核条按该核心负载；内存按已用比例判断，未接入 macOS 的 memory pressure 指标。四档尺寸均支持颜色开关。

## 面板控制、定时亮度与定时黑屏

编辑器底部“面板控制”及 macOS 菜单栏的“面板控制…”打开同一个设置面板，包含黑屏、常规亮度、定时亮度、定时关闭屏幕、目标刷新频率和空闲降帧。设置“保存并生效”后写入本机 `display.json`，独立于项目草稿/播放快照，不改变布局或要求重新应用场景。

默认启用每天 **23:00 至次日 08:00、25% 亮度**，按电脑本地时间判断。开始时刻包含、结束时刻不包含，支持跨午夜，也支持白天时段。时段结束恢复记录的常规亮度；在定时时段修改常规亮度会用于其他时段，关闭定时可立即使用常规亮度。开始、结束时间与定时亮度均可修改，开始和结束不能相同。睡眠唤醒、App 重启和电脑时区改变后按当前时间重新判断；不会自动取消黑屏或启动已停止的输出。菜单栏可直接勾选开关定时，并显示当前配置时段。

“启用定时关闭屏幕”默认关闭，初始时段同为 23:00–08:00，可独立修改。两项定时可同时开启、时段可重叠，**重叠期间黑屏优先**；黑屏结束后，仍在亮度时段则恢复定时亮度，否则恢复常规亮度。例如定时亮度 23:00–08:00、定时黑屏 00:00–07:00：23:00 降至 25%，00:00 黑屏，07:00 恢复 25%，08:00 恢复常规亮度。手动黑屏保持不变；停止输出后定时不会自行启动 USB。菜单栏有独立的定时黑屏开关。`display.json` 中 `off_schedule` 保存 enabled/start_minute/end_minute，旧版本配置自动补齐默认关闭。

刷新频率默认跟随项目，活动/空闲沿用项目设置。可指定 1–30 FPS 的预览和上屏活动目标，默认勾选“空闲时自动降低刷新率”；取消该选项后持续使用目标帧率。实际速度受渲染耗时和 USB 性能影响。精确补足每帧等待时间，设置改变会立即打断旧的帧率等待。

黑屏每 500ms 重发缓存纯黑帧保活，避免 LY 固件停帧后回到 Logo；取消手动黑屏后按当前定时规则恢复已应用画面；原来的“停止屏幕输出”释放 USB 并保留最后一帧。常规亮度范围为 1–100%，菜单栏仍可选 25% / 50% / 75% / 100%。当前实际亮度与定时是否生效显示在编辑器底部和控制面板中；黑屏时显示 0% 和对应的手动/定时状态。

这些功能调整上屏像素，不改变编辑草稿预览。本 LY 协议实现未发现确认可用的背光或断电命令；黑屏仍有背光，软件亮度不等于硬件背光调节。App 运行时执行定时，关闭编辑窗口后后台继续运行。

## 天气与时钟

新增“天气”（`weather.current`），四档尺寸均可用。辅助文字最小 14px，normal 的湿度/风速通常 16px、来源 14px，large 分别为 18px/16px；紧凑高度会重新排布底部信息行。属性“城市”默认上海，可填写中英文城市名，如“太原”“Tokyo”“Paris, France”；每个组件可设置不同城市，按城市名去重，最多同时采集 8 组城市/来源/定位模式。默认绑定 `weather.locations`（array），组件从中匹配自己的城市。实时显示气温（°C）、体感、天气、湿度和风速（m/s），normal / large 显示城市当地的更新时间及 Open-Meteo 来源。高窄卡按剩余高度自上而下补齐体感→湿度→风→逐日预报→日出日落，塞不下的行整行省略，底部保留来源行；数据未就绪时不显示占位行。

城市检索由 [Open-Meteo Geocoding](https://open-meteo.com/en/docs/geocoding-api) 提供；天气可手动选 [中国 CMA](https://open-meteo.com/en/docs/cma-api)、[日本 JMA](https://open-meteo.com/en/docs/jma-api)、[德国 DWD](https://open-meteo.com/en/docs/dwd-api)、[美国 NOAA](https://open-meteo.com/en/docs/gfs-api)、[英国 UKMO](https://open-meteo.com/en/docs/ukmo-api)，或原 Open-Meteo 自动源。它们是不同气象机构/模型的数据，统一通过 Open-Meteo 接入，并非互相独立的天气服务平台。无需密钥，使用公共非商业接口，底部保留机构与平台来源。UKMO数据许可为CC BY-SA 4.0，其余以提供方页面为准。

默认“自动（按位置/时区）”：手动城市以城市IANA时区、设备定位以附近坐标解析出的时区做匹配；比较机构所在时区的当前UTC偏移，支持夏令时、半小时时区和日期线，选择24小时环形距离最近者。并列时按固定顺序选择，这是一项就近偏好。手动选择优先于自动；模型不可用时回退Open-Meteo自动源并标记“备用”，不把旧来源伪装成所选来源。同城不同源/定位模式独立缓存。请求在后台进行，正常约10分钟刷新，失败约1分钟重试并保留有效旧数据、标记更新延迟；单次最多15秒。模拟预览不为草稿请求真实天气，已应用画面按自身配置使用实时数据。

在天气组件“设计 → 天气地点”开启“使用设备位置”，或点击“获取 / 更新设备位置”后，当前浏览器/系统才会请求定位。原生App首次授权后按需每小时单次更新，CLI浏览器只获取一次附近位置；纬经度以0.001°保存（有效精度至少150米），位于本机数据目录 `location.json`，Unix权限0600；坐标会用于所选天气接口的请求。移动后可手动更新；清除本机定位会停止原生后台更新，也不随项目ZIP导出。拒绝、超时或平台不支持时清除已有坐标，自动天气源按系统时区选择，天气地点仍使用可编辑的手动城市，界面明确显示该依据，不从时区猜测精确城市。关闭组件的定位选项恢复手动城市模式。

原生macOS定位由后台进程持有，不依赖窗口或Web Server；CLI定位依赖打开页面的浏览器。系统/浏览器拒绝或不支持定位时使用上述回退。

“时钟与日期”新增“时间与日期同行”（`inline`）开关，默认关闭以保留上下布局；开启后同一行左侧时间、右侧日期，nano 使用紧凑月/日。新组件升级保留已有的位置、尺寸、颜色和绑定。

## 正在播放组件

normal / large 右上角显示28 / 36px状态徽标，内部矢量图标18 / 24px并居中；播放、暂停、停止、读取和不可用均用图标，不再显示状态文字。mini / nano使用紧凑图标。

选中“正在播放”组件，在右侧“设计 → 允许的播放器”管理名单。默认允许 Apple Music、网易云音乐、QQ 音乐、Spotify、VLC、IINA 等常见影音播放器；展开“常见影音播放器”可取消或重新勾选。从“添加其他播放来源”选择浏览器或其他 App 后点击“添加到允许名单”，已添加的来源可移除。其他 App 向系统提供过播放信息、被 Studio 读取后才会进入历史候选；旧版和 Studio 未读取期间的播放记录不会补录。

名单是本机设置，保存在数据目录 `media-players.json`，修改后立即影响正在播放数据和歌词，不修改项目草稿或绑定。未允许的当前来源显示“来源未允许”，不保留其曲目信息；历史只保存 App 名称与标识。系统仅提供当前会话时，排除当前来源会清空显示。模拟数据不受此名单影响。

组件库新增“正在播放”（`media.now_playing`），支持 nano / mini / normal / large、透明背景、图层叠加与默认绑定。小尺寸显示曲名和状态；mini 及更大尺寸将歌手和专辑放在同一行的左右两列，隐藏专辑时歌手占满该行。normal / large 显示进度条及放大的已播时间、总时长（默认 18px / 28px）。强调色、进度和专辑显示可在属性页调整。

歌名、歌手、专辑及播放器名称超过各自列宽时，按字体实际像素宽度往返滚动，在两端各停留 2 秒，默认速度 32px/s；短文本保持静止。换歌或元数据改变后从头开始。`scroll_text` 可关闭滚动、恢复省略号；`scroll_speed` 和 `scroll_pause` 可调整速度和停留时间。文本始终裁切在各自列内，支持透明背景。

normal / large 默认显示封面，`show_cover` 可关闭；nano / mini 优先保留文字。macOS 接收系统封面，Windows 读取系统缩略图，Linux 读取 MPRIS 的本地 file:// 封面（暂不下载 HTTP 封面）。图片在后台限制源大小 4MiB、尺寸 4096×4096，归一到最多 256px；损坏或缺失时显示占位图，空会话清空封面。模拟数据包含示例封面。

新增组件后，切换“实时数据”读取系统当前媒体会话。模拟模式显示带“模拟”标记的示例歌曲；“应用”后的屏幕始终使用实时数据。当前版本只读取信息，不发送播放、暂停或切歌命令，也不需要网易云账号或 API 服务。

| 平台 | 读取方式 | 运行条件 |
|---|---|---|
| macOS | 内置 MediaRemote 事件桥，单独后台进程 | 播放器需发布系统 Now Playing；使用私有 API，系统更新后可能需要更新适配 |
| Windows | 系统 SMTC 会话 | 播放器启用系统媒体集成；尚未在 Windows 实机验证 |
| Linux | MPRIS / `playerctl` | 安装 playerctl，播放器提供 MPRIS；尚未在 Linux 实机验证 |

网易云音乐通过同一系统来源读取；能否显示取决于该客户端是否发布媒体信息，未发布的字段显示为空。当前 macOS 验证了桥接进程的启动、空会话和退出；上游端到端自检返回 4（没有读到临时测试曲目），尚未确认本机网易云真实曲目读取可用。组件不会把旧曲目信息保留为当前播放。

Lua 输入的默认来源：`media.title`、`media.artist`、`media.album`、`media.player`、`media.state`、`media.status`、`media.message`、`media.cover`（image）、`media.position`、`media.duration`；另有 `media.progress`（0–100）。时间单位为秒；未知时间为 null。`state` 为 playing / paused / stopped / loading / unavailable，`status` 为中文展示文本。暂停时进度保持不动，无会话时清空元数据。只有预览或屏幕实际用到媒体绑定时才启动读取。

已有项目重启或导入时自动补充组件脚本，保留布局和自定义 Lua，启动前备份为 `backups/pre-upgrade-*.zip`；保存版本和已应用播放快照不参与迁移。

## 歌词组件

在组件库点击“歌词”（`media.lyrics`）添加到画布，调整大小/位置后点击“应用到屏幕”。已有项目只补充组件脚本，不自动插入组件、改布局或应用其他草稿。建议宽度至少 320px；长句较多时可拉宽到 480–640px。四档尺寸均可用，歌词原文下限 14px、译文下限 12px；建议高度至少 120px 以显示三组原文与译文。

当前显示上一句、当前句、下一句三组歌词；有译文时放在对应原文下方第二行，字号更小。切句用 0.5 秒动画由下向上移动，边缘淡出，当前句使用主题强调色。背景默认约 53% 不透明（alpha 0x88），文字保持独立透明度，不显示歌曲名、歌手或来源；公共背景属性仍可调整颜色/透明度。小尺寸放不下三组时优先当前一组。属性可调原文字号、译文字号（默认 16px，自动小于原文）、译文开关、长句横向往返和时间偏移。歌词提前正值提前、负值延后；暂停冻结纵向和横向动画，跳播直接定位。旧内置脚本升级时只更新歌词样式及对应旧属性，保留布局和其他组件；自定义脚本保留。

后台按以下顺序获取歌词，来源仍在数据绑定中保留，组件不显示：

1. **Apple Music 本地**：macOS 只读 Music 已下载的 `Cache.db` / `fsCachedData`，匹配曲目后解析 TTML；不打开播放器、不读取账户凭据，也不写播放器缓存。只查最近 160 个索引候选及最多 160 个最近缓存文件。其他系统直接使用后续来源。
2. **QQ 音乐 → 酷狗音乐 → LRCLIB**：本地与本项目缓存没有命中时按顺序查询；已知曲长时核对 ±2 秒，曲名与歌手也须匹配，避免翻唱、Live 和短剪辑。QQ 优先同专辑候选，提供时合并译文。服务异常继续回退，纯文本结果仍会继续寻找同步版本。
3. **AMLL TTML DB**：QQ 搜索确定准确 Songmid 后先用该 ID 查社区 TTML，命中则优先于 QQ LRC；不按模糊歌名或歌词末时间猜版本。

只有可见歌词组件被预览或屏幕播放消费时才启动后台读取。网络源按需发送当前曲目的歌名、歌手、专辑、时长或已匹配的平台 ID，不发送音频或整个音乐库。接口与缓存均在后台线程处理，不在 USB 渲染线程等待网络。QQ/酷狗使用公开匿名接口，可用性变化时自动回退。[LRCLIB 文档](https://lrclib.net/docs)、[AMLL 歌词库](https://github.com/amll-dev/amll-ttml-db)；本地格式依据 [apple-music-lyrics](https://github.com/Takpap/apple-music-lyrics)，平台接口参考 [LyricsKit](https://github.com/ddddxxx/LyricsKit)。

支持行级 LRC 多时间戳、毫秒偏移、空白间奏和同时间副行，以及 TTML 嵌套词片段、Apple 头部译文、AMLL 行内译文和独立中文本地化；TTML 当前转换为组件原有的行级时间轴，不新增逐字动画。只有来源含译文时才显示译文，不自动翻译。前奏/间奏、纯音乐、查找中、未匹配和服务不可用各有状态。仅有纯文本或播放器没有进度时显示文本，不生成虚假的同步/逐字时间轴。歌词库未覆盖的曲目显示“暂无匹配歌词”。

磁盘缓存位于数据目录 `lyrics-cache/`，最多 64 首，成功缓存 30 天，所有来源均明确无匹配时缓存 6 小时；暂时失败不写负缓存，约 5 分钟重试。缓存 schema 已升为 v2，旧 LRCLIB 缓存会重新匹配一次；新缓存保留实际来源。每次匹配先查 Music 本地缓存，在线结果展示期间每 30 秒复查，以接住播放器稍后下载的歌词。每个来源顺序请求且间隔至少 350ms，各自遵守 Retry-After，不拖延其他来源的回退。删除组件或不再消费时关闭对应后台读取；简洁模式已应用的歌词仍能跟随 USB 播放。

数据绑定：`media.lyrics` 是 `{time: 秒或 null, text: 文本}` 数组；`media.lyrics_status` 为 synced / plain / instrumental / loading / not_found / unavailable / stopped；另有 `media.lyrics_message`、`media.lyrics_source`，播放位置仍用 `media.position`。模拟歌词为原创示例，不发起网络查询；已应用版本始终使用实时数据，因此播放版若有歌词组件仍按需查询。


## 数据与限制

支持 CPU、动态每核负载、内存、时钟、天气、音频频谱、Agent 会话状态、兼容的进程存活状态及系统正在播放/歌词信息。CPU 温度仍不可用。Agent 采用 Hook 优先、会话日志回退，后台读取 Kimi / Codex / Claude Code / Cursor / DSH 的项目、工具、简短可见摘要和执行/授权/问答状态；无明确授权事件时不根据文字或未返回工具调用猜测授权等待。

选中 Agent 组件后，在属性顶部直接选择要监控的 Agent，所需绑定自动设置；原始绑定收在默认折叠的“高级绑定”。未接入 Hook 时，面板提供“安装 Hook”入口并自动选对 Codex/Claude Code，也可从左侧组件库打开“Agent 接入”。在引导界面点击“自动安装”会备份并合并所选客户端配置，保留其他设置和 Hook；重复安装不会重复添加，配置无效时停止。结果中显示目标和备份路径，仍可复制或下载当前 App 对应配置。只读检查会区分未接入、已配置待事件、已收到事件和配置不可读取，内置 LCD Agent 卡片也显示缺 Hook 提示。Kimi/Cursor/DSH 使用本地会话适配，无需安装 Hook。安装后需在相应客户端审核、信任并启用，开始新会话。Studio 只在点击“自动安装”时写入所选客户端配置，不更改权限或信任设置。Kimi 和 DSH 的授权请求/结果可直接读取本地事件。详细流程、事件协议和路径见 [AGENT_HOOKS.md](AGENT_HOOKS.md)。只匹配原样内置 Agent 脚本进行升级，保留已有位置和自定义 Lua；已应用快照保持原样，升级草稿需点击“应用到屏幕”后显示新组件样式。

物理输出针对 1920×462 的 Trofeo Vision。其他画布尺寸可离线编辑，开始输出时会检查尺寸。图片限 PNG/JPEG、最大 4096×4096；项目解压后上限 40 MiB。JPEG 自动降低质量以满足每帧 450,000 字节的设备限制。

当前实现一个活动项目，通过保存、导出和导入切换；批量项目管理、组件内部节点双向编辑、竖屏、多屏、视频、登录启动 UI 及自动更新尚未加入。Windows/Linux 的基础实现可构建，硬件与安装包需要各平台实测。

## 验证

```sh
npm --prefix studio-web test
# 先按上文构建最新前端及CLI；圆角真实键盘回归需Node.js 22+、Chrome（CHROME_BIN可覆盖路径）
node scripts/test_corner_input.mjs
# 天气源与定位回归，仅使用模拟坐标/站点权限，不获取真实位置
node scripts/test_weather_location.mjs
cargo test --features studio --lib
python3 scripts/test_studio_api.py
```

API 集成测试会创建隔离目录与 USB-disabled 服务，验证会话、来源检查、版本冲突、Lua 超预算、草稿/播放隔离、ZIP 和重启恢复；不占用物理屏幕或主动开启音频。

## 许可与字体

应用代码保持 GPL-3.0-or-later。默认使用 MiSans Regular（原始字体，Version 4.009），编辑器和 LCD 渲染均内嵌字体。本软件使用 MiSans 字体；字体版权及许可单独适用，见 `studio-assets/fonts/MiSans-NOTICE.md`、`MiSans-License.pdf`，均随 App 打包。缺字回退字体 Noto Sans SC 来自 [google/fonts](https://github.com/google/fonts/tree/main/ofl/notosanssc)，将可变字体实例化为 weight 400；许可证见 `studio-assets/fonts/OFL.txt`，随 App 一并打包。图标由 `scripts/make_studio_icon.py` 生成。

macOS 媒体桥采用 [ungive/mediaremote-adapter](https://github.com/ungive/mediaremote-adapter)，固定源码版本见 `vendor/mediaremote-adapter/UPSTREAM.md`；BSD-3-Clause 许可与来源说明随 App 打包。

### 后台定位（0.10.10）

原生 macOS App 的天气设备定位在用户点击后启动单次定位，并在有定位天气组件使用时每小时刷新一次；关闭窗口或切换简洁模式后仍由进程更新。清除本机定位会停止后续获取并清除坐标。浏览器连接 CLI 时仍为单次定位。行政区解析成功后显示“城市·区县”；失败保留“设备附近”，无定位权限时按系统时区选天气源并使用手动城市。仅保存最近的附近坐标，不记录位置历史。

### v0.11 组件与传感器

时钟与天气宽扁时自动左右排布，高窄天气和表盘采用上下排布；四档仍控制信息密度。歌词按高度显示1–9行组。设计面板的“毛玻璃背景”模糊其下方已合成内容，透明度100%时背景全透；macOS 默认使用 wgpu 全分辨率实时模糊，关闭 GPU 或硬件失败时使用四分之一缓存；空闲冻结，仍按主题与四角裁切。

macOS后台每秒采集：`system.disk.percent`（Data卷）、`system.net.up/down`（B/s，en*接口）、`system.temp.cpu/gpu`（°C）、`system.fan.0.rpm/1.rpm`、`system.gpu.usage`。每个字段附`.status`（ok/unavailable/stale）、`.source`、`.updated_at_ms`；失效数值为null，可显示`--`。缺少硬件或系统限制时返回不可用，不以0冒充。模拟数据附`system.sensors.simulated=true`，来源标“模拟示例”。Windows/Linux当前这些新源返回不可用。

关闭Studio窗口后保留后台服务；Web Server模式启动和进程切换不会自动打开浏览器。通过菜单“在浏览器中打开”主动打开。原生测试可传`--data-dir <临时目录> --no-usb`隔离USB输出。黑屏仍为软件黑帧，背光控制尚无适用于LY的已验证指令。


### v0.12 渲染加速

预览下方“渲染加速”提供两个独立的本机设置，立即生效并保存在数据目录 `acceleration.json`，不写入项目：

- JPEG 编码：自动 / 硬件优先 / 仅软件。macOS 前两项均要求 VideoToolbox 硬件编码，会话失败或运行错误时当前帧改用纯 Rust；其他平台保持软件。硬件使用 BT.601 色彩矩阵及标定后的 Quality；质量90以上沿用软件4:4:4以保留彩色细节。超过450,000字节的硬件帧也改走原软件限长编码。
- GPU 加速：自动 / 开 / 关。macOS 的自动/开使用 Metal 上的 wgpu 30.0.2，为当前背景执行全分辨率高斯模糊/着色合成，CPU Lua、文字、图层顺序与圆角继续保留。上传包含36px采样边界的组件区域，并回读组件像素；空闲复用最近表面，草稿与播放分开缓存。Windows/Linux保留v0.11路径。

界面显示正常（硬件正在使用）、降级（软件回退及原因）、不可用（GPU关闭或尚无毛玻璃任务）。设备错误会停用当前加速会话，改变相应设置可重新初始化；单帧超长及高质量编码回退不永久停用硬件。硬件优先和“开”也保留软件回退。

状态随鉴权 `GET /api/v1/project` 的 `acceleration` 返回；`PUT /api/v1/acceleration` 接收 `{"encoding":"auto","gpu":"auto"}`，编码值为 `auto|hardware|software`，GPU值为 `auto|on|off`。当前平台外的实现不因设置为“开”而启用。

离线回归：`cargo test --release --features studio --test studio_v012 -- --test-threads=1`。在能访问 Metal/VideoToolbox 的 macOS 主机上增加 `--include-ignored`，输出60帧基准、同像素PSNR和四档快照。HTTP/Chrome隔离验收：`node scripts/test_studio_acceleration.mjs`（临时目录、禁USB）。

### v0.13 多场景与自动切换

左侧“场景”管理新建、复制、名称、顺序、默认场景与删除，最多32个场景。新建使用Zen的默认画布/主题和空组件列表，适用于仅包含自定义脚本的导入项目；从共享组件库添加内容。每个场景独立保存画布、网格、旋转、主题、组件、属性及绑定，Lua 和 assets 属于整个项目并共享。复制后修改布局或组件属性互不影响；修改共享 Lua 会影响使用该脚本的所有场景。

“预览”选择编辑草稿，“切换到 LCD”只选择已应用快照中的同 ID 场景并开启手动保持。草稿里新建的场景要先应用整个项目才能播放。保存整个项目不会应用；应用会验证所有场景，并从项目默认场景开始播放，同时清除手动保持、临时返回与已处理完成事件。其他场景草稿仍完整保留。删除场景先只改草稿，随项目应用时回到明确的默认场景；删除默认场景会把列表首个剩余场景设为默认，相关规则随草稿删除。

预览选择也是草稿的一部分，场景管理操作立即写恢复草稿；普通画布/源码编辑沿用约2秒恢复快照，显式保存立即落盘。保存、导出、导入与磁盘重载均处理完整项目。项目目录/ZIP新增 `scenes.json`，其中保存顺序、稳定ID、名称、全部场景TOML、预览/默认选择和规则；`project.toml`保持当前预览场景的原始源码，也是该场景在外部编辑时的入口。其他场景源码在清单中；清单内当前预览场景的副本会被 `project.toml` 覆盖。Lua/assets不复制。旧项目没有清单时按一个 `default` 场景解释，不重写原始TOML、资源或显示设置；首次场景管理后才增加清单。新格式不能交给0.12或更早版本编辑，应保留旧版ZIP备份。

`playback.json` 独立记录已应用场景ID、来源、手动保持、临时到期/返回及完成事件去重。重启优先恢复 `applied.zip` 和播放状态；无效或损坏播放状态回默认场景，过期临时场景在下一个规则周期返回。三模式切换和关闭HTTP/窗口保持同一个播放状态。黑屏期间规则与到期判断继续，停止LCD画面渲染，纯黑看护仍按原策略发送缓存黑帧；恢复时绘制当前应播放场景。显示/输出开关保持原控制边界。首版直接切换，无额外动画帧。

“自动切换规则”支持时间段、媒体播放/暂停/停止、指定codex/claude/kimi/cursor/dsh的忙碌/等待授权/等待输入/完成/错误/离线。默认没有规则。目标从已应用场景列表选择；规则先写草稿，应用整个项目后生效。优先级越大越优先，同级按规则列表顺序，可增删、编辑、上下排序。最短停留1–300秒，默认5秒；同一持续条件只在目标改变时切换。时间按本机时区，起点包含、终点不包含，支持跨午夜，不允许相同起止时间。媒体必须是正在工作的系统监视器在120秒内给出的有效状态（长期无新观测的暂停/停止也视为过期），加载/过滤/不可用/unknown/stale均不匹配；模拟预览不驱动播放规则。Agent普通状态要求记录在120秒内，离线必须是明确的进程离线观测，缺失数据不算离线。

完成按 `session_id + updated_at` 识别事件；一个事件只处理一次，可持续显示或临时显示5–300秒。普通最短停留期间等待该事件，手动保持、禁用或其他更高优先规则获胜时消费事件；不会在解除保持后回放旧完成事件。临时场景在到期前保持（手动切换可立即覆盖），到期优先选择当前匹配的持续规则，再返回此前手动/默认场景；此前为自动场景而条件已失效时回默认。未设TTL的完成场景保持到其他规则或手动切换。“恢复自动”解除手动保持并立即重新评估，若没有规则匹配则保留该手动场景。顶部显示预览、LCD场景、上次切换来源、保持状态，规则面板显示禁用、数据不匹配/过期、保持、优先级/停留或已匹配原因。

新增API沿用本地会话/Bearer鉴权、Host/Origin和revision冲突保护：

| 接口 | 请求 |
|---|---|
| `POST /api/v1/scenes` | `{revision, action, id?, name?, order?}`；action为`new/copy/rename/delete/reorder/preview/default` |
| `POST /api/v1/playback` | `{scene: "已应用ID", hold: true}`；`{}`恢复自动，不改项目revision、草稿或输出开关 |
| `PUT /api/v1/rules` | `{revision, minimum_dwell_seconds, rules:[{id,enabled,target,priority,trigger,temporary_seconds}]}` |
| `GET /api/v1/project` | 新增`scenes`、`applied_scenes`及`playback`，原`scene/source`对应当前预览 |

触发器JSON示例：`{"kind":"time","start_minute":1380,"end_minute":480}`、`{"kind":"media","state":"playing"}`、`{"kind":"agent","provider":"codex","state":"completed"}`。Agent忙碌枚举`busy`，其他枚举`waiting_approval/waiting_input/completed/error/offline`。`temporary_seconds`只允许完成事件，为null或5–300整数。清单、规则和请求边界拒绝未知字段、重复/无效ID、不完整排序与非法目标；单场景TOML256KiB、共享资源和项目40MiB总限额继续生效，ZIP拒绝重复路径、符号链接和不安全路径。

最小CLI使用指定数据目录内的认证服务发现文件，不输出凭证：

```sh
trofeo-studio switch-scene --data-dir DIR --scene SCENE_ID --hold
trofeo-studio switch-scene --data-dir DIR --auto
```

CLI要求HTTP处于Web Server/Studio模式；简洁模式无HTTP入口，切回Web Server后可使用。隔离验证：`cargo test --release --features studio --test studio_v013 -- --test-threads=1`，性能项增加`--include-ignored --nocapture`；`node scripts/test_studio_scenes.mjs`使用临时数据/Chrome配置、禁USB。


## v0.14 第三方数据与通用展示

组件库下方“第三方数据”创建本机应用，声明 string/number/boolean/同型array字段；创建或轮换时完整token仅显示一次，请存入0600文件。添加外部文字、数值、进度或状态组件，在绑定中选择 `external.<app_id>.<key>`，或点击管理面板的“绑定到所选组件”。多场景的绑定相互独立；应用项目后按既有播放规则展示。

应用面板可改名称、增删字段、启用/禁用、轮换/撤销；类型或单位变动清除对应旧值。状态显示当前值、最后有效值、来源、接收时间、TTL、接收update_id与最近采样ID。TTL默认30秒、允许1秒至24小时；过期绑定为null并显示已过期，删除/禁用/撤销为不可用，未绑定显示等待。最后值仅用于调试。

```sh
trofeo-studio push --app demo --token-file /path/to/demo-token \
  --binding external.demo.message --type string --value '原创观测模拟：就绪' --ttl 30
```

批量用 `--stdin` 输入JSON，详见 `trofeo-studio push --help`。HTTP关闭或App未运行时，CLI在独立数据目录内使用同一鉴权/校验/限流入口投递；重启按绝对TTL恢复。只在连接未建立时使用离线路径，HTTP返回错误/结果不明不自动重投。推送不改revision，不自动保存/应用，不控制场景、显示、黑屏或USB。成功回执表示已接收；最近采样ID表示渲染循环读取快照，均不承诺物理屏幕已显示。

每应用64字段，字符串4096字符、数组256项、单请求64KiB、10请求/秒与突发20。不同应用凭证/命名空间隔离；管理界面会话与第三方token不可混用。仅127.0.0.1开放，Host/Origin限制保持。外部注册表、摘要和当前值不导出至项目，导入后需在目标机器明确配置应用字段与权限；自定义Lua与已应用快照不被替换，旧场景不自动插入新组件。

接口、错误表、Schema和使用凭证文件的curl/Python/Node示例见[External API v1](docs/external-api-v1.md)。组件直写、external WS/SSE、局域网/公网、远程Lua/安装、桌宠与完整渲染器迁移不在此版本。

## v0.15 透明宠物

0.18.3 默认开启“跟随音乐”（`follow_music`），默认输入为 `media_state → media.state`：音乐播放且待机时，从普通待机、哼歌、摇摆舞、吹笛子、小提琴五段选择，权重依次为2、5、5、1、1；排除上一整段后重新归一化，完整播放且不连续重复。暂停、停止、缺失或关闭恢复原休闲池，Agent、第三方独占、终态及冻结时钟语义保留。旧项目显式升级草稿中的 pet.lua，实例属性保留；旧实例需在界面启用 `media_state → @default`（或 `media.state`），审核后自行应用。

宠物默认按任意 Agent 的有效活动聚合状态；可关闭“响应 Agent”或取消 state 绑定，独立完整播放随机休闲片段。“待机间隔”默认5秒、允许0–60秒：每段完整播放后停在最后一帧，再随机选择不连续重复的下一段；0秒保持旧即时切换行为。该间隔也适用于旧无groups素材的混合休闲池和第三方独占idle；工作、思考、结果、等待动画不增加间隔，success/error仍只播一次后回休闲，Agent活动立即抢占。播放和停留共用可冻结的单调时间轴，恢复不补播，晚tick跳过完整周期且只选一次下一段。手动绑定优先于默认提供方。内置素材采用固定源视窗 [71,0,178,175]，中轴160、落脚174；人物源帧本来同尺度，所有动作固定预留相同顶部特效空间，气泡不再改变动作间缩放。完整RGBA像素与“完整画面”、65%–100%缩放保留。人物连通域中位高度/有效面积及蓝色人物材质独立度量。

旧随包宠物脚本仅按精确全文候选在`component_source`内存升级；包括早期stock和既有随包脚本（完整副本`studio-templates/zen/legacy/pet-motion-pack-v015.lua`），旧原版实例缺省也获得5秒。自定义Lua（包括只添加注释）始终保留；不宽松匹配、不改写项目Lua/TOML或Bundle导出字节，不自动保存/应用。

App 默认提供 DSH-PET 25段12fps动画、2,866张透明PNG（主包约92.65MiB）、manifest与NOTICE。idle五段、thinking两段，working/result/waiting/success/error各三段，另有三段音乐动作；完整片段后随机切换且不连续重复。终态每次进入只播一次后回休闲，Agent活动立即抢占；第三方独占无值/过期仍普通idle。统一源视窗稳定人物尺度，移除多气泡 thinking_deep（含随机池和旧目录），保留源帧完整RGBA及完整画面模式；自动裁剪允许音乐外围音符在共享视口边缘截断；旧v1清单和旧随包Lua在内存兼容。组件库手动添加「透明宠物」即可使用，`pet` 默认 `dsh`，无需导入或 ffmpeg；新项目和旧项目中新添加的组件均有效。不会自动添加组件、保存/应用或批量修改草稿，旧实例显式空选择保持原样。

可选在资源页导入本地七段 DSH WebM。`dsh` 优先使用项目显式导入的同名素材；属性「宠物素材」选择「内置 DSH（固定）」（`builtin:dsh`）即可恢复内置版，导入素材原样保留。内置帧使用保留路径 `pets/@builtin/dsh/`，从二进制读取，不复制到项目、不占项目40MiB预算；项目ZIP和快照只保存该选择，重启仍可用。旧版只带导入器的0.15.0构建需更新，或自行导入项目素材。

支持现有 Agent 状态、四档、亮暗主题、旋转、透明度与多场景，完成一次后回待机。动画作者 PC2005-cloud/dsh-pet 贡献者，原型「溟月」上善无形，DeepSeek 版设计 ZipZipPipe；素材 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/)，署名、仅非商业、相同方式共享，公开衍生附 [原作者仓库](https://github.com/PC2005-cloud/dsh-pet)。VP9-alpha 离线解码、全动作12fps采样、Lanczos缩放到320×180 RGBA；manifest/NOTICE与App署名文件均保留转换说明。见 [解析、导入、状态与许可合同](docs/pet-animation-v1.md)。

隔离回归：`cargo test --offline --features studio --test studio_default_pet -- --test-threads=1`、`node scripts/test_studio_default_pet.mjs target/release/trofeo-studio`。

### 第三方独占控制（0.15.0 未发布）

打开组件库的“第三方数据”，创建应用并声明string状态字段（例如`state`）及可选boolean关注字段（例如`attention`）。在“第三方独占控制”中选择获授权应用和字段，勾选启用并点击“保存独占控制设置”。设置立即作用于所有场景中的透明宠物与Agent状态卡片，无需保存或应用项目。

独占期间，这些组件仅响应所选应用通过原外部API或push CLI推送的类型化数据。Agent运行、授权等待、完成与错误均不能抢占。提供方、响应开关和默认/自定义绑定保留在项目中，界面禁用并显示暂停状态；其他组件继续使用自己的数据绑定。取消独占并保存设置后，原配置立即恢复。

没有值、TTL到期、字段被删除/改型或应用禁用/撤销时，宠物保持普通idle，不恢复Agent绑定，也不随机播放工作片段。来源仍显示ok/stale/unavailable。完成/错误动画播放一次后回idle。可选关注字段为true且状态有效时显示等待；过期状态不能被单独有效的关注字段唤起。

管理API为`GET/PUT /api/v1/external/pet-control`，只接受Studio管理认证；第三方凭证只能推送自己的已声明字段，不能开关独占、修改场景/布局/绑定或其他组件。配置与凭证注册表独立于项目ZIP，重启继续按绝对TTL判定。完整合同见[External API v1](docs/external-api-v1.md)。隔离验收：`cargo test --offline --features studio --test studio_pet_control -- --test-threads=1`、`node scripts/test_studio_pet_control.mjs target/release/trofeo-studio`；脚本自动创建临时项目/数据/Agent目录/Chrome profile，禁用USB并清理。

### 0.17.0：图片适配与CodexBar

透明宠物新增“图片适配”：默认contain/完整显示保留0.16.1统一主体视窗，cover/填满裁切按可用图片区放大，可裁掉头发、裙摆、扇子或特效边缘。主体缩放、两种画面范围和状态栏继续有效，超出图片区不覆盖状态文字。旧内置Lua精确匹配后在内存添加默认contain，不写项目；定制脚本保持。此为0.17适配历史；0.18素材重抽见下文。

订阅用量增加数据源CodexBar，“额度提供方”替代原“OpenUsage提供方”标签。需在CodexBar Settings → Advanced → Install CLI安装CLI，自行在CodexBar配置提供方；Studio仅通过固定路径官方CLI的JSON接入，不启动其App，不直接读取其凭证/缓存。CLI可能刷新，不属于只读缓存适配；只由已应用、可见、启用且绑定usage.providers的组件触发，失败保留成功快照并stale。账号标签和原始错误丢弃，多账号只匿名编号，没有路径/URL/账号/凭证输入。详见docs/subscription-usage-v1.md。

0.16.1 未单独发布，功能并入 0.17.0。

## 0.18.0 宠物12fps

默认动画FPS为12，全部25段均为12fps；原22段保持原片段时长，三段音乐各120帧/10秒（源时长记录10042ms），休闲片段间默认5秒定格。播放动画请求活跃刷新，定格/黑屏降低需求且不补播，用户显示帧率上限优先。状态栏活动仍只表示Agent，不因待机播放变为工作色。内置构建预算96MiB；外部导入仍32MiB、1024项目条目、idle2fps。旧复制脚本使用只读0.17.1素材视图，已保存fps不改写；既有项目需用户另行批准升级脚本/素材后才能看到12fps。

## 0.18.0 宠物最小尺寸

nano 已于0.18.0从宠物可选档位移除，最小mini（160×80），其余normal/large保留；其他组件仍可用nano。新建、复制或修改宠物实例时，编辑器与SceneVm编辑边界同时校验实际物理宽高（逻辑格需向上取足够整格），小于最小值或新指定nano会拒绝，保持原草稿revision。

加载既有项目不执行编辑最小值迁移：旧nano保留原尺寸、variant、脚本/素材时钟与可渲染语义，Bundle字节不改；编辑其他组件可携带未改的旧nano。要编辑该宠物，先显式选择mini或更大档位；保存/应用或打开项目不会擅自放大。新渲染矩阵使用mini最小值、mini自定义200×100、normal、large与4×4，原人物比例阈值不变，另测旧nano兼容渲染。

## 0.18.4 订阅用量圆环布局

0.18.1采用大读数卡片与分档信息预算；0.18.4在mini/normal/large/4×4改为同心圆环，外环最长窗口、内环最短窗口，主读数28/32/44px（4×4为44px）。nano保持原20px文本路径，余额保持原四档文本路径。中间窗口按used降序并按空间省略，详见[圆环布局合同](docs/subscription-usage-v1.md#0184-圆环布局合同)。重置/配速从normal起可选，更新时间/短来源/充值赠送/安全数值明细仅large可选，六项默认关闭。多账号保留匿名序号，余额不合计、不当百分比；旧复制Lua保持原字节，需用户批准后单独升级草稿。
