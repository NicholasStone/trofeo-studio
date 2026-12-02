## 2026-12-02：v0.14 第三方数据推送与通用展示已完成

- 版本0.14.0；先核对v0.13多场景/草稿播放/绑定/Lua沙箱/管理认证/CLI边界。新增独立external运行时快照、四类型、TTL三态、每应用256位随机凭证及SHA-256摘要；不改项目revision/save/apply、场景、显示或USB。
- HTTP专属PUT values/GET status/DELETE key与push单值/stdin CLI共用事务校验/限流；在线HTTP、简洁/未运行时锁+fsync+原子本机投递，HTTP失败/不明结果不重放。64字段/64KiB/10Hz突发20，Host/Origin和管理权限隔离。
- 四个外部通用组件、可选库添加和原自定义脚本保留；应用/字段管理、启停/轮换/撤销、token一次显示、来源/TTL/update_id/采样调试和绑定入口。旧场景无自动实例/规则变动。
- 最终专项/回归结果、性能及物理验收清单见V0_14_REPORT.md和artifacts/v0.14；API v1合同/Schema与curl/Python/Node示例见docs/external-api-v1.md。最终Rust分组224 passed/26 ignored、release基准1、前端23/构建、旧API58、模式14、外部HTTP/CLI/Chrome54、原生1全部通过；四组件平均5.41ms/p95 6.01ms，10Hz推送时11.26/1.99fps，完整收据见CODEX_PROGRESS.md。
- 独立App：target/v014-native/release/bundle/macos/Trofeo Studio.app（约50.28MiB），0.14.0、严格ad-hoc验签，未公证/安装/启动。CLI target/release/trofeo-studio；本轮无Git提交，无真实用户数据/第三方凭证/服务、运行App/USB/黑屏操作。
- 组件直写、external WS/SSE、公网/局域网、远程Lua/安装、桌宠、完整渲染器迁移仍在范围外。以下为历史记录。

## 2026-12-02：v0.13 多场景与自动切换已完成

- 源码/CLI/前端/原生与锁文件统一0.13.0。Bundle新增可选scenes.json：稳定场景ID、独立Scene、共享Lua/assets；旧v0.12单场景原始源码/资源保留，默认无规则。支持场景CRUD/深复制/排序/默认、完整导入导出和限额。
- 预览与已应用播放分离；保存不应用，应用验证全部场景并播放默认场景。playback.json恢复手动保持/来源/临时返回/完成事件去重，三模式和黑屏保留状态。新鉴权scenes/playback/rules端点及switch-scene CLI，操作说明见STUDIO_README.md。
- 类型化时间/媒体/Agent规则、优先级/顺序/最短停留、unknown/stale过滤、保持/恢复自动、完成事件5–300秒临时显示完成。采用直接切换，可选GPU动画未实现。修正自保存后快速编辑的假磁盘冲突。
- 最终完整Rust220 passed/25 ignored；v0.13显式基准另行1 passed（专项共7项），前端23/生产构建、原API58、模式14、HTTP/Chrome38、原生1通过，零浏览器异常，最终截图已目视检查。全部运行测试隔离临时目录且禁USB。
- release软件Zen六组件：持续16.61ms/p95 26.17ms，每帧直接切换17.41ms/p95 25.60ms，选择+VM+规则4.48ms，满足83.33ms预算；实测11.58/1.99fps。不替代v0.12四卡18.69ms或其15ms未达结论。
- 独立App：target/v013-native/release/bundle/macos/Trofeo Studio.app，49.99MiB、0.13.0、严格ad-hoc签名验证通过，未公证/安装/启动。原用户数据、运行App、USB、黑屏均未操作，未提交Git。
- V0_13_REPORT.md含兼容/API/UI/规则语义、完整证据与用户LCD/长期验收清单。artifacts/v0.13保存最终日志、JSON和截图。本轮必做项已完成，无额度中断断点。以下为历史记录。

## 2026-12-02：v0.12 可回退的macOS加速已完成

- 当前源码/独立构建版本0.12.0。VideoToolbox要求硬件JPEG、BT.601颜色修正、质量标定及同帧软件回退；质量90以上保留软件4:4:4，超长仅回退当前帧。macOS wgpu30.0.2/Metal原尺寸毛玻璃区域模糊/合成，CPU Lua/文字/顺序保留，设备故障回到v0.11缓存路径。
- “渲染加速”入口含独立编码/GPU设置与正常/降级/不可用原因，持久化acceleration.json，鉴权PUT /api/v1/acceleration；项目和显示设置保持。
- 完整release回归214 passed/24 ignored；显式硬件/质量/性能6 passed；前端23/构建、API58、模式14、隔离HTTP/Chrome18通过。四档亮暗与JPEG对比已目视检查，全部功能测试禁USB。
- 最终四卡正式管线：软件25.31ms，GPU+软件19.96ms，GPU+硬件18.69ms/p95 21.37ms，空闲12.83ms；较同场景CPU减少26.2%，未达到15ms目标。保留CPU绘制的范围不扩大，真实引擎12/2fps节流通过。默认质量88硬件39.82dB对软件38.97dB；完整原始数据artifacts/v0.12。
- 独立App：target/v012-native/release/bundle/macos/Trofeo Studio.app，版本/签名/随包wgpu与pollster许可已核验。未安装/启动；运行App、用户数据、USB及真实黑屏设置均未操作，未提交Git（HEAD仍503937941c806d875309283c7734c9e7fcd22ea9）。
- 完整交付及用户实机清单：V0_12_REPORT.md。剩余实机项为LCD层次、固件JPEG兼容性、连续运行/睡眠唤醒与功耗观察，不宣称省电。复现入口tests/studio_v012.rs及scripts/test_studio_acceleration.mjs。以下为历史记录。

## 2026-12-02：GPU/桌宠/第三方方案与GitHub开源发布

- GPU独立PoC：Apple M4/Metal各路径60帧，全尺寸GPU模糊3.48ms，wgpu含回读/CPU JPEG整帧11.56ms；原生Metal→IOSurface→硬件JPEG整帧4.36ms，应用侧无像素回读。GPU_RENDER_REPORT.md结论局部采用，未接正式管线。
- PET_PLAN.md与THIRD_PARTY_API_PLAN.md仅方案。
- 公开仓库https://github.com/NicholasStone/trofeo-studio；315工程文件，main HEAD901a95d，39个提交（35工程历史+4发布提交）。原浅克隆已补齐；独立发布副本target/publish-source剔除历史HANDOFF，原工作区完整历史保留，未在原工作区commit。后续发布从该干净副本继续。
- Gemini agy1.5.20成功撰写中英文README，保留印尼语；GPL LICENSE/NOTICE与原创模拟截图齐备。全树及可达历史扫描没有真实凭据、个人路径、内网IP，唯一字面量命中为明确单测占位。任务/报告/收据/备份与GPU研究工程未推送。
- CI工作流YAML修正后Linux通过，Windows媒体封面读取WinRT接口类型转换E0308待单独处理，macOS CI通过；未按发布任务扩改功能源码。详情PUBLISH_REPORT.md。

## 2026-12-02：0.10.10与v0.11实现及隔离验证

- 0.10.10后台原生定位、城市·区县解析完成；定位/天气/原生单测通过，58项API及16项模拟定位Chrome通过；独立包0.10.10曾完成签名验证。
- v0.11响应式时间/天气/表盘与歌词、统一后台传感器及macOS实现、四分之一缓存毛玻璃完成；浏览器改为仅主动菜单打开。桌宠仅PET_PLAN.md，背光未找到可信LY指令，保持软件黑帧。
- 版本统一0.11.0。完整release回归210 passed/21 ignored；后续定向持久化1项、集成4项（含60帧）、前端23项、原生1项、API58项、模式14项、Chrome20项通过。四卡动态毛玻璃+JPEG平均25.32ms/p95 26.15ms，12fps预算通过。
- 独立App：target/queue-native/release/bundle/macos/Trofeo Studio.app，签名验证通过；源码/构建交付，未切换运行App、未写用户数据目录或操作USB。原生授权/一小时更新、关闭窗口/重启/升级桌面交互与LCD效果仍待专门验收。报告V0_11_REPORT.md/PET_PLAN.md，证据artifacts/v0.11及artifacts/releases/0.11.0。

## 2026-12-01：0.10.9 播放图标、多天气源与可选定位已发布

- 播放状态移除文字，改成居中的矢量播放/暂停/停止/读取/不可用图标。normal/large徽标28/36px、图标18/24px，mini/nano紧凑图标；为顶部空间适配正文起点，不修改布局/TOML。像素边界中心断言和亮暗特写已检查，图片 artifacts/releases/0.10.9/player-status-detail.png。
- 天气新增中国CMA、日本JMA、德国DWD、美国NOAA、英国UKMO及原Open-Meteo自动源，统一由Open-Meteo接入。默认按位置/城市/系统IANA时区当前UTC偏移就近匹配，含DST、分数时区、日期线；手动选择覆盖自动，源失败回退并显示实际来源/备用。请求按城市+提供方+定位模式隔离，5日预报/湿度/风/日出日落保持。新增可选chrono-tz 0.10.4（仅studio特性）用于IANA/DST，两个Cargo锁文件同步。
- 天气设计面板新增一次性设备定位：用户点击才请求浏览器/系统权限，保存附近坐标0.001°且精度至少150m，location.json权限0600，可清除；不持续追踪。拒绝/失败清除坐标并按系统时区选默认天气源，天气仍用手动城市，不从时区猜精确城市。其他手动天气组件不改成定位；手动城市用lazy绑定保护输入。Location状态是本机设置，项目只保存use_device_location选择，不导出坐标。模拟草稿与实时天气请求分开；原生包增加macOS定位用途描述，未安装仅支持移动端的Tauri定位插件。桌面能力取决于WebView/浏览器，不支持则走回退。
- 后端新增鉴权PUT /api/v1/location、Settings加载/保存及坐标边界验证；Collector/天气线程共享定位设置。无定位记录时只用城市/系统数据，启动不读取定位；本次未请求真实位置。Chrome测试使用模拟上海坐标和站点权限，验证启动零请求、点击授权、拒绝、清除、系统时区、手动城市慢输和保存刷新。真实macOS系统授权弹窗未触发。
- 验证：5项天气离线、2项定位、25项渲染、11项迁移测试，5家源联网当前+5日预报实测，57项API，16项隔离Chrome检查全部通过，零浏览器异常、禁USB；亮暗播放/暂停/停止及定位拒绝截图检查完成。前端TS/CLI/原生构建签名通过。可复用UI脚本 scripts/test_weather_location.mjs，仅模拟定位；对外请求为公共天气样例。
- **当前包：target/releases/0.10.9/Trofeo Studio.app，PID=50515；webserver模式、USB输出中、音频采集中、诊断为空。** 实际页面验证7个天气源选项和定位入口，自动定位调用0，当前定位状态idle、未存设备坐标；上海实际数据源CMA · Open-Meteo已成功、未回退。
- 切换前最新draft/saved/applied=43/0/6，独立升级草稿和已应用ZIP，仅两个匹配旧原样Lua改变：now_playing.lua/weather.lua。全部TOML（布局/圆角/绑定等）、其他脚本/资源、保存project.zip/display/ui及播放器名单精确保留；自定义Lua不覆盖。重启draft/applied=1/0，实际只读核对时为5/0；保留后续编辑及原草稿与播放差异，未自动应用其他草稿。
- 备份 target/release-0.10.9-backup-20261201-231004，包含原始/升级后的草稿与播放ZIP；旧0.10.8保留。README/CHANGELOG/进度、前端/原生/npm/Cargo锁与版本同步0.10.9，未提交Git；下一次小修复为0.10.10。以下为历史记录。

## 2026-12-01：0.10.8 圆角数字输入回跳修复已发布

- 用户报告点击圆角数字并输入后会立刻跳回。旧0.10.7隔离禁USB服务以Chrome原生Input.insertText输入47、等待刷新后实际回到18，已复现。根因是:value＋change绑定在未提交期间被父组件重渲染覆盖DOM值；此前只派发change的测试未覆盖焦点内编辑。
- 五个圆角输入改为可写computed＋v-model.lazy，依靠Vue已有的聚焦编辑保护保留临时输入，失去焦点后仍走setCornerRadius/field提交；不直接修改模型数组，不改圆角归一化、渲染、模型或API，不新增依赖。保留范围限制和空值不提交的原行为。
- 新增 scripts/test_corner_input.mjs 可重复执行真实键盘回归：统一/四角逐位慢输，每位间等待1.6秒刷新，清空后重输、空值失焦恢复、原生步进、保存/应用/刷新。16项通过、零浏览器异常、禁USB，只在临时目录修改示例组件；旧版复现和新版结果/截图 artifacts/releases/0.10.8。前端TS/构建、CLI与原生构建签名通过；本次Rust模型/渲染无改动，沿用0.10.7已通过的23项渲染与51项API，不重复执行。
- **当前包：target/releases/0.10.8/Trofeo Studio.app，PID=27193；webserver模式，USB输出中、音频采集中、诊断为空。** 实际页面版本/圆角控件/单行标签只读检查通过，未用真实项目输入做测试。音频已恢复采集中，保留原开关。
- 切换前最新draft/saved/applied=1/0/1，完整TOML（含所有当前圆角）/脚本/资源及project/applied/display/ui精确保留；播放器allowed精确保留、历史来源保留。新进程draft/applied=1/1，备份 target/release-0.10.8-backup-20261201-223647，旧0.10.7包保留。
- CODEX_PROGRESS、CHANGELOG、README与版本/锁文件更新，README注明数字失焦提交和真实键盘回归命令；未提交Git。下一次小修复为0.10.9。以下为历史记录。

## 2026-12-01：0.10.7 组件四角圆角已发布

- 用户要求四角圆角调节。实例新增可选corner_radii数组，顺序左上/右上/右下/左下，0–4096px有限数值；缺省时沿用原主题，不升级或改写现有项目。设计“背景与叠加”提供统一输入、四角独立输入和恢复主题默认按钮；0为直角，独立角值不同时统一输入显示“各角不同”。窄面板标签已修正为单行。
- 渲染器使用同一四角路径裁切背景/内容并描macOS主题外边框，支持macOS、简约磁贴及无主题。相邻半径超过宽高时整体等比例缩小；主题默认路径及Lua节点自身半径行为保持。设置随通用模型保存、应用、复制、撤销流程保留，无Lua或项目结构迁移、无新依赖。恢复默认从TOML移除corner_radii。
- 验证：模型持久化/非法值/省略默认和四角独立像素、边框开关、三种风格及大半径归一化通过；23项渲染回归、51项API、前端TS/CLI/原生构建签名通过。隔离Chrome禁USB18项检查覆盖统一0、显式默认像素一致、独立四角顺序、非对称效果、背景/opacity/props/几何不变、边框联动、恢复默认像素、磁贴、自定义保存应用刷新及零异常。另针对窄面板复验四角标签单行（13px高），截图已检查。初次浏览器脚本错把右下/左下的数组索引对调，已纠正测试并完整通过。
- **当前包：target/releases/0.10.7/Trofeo Studio.app，PID=17716；webserver模式，USB输出中、诊断为空。** 音频开关保留开启，实际当前状态“等待系统音频信号或授权”，未操作音频权限或音乐播放。实际服务只读核对统一/四角输入和单行标签、标签栏47px通过，未修改用户圆角。
- 首次从0.10.6切换前最新draft/saved/applied=99/0/99，备份 target/release-0.10.7-backup-20261201-222107。标签布局修整前重新备份最新1/0/1至 target/release-0.10.7-final-backup-20261201-222358；初始0.10.7包在该备份归档，最终包验证后替换。两次均保持全部TOML/脚本/资源与project/applied/display/ui原字节，播放器allowed集合精确保留、历史来源保留，新进程draft/applied=1/1。旧0.10.6包保留，未用早期快照覆盖后续编辑。
- 收据/PNG/截图 artifacts/releases/0.10.7；初次切换收据以initial-前缀保留，最终为live-result/live-ui。README、CHANGELOG、进度及全部版本/锁文件同步，未提交Git；下一次小修复为0.10.8。以下为历史记录。

## 2026-12-01：0.10.6 右侧标签与播放器允许名单已发布

- 用户报告右侧“设计/数据绑定”切换行高变化。旧版隔离复现CPU设计标签栏17px、数据绑定47px；.side-tabs禁止flex收缩，按钮预留透明下划线并固定line-height。CPU/播放器两页及700px短窗口均验证标签栏47px、按钮46px。
- “正在播放”设计属性新增“允许的播放器”，24类常见专用影音App默认允许，可展开勾选；浏览器和其他来源默认过滤，收到过系统播放元数据的来源可从历史添加/移除。本机统一名单，修改立即影响媒体与歌词，独立于草稿/保存/应用；不修改Lua、绑定、组件或项目结构。模拟预览沿用模拟数据。
- 新media_players模块维护内置别名/稳定ID、允许名单、历史名称，存media-players.json。macOS/Windows/Linux后台适配发布快照时记录来源，历史不含曲目；Collector在歌词查找前过滤当前快照，排除时清空媒体元信息并给出“来源未允许”。历史从新版实际接收系统信息时积累，不能补录过去未采集的来源；系统只提供当前会话时，过滤后不会回退到另一个后台播放器。
- GET/PUT /api/v1/media/players沿用会话/来源检查，PUT只接受allowed ID集合，限制为内置或已观察来源；写入成功后更新内存。/project新增media_players、数据目录新增media.player_id。CLI render与原生/CLI服务共用名单，路径及别名离线解析，无新依赖。
- 验证：6项媒体解析/名单单测、1项歌词过滤测试通过（真实系统读取测试原有ignored）；48项API含名单独立性、未知来源拒绝及重启保留；隔离Chrome禁USB17项检查覆盖高度、默认名单、历史添加/移除/重加、浏览器手动允许、刷新持久化、项目不变及零异常。前端TS/CLI/原生构建签名通过。收据/截图 artifacts/releases/0.10.6；初次CLI编译发现render子命令的Collector构造调用需同步，已修复并重编通过。
- **当前包：target/releases/0.10.6/Trofeo Studio.app，PID=6771；Web Server模式，USB输出中、音频采集中、诊断为空。** 切换前最新draft/saved/applied=104/0/104，全部TOML/脚本/资源与project.zip/applied.zip/display/ui精确保留，重启draft/applied=1/1。未改变音乐播放状态或真实客户端Hook配置，未用旧备份覆盖后续编辑。
- 备份 target/release-0.10.6-backup-20261201-221127，旧0.10.5包保留。README、CHANGELOG、进度与版本/锁文件同步更新，未提交Git；下一次小修复为0.10.7。以下为历史记录。

## 2026-12-01：0.10.5 引导界面自动安装 Hook 已发布

- 用户要求在引导界面点击自动安装。Agent 接入在客户端选择下方提供“自动安装”主按钮，打开即可看到；保留复制/下载。安装期间禁用重复操作，结果显示目标和备份路径，失败在引导内提示；打开引导、选择 Agent、启动 App 不触发安装。
- POST /api/v1/agents/hooks 沿用会话鉴权与来源检查，只接受 provider=codex/claude。固定用户配置路径，命令使用当前 App/CLI 与 Studio 数据目录；合并时仅替换指向同一 provider/数据目录的 Studio 接收命令，保留其他设置、分组属性和 Hook。原文件精确备份到数据目录 backups/hooks，临时文件写完再替换，重复安装保持原文件；坏 JSON/无效结构/超大配置停止。安装器不改权限、信任或审批设置，客户端审核/启用后开始新会话。
- 验证：14项 Agent 单测、44项 API、53项隔离 Hook 通过；前端TS/构建与CLI/原生构建签名通过。隔离Chrome禁USB的22项检查验证按钮无需滚动可见、鉴权、Codex/Claude原设置及其他Hook保留、原字节备份、重复安装无重复/无多余备份、坏配置不覆盖/内联报错、模拟事件接收及零浏览器异常。真实客户端配置未写入。
- **当前包：target/releases/0.10.5/Trofeo Studio.app，PID=92786；Web Server模式，USB输出中、音频采集中、诊断为空。** 切换前最新draft/saved/applied=159/0/159，完整export/TOML/全部脚本/资源与project.zip/applied.zip/display/ui精确保留；重启后draft/applied=1/1。无Lua或项目结构迁移，保留用户最后选择的运行模式。
- 备份 target/release-0.10.5-backup-20261201-215046，旧0.10.4包保留；收据与截图 artifacts/releases/0.10.5。AGENT_HOOKS、README、CHANGELOG、进度已更新，版本和锁文件同步0.10.5，未提交Git；下一次小修复为0.10.6。以下为历史记录。

## 2026-12-01：0.10.4 组件边框开关已发布

- 用户要求隐藏组件边框。新增实例公共属性 show_border（serde bool，缺省true），编辑器“背景与叠加”提供“显示边框”复选框。关闭只跳过macOS主题统一外轮廓描边，保留圆角蒙版、背景/透明度和节点内容；Lua内部描边保持脚本行为。旧项目没有该字段时沿用原效果，不自动隐藏任何组件。
- model.rs在false时写show_border=false，true时省略以兼容原模板；API场景数据含布尔值。新建/复制/保存/应用沿用通用属性流程。源文件、版本与锁文件同步0.10.4，无新依赖。
- 验证：亮/暗透明底像素证明关边框后只剩画布背景，实色底圆角和中心颜色保持；模型默认true/保存false/恢复默认通过。前端TS/构建、44项API通过；隔离Chrome禁USB验证默认显示、隐藏改变PNG、重新开启完全恢复原PNG、背景/opacity/props不变、保存/应用/刷新保留false及零异常。测试首次超时因直接API设置后未等待UI同步版本，补同步等待后完整通过；真实项目未用于测试。
- **当前包：target/releases/0.10.4/Trofeo Studio.app，PID=62080。** 构建签名与两个安装包版本字段校验通过，USB输出中、诊断为空。切换时Web Server恢复；音频初始为等待信号或授权，后续界面及API已确认“采集中”。最后只读核对时运行模式为Studio，draft/applied为159/159，保留其当前状态；未操作音频授权按钮或音乐播放。
- 发布切换前最新draft/saved/applied=58/0/43，完整export与全部旧脚本/资源、project.zip/applied.zip/display/ui保持原内容，未应用那时未应用的草稿。切换后的计数重置，用户后续修改照常保留；没有用旧备份覆盖后续编辑。
- 备份 target/release-0.10.4-backup-20261201-210801，旧0.10.3包保留；收据/前后PNG/截图 artifacts/releases/0.10.4，live-result记录切换时状态，live-ui记录音频恢复后的最终状态。README/CHANGELOG/进度已更新，未提交Git；下一次小修复为0.10.5。以下为历史记录。

## 2026-12-01：0.10.3 Agent 简化与 Hook 提示已发布

- 用户要求去掉透明背景复选框，并将Agent绑定简化为直接选择，未安装Hook时面板提示。已移除复选框，保留百分比；Agent属性顶部只有一个选择器，用户选择时原子设置provider和全部默认绑定，识别旧内置标题后恢复自动标题。provider不再在设计属性重复显示，原始绑定默认折叠到高级选项；迁移本身不重置用户绑定。
- agents.rs只读检测Codex hooks.json / Claude settings.json中指向当前Studio数据目录的接收命令，并结合15分钟内本机Hook事件；区分not_installed/configured/connected/unreadable/not_required/demo（初始化unknown）。只公开hook_status/message，不输出配置内容；不修改客户端配置。Kimi/Cursor/DSH本地会话模式无需Hook。安装入口打开对应客户端的既有配置说明，仍由用户在客户端合并、审核与启用。
- 内置agent.lua增加缺Hook提示，普通尺寸保留真实运行状态/任务，nano显示安装提示。legacy-v0.10.2保存旧脚本，迁移只匹配原样stock，自定义不覆盖。API数据新增agents.snapshots对象中的hook_status/message及各provider同名独立来源，API协议版本不变。
- 验证：17项Agent/升级/渲染测试、44项API、53项隔离Hook检查通过；前端TS/构建、CLI和原生构建通过。Chrome隔离禁USB验证单选修正旧绑定、安装入口预选Codex/Claude、未接入→配置→收到模拟事件、其他Agent无Hook要求、高级绑定默认收起及保存应用，零异常；只在临时目录写测试配置。实际新版只读浏览器检查0.10.3、单选、背景百分比、无透明背景复选框，且当前显示Hook安装入口。
- **当前包：target/releases/0.10.3/Trofeo Studio.app，PID=51452；Web Server模式，USB输出中、音频采集中、诊断为空。** 签名与正常退出验证通过，帧推进。当前Codex/Claude尚未接入Hook；其余本地适配为not_required，面板按实际状态提示，不会自行安装。
- 切换前最新draft/saved/applied=106/0/1，分别在隔离引擎迁移draft/applied，两个ZIP都仅components/agent.lua变化，所有TOML/布局/绑定/其他脚本/资源精确保留。新进程draft1/applied0，保留未应用的草稿修改；保存project.zip、display/ui保持原字节。最新数据在停旧App前重新核对，真实客户端配置未写入。
- 备份 target/release-0.10.3-backup-20261201-205619，含原始和升级后draft/applied；旧0.10.2包保留，回滚需同时恢复旧脚本快照。收据/截图 artifacts/releases/0.10.3；CODEX_PROGRESS、README、AGENT_HOOKS及CHANGELOG已更新，未提交Git。后续小修复为0.10.4；以下为历史记录。

## 2026-12-01：0.10.2 背景透明度百分比已发布

- 用户要求给组件背景透明度加百分比。App.vue 在“背景与叠加”加入0–100滑块及数字输入，0%不透明、100%全透明，直接修改既有 RGBA alpha；不改整体 opacity、文字/图标或组件内部绘制。更改颜色保留 alpha，RGBA 文本输入同步百分比，透明背景开关保留RGB并设置100/0。原“整体透明度”标签改为准确的“整体不透明度”，原数值/行为不变。
- UI 默认背景按 renderer 的实例背景→脚本默认→场景主题卡片→透明顺序显示，所有组件均可操作。style.css 加入滑块/数字双列布局；存储格式、Rust/API/渲染逻辑不变，无新依赖。按用户约定同步前端/原生/npm/Cargo锁与Tauri版本为0.10.2，CHANGELOG更新；下次小修复为0.10.3。
- 前端TS与打包、CLI/原生构建签名通过。隔离Chrome禁USB验证：默认alpha88为47%、滑块50%、数字25%、换色保留alpha、RGBA同步、0/100端点/复选框、整体opacity和组件props不变、保存/应用/刷新恢复、零浏览器异常。脚本首次因现有f32精度严格等值断言失败，后改为与操作前原值比较；第二次因刷新后未打开图层标签导致等待超时，修正测试导航后完整通过。未修改真实项目进行测试。
- **当前包：target/releases/0.10.2/Trofeo Studio.app，PID=26297，Web Server模式，USB输出中、音频采集中、诊断为空。** 安装包版本字段0.10.2，实际服务前端包含百分比控件和0.10.2；用户当前透明度、所有草稿TOML/Lua/资源及project/applied/display/ui字节保持。没有应用其他草稿或改变播放器状态。
- 备份 target/release-0.10.2-backup-20261201-201149，旧0.10.1包保留。切换时最新draft/saved/applied=1/0/1，重启后同值。收据/页面截图 artifacts/releases/0.10.2；README/进度已更新，未提交Git。以下为历史记录。

## 2026-12-01：0.10.1 字体缺字修复与补丁版本号

- 用户报告当前歌曲作曲/人名之间出现方框。扫描当前媒体与歌词缓存实际字符，MiSans 唯一缺字为日文间隔点 ・（U+30FB）；项目已有 Noto Sans SC 可显示。另用原创示例复现了 ♪ 的缺字，前后图中两个符号均恢复正常。
- src/studio/render.rs 增加 font_for：MiSans 有字形则保持原字体，缺字时按需加载内置 Noto，全进程 OnceLock 共享。测宽/换行/省略/ink bounds 居中/栅格绘制统一选字形；字符/字号缓存保持一致。无新增依赖、无需系统字体；Noto OFL 已随包分发。
- 20 项渲染回归通过；补充带 ・ 的长文本滚动裁切用例后该项定向通过。新增测试验证确实不再是缺字长方框、间隔点居中、常用中文字形仍来自 MiSans。before/after-sample.png 为原创作曲/英文/音乐符号对比，已目视检查，见 artifacts/font-symbols。
- **用户新约定：每次小修复发布，第三位版本号 +1；不再把多次已发布修复放在一个版本。此次为 0.10.1，下次小修复为 0.10.2。** 前端/原生 npm package/lock、Tauri 配置、原生 Cargo/lock 已同步；App.vue 从前端 package.json 读取版本，移除 v0.10 硬编码。安装包 Info.plist 的 ShortVersion/BundleVersion 均为0.10.1，Chrome 只读检查实际页面 v0.10.1。
- **当前运行 App：target/releases/0.10.1/Trofeo Studio.app，PID=22148，Web Server 模式，USB 输出中、音频采集中、诊断为空。** 构建/签名/原生正常退出与帧推进验证通过，前端与CLI已构建。全部草稿 TOML/Lua/资源以及 project.zip/applied.zip/display/ui 字节精确保留，不应用未应用草稿，不改变播放器状态。
- 备份 target/release-0.10.1-backup-20261201-200532；字体修复首次切换前备份 target/font-symbols-backup-20261201-200247。临时 font-symbols-app（PID20384）已被0.10.1包替代。正式版本收据 artifacts/releases/0.10.1，字形对比 artifacts/font-symbols，CHANGELOG/README/进度已更新，未提交Git。以下为历史记录。

## 2026-12-01：歌词三组向上滚动样式已切换

- 用户要求隐藏歌名/来源、半透明背景、有译文时放第二行、三行由下向上滚动，并补充“翻译的字号小一些”。按已说明的解释实现上一句/当前句/下一句三组，每组原文＋较小译文；空间不足收为当前一组。未收到对三组解释的不同意见。
- lyrics.lua 删除 show_title/show_source/context_lines 控件和显示，新增 translation_size（默认16、下限12、自动小于原文），保留原文/强调色/译文开关/长句水平滚动/偏移。背景默认 #12121788，旧实例保留 RGB 并将 alpha 设为88；不再绘制不透明的当前句底面。0.5秒 smoothstep 向上移动、边缘淡出；暂停冻结、seek/切歌直接重定位。
- 新增 legacy-v0.10-lyrics 内置版本和迁移，只升级旧 stock 脚本、移除旧属性并改背景；自定义脚本不覆盖。13 项歌词相关测试通过（2 ignored 的外部测试本轮未重跑），含运动方向/暂停/seek、元信息隐藏、译文位置/相对字号、透明像素混合、112组主题/尺寸/状态。另9项迁移测试通过；前端构建通过。22张原创模拟图在 artifacts/lyrics-scroll，已查看当前629×143、亮/暗与中间动画帧。
- **当前 App：target/lyrics-scroll-app/release/bundle/macos/Trofeo Studio.app，PID=16240，Web Server 模式，USB 输出中、音频采集中、诊断为空。** 签名/正常退出验证通过。实际当前曲目已暂停且无匹配歌词；实时验收的 synced 断言未通过，原因是数据为 not_found，不是渲染错误。三组/译文/滚动以模拟预览与节点测试验证，未改变播放器状态，也未声称观察到实屏同步滚动。
- 切换前最新 revision=136/saved=0/applied=133；分别用禁 USB 的隔离新引擎迁移 draft 与 applied，仅 project.toml 中歌词旧属性/背景以及 components/lyrics.lua 变化，其他场景值/脚本/资源精确保留。新进程 revision=1/applied=0，未应用另外3次草稿编辑；project.zip、display/ui 字节不变。
- 备份 target/lyrics-scroll-backup-20261201-195531，含原始与升级后的 draft/applied，原 lyrics-sources App保留；收据 artifacts/lyrics-scroll/{activation-plan,live-result}.json。进度、使用文档已更新，未提交Git。下方内容为历史记录。

## 2026-12-01：多源歌词已接入并切换运行

- 用户确认采用本地缓存优先、QQ/酷狗补充、LRCLIB 兜底；QQ 确定准确 Songmid 后先查 AMLL TTML DB。已在 src/studio/lyrics/{apple,providers,ttml}.rs 实现；lyrics.rs 负责来源、缓存及按需后台调度，data.rs 补来源字段。Lua/布局/前端控件保持当前用户版本。
- Apple Music 只读 CFNetwork Cache.db（sqlite3 -readonly）和 fsCachedData，最多 160 个已索引候选 + 160 个最近文件；严格曲名/歌手/已知时长 ±2 秒匹配。不打开 Music、无需 Automation/辅助功能，不读取账户凭据、不写播放器缓存。支持 TTML 嵌套词片段、头部/行内译文及中文本地化，转换为既有行级时间轴，不增加逐字动画。
- QQ / 酷狗采用公开匿名 HTTPS 接口，解析一次进入 typed struct；QQ 同专辑优先并保留搜索顺序（相同歌名的最后一个候选可能没有有效歌词），合并译文/解码实体；酷狗按曲长拒绝短剪辑，下载 base64 LRC。AMLL 只按准确 QQ Songmid 获取 TTML。单源异常回退，纯文本继续寻找同步歌词；每源独立间隔和 Retry-After，限流不会阻塞下一家。
- lyrics-cache schema v2：旧版缓存重新匹配一次，实际来源随结果缓存；成功 30 天、全部明确无匹配 6 小时、任一源暂时失败且无结果则不写负缓存，约 5 分钟重试。Music 稍后下载歌词时每 30 秒复查本地。网络/磁盘均在后台，切歌屏蔽旧结果；模拟模式本身不联网，已应用输出继续用实时来源。
- 验证：76 项 Studio 离线回归通过（当时两个 ignored：Now Playing 实机、公开网络），随后新增只读本机缓存 ignored 测试单独执行通过（真实缓存 29 行）。QQ / 酷狗完整版本时长 / AMLL 的公开网络测试执行通过；44 项 API 检查与前端构建通过。隔离 Chrome 添加、字号、保存/应用、当前曲目本地歌词 59 行、零异常通过，USB 禁用且未改音乐播放状态。
- **当前 App：target/lyrics-sources-app/release/bundle/macos/Trofeo Studio.app，PID=8849；Web Server 模式，USB 输出中、音频采集中，歌词来源 Apple Music 本地、同步 59 行，诊断为空。** 原生签名校验通过，旧 App 正常退出；用户期间新增并应用的歌词组件保留（旧 revision=35/saved=0/applied=35，新进程 revision=1/saved=0/applied=1），未应用其他草稿。
- 切换前再次捕获最新 export；全部草稿 TOML/Lua/资源逐项相同，project.zip/applied.zip/display.json/ui.json 字节相同。备份 target/lyrics-sources-backup-20261201-193920，旧 target/lyrics-app 包保留。收据 artifacts/lyrics-sources/{activation-plan,live-result,browser-result}.json，不含 token 或歌词正文。STUDIO_README.md 已更新，未提交 Git。下方 PID、包和来源方案均为历史记录。

## 2026-12-01：播放器直读与歌词多来源调研（未改运行实现）

- 用户询问是否可直接从播放器获取歌词，并要求寻找其他平台。Music.sdef 有 track.lyrics 文本字段；已查到 Takpap/apple-music-lyrics 用只读 CFNetwork Cache.db + fsCachedData 解析 Apple Music TTML 的实现。当前媒体桥没有歌词输出，需要新适配；MusicKit 的 hasLyrics 只是是否有歌词的标志。
- 本机仅只读查询带 syllable-lyrics 的已索引响应：18 个候选，11 条响应有歌词字段；按当前曲名精确比较未命中，尚未扫所有最近文件或做完整曲目 ID/别名匹配，不能推断当前歌曲绝对没有本地缓存。没有打印歌词正文或读取账户凭据。
- 固定公开样例实测 QQ 搜索/歌词均成功（63 个 LRC 时间戳）；酷狗搜索/下载成功（候选前两个约 25/30 秒短剪辑，第三个 52 时间戳），须保留版本/时长匹配；网易云匿名搜索返回 -462，不能承诺可用。新平台测试没有转发用户实时播放信息。
- 建议缓存优先、QQ/酷狗补充、LRCLIB 兜底；AMLL 社区 TTML 库适合已知平台歌曲 ID 时获取逐词/译文。AMLL LRCLIB 兼容接口 duration 是末歌词时间而非音频总时长，不能照搬 ±2 秒规则。Musixmatch 官方 API 要 API Key，暂不优先。原始参考与样例结果在 artifacts/lyrics/source-feasibility.json。
- 本轮只做只读调研和文档记录；**运行组件仍只有 LRCLIB**，没有新增适配、重启 App、修改项目/USB 或音乐播放。当前运行状态继续以下节为准。

## 2026-12-01：歌词组件（已加入当前组件库）

- 新增 media.lyrics / lyrics.lua，可从组件库“歌词”添加并应用；四档尺寸、主题当前句底面/强调色、前后 0–2 句、长句往返滚动、同时间译文、字号/来源/歌曲信息和时间偏移。字号下限 14px；nano 优先当前句，空间不足时减少上下句，译文与较大字号经过边界测试。按媒体进度定位，暂停停止滚动，跳播重新定位；不合成逐字时间轴或自动翻译。
- 新增 src/studio/lyrics.rs，LRCLIB 后台按需查询，只发送歌名/歌手/专辑/时长。系统多歌手与来源艺名按片段匹配，曲名严格归一化匹配、已知时长 ±2 秒，避免同名错歌；先 get 再 search。行级 LRC 多时间戳、offset、空白间奏、同时间副行；纯文本/缺进度只显示文本，纯音乐/无匹配/连接失败有明确状态。
- 只有被预览或播放消费的可见歌词绑定才启动 Monitor；不在渲染线程等待网络，删除/停止消费后停止后台循环。64 首磁盘缓存 lyrics-cache，成功 30 天、无匹配 6 小时，失败约 5 分钟重试；顺序请求并遵守 Retry-After。模拟草稿自身不联网，已应用版本仍一直使用实时来源。新数据字段 media.lyrics / lyrics_status / lyrics_message / lyrics_source；SceneVm 与 CLI render 均接入。
- 实机联网测试第一次被自动审批拒绝（未明确允许发送系统曲目信息），用户随后明确回复“允许发送曲目信息并实测”，已按此授权完成；没有发送音频、音乐库或源码。今后不需为本轮已授权的同类歌词获取重复询问。
- 验证：71 项 Studio Rust 测试通过（1 ignored），含歌词 6 项解析/版本匹配/切歌清空/缓存/HTTP 限流，112 组四档×亮暗×两风格×状态边界与暂停/双向跳播；译文尺寸最终调整另跑对应定向测试通过。44 项 API 回归、Web 构建通过，隔离 Chrome 添加/默认绑定/字号/保存/应用/真实当前曲目同步歌词（72 行）/无异常通过，USB 禁用。20 张原创模拟歌词预览已检查，未改系统播放状态。
- **当前 App：target/lyrics-app/release/bundle/macos/Trofeo Studio.app，PID=94611，Web Server 模式（用户在本轮前已选择），USB 输出中、音频采集中、诊断为空。** 签名校验后正常退出原 App 并恢复当前模式/开关；不创建独立窗口，也未启动 Vite。当前库可见“歌词”，没有自动把组件放入画布或应用其他草稿。
- 只在当前草稿库补 lyrics.lua；原 source/TOML、格坐标、属性/绑定、所有旧 Lua/资源、project.zip、applied.zip、display/ui 均保留。用户的草稿与播放差异保留；进程计数重置 revision=1、saved/applied=0。备份：target/lyrics-update-backup-20261201-190655（切换时再次捕获最新草稿）；收据/预览：artifacts/lyrics/。原 runtime-modes App 保留，未提交 Git。
- 后续前端仍用 Vite 热更新，Rust/新增媒体源需增量编译；当前使用说明见 STUDIO_README.md“歌词组件”。下方 PID、模式与包路径为历史状态。

## 2026-12-01：简洁 / Web Server / Studio 三种运行模式

- 共享同一个 Engine，将 HTTP 和原生 Webview 生命周期拆开。简洁关闭监听/已有 WS，销毁窗口，释放草稿 VM 与预览 JPEG/像素缓存；Web Server 保留 HTTP 并用浏览器，销毁独立窗口；Studio HTTP 与独立窗口均开启。USB/音频/数据采集、黑屏保活与显示设置按原值继续，模式切换不应用/保存项目。
- 页面右上角和托盘“运行模式”可切换，先提交客户端未验证源码至恢复草稿；runtime.json 独立记录模式和切换时的音频/输出开关。简洁可通过托盘或重新打开 App 返回。窗口关闭改为 Web Server，真正 destroy；避免了“隐藏窗口仍占内存”。通过窗口销毁标记区分 Tauri 的自动退出请求与系统退出：两者都可能是 code=None；仅抑制自身销毁窗口产生的请求，用户退出仍关闭引擎。
- CLI serve --mode simple/webserver；--audio/--start-output 可无页面恢复开关；--no-usb 对全部模式生效。纯后端首次可自动验证/应用初始项目，已有 applied.zip 优先，待应用草稿不抢占播放。CLI 无原生窗口宿主时 Studio 选项禁用，可退出后以 --mode webserver 返回。直接 CLI 简洁启动不创建 WebKit；原生切换销毁 WebContent 后 macOS 可能缓存 GPU/Networking 辅助进程，不宣称全部 WebKit 帮助进程立即退出。
- 验证：63 项既有 Studio Rust 测试（1 ignored）、新增三模式往返 Rust 测试、23 项前端与构建、44 项 API 回归、14 项模式集成检查通过；隔离 Chrome 验证选择入口、CLI Studio 禁用、简洁页面/编辑器释放/HTTP URL 移除/零异常，以及窗口重建后的面板控制入口。原生实机 Studio→Web Server→简洁→Studio，PID 保持、窗口 1→0→0→1，HTTP 关闭，最终该轮简洁 5 秒帧增 63，USB/音频正常，草稿/播放/保存 ZIP 及 UI/显示保持。
- 实机 WebContent 页面进程已退出，5 秒时 GPU/Networking 仍缓存；App+WebKit RSS 采样见收据，属于单次进程采样，非稳定内存基准。详细证据：artifacts/runtime-modes/live-result.json、browser-result.json；截图同目录。模式启动/认证数据未写入公开收据。
- 新包 target/runtime-modes-app/release/bundle/macos/Trofeo Studio.app 已独立构建和签名；**当前 App PID=83372，Studio 模式，USB 输出中、音频采集中、诊断为空；无常驻 Vite。** 最终 macOS Quit 正常退出、移除 instance.json 并重开恢复的检查通过；新增 RunEvent::Exit 清理以覆盖系统 applicationWillTerminate 直接退出路径。原 CLI/Vite 已退出，最新草稿与已应用版本的差异保留，project.zip 未重写；进程计数重置 revision=1、saved=0、applied=0。
- 备份：target/runtime-modes-update-backup-20261201-170838；其中 quit-check-draft.zip 是最终退出检查前最新草稿，避免沿用较早备份覆盖用户期间编辑。收据 final_engine_pid 为当前进程，engine_pid 为模式往返实测时进程；这是两次验证，不能误读为模式切换重启了引擎。旧包及各次数据备份保留，未提交 Git。
- 下一步 Vue/CSS 仍用 npm --prefix studio-web run dev（先切到 Web Server/Studio）；需要省内存时在终端结束 Vite 开发服务，该外部开发进程不由 App 管理。下方 CLI/PID 状态为历史记录，以本节及最终补记为准。

## 2026-12-01：组件内部主题与 Agent 改进（当前 CLI 开发引擎）

- 用户要求主题进入组件内部，并为 Agent 加右上角 Logo、减少状态上方留白、改善层次；允许随时切换开发 USB。实际调用 Kimi Code 2.3.2 与 Gemini（agy / gemini-4-hydrogen-high）讨论需求；未外发源码/截图/真实项目。原源码评审调用被自动审批拒绝，已用空白目录纯需求讨论完成，建议及取舍在 artifacts/theme-interiors/。
- 新增少量派生角色 secondary/surface/border/radius，内部微染色表面、主副图形色与中性文字，补齐圆环缺省轨道；CPU/内存/频谱/天气/音乐同步。Agent 状态位于标题下方，任务分区、项目及底部信息按空间排版，右上角离线 Logo；官方原资源及来源见 studio-assets/agents/README.md。未知来源用终端标记，运行时不联网取图。
- 63 项 Studio Rust 测试（1 ignored），覆盖 120 组 Agent 尺寸/来源/风格/亮暗边界、颜色角色和保留定制脚本；44 项 API、38 项主题 API 通过。四配色×两风格同布局前后 PNG 已检查，最后天气云色调整另有 WMO 定向回归通过。真实浏览器开发页连接/实时帧/无 gap 填色/无异常检查通过。
- 切换前发现旧 App PID=87901 已退出，未确认退出原因；先备份完整数据，再启动 release CLI 开发引擎，避免重复打 App 包。**当前后端 PID=11583，路径 target/release/trofeo-studio，工具会话 88509；前端 PID=12368，http://127.0.0.1:5173/，会话 55739。** 两个服务均保持运行，已打开认证后的开发页；原生包内不含本轮内容。
- 当前 7 组件草稿与原播放的 TOML 恰好相同，完整保留布局/属性/绑定，仅替换 6 个视觉脚本。自定义 animated=true / 128 条频谱只改两处颜色表达式，逆替换可还原原脚本；project.zip、display.json、ui.json 未改。revision/applied=2、saved=0，实时/音频采集中/USB 输出中，帧推进、诊断为空。
- 备份：target/theme-interiors-update-backup-20261201-160511；live-result.json、live-lcd.png 及主题对照在 artifacts/theme-interiors/；真实开发页截图在忽略目录 target/theme-interiors-preview/current-dev.png。旧 App 保留；若回滚需停止 CLI，并配套恢复旧数据/脚本，避免旧引擎缺少内置 Logo。没有提交 Git。
- 继续开发使用 Vite 热更新；Rust 改动需增量编译并重启 CLI/前端，Lua/TOML 走原验证/应用流程。后续以本段为当前状态，下方 App 路径与 PID 均为历史记录。

## 2026-12-01：轻量网格提示与前端开发模式（已启动）

- 用户反馈 Studio 的 gap 色带盖住组件，且反复编译打包不便。已删除 CanvasEditor 的 gutter 填色，细线强度从 25% 降至 10%，坐标改淡灰；真实网格间隔/屏幕边距不变。
- 新增 studio-web/dev.mjs，npm --prefix studio-web run dev 读取现有引擎发现文件、运行 127.0.0.1:5173 Vite 开发页并自动认证打开。API/实时帧走本地代理，保留后端 Host/认证/Origin 校验，只改写本开发页面的合法 Origin；不将凭据打印到控制台。页面有“开发模式 · 热更新”标识，studio-app 增加 dev:web 等价入口。
- 23 项前端测试/类型检查/生产构建、12 项独立 Chrome 开发模式检查通过：代理会话与来源限制、实时帧、无填色、约 10% 细线、CSS 保存后无需刷新且项目 revision 保留、无异常、USB 禁用。当前真实开发页面连接与实时预览亦已核验；截图在忽略目录 target/dev-mode-preview/current-dev.png，结果在 artifacts/dev-mode/。
- 开发前端已运行并打开：http://127.0.0.1:5173/（工具会话 43053）；原 native 引擎 App 仍是 target/grid-spacing-app/...，PID=87901，USB 正常。现场 revision=4、saved=0、applied=3，用户期间已自行应用并继续编辑；本次没有修改项目/开关或重启 App。
- 后续前端界面修改默认使用当前 Vite 页面热更新，不应为 Vue/CSS 修改反复编译/打包/切换 App。原生 App 自带的嵌入页面仍是上次构建内容，最新网格提示在开发页面生效；发行时再打包。Rust 引擎改动仍须增量编译，但可运行 CLI 无需 App bundle；引擎重启后重启 dev 命令读取新端口/会话。Lua/TOML 用源码面板验证/应用或 --project 文件检测；用法已写 STUDIO_README.md。
- 当前开发页共用真实项目与 USB，保存/应用作用相同；独立开发目录可用 TROFEO_STUDIO_DATA 配合 --demo --no-usb。没有增加依赖、未提交 Git。

## 2026-12-01：手机图标式网格间隔与四周边距（已启用）

- 用户要求逻辑上相邻的组件自然分隔，屏幕边缘也留白。逻辑 gap 同时定义组件间隔与屏幕四周边距，预设和新项目默认 8px；同一组件跨多格时内部连续。前后端轴计算、吸附/移动/缩放、放置、格坐标、旋转及标尺/留白覆盖同步更新。进阶像素逻辑保留，旧逻辑 gap=0 继续表示无网格留白。
- 逻辑模式使用实际留白后尺寸排版；简约磁贴不再叠加 3px 风格内缩。自动信息档位以逻辑跨度对应的尺寸判断，避免因 8px 留白使 CPU/内存仪表降档；显式选择的档位保持。
- 60 项 Studio Rust 测试（1 ignored）、23 项前端测试及构建、18 项隔离功能、44 项 API、最终 11 项独立 Chrome 交互通过；像素测试覆盖无主题/macOS/简约磁贴的相邻缝隙和四周 8px，模型测试覆盖三档/竖向/持久化，前端覆盖拖动/缩放/旋转和信息档位。预览已目视检查，见 artifacts/grid-spacing/。
- 当前 App：target/grid-spacing-app/release/bundle/macos/Trofeo Studio.app（PID=87901），已签名并切换；USB/实时/音频恢复，原播放快照保留。
- 当前草稿已由用户改为 48×12，切换后仅把 gap 从 0 改为 8，保留原格坐标/跨度/属性/绑定/脚本；全部组件在 8px 屏幕边距内，revision=2、saved/applied=0，无诊断。播放仍为进阶模式，applied.zip 和 project.zip 逐字节不变；未替用户把其他草稿布局变化上屏，点击“应用到屏幕”即可播放当前小格版本。既有音乐/频谱重叠布局亦保留。
- 备份：target/grid-spacing-update-backup-20261201-145909；收据：artifacts/grid-spacing/activation-result.json、live-result.json（标明仅更新草稿间隔）；ZIP：target/Trofeo_Studio_0.10.0_grid-spacing_macOS_arm64.zip。旧包保留；用户的开发阶段 USB 切换授权持续有效，未提交 Git。

## 2026-12-01：统一底色“简约磁贴”（已上屏）

- 用户要求将方形统一底色风格命名为“简约磁贴”。已删除 Metro 按组件序号分配四色背景的逻辑，全部卡片使用所选色板的 card；保留直角、3px 内缩、语义强调/状态色，文字/强调/状态色按底色保持可读对比，渐变收为纯 accent。UI 和 Zen 搭配名称同步；内部 style=metro 保留旧项目兼容。
- 57 项 Studio Rust 测试（1 ignored）、21 项前端测试与构建、38 项隔离主题 API、10 项独立 Chrome 交互全部通过；统一背景/直角边界有像素测试。亮暗 LCD 与编辑器截图已检查，均在 artifacts/simple-tiles/。
- 当前 App：target/simple-tiles-app/release/bundle/macos/Trofeo Studio.app（PID=80383）；签名校验后正常切换，USB/实时/音频已恢复；已沿用当前 Catppuccin Mocha 配色将简约磁贴应用到 LCD。
- 检查到草稿与播放有两处 x 位置不同。仅给原播放快照修改 theme.style 并应用，再还原带相同新风格的原草稿，保留待应用的位置差异；脚本/资源/布局/绑定、UI/显示设置和 project.zip 均保持。revision=3、applied=2、saved=0，帧推进、诊断为空；尚未替用户保存或应用其他草稿变化。
- 备份：target/simple-tiles-update-backup-20261201-143352；收据：artifacts/simple-tiles/activation-result.json（切换阶段仍保留原快照）和 live-result.json（风格上屏后）；ZIP：target/Trofeo_Studio_0.10.0_simple-tiles_macOS_arm64.zip。旧包保留，未提交 Git；开发阶段 USB 切换授权继续有效。

## 2026-12-01：选择小格回退进阶（已修复并切换）

- 根因：logicalGrid 对 Vue reactive 场景执行 structuredClone，实际页面抛 DataCloneError；纯对象测试未覆盖。改用既有 JSON 场景复制方式，预览与原场景隔离；密度下拉框在确认期间显示待换算档位，取消恢复原档位。
- 21 项前端测试/构建、17 项隔离功能检查通过。独立临时 Chrome 交互 10 项通过：确认前轮询不回退、取消不修改场景、确认 48×12、保存刷新保留、属性/绑定保留、LCD 亮暗入口、无异常/USB 禁用。已检查实际页面截图；结果与截图在 artifacts/grid-fix/。此前 LCD 主题入口的点击待验项已在本轮补齐，系统外观联动等其余待验项仍按原记录。
- 当前 App：target/grid-fix-app/release/bundle/macos/Trofeo Studio.app（PID=77787）；已构建签名并正常切换，实时/音频/USB 恢复，7 组件 scene/source/scripts、UI/显示设置和 applied.zip 不变，帧推进、无诊断。未替用户确认网格换算或应用草稿，保存/应用快照与草稿的差异保留。
- 回滚备份：target/grid-update-backup-20261201-142621；旧包保留；ZIP：target/Trofeo_Studio_0.10.0_grid-fix_macOS_arm64.zip；收据：artifacts/grid-fix/activation-result.json。
- 开发阶段随时切换 USB 的用户授权继续有效。正常退出通过系统 App 退出请求完成，再以实际进程退出检查继续启动；未强制结束进程。未提交 Git。

## 2026-12-01：LCD 组件主题入口（已切换新版）

- 用户澄清顶部亮色／暗色皮肤应控制 LCD 组件。顶部已改为项目级原始／亮色／暗色、过滤配色、macOS／Metro 风格；连接 scene.theme，预览后由既有应用流程输出。Studio 外观只保留独立系统／明亮／暗黑入口。
- 20 项前端与构建、38 项隔离主题检查通过；亮暗渲染 PNG 已检查，浏览器实际交互仍待补验。
- 当前 App：target/lcd-theme-app/release/bundle/macos/Trofeo Studio.app（PID=67688）；Tauri release 构建、独立 bundle 与签名校验完成，运行服务已提供本轮前端。正常退出旧 App 后切换，恢复实时、音频与 USB 输出，7 组件 scene/source/scripts、UI/显示设置不变，applied.zip 逐字节相同，帧持续推进，诊断为空。无新增迁移；进程重启后 revision/saved/applied 重置为 1。
- 用户授权：当前处于开发阶段，可以随时切换 USB 输出；后续开发切换可直接暂停和恢复输出，无需逐次确认。此授权覆盖原需求文档的 App/USB 不干扰约束。
- 回滚备份：target/lcd-theme-update-backup-20261201-134156；旧 App 原包保留。交付 ZIP：target/Trofeo_Studio_0.10.0_LCD-themes_macOS_arm64.zip。
- 收据：artifacts/v0.10/lcd-theme-controls-result.json、artifacts/v0.10/activation-result.json；说明同步至 THEME_REPORT.md、STUDIO_README.md。未提交 Git。

## 2026-12-01：天气字号与默认灰色提亮（已热更新）

- 天气辅助文字下限 14px；normal 常用湿度/风速 16px，来源 14px；large 湿度/风速 18px，来源/日期/日出日落 16px。240×141 的 normal 信息行重新排布，开启次日预报时也不重叠；nano 改为城市、温度两行，保留可读字号。
- 默认辅助灰 #8A8A96/#6F7D90 提亮为 #B8B8C2；较暗状态/频谱灰为 #A8A8B4。Lua 优先遵循项目主题的 muted 色，源码中的 macOS Dark muted 同步提亮；其他终端方案原色值保留。
- 已备份后在当前 App 热更新、保存并应用至 revision=3，PID=56493 未变，USB 继续输出；7 组件布局、属性和绑定、原 TOML、显示/音频设置不变。定制频谱只改灰色，animated=true 与 128 条行为保留。
- 78 项 Rust 库测试（2 ignored）、20 项前端测试、44 项隔离 API 检查通过，CLI/Web 构建通过。四档及实际尺寸对比 PNG 在 artifacts/readability/，实际前后预览/回滚数据在 target/readability-update-backup-20261201-131030。未重启 App、未提交 Git。

## 2026-12-01：黑屏 Logo 保活修复（已切换修正版）

- 根因是黑帧只发一次，LY 固件停帧数秒后回退 Logo；改为每 500ms 重发缓存纯黑 JPEG，无额外渲染/编码。
- 76 项库测试、44 项隔离 API、CLI/原生 check 通过；用户批准的正式引擎实机测试中，手动/定时各 10 秒持续纯黑，用户确认无 Logo且原画面恢复。
- 经用户同意已正常退出原 0.8.0 App，启动 target/blackout-fix-app 下的独立 0.10.0 修正版（PID=56493）；恢复实时/音频开关和 USB 输出，7 组件几何及既有绑定、display、applied.zip 保留。草稿默认脚本/Agent 输入有已告知的迁移，未自动应用到屏幕；原 App 与升级前数据备份保留。详见 BLACKOUT_FIX_REPORT.md。

## 2026-12-01：Liquid Glass 独立技术验证（未进入正式版本）

- examples/liquid_glass.rs 比较渐变高光、逐帧全尺寸模糊、低分辨率缓存模糊，未改正式渲染入口、未接 USB。
- release 每方案 60 帧，缓存方案渲染+JPEG 平均 15.07ms，完整模糊 56.75ms；quality 88 的缓存帧为 100,854 字节。PNG/JPEG 对照和原始统计在 artifacts/liquid-glass/。
- 结论“可行但需降级”：推荐固定背景缓存近似，真实 LCD 效果待单独验证，是否立项由用户决定。详见 LIQUID_GLASS_REPORT.md。

## 2026-12-01：Studio v0.10 双主题与卡片风格

- Studio 跟随系统/亮/暗，ui.json 独立持久化；集中 UI tokens、CodeMirror 与画布选择态。
- 16 套本地共享色板（14 个终端方案/变体及 macOS 亮暗），正式 macOS 圆角与 Metro 磁贴平级，项目切换保留布局/绑定，Zen 五套搭配。Metro 文字/告警对比度已验证。
- 验证：完整 Rust 155 passed / 15 ignored，最终主题测试 2 项与前端 20 项通过；32 组合在内的隔离 API 38 项通过，CLI、Web 构建及原生 App cargo check 通过，四张渲染截图已检查。未启动 App/USB，未安装或发布；UI 实际交互因浏览器宿主不可用待补验。详见 THEME_REPORT.md。

## 2026-12-01：Studio v0.9 组件与逻辑网格

- 天气 WMO 矢量图标、五日预报与日出日落；独立月历和模拟表盘四档组件。
- 项目持久化四向旋转，90/270 交换逻辑宽高与网格行列，USB JPEG 前旋转；编辑与 PNG 预览使用逻辑画布。
- 新项目默认 24×6 逻辑网格，48×12、12×3 可选；TOML 只存格坐标与跨度。像素进阶模式完整保留，旧项目不自动改布局；切换预览影响、确认后备份到 pre-logical ZIP，项目仍需用户保存。
- 验证：153 项 Rust、18 项前端、44 项原 API、17 项新功能检查通过；四档快照已检查。浏览器宿主不可用，UI 点击/显示检查与 USB 四方向实测单列待验，未碰真实项目或运行中的 App。详见 FEATURE_REPORT.md。

## 2026-12-01：Studio v0.8 Agent Hook

- 核验五种 Agent 日志适配、CLI、配置生成与 UI/API；修复 tool_use_id 关联授权等待，支持异步问答工具。接收端保持被动、不输出审批决定。
- 验证：149 项 Rust 测试通过、15 ignored；16 项前端、44 项隔离 API、53 项 Hook CLI 检查通过，前端生产构建与 CLI 编译通过。硬件专用测试保留断言、显式 ignored；JPEG 性能检查并行偶发越界，串行通过。
- 配置仅生成至临时目录；未触碰真实项目/客户端配置，未重启 App 或接入 USB。真实客户端启用 Hook 和跨平台包仍需人工验证。详见 CODEX_REPORT.md。

# HANDOFF — Trofeo Vision LCD 副屏项目

## 2026-11-30：Studio v0.7.1 定时黑屏及重叠优先级

- “面板控制”新增“启用定时关闭屏幕”，独立的开始/结束时间；默认关闭，初始时段 23:00–08:00。保留原有默认开启的定时亮度和用户设置。菜单栏新增对应定时黑屏开关，Web 与菜单状态同步。
- 用户最终确认的规则：**两项可同时启用，允许时段重叠，重叠期间黑屏优先**。黑屏结束后，仍在定时亮度时段则恢复定时亮度，否则恢复常规亮度；手动黑屏保持，不自动启动已停止的输出。按电脑本地时间、开始包含/结束不包含，支持跨午夜。
- `display.json` 新增 `off_schedule`（enabled/start_minute/end_minute）；旧配置默认补齐关闭。POST `/api/v1/display` 支持部分更新、校验与保存，设置不修改手动 screen_off 标记或项目布局。API view 新增 off_schedule_active/effective_screen_off，实际亮度黑屏时显示 0%；schedule_active 表示亮度时段，重叠时仍可为 true，由黑屏优先覆盖。
- USB 根据当前手动/定时黑屏合成状态发送黑帧，并区分“已黑屏”和“定时黑屏”；同一黑帧不重复发送但状态来源可更新。媒体/天气消费及播放渲染判断采用实际黑屏状态，结束后恢复播放。软件黑屏仍保留背光。
- 验证：57 项 Rust 测试通过（真实音频/媒体 2 项 ignored）、16 项前端测试、39 项隔离 API 检查通过。覆盖两项重叠、午夜/边界、亮度恢复、手动黑屏保持、旧配置、无效更新原子拒绝及定时配置重启持久化。Web 验证两项同时启用、黑屏时间校验、保存重开与 0% 状态，无 console error。
- 实际 App 已重开为 v0.7.1，恢复音频采集和 USB 输出。实机验证重叠黑帧 ACK、时段结束后恢复 25%/100%、手动黑屏优先及设置不唤醒停止输出；测试后恢复原有设置，定时黑屏保持默认关闭。7 个组件、项目源文件、Lua 和 applied.zip SHA256 与升级前一致，未自动应用草稿。
- App：`target/studio-app/release/bundle/macos/Trofeo Studio.app`；包：`target/Trofeo_Studio_0.7.1_macOS_arm64.zip`。生产构建、严格签名校验及前端嵌入一致性验证通过；说明见 `STUDIO_README.md`。

## 2026-11-30：Studio v0.7 面板控制、定时亮度与刷新频率

- 编辑器底部新增“面板控制”，菜单栏“面板控制…”打开同一面板，集中配置黑屏、常规软件亮度（1–100%）、定时亮度、目标刷新频率及空闲降帧。表单保存后立即生效，不应用或修改项目布局。
- 默认启用每天 **23:00 至次日 08:00、25% 亮度**，按电脑本地时间计算，开始包含、结束不包含，支持跨午夜。时段内定时值优先，结束或关闭定时后恢复常规亮度；修改常规值不覆盖定时值。App 运行期间执行，隐藏窗口仍有效；不启动已停止输出、不唤醒黑屏。黑屏与软件亮度仍只调整像素，背光不变。
- `display.json` 增加 `schedule`（enabled/start_minute/end_minute/brightness）、`refresh_fps`（null 跟随项目，1–30 全局覆盖）、`adaptive_refresh`（默认 true）。旧配置保留黑屏/常规亮度并补齐默认值。设置独立于草稿、项目 ZIP 与 applied.zip；认证 `/api/v1/display` 支持部分更新、校验后原子合并。`--no-usb` 允许保存亮度/刷新设置，继续禁止黑屏和启用输出。
- 刷新设置同时控制预览及播放的目标帧率；跟随项目沿用 active_fps/idle_fps，空闲降帧启用时取目标与项目 idle_fps 较小值。修正等待不足 10ms 时提前结束导致低帧率偏快的问题，设置变化可中断旧帧等待。USB 发送前校验实际生效亮度，避免定时边界继续发送旧亮度帧；实际速率受渲染/USB 限制。
- 菜单栏保留黑屏和常规亮度快捷项，新增定时开关及当前时段标签；每秒同步 Web 修改后的设置。表单打开时读取最新设置，防止用旧状态覆盖菜单修改。相同开始/结束时间和无效数值禁止保存。
- 验证：55 项 Rust 测试通过（真实音频/媒体 2 项 ignored）、15 项前端测试、35 项隔离 API 检查通过；覆盖跨午夜和 23:00/08:00 边界、恢复常规亮度、旧配置兼容、原子校验、刷新策略及持久化。Web 页面验证默认值、时间校验、保存重新打开和布局，无 console error。
- 实际 macOS App 已重开为 v0.7，恢复实时数据、音频采集和 USB 输出。已验证定时 25%/关闭后 100% 的 USB 输出、黑屏 ACK 与恢复；固定 1/12 FPS 在 2.2 秒内分别产生 frame_seq 增量 4/52（草稿和播放各占一帧）。测试后恢复默认定时、跟随项目与空闲降帧。用户 7 个组件、源文件和 Lua 与升级前一致，applied.zip SHA256 不变，未自动应用草稿。
- App：`target/studio-app/release/bundle/macos/Trofeo Studio.app`；包：`target/Trofeo_Studio_0.7.0_macOS_arm64.zip`。CLI/App 生产构建、严格签名及嵌入前端一致性检查通过，详细用法见 `STUDIO_README.md`。

## 2026-11-30：Studio v0.6 字体、状态色、屏幕控制、封面、天气与时钟

- 默认 LCD 渲染和 Web 编辑器均使用原始 MiSans Regular（Version 4.009，SHA256 9c120f0a849bc0aa5048daae2a3c0f6eecd828b5b33fce682a9622833f5feea6），来自本机已安装字体。官方 MiSans 许可 PDF、版权说明随 App 打包，页脚标注字体。原 Noto 资源保留用于历史记录。
- Rust text 新增 height + valign=middle，以实际字形 ink bounds 对齐水平/垂直中心；CPU/MEM 环心数值修正。auto_color 默认 true，70% 起黄、90% 起红，关闭后使用 accent；CPU 各核条按各自占用率变色。属性新增可选 label，UI 显示中文开关；内存按已用比例而非系统 pressure。
- 菜单栏新增“关闭屏幕（黑屏）”勾选项和“屏幕亮度（软件）”25/50/75/100%。发送一次黑帧后保持，取消后恢复已应用画面；保留“停止输出”释放 USB。新增 display.json 设置持久化和认证 POST /api/v1/display；--no-usb 禁止控制。未发现确认可用的 LY 背光断电指令，黑屏仍有背光。实际 USB 已验证 50% 帧发送、黑帧 ACK、恢复 100% 与输出中，未更改已应用快照。
- 音乐新增 show_cover（默认 true，normal/large）及 media.cover image 默认源：左封面、右文字，保留作者/专辑双列和放大时间；缺失时唱片占位图。macOS 去掉 no-artwork，并以最大 8MiB 事件读取；原图最多 4MiB、4096px，后台归一为最多 256px 的 JPEG data URI 并缓存；渲染只解码内嵌 PNG/JPEG、限制最多 8 张运行时封面缓存。Windows 增加 SMTC Thumbnail 读取；Linux 支持 MPRIS file:// 封面，HTTP 封面不下载。Windows/Linux 未实机验证；本机真实网易云曲目/封面仍未完成联调，示例封面和状态显示已验证。
- 新 weather.current Lua 组件：默认城市上海，可改城市中英文名，最多 8 城市；默认 weather.locations 数组按城市匹配，四档密度，温度/天气/湿度/风速及 Open-Meteo 来源。系统 curl 后台请求，10 分钟刷新、失败 1 分钟重试，过期保留数据并标记状态。请求连接超时 10 秒、总超时 15 秒（原 3/5 秒在当前代理链路不足），不阻塞渲染；本机通过实际后台组件读取到上海天气。仅实时消费者需要时启动；模拟数据不联网。
- clock.card 新增 inline（默认 false，中文“时间与日期同行”），同排左时间/右日期，nano 紧凑月日；旧上下布局默认保留。
- 迁移只匹配原样内置脚本，涵盖旧 v0.2/v0.3（没有 default_binding）及 v0.5/0.5.1；保留自定义 Lua，音乐新增 cover=@default 绑定；补充天气脚本。实际用户项目为旧脚本，已精确验证后热更新 CPU/MEM/clock 三个默认定义，已有位置、大小和绑定不变；新开关当前 App 可用。
- 验证：53 项 Rust 测试通过（真实音频/媒体 2 项 ignored），13 项前端测试、31 项隔离 API 检查通过；CLI、App 构建、严格 codesign 验证及嵌入前端一致性检查通过。
- 当前 App 已重开为 v0.6，恢复实时模式、音频采集和 USB 输出。用户有未应用的布局草稿，已保存并保留；**未把草稿自动应用到屏幕，applied.zip 继续原样**。要让草稿布局/新版组件样式上屏，由用户点击“应用到屏幕”。天气组件在左侧库提供，不自动占用用户画布位置。
- 已验证 MiSans 页面实际加载、黄色/红色与关闭恢复强调色、环心居中、示例封面、日期同行、天气城市设置及真实天气；无页面 console error。Windows/Linux 硬件及天气 curl 环境未实机验证。菜单栏 AX 检查超时，屏幕控制已通过实际服务/API到 USB 验证。
- App 路径：target/studio-app/release/bundle/macos/Trofeo Studio.app；包：target/Trofeo_Studio_0.6.0_macOS_arm64.zip。完整用法见 STUDIO_README.md。


## 2026-11-30：Studio v0.5.1 长文本滚动与音乐布局

- 正在播放组件的长歌名、歌手、专辑、播放器名按真实字体宽度往返滚动，两端各停 2 秒、默认 32px/s；短文本静止，元数据改变复位。新增 scroll_text / scroll_speed / scroll_pause 属性。
- mini / normal / large 的歌手与专辑改为同行左右两列；隐藏专辑时歌手占满。normal 时间字号由 9px 提至 18px，large 由 12px 提至 28px，进度条上移；nano 继续只显示状态点和曲名。
- Rust text 节点新增可选 overflow=marquee、scroll_elapsed、scroll_speed、scroll_pause；在文字列宽内精确裁切，保留透明度及叠加。普通文本继续省略或换行；Lua 声明 animated=true 并管理独立实例计时。
- 只替换与 legacy-v0.5/components/now_playing.lua 完全相同的默认脚本，自定义脚本保留。布局和资源不变。
- 23 项 Studio Rust 测试通过、1 项真实媒体测试 ignored；新增验证双端停留/往返、中文裁切、短名称静止、换歌复位、同行双列与时钟字号、默认脚本升级保留自定义。26 项隔离 API 检查、前端类型/生产构建、CLI/App 构建与签名校验通过；四档隔离预览确认长文本末尾可见、两列和放大时间，无 console error。
- 已保存用户最新草稿并重开 App v0.5.1，恢复实时数据、音频采集和 USB 输出。实际草稿与已应用布局逐字节相同，仅 now_playing.lua 为原始 v0.5 → 新版本，确认后仅应用该脚本更新并保存；上屏输出中。保留所有位置、尺寸、绑定和其他脚本。
- App：target/studio-app/release/bundle/macos/Trofeo Studio.app；包：target/Trofeo_Studio_0.5.1_macOS_arm64.zip。


## 2026-11-30：Studio v0.5 正在播放组件

- 新增 Lua 组件 `media.now_playing`：歌名、歌手、专辑、播放器、播放/暂停状态、进度和时长，支持 nano / mini / normal / large、强调色、隐藏专辑/进度、透明背景及叠加。组件输入自动绑定 `media.*`，模拟数据明确标记为示例。
- `src/studio/now_playing/` 为后台系统媒体采集：macOS 使用固定版本 `mediaremote-adapter`（源码和 BSD 许可位于 `vendor/mediaremote-adapter`）；Windows 使用 SMTC；Linux 使用 MPRIS/playerctl。macOS 在 build.rs 编译并内嵌桥接库和 Perl 脚本，无需用户安装开发工具。运行时只有 read-only stream，不发播放器控制命令。
- 单独线程和持久事件流避免阻塞渲染/按帧启动进程；暂停停止推进、空会话清空、未知时间为 null、断开退避重连。只有实际预览/输出消费媒体绑定时才启动采集。macOS 使用私有 API，OS 升级后需复验。
- 网易云走系统 Now Playing，未接账号或云端服务。**本机只验证了桥接启动、空会话与退出；上游临时曲目自检返回 4，尚未确认真实网易云曲目可读。** 原样 CMake 构建和项目 build.rs 构建均如此，未修改系统权限或控制用户播放器。Windows/Linux 采集未在实机运行。
- 已有项目在启动/导入时只补充缺少的组件脚本，保留布局/定制脚本；文件名冲突另选名称、相同组件 ID 不重复；启动迁移前备份 `backups/pre-upgrade-*.zip`。已保存项目和已应用快照不参与迁移。
- 歌词本轮仅讨论方案，未实现：可独立歌词源+系统时间轴；准确版本匹配和逐字歌词优先加入网易云歌曲 ID 适配。
- 验证：41 项 Rust 测试通过，2 项 ignored（另单独运行媒体桥启动/空会话/退出测试通过）；13 项前端测试、26 项隔离 API 检查通过。页面验证默认媒体绑定、模拟歌曲和进度、large 布局、透明背景及切换实时后的清空，无 console error。前端生产构建、CLI 和 App 构建通过，App codesign 严格校验及前端嵌入一致性检查通过。
- App v0.5.0：`target/studio-app/release/bundle/macos/Trofeo Studio.app`；压缩包 `target/Trofeo_Studio_0.5.0_macOS_arm64.zip`。用户原 App/草稿/输出未被重启或修改；保存草稿并完整退出重开后加载新版。






## 2026-11-30：Studio v0.4 默认数据绑定与铺满网格

- 输入描述符新增 `default_binding`，内置 CPU/内存/时钟/频谱/Kimi Agent 均有推荐默认源。实例绑定值 `@default` 表示使用默认源，新组件自动使用；数据页增加默认选项和“使用默认绑定”。缺省绑定仍为未绑定，旧手动选择及播放快照保持原有含义。旧内置 Lua 脚本通过匹配输入类型和单位获得推荐选项，定制脚本可声明自己的默认源。
- `[canvas.grid]` 新增 `fit`，默认 false 兼容旧方格。勾选“铺满画布”按目标密度取最近行列数，横纵分别均分余边并对齐整数像素；大 80px/零间距为 24×6，每格 80×77。推荐中等 40px/间距 8px/fit=true，为 40×10，每格约 40.2×39，右侧和底部余边都是 0。
- 网格 SVG、位置/尺寸吸附、拖动、多选、方向键、缩放、自动放置和 Rust 校验共用相同行列边界规则；实际格子最多相差 1px。组件仍为矩形，间距及图层叠加继续支持。
- 验证：35 项 Rust 测试通过（真实音频采集 1 项 ignored）、13 项前端测试、24 项 API 检查；页面已确认新 CPU 默认绑定有数据、未绑定可选、一键恢复、80×77 格子、40px+8px 的零余边，以及 Y=308/H=154 的组件精确到达第 462px。控制台无 error。
- CLI、App 的前端嵌入版本一致；App v0.4.0 构建及 codesign 验证通过。
- 新包：`target/Trofeo_Studio_0.4.0_macOS_arm64.zip`。保留用户当前编辑窗口和正在输出的服务，保存草稿并退出重启 App 后启用新版本。

## 2026-11-30：Studio v0.3.1 网格档位修订

- 按用户要求调整为密集 20px、中等 40px、大网格 80px。自定义边长和格间距的规则保持兼容，已有项目不会自动改变网格尺寸。
- 8 项网格回归测试、前端类型与生产构建、App 构建及签名检查通过；CLI 和 App 均嵌入最新前端。用户仍在编辑的窗口保持运行，保存草稿并重启后显示新档位。
- 包：`target/Trofeo_Studio_0.3.1_macOS_arm64.zip`。

## 2026-11-30：Studio v0.3 网格密度与间距

- 网格密度预设：密集 20px、中等 40px、大网格 80px；工具栏“网格设置”支持自定义格子边长 8–256px（不超过画布短边）和格间距 0–64px，整次调整可撤销。
- `[canvas.grid]` 新增可选 `gap`，默认 0，兼容 v0.2 项目及已应用快照。位置按 size+gap 吸附，N 格组件尺寸为 N×(size+gap)−gap；拖动、缩放、键盘、数值输入、自动放置、边缘限制和可视化网格使用同一规则。
- 组件库显示吸附后的实际尺寸，属性面板正确显示跨格数量；纯移动保留显式尺寸档位。
- 设置面板先编辑参数，再“应用网格”一次提交，避免逐次输入导致组件反复缩放；支持显示当前行列数和间距。
- 验证：32 项 Rust 测试通过（真实音频采集 1 项 ignored）、8 项网格测试、22 项 API 检查；页面已验证中等/大网格、12px 间距、自定义 37px+8px、撤销和无 console error。
- 实际 macOS App 已升级 v0.3，网格设置面板已打开；用户最新草稿（包括脚本和资源）逐文件一致，保存版本与已应用快照逐字节一致。已恢复原来的模拟模式、音频采集开关和 USB 输出（输出中）。
- 包：`target/Trofeo_Studio_0.3.0_macOS_arm64.zip`，使用说明 `STUDIO_README.md`。

## 2026-11-30：Studio v0.2 网格与组件尺寸

- 继续使用 Lua + Rust 渲染；未引入 CSS/DOM 组件渲染。
- 画布持久化 `[canvas.grid] enabled=true, size=20`，可切换 10/20/40px，网格显示独立开关。拖动、矩形缩放、输入数值、方向键与多选操作按网格约束，限制在画布内。
- 四档默认尺寸：nano 80×40、mini 160×80、normal 320×160、large 480×320；Lua 获得 `ctx.variant` 并按档位改变信息密度，描述符可通过 `sizes` 自定义四档尺寸。
- 实例公共 `background`（RGBA）、`opacity`、`variant` 与图层顺序同步到 TOML；Lua 描述符 `default_background` 交由 Rust 绘制，支持透明背景、整体透明度、置顶/置底与简单叠加。
- 旧草稿启动/导入时转换；启动先保存 `backups/pre-grid-*.zip`。只有与 v0.1 原始脚本完全一致的内置组件会被替换，自定义 Lua 保留。`applied.zip` 不参与转换。
- 已用用户原项目的隔离副本和实际 App 验证：保留 5 个组件；实际 App 已升级 v0.2，USB 输出恢复“输出中”；已应用快照与升级前逐字节相同，转换后的草稿暂未保存或应用。
- 验证：31 项 Rust 测试通过（真实音频采集 1 项 ignored）、4 项前端网格测试、18 项 API 集成检查；前端类型/生产构建、旧 binaries check、App 构建及 codesign 验证均通过。页面验证了四档选择、输入 83 自动吸附 80、透明背景、网格切换，无 console error。
- 新包：`target/Trofeo_Studio_0.2.0_macOS_arm64.zip`；App 位于 `target/studio-app/release/bundle/macos/Trofeo Studio.app`。

## 2026-11-30：Trofeo Studio 首版

现已增加可运行的 **Rust + Lua + TOML + Vue Web Studio**，以及 Tauri macOS App。

- 使用说明与构建命令：`STUDIO_README.md`；原始实施计划：`STUDIO_PLAN.md`。
- 服务入口：`cargo build --release --features studio --bin trofeo-studio`，先在 `studio-web` 安装依赖并构建前端。
- 默认只监听 `127.0.0.1`，端口自动分配；使用启动时提供的完整链接进入。
- App 入口：`studio-app`，构建产物位于 Cargo target 的 `release/bundle/macos/Trofeo Studio.app`。
- 新模块：`src/studio/`；默认 Lua/TOML：`studio-templates/zen/`；前端：`studio-web/`。
- 已实现组件拖动/缩放、多选对齐、属性、绑定、TOML/Lua 编辑与热加载、PNG、项目 ZIP、草稿恢复、已应用快照和单一 USB 输出。
- CPU、内存、时钟、频谱、Kimi 增量日志和进程状态接入。DSH 按 DeepSeek Harness / dsh 名称识别；温度仍不可用。
- App 关闭窗口继续后台运行；退出释放接口。首次及重启后默认不自动开始物理输出。
- 已验证浏览器主要操作、App 启动、USB 输出、关闭窗口继续输出和正常退出；27 项库测试、15 项隔离 API 检查通过，真实音频采集测试为 ignored。
- App 使用 ad-hoc 签名，未 notarize；Windows/Linux 的硬件和安装包未实测。音频授权与真实播放信号需在 App 中进一步验证。
- 默认本机项目位于 `~/Library/Application Support/Trofeo Studio/`；项目、自动草稿和已应用版本分别保存，编辑错误不会替换播放版本。

下文为 2026-11-27 的原始 `zen` 交接记录，运行状态以本节及当前实际进程为准。

> 交接日期：2026-11-27 · 项目位置：`/Volumes/ExternalStorage/Workspace/AgentHome/trofeo-lcd`

## 这是什么

一块 **利民 Thermalright Trofeo Vision LCD 副屏**（9.16 英寸 IPS，1920×480 物理分辨率，逻辑帧缓冲 1920×462，USB-C 形态但本质是 USB 2.0 数据设备），现在由本项目在 **macOS 上原生驱动**，显示自定义仪表盘。

官方软件 TRCC 仅支持 Windows；本项目基于社区逆向成果，在 Mac 上实现了完整替代 + 自定义 UI。

## 硬件关键事实

| 项目 | 值 |
|---|---|
| USB VID:PID | `0416:5408`（系统里显示为 "USBDISPLAY"） |
| 协议 | "LY" Bulk 协议（社区已逐字节逆向） |
| 帧格式 | RGB888 帧缓冲 → JPEG → USB bulk 推送 |
| 实测帧率 | 动画约 12–15 fps，静态内容随意 |
| 注意 | 不是显示器，不传视频信号；无触摸；纯推帧设备 |

## 上游项目

本仓库 clone 自 [sukualam/trofeo-lcd](https://github.com/sukualam/trofeo-lcd)（Rust，GPL-3.0），其协议逆向来自 [Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux)。

相关生态：
- `beret21/MacTR`（Swift 原生 macOS 菜单栏应用，韩文 UI，已装于 `/Applications/MacTR-original.app`，v1.3.20 可用）
- `m1ng-li/mac-thermalright-ai-monitor`（MacTR 的中文分叉版，带 AI agent 面板 + 桌宠，但在此设备上未能认领 USB——原因未查明，已删除）

## 我们加了什么：`src/bin/zen.rs`

自定义仪表盘（**当前默认上屏的程序**），与原版 `trofeo_lcd` 主程序并存：

- **渲染层 v2**：`tiny-skia`（圆角卡片、描边圆环、抗锯齿）+ `fontdue`（TTF 字体，支持中文）
- 字体加载链：`STHeiti Medium.ttc` → `Arial Unicode.ttf` → `HelveticaNeue.ttc`
- **四卡片布局**（1920×462 逻辑分辨率）：
  1. CPU：环形占用仪表 + 温度（Apple Silicon 上 SMC 读不到，显示 `--`）+ 每核负载条
  2. KIMI：实时 agent 状态（见下）
  3. 其他 AGENT：ChatGPT / DSH 进程存活状态
  4. 内存：环形仪表 + 用量 GB + 大时钟 + 中文日期
- **底部全宽音频频谱**（96 条，FFT 1024，Core Audio process tap 捕获系统声音，macOS 14.2+ 原生支持）
- 自适应帧率：有声音或 agent 活跃时 12 fps，空闲 2 fps

### Kimi agent 状态采集原理（核心彩蛋）

直接解析 Kimi Work 本地会话记录：

```
~/Library/Application Support/kimi-desktop/daimon-share/daimon/runtime/kimi-code/home/sessions/*/conv-*/agents/main/wire.jsonl
```

- 最新 mtime 的 `wire.jsonl` = 当前活跃会话
- 状态判定：`tool.call` 无配对 `tool.result` → "执行中 工具: XXX"；`AskUserQuestion` 待回复 → "等待确认"；20 秒内有 LLM 事件 → "思考中"；否则 "等待输入"
- 统计：`usage.record` 的 output token 合计、user 消息数、最近用户指令
- 项目名取自同目录 `state.json` 的 `cwd`

⚠️ 该路径和事件格式是 Kimi Work 内部实现，升级客户端后可能变动。

## 构建与运行

```bash
cd /Volumes/ExternalStorage/Workspace/AgentHome/trofeo-lcd

cargo build --release --bin zen        # 编译自定义仪表盘
./target/release/zen                   # 上屏运行
./target/release/zen --demo            # 假数据（拍照/调试用）
./target/release/zen --snapshot x.png  # 渲染一帧存 PNG（不接屏也能预览布局）

cargo build --release                  # 编译原版 trofeo_lcd / trofeo_screen
```

⚠️ 同一时刻只能有一个进程占用 USB——切换程序前先 `pkill -f "target/release/zen"`。

## 当前运行状态

- `zen` 正在运行（PID 见 `pgrep -fl "release/zen"`）
- **尚未配置开机自启**（重启后需手动运行）
- 宠物（像素猫）代码仍在 `src/bin/zen.rs` 历史中（git 无提交，重写时被移除；如需找回参考 git log 或重写）

## 已知问题 / 限制

1. **CPU 温度**：trofeo-lcd 的 SMC 读取在 Apple Silicon 上不可用；MacTR 用 `IOHIDEventSystemClient` 能读到，可移植（参考 fermion-star/apple_sensors）
2. **DSH**：用户提到常用 agent 之一是 "DSH"，具体是什么软件/进程名尚未确认，当前按进程名 `dsh` 检测，大概率匹配不到
3. **ChatGPT**：桌面 App 无本地会话文件，只能显示进程 RUNNING/OFF
4. zen.rs 每 3 秒全量读一次 wire.jsonl，会话文件很大时有优化空间（可改为增量读）
5. 频谱在无声音时只显示基线（设计如此）

## 下一步候选

- [ ] 开机自启（LaunchAgent `~/Library/LaunchAgents/com.user.trofeo-zen.plist`）
- [ ] 确认 DSH 是什么，补监测逻辑
- [ ] 移植 IOHIDEventSystemClient 温度读取，点亮 CPU 温度
- [ ] wire.jsonl 增量解析（记录文件偏移量）
- [ ] 天气 / 股票 / 自定义卡片
- [ ] 像素猫桌宠回归（代码曾在 v1 渲染层中）
- [ ] `trofeo_screen` 副屏模式（虚拟显示器串流，见 GUIDE_SECOND_MONITOR.md）

## 环境

- macOS 26.5 (Tahoe)，Apple Silicon（12 核）
- Rust 工具链已装（`~/.cargo/bin`）
- 屏幕当前直插 Mac 机身 USB-C 口（走 Hub 也能点亮，高帧率动画建议直插）
