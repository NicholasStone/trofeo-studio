# 订阅用量组件与数据合同（0.17.1）

组件 ID `usage.subscription`，默认数组绑定 `usage.providers`。从组件库手动添加；打开旧项目只提供库描述符，不追加脚本、实例或改变已有 Bundle 字节。手动添加时把 Lua 复制为项目脚本（同名文件保留并选择未占用文件名），可编辑、导出、跨场景/快照往返。无脚本的快照也可用内置库渲染。没有自动保存/应用操作。

## 数据源

- **Codex 原生**：通过已安装 CLI 的官方 `app-server --stdio`，依次发送 `initialize`（clientInfo、experimentalApi）、`initialized`、`account/rateLimits/read`。只读订阅额度，不发模型请求，不登录。协议参照本机 CLI 0.172.0 导出 schema；独立于可选的 CodexBar 适配。先在 CLI 使用 ChatGPT 订阅登录；API Key 无订阅窗口时显示说明。
- **OpenUsage（可选）**：只执行 `openusage <提供方白名单>`，接受 `openusage.limits.v2`。读取其 App 上次抓取的缓存；不会刷新、登录、读凭证或启动其 App。本机未安装，显示配置提示；未以真实账号验收其缓存。需用户自行安装 OpenUsage 0.8，并在 Settings → Advanced → Command Line 安装 CLI。
- **CodexBar（可选）**：直接执行官方 `codexbar usage --provider <白名单ID> --format json --json-only`，不启动 CodexBar App。请先在 CodexBar Settings → Advanced → Install CLI 安装 CLI，并由用户在 CodexBar 配置提供方。此 CLI 可能刷新数据并复用 CodexBar 自己的配置、凭证与缓存，不能视为 OpenUsage 那种纯缓存读取。Studio 不直接打开其配置/私有缓存/Cookie/Keychain/账号数据库，也不提供路径、账号或凭证输入。
- Claude、Cursor 等可通过 OpenUsage 或 CodexBar 展示；没有其原生额度适配，Studio 不调用私有 Web 额度接口。

官方来源：[Codex app-server](https://developers.openai.com/codex/app-server)、[OpenUsage CLI](https://github.com/robinebers/openusage/blob/main/docs/cli.md)、[CodexBar CLI](https://github.com/steipete/CodexBar/blob/main/docs/cli.md)、[官方 provider IDs](https://github.com/steipete/CodexBar/blob/main/docs/provider-ids.md)、[usage/RateWindow 类型](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBarCore/UsageFetcher.swift)、[CLI 数组载荷](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBarCLI/CLIPayloads.swift)、[套餐观测字段](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBarCore/ProviderPlanObservation.swift)、[CLI ISO-8601 编码](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBarCLI/CLIErrorReporting.swift)。

## 属性

| 属性 | 默认与范围 |
| --- | --- |
| `enabled` | `true`，采集开关 |
| `source` | `Codex 原生` / `OpenUsage` / `CodexBar` |
| `provider` | `codex`；OpenUsage / CodexBar 使用（UI“额度提供方”）；两者共用 codex/claude/cursor/amp/antigravity/copilot/devin/grok/muse/ollama/opencode/openrouter/zai，**仅 CodexBar** 另有 kimi/opencodego/deepseek |
| `refresh_seconds` | 300，60–3600 秒；重复实例合并为最短间隔 |
| `accent` | `#7AC6FF`，主题映射沿用普通组件 |
| `display` | `剩余` / `已用` |

没有路径、命令行、URL、账号 ID、邮箱或凭证输入。

## 规范化数据

`usage.providers` 是最多 30 项的数组（1 个 Codex 原生、13 个 OpenUsage、16 个 CodexBar 提供方）。非 CodexBar 来源仍只接受原 13 个 provider ID；界面切换来源时会把不兼容的新 ID 恢复为 codex。每项包含：

| 字段 | 类型与语义 |
| --- | --- |
| `source` | `codex_native` / `openusage` / `codexbar` |
| `provider`, `name` | 固定白名单 ID 与提供方名称；从不使用账号标签 |
| `plan` | 白名单产品套餐；未知为 `未知套餐`，混合为 `多套餐` |
| `status` | `waiting` / `ok` / `stale` / `unavailable` |
| `message` | 静态人类可读状态或配置引导；不转发进程错误原文 |
| `stale` | 当前值已过期或最近采集失败 |
| `fetched_at` | 最近成功采集时间，Unix 秒，未知为 null；OpenUsage 使用其 fetchedAt，CodexBar 使用 usage.updatedAt；均非本次 CLI 读取时间 |
| `updated_text` | 本地时区的 `MM-DD HH:MM` 或未知提示 |
| `windows` | 最多 8 项，缺失额度是空数组，不伪造 0% / 100% |
| `balances` | 可选数组，只有 CodexBar DeepSeek 的合法人民币余额才存在；最多4项，每项仅 `name`（匿名“账号N · 余额”）与 `amount_text`（严格金额文本），不合计多账号余额 |

窗口字段：`name`、`duration_minutes`（未知 null）、`used_percent`、`remaining_percent`、`resets_at`（Unix 秒/未知 null）、`reset_text`（本地时区文本）。百分比必须有限且在 0–100，剩余严格为 `100-used`。非法窗口跳过；全部无效进入无额度状态。时长 1–5,256,000 分钟，其他视为未知。

Codex 优先 `rateLimitsByLimitId`（最多 4 桶），无多桶才用兼容 `rateLimits`；每桶 primary/secondary 只是传输槽位。根据 `windowDurationMins` 显示 5小时、7天、30天或 N分钟。桶/模型标识仅映射已知 Codex/Spark，其他按匿名序号显示。OpenUsage 最多合并该提供方 4 个账号的有界 consumption 资源，用匿名序号区分；balance/无界值不伪装成百分比。最多 8 窗口，超出不进入快照。它的账号键、displayName、原始资源名不会输出。

CodexBar 的顶层是数组，每项取匹配 provider 的 usage（最多4账号），合并最多8窗口。primary/secondary/tertiary及extraRateWindows[].window均只根据usedPercent、windowMinutes和resetsAt归一化，不按槽位猜时长；未知时长显示“窗口”。isSyntheticPlaceholder=true、usageKnown=false或缺少合法百分比的窗口跳过；不把余额、令牌数、未知用量伪装成百分比。任意标题、rateWindowLabels及resetDescription原文可能含账号标签，均不输出；仅下述DeepSeek严格金额提取例外。套餐仅从planObservation.rawPlan精确匹配既有套餐白名单，未知为“未知套餐”，不把identity.loginMethod或账号显示名当套餐。无错误账号均有合法时间时，fetched_at取usage.updatedAt的最早值；缺失/未来超过60秒为未知且stale。部分账号失败时标记stale，汇总时间可能保守地为未知，重置只接受合法ISO时间且不超过10年时长上界。多账号只用“账号1/账号2”匿名序号。部分错误保留可用窗口并stale；全部失败进入静态错误或保留上次成功结果。

CodexBar支持上述13个ID及kimi/opencodego/deepseek，共16项；新三项与[官方0.85.0生成清单](https://github.com/steipete/CodexBar/blob/v0.85.0/docs/provider-ids.md)逐项核对。不承诺所有提供方都有订阅窗口。OpenUsage的列表与解析边界独立保持13项。

Kimi、OpenCode Go 沿用有界百分比窗口；`extraRateWindows[].usageKnown` 缺失时允许合法数值，为 false 才跳过。缺少重置时间/时长保留未知，忽略上游自定义标题。DeepSeek 为余额型，其 primary 的合成 `usedPercent=0` **不进入 windows**，不会显示“剩余100%”。只从 `primary.resetDescription` 的开头提取 `¥` 人民币金额：整数为ASCII数字，可用标准三位千分组，小数最多两位，总金额文本最多20个ASCII字符；可跟空格加左括号的明细，括号及其后所有内容立即丢弃。其他前后缀、负数、非法分组/小数、未知币种均拒绝。图表、rateWindowLabels、resetDescription原文及未知明细不进入规范化输出；0.18.1仅增加下文的类型化安全数值子集。不识别金额时显示静态“余额型数据暂不支持”说明，已有成功余额按stale保留。余额本身是授权展示的数据，账号标签始终丢弃；多账号仅匿名序号，最多4项，不相加。

账号 ID 在类型化解析边界丢弃。CodexBar的account/email/accountID/displayName、identity和原始错误被serde跳过，既不进入中间JSON Value，也不进入规范快照。未知响应字段跳过，RPC 错误只保留静态状态。快照在内存；项目只存配置/Lua，不存实时账号响应。原始账号响应不写 artifacts、API、日志或项目。

## 调度、故障与布局

仅当前已应用/正在播放场景内 **可见、启用、绑定 usage.providers** 的组件触发采集；未应用草稿、其他场景、关闭/不绑定组件不会访问账号服务。采集在线程执行，渲染线程只更新查询集合和读取快照。首次有需求才建立 Monitor；之后空集合保留休眠工作线程，避免渲染线程等待 join。

每次串行单flight。关闭或改变集合增加 generation，25ms 轮询取消旧工作，清理进程，禁止旧结果发布。失败保留上次成功窗口/余额与 fetched_at 并 stale，多次失败不清零。成功值超过刷新间隔两倍亦 stale；OpenUsage 还遵守 expiresAt / stale。切换来源清除旧来源快照，重新启用重新读取。

直接 Command，无 shell。macOS 固定路径 `/opt/homebrew/bin/codex`、`/usr/local/bin/codex`、`/usr/local/bin/openusage`；不执行项目传入路径。CodexBar仅macOS固定`/opt/homebrew/bin/codexbar`、`/usr/local/bin/codexbar`，不通过PATH或直接App helper兜底；这些可为官方安装的symlink，凭证缓存访问及签名信任由CodexBar自身识别真实运行helper并管理，Studio不绕过该边界。每个子进程独占生命周期内的临时空cwd。整体超时15秒、stdout总256KiB/单行64KiB/256行，stderr丢弃。没有管道读取线程；Unix 杀进程组（含CLI包装器子进程）并 reap；其他平台终止/reap直接子进程。退出时取消并 join Monitor。Codex原生/OpenUsage在非macOS固定命令名称解析；CodexBar尚未实现其他平台，未作对应平台实机验收。

0.18.1的历史文本布局主读数nano/mini/normal/large为20/28/32/44px，小档只显示最紧张窗口的读数与时长，不轮播；normal默认2窗口，large与4×4按空间最多4窗口，附加信息占用行高时减少窗口数，不缩字号。0.18.4的百分比组件改用下文[圆环布局合同](#0184-圆环布局合同)；nano及余额继续沿用上述文本路径。单账号省略账号前缀、多账号仅匿名序号，窗口标签只取实际时长，未知时长不猜测。

DeepSeek四档均显示余额金额，不显示百分比或进度条，忽略“剩余/已用”切换。nano/mini显示第一个匿名账号金额及其余账号数，normal最多2个、large最多4个余额；失效时显示STALE，关闭采集时不展示余额。

自动化解析/SceneVm验证使用合成JSON、虚构套餐/百分比/账号ID。Chrome配置引导和保存/应用/刷新验收保持采集关闭，通过临时项目Lua注入Rust解析后的脱敏夹具；产品没有夹具路径/命令覆盖入口。

2026-12-03，新增三家通过隔离Studio各做一次真实CodexBar 0.85.0采集（刷新间隔3600秒，无重试）：Kimi 3窗口、OpenCode Go 4窗口、DeepSeek 1余额/0窗口。只保存通过隐私检查的usage.providers，等待数据就绪后至少2个预览帧再保存PNG/JPEG；原始CLI输出不落盘，未启动CodexBar App。

## 0.18.1 可选信息与扩展合同

新增show_reset、show_updated、show_pace、show_source、show_breakdown、show_details六个布尔属性，默认均false；重置/配速normal起，更新/短来源/余额拆分/安全明细large专用，4×4为normal预算。enabled/source/provider/refresh_seconds/accent/display及采集触发条件不变。

可选window.pace仅含expected_used_percent/delta_percent/will_last_to_reset/stage：有限有界数值与7个官方stage枚举，未知/矛盾配速丢弃；不输出summary。余额可选paid_text/granted_text仅从精确人民币拆分语法提取；total格式不变，原描述不存储。provider.metrics最多8项，kind仅kimi_code_percent/kimi_other_percent/deepseek_requests，附匿名account序号及数值；Kimi用已知行progress.used/total，DeepSeek只认Usage段Requests的严格非负整数。无有效额度/余额的账号不提供附加明细，API keys/Top model/图表/任意label/value不透传，不猜周期或币种。可选格式不匹配在serde Known/Ignored边界丢弃，保留有效核心额度；旧快照缺失字段默认空且不序列化，旧复制Lua不自动迁移。

## 0.18.4 圆环布局合同

mini、normal、large、4×4的百分比路径使用参考 Apple Watch 运动条的同心圆环，数据仍取 `usage.providers`，不改规范化合同或渲染引擎。

- 候选仅含时长已知的窗口。外环为最长窗口，内环为最短窗口；等长按原序选取并排除已占外环的同一条目。只有一个候选时只画外环、只显示一行主读数。全部时长未知时，外环回退为 used 降序（同值按原序）的首项，内环省略，标签显示“周期未知”。
- 未被圆环选中的窗口按 used 降序（同值按原序）列出：mini不列，normal最多2行，large/4×4最多3行。附加信息优先占用预算，未展示窗口计入标题 ` · +N`。
- `fraction=(display=="已用" ? used_percent : remaining_percent)/100`，数字与环同源同义；默认剩余随消耗收缩。外环使用accent（默认`#7AC6FF`），内环使用主题前景（默认`#E8E8EC`）；不传track_color，使用引擎`#2C2C34`默认值，不按阈值变色。
- 环块边长`S=min(内容高,cap)`，cap为mini 60、normal 84、large 112、4×4 128。外环厚`clamp(round(S×0.11),6,12)`，间隙`max(3,round(S×0.055))`；内环边长`S−2(T_out+G)`，厚`clamp(round(S_in×0.13),5,10)`。环在内容区左侧垂直居中，文本从`pad+S+12`开始。
- mini无标题，28px主读数取内环（单环时取外环）；14px caption分成模式/时长两行，保留剩余/已用语义与STALE前缀，常见时长不缩字。normal主读数32/22px，large与4×4为44/28px；normal/large把时长及显示语义放在同排，4×4把标签放在数字上方，中间文本行沿用normal的16px，保证未知时长与百分比可读。多账号仍用匿名序号。
- show_reset在每个主读数下显示“重置 …”，normal 16px、large/4×4 18px。show_pace仅挂内环行，单环无配速行。show_updated/show_source/show_details继续仅large footer生效，show_breakdown继续只作用于large余额路径；4×4不扩大这四个开关的权限，六项仍默认关闭。
- nano继续80×40、caption 12px/主读数20px的原文本分支：这个尺寸优先保证金额与读数可读性，不挤入环，也不缩字。DeepSeek余额、待采集/待配置/已关闭不画环，保留原文本渲染与stale语义。

随包新增`legacy/subscription-usage-v0181.lua`精确副本；项目已复制的旧Lua打开、导出及渲染保持原字节，不自动升级。新建/显式替换脚本后才使用圆环模板。

## 右侧额度重置时间

当前模板的 `show_reset` 默认开启：normal、large、4×4 保留左侧百分比圆环，右侧按项显示额度周期和本地时区的绝对重置时间，例如“5小时 · 12-05 18:54”“7天 · 12-07 07:59”。右侧按窗口时长从短到长向下排列，例如5小时、7天、30天；周期未知的排在最后，等长或同为未知时保持数据原序。外环/内环对应行继续沿用各自配色；已知 Codex/Spark 额度桶和多个匿名账号仍予以区分。未知周期显示“周期未知”，缺少重置时间显示“时间未知”，不推算日期。

normal 的常用两项或四项窗口均可逐行列出；窄列采用周期、时间两行，放不下的窗口计入标题 `+N`。配速和页脚继续占用实际高度。关闭 `show_reset` 可恢复右侧百分比读数；显式保存的 false 继续生效。mini/nano 的紧凑读数、余额路径和已复制的旧 Lua 保持原行为。
