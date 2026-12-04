# 透明宠物动画 v1 · Trofeo Studio 0.18.0

Studio 默认提供 DSH-PET 22段透明动画（2,506张12fps、320×180 RGBA PNG，主包约80.51MiB），无需导入或安装 ffmpeg。在组件库手动添加「透明宠物」即可预览，按原流程保存/应用。不会向场景自动添加组件，也不会自动保存/应用或批量改写已有草稿。运行时由 Lua 选择 `image.asset`，复用 contain、alpha 合成与图片缓存。

## 内置资源、同名优先级与恢复

正式素材在 `studio-assets/pets/dsh/`，含22段 PNG、原始 `manifest.json` 与 `NOTICE.txt`，通过 Rust `include_dir` 嵌入 CLI 和原生 App 二进制；不依赖工作目录、artifacts 或用户数据目录。原始 WebM 不进入包。新脚本的 `pet` 默认值为 `dsh`；旧项目的 `pet.dsh` 空默认仅在内存描述符中更新为 `dsh`，供新添加组件使用，不修改原 Lua 或已存在组件的显式属性（含空选择）。自定义的非空默认保持。

| 组件 `pet` 选择 | 解析规则 |
|---|---|
| `dsh`（默认） | 优先使用项目内显式导入的 `pets/dsh/manifest.json`；没有同名项目素材时使用内置 DSH |
| `builtin:dsh`（UI「内置 DSH（固定）」） | 始终使用内置 DSH，保留所有用户导入素材 |
| 其他 ID | 只使用对应项目素材，缺失时显示导入提示 |
| 显式空值 | 保留已有未选择状态 |

内置播放路径为保留命名空间 `pets/@builtin/dsh/<action>/<frame>.png`，总是读取内嵌内容；即使项目已有同路径资源，也不覆盖或删除它，更不会把它当作内置帧。用户导入 ID 不允许 `:`、`/`、`@`，所以不能与固定选择或内置路径混淆。恢复默认只需在该组件的「宠物素材」中选择「内置 DSH（固定）」并按需保存/应用；以后选回 `dsh` 可继续使用同名项目素材。

API `project.pets` 的键是组件选择值，每项保留素材清单字段并附 `origin=builtin|project`；`id` 仍是原始清单 ID。`dsh` 返回当前优先项，`builtin:dsh` 始终可选。恢复 VM 时把内置清单的运行时 `id` 定位为 `@builtin/dsh`，以兼容旧版 Lua 的 `pets/..pet.id` 路径构造；磁盘清单不变。

内置资源不注入 Bundle、ZIP、工作区或快照，因此保存/应用/重启只保存选择值，重新解析内嵌帧。导出的项目在带此内置素材的 Studio 0.15.0 构建中可直接使用；更早的仅导入器构建需导入素材或更新 App。项目自带的素材仍完整随项目导出。

## 可选导入

资源 → 透明宠物 → 填写未被项目资源使用的素材 ID（内置默认不占用 `dsh`） → 选择本地 WebM 目录。浏览器只提交下列七个名称，其他文件不上传。导入成功仅修改草稿资源；从组件库手动添加「透明宠物」、选择素材和 Agent，按原流程保存/应用。

离线命令（输出必须是新目录）：

```sh
trofeo-studio import-pet --input /path/to/dsh-pet/assets/webm --output /tmp/my-pet-project --id dsh --fps 6
```

命令输出可独立打开的项目目录，初始场景为空，不修改现有项目。Web UI 直接导入目录；CLI 不要求运行 Studio/DSH，不联网。ffprobe/ffmpeg 优先查 `/opt/homebrew/bin`，其次 PATH；ffmpeg 必须提供 `libvpx-vp9` 解码器。缺失工具会明确报错。

## 受控转换与清单

只读取待机与六档工作 WebM：每文件≤16MiB、640×360、单 VP9 视频流、WebM 容器、alpha_mode=1、时长>0且≤12秒。拒绝文件符号链接、重复文件名、未知文件和缺段。离线强制 `libvpx-vp9` 保留 alpha，采样后 Lanczos 缩放为 320×180 RGBA PNG；每段≤144帧，输出素材≤32MiB。每段转换结果须含透明像素，失去alpha则整次导入失败。

默认忙碌采样6fps（可设1–12），idle固定2fps。目录转换在独立临时工作区完成，结束自动清理；HTTP在阻塞工作线程转换，成功后通过既有revision边界一次替换草稿，失败保留原草稿。原始WebM不保存在项目中。

项目资源布局：`pets/<id>/manifest.json`、`NOTICE.txt`、`<action>/000.png`…；清单类型版本1，包含尺寸、来源、作者、素材许可/链接、代码许可说明、非商业与相同方式共享标记、变换说明、每段帧数/fps/源时长/原始文件SHA-256。具体格式见 [Schema](pet-animation-v1.schema.json)。v1现增加可选`groups`（状态→动作ID数组）、`clips.<id>.crop=[x,y,width,height]`和`source_commit`；旧清单不必补字段。最多32段，每组1–16个唯一且存在的动作引用，仅允许七个规范状态组；idle组全部2fps。动作ID限制为1–48位字母/数字/下划线/连字符。边界校验还检查crop尺寸、坐标及全部帧alpha>4可见内容包含关系（不是人物尺寸度量），错误清单整套拒绝。旧清单缺crop时在VM建立时按动作计算一次，不改写项目。项目ZIP/目录/草稿/应用快照均沿用共享assets，保留清单和NOTICE。恢复导入的清单在构建VM时校验；idle必需，其他缺段回退idle并显示文字。

内置素材不占项目字节/条目/四套导入素材额度；项目上限仍为40MiB；为容纳离散帧，资源数上限由128改为1024，ZIP条目上限1090（64脚本、1024资源、2清单）。单资源仍≤12MiB；最多4套宠物，仍受总资源数/字节上限约束。图片缓存最多64MiB，宠物只保留最近8帧（320×180×4×8 = 1,843,200字节），按需解码PNG并淘汰旧帧。

## Agent 状态与帧时钟

`pet.dsh` 的类型化输入为 `state:string`、`needs_attention:boolean`。默认绑定随 provider 属性选择 `agents.<provider>.state/needs_attention`（dsh/codex/kimi/claude/cursor）；手动绑定优先。共享素材的不同场景/实例独立选择提供方并保存播放状态。

| Studio状态 | 分组 / 上游动作中文名 | 播放 |
|---|---|---|
| idle / interrupted / 未绑定 / 不响应Agent | idle：待机呼吸休闲、悠闲哼歌、超大伸懒腰、摇扇纳凉、撸猫 | 5段12fps随机休闲（旧导入仍2fps） |
| thinking | thinking：工作状态-思考冒泡、深度思考碎碎念、原地专心玩魔方 | 3段随机 |
| running / working / tool | working：工作状态-忙碌点按、写代码、轻快记录 | 3段随机 |
| reviewing / result / tool_result | result：工作状态-清点归档、拆礼物、女仆屈膝礼仪 | 3段随机 |
| waiting_approval / waiting_input，或有效活动状态needs_attention=true | waiting：工作状态-原地踱步张望、东张西望、期待开饭 | 3段随机，关注优先 |
| completed | success：工作状态-雀跃庆祝、点击回应-开心跃动、点击回应-元气挥手 | 每次状态进入选1段，完整一次后随机idle；持续completed不重播 |
| error | error：工作状态-垂头叹气冒汗、碰撞回应-眩晕扶额、玩游戏气急败坏 | 每次状态进入选1段，完整一次后随机idle |
| offline / stale / unknown / 无法识别 | idle休闲池 | 保持原独立休闲语义，不被过期attention覆盖 |

普通循环状态完整播放当前片段后才随机选下一段，池内多段时不连续重复；终态在下一次进入时避开上次同态动作。第一次进入各状态保留原七段动作，后续选择使用每实例独立随机序列。Agent活动可立即抢占休闲；默认任意Agent聚合仍以活动、等待、终态顺序选择，手动绑定优先，`react_to_agents=false`保持独立运行。旧v1清单无groups时保留原单段状态和idle/思考/工作/归档混合随机休闲。

`idle_interval`（“待机间隔”）默认5秒，允许0–60秒。仅独立待机（无Agent动作group，包括旧混合休闲池、第三方独占idle及终态结束后的休闲）在完整播放后停留最后一帧，再选下一段；PNG从000编号，最后一帧为`frames-1`。0秒保留旧即时切换的像素与时间行为。Agent思考/工作/结果/等待没有该间隔，success/error完整一次即回休闲。精确全文旧脚本候选包含早期stock及`legacy/pet-motion-pack-v015.lua`；内存升级后缺省获得5秒，自定义Lua和项目/Bundle字节保持。

第三方独占仍跳过Agent及原手动绑定，复用第三方类型、TTL与关注状态。无值/过期/删除/禁用/撤销时强制普通`idle`单段循环，不参与随机工作或其他休闲动作；退出恢复原绑定/提供方/响应开关。终态播放一次后在独占下也回普通idle。详情见[第三方合同](external-api-v1.md)。

已有Agent采集只输出规范状态；working/tool/result/tool_result是手动绑定可用别名。默认 `dsh` 已内置；显式选择缺失的项目素材时显示「导入宠物素材」。完成去重为当前Lua实例的状态边沿；重建VM（如重新应用/切场景）会重新观察当前状态。

`ctx.time.animation_elapsed` 来自引擎 Instant 单调时钟，仅扣除黑屏区间；Lua使用 `floor((now-start)*fps)`定位，错过帧直接跳到当前位置。动作时长与待机停留都在该时间轴上；晚tick最多选择一次下一段，跳过“该动作时长＋间隔”的整周期，再定位动作帧或最后一帧停留。黑屏不推进动作或间隔，恢复首tick不计黑屏间隔，没有待发送动画队列；状态在黑屏中变化时恢复使用最新状态。`ctx.time.elapsed`与原组件保持既有语义。

动画帧率默认12、上限12，不超过素材采样率；显式保存的fps保留，降低会放慢内置动作。内置全部22段为12fps，每段帧数按旧帧数×12/旧fps生成，时长保持；外部导入idle仍2fps，旧素材混合休闲池速度保持。animation_active表示片段正在播放，active仍表示Agent组活动；播放请求活跃节拍、5秒定格/黑屏保留空闲与冻结语义，不补播。用户显示帧率上限优先；没有新增输出线程或动画定时器。

## 布局与许可

四档80×40、160×80、320×160、480×320；主题只影响状态字和通用背景/边界，保留角色颜色和alpha。支持亮暗、macOS/简约磁贴、圆角、透明度、多场景与既有四向输出旋转。可关状态字；Nano保留12px状态字，角色区域按contain显示。自动主体裁剪按当前动作取全帧静态安全框，不逐帧追踪：alpha>4的全帧并集加3px，水平中轴固定160、落脚边界174（超出时安全扩展）。alpha≤4视为VP9低强度噪声，源RGBA不改写；完整画面仍呈现原320×180画面。宽动作受宽度限制时按裁剪图底部对齐，避免contain垂直居中抬高角色。各动作不再共用工作特效撑大的裁剪框；主体缩放仍65%–100%，保证全动作主体可见。旧版随包脚本仅在内存升级，定制Lua和项目磁盘字节保持。

源仓库：[PC2005-cloud/dsh-pet](https://github.com/PC2005-cloud/dsh-pet)。本实现的映射核对提交为`bea9f734ae540a5815db0dacee38093fd79c9a02`，离线用户文件以各自SHA-256标识，不推定来自该提交。

动画作者：PC2005-cloud/dsh-pet贡献者。形象原型「溟月」：上善无形；DeepSeek女仆鲸鱼娘设计：ZipZipPipe。该角色为社区二创。上游代码MIT；形象/动画遵守 **CC BY-NC-SA 4.0：署名、仅非商业、相同方式共享**。公开衍生作品必须附原作者仓库地址。项目导入素材导出时保留作者、来源、许可链接、变换说明和NOTICE，内置素材的对应信息随 App 保留；公开传播转换帧须继续遵守素材许可。软件GPL或上游代码MIT均不能替代素材许可。

内置素材同样遵守上述许可；转换说明、原始 WebM SHA-256 与 NOTICE 保留在正式源码和 App 二进制内，App 的 `Contents/Resources/licenses/DSH-PET-NOTICE.txt` 另附完整署名、许可链接与转换说明。不接入 DSH HTTP/Cordis 或桌面行为系统。

隔离验收（所有运行实例使用临时目录与 `--no-usb`，不启动真实 App）：

```sh
cargo test --offline --features studio --test studio_default_pet -- --test-threads=1
node scripts/test_studio_default_pet.mjs target/release/trofeo-studio
node scripts/test_studio_pet.mjs target/release/trofeo-studio
```

离线复现素材：`python3 scripts/build_pet_motion_pack.py`（只读取现有本地115段，原始WebM不打包）；像素专项：`cargo test --offline --features studio --test studio_pet_motion_pack -- --test-threads=1`；联系表：`python3 scripts/pet_motion_contact.py`。

## 0.16.1 人物尺度

从本地115段WebM离线重建22段845帧。删除多气泡 thinking_deep，不保留隐藏动作。源动画的人物本来处于共同坐标/尺度；固定视窗 `[72,0,176,175]`、中轴160、落脚174，全部动作预留相同顶部装饰空间。alpha并集仅用于逐帧包含检查，不能决定缩放或作为人物大小指标。保持全部保留帧的RGBA像素，不剪掉头发/头饰/裙摆/手脚/尾巴，也不截断或重排特效；普通idle相比0.16.0略小是统一安全余量的明确取舍。

测量使用源帧躯干种子的连通域：alpha>16、3×3连接小间隙后回到原alpha像素，统计每段中位高度与alpha加权面积；另测蓝色头发/尾巴/服饰材质面积以排除中性色气泡及金色道具影响。短暂接触特效或手持道具可进入连通域，因此同时报告材质指标和逐帧范围，不把整图alpha冒充人物。相同渲染尺寸下高度相对idle应在0.90–1.10、连通域有效面积0.85–1.20、蓝色材质0.85–1.15；保留动作原有跳跃/鞠躬，不逐帧校正自然姿态。生成脚本先清理仓库生成目标的动作目录，避免旧动作和旧帧号残留；运行时无需ffmpeg。

旧导入素材的可选逐动作crop及缺crop推导逻辑不变；不改真实项目或旧脚本字节。

## 0.17.0 图片适配

“图片适配”持久化属性fit默认`contain`（完整显示），可手动选`cover`（填满裁切）。自动主体裁剪使用原统一视窗：contain取min(width/crop_width,area/crop_height)，cover取max，均乘主体缩放，保持水平居中和底部落脚锚点；cover超出部分在图片区边界裁住，不会盖住状态栏。完整画面模式使用同一fit，按原图宽高在缩放后的图片区contain/cover，居中裁切。状态栏高度与主体缩放仍独立计算；用户缩小scale后允许留白。

cover是用户主动选择的临时调节手段，可能裁掉头发、头饰、裙摆、手脚、尾巴、扇子或特效边缘；默认contain和22段统一源视窗不变，不恢复thinking_deep。精确匹配的0.16.1内置Lua只在内存升级，新fit默认contain；定制脚本和Bundle字节保持，不自动保存/应用。

## 0.18.0 内置12fps与兼容

24fps本地源WebM经libvpx-vp9透明解码、fps=12与Lanczos缩放为320×180；22段共2,506帧，主包84,422,656字节。统一安全框扩为`[71,0,178,175]`，中轴160/落点174不变。内置构建预算独立96MiB，外部导入合同仍32MiB、项目40MiB/1024条目、idle2fps。

0.18内置Lua声明pet_native_timing以选用新素材；缺少此声明的旧复制Lua使用只读dsh-v0171兼容视图（845帧、2/4/6fps），避免变为60秒待机。更早精确内置脚本的内存迁移止于冻结的0.17.1版本；定制脚本、Bundle与已保存fps字节不改写。真实项目内嵌pet.lua与素材需要用户另行批准升级。运行时仍无ffmpeg需求，不插帧。

## 0.18.0 宠物最小尺寸

nano 已于0.18.0从宠物可选档位移除，最小mini（160×80），其余normal/large保留；其他组件仍可用nano。新建、复制或修改宠物实例时，编辑器与SceneVm编辑边界同时校验实际物理宽高（逻辑格需向上取足够整格），小于最小值或新指定nano会拒绝，保持原草稿revision。

加载既有项目不执行编辑最小值迁移：旧nano保留原尺寸、variant、脚本/素材时钟与可渲染语义，Bundle字节不改；编辑其他组件可携带未改的旧nano。要编辑该宠物，先显式选择mini或更大档位；保存/应用或打开项目不会擅自放大。新渲染矩阵使用mini最小值、mini自定义200×100、normal、large与4×4，原人物比例阈值不变，另测旧nano兼容渲染。
