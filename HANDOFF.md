## 2026-12-04：第7–8轮0.18.4订阅用量圆环完成并公开发布

- 第8轮公开发布完成：`NicholasStone/trofeo-studio` 的 `main`/HEAD 均为 `309431329f44ffe5900d27f2fa52cdf61680962a`，普通快进推送并经独立 `ls-remote studio` 复核；父提交精确为 `c1adcdd93f196416eb6ce4d960a2c8d7f05091b2`，恰好一个新提交。工作仓库源码提交 `16add91171371d4116821cfb1f75ccb0149b6c41`，20文件（18修改+2新增），HANDOFF另做docs提交。
- C6全量门禁通过：43可达提交、3553唯一blob、250目录树；当前4106文件，当前树/新增diff/全历史凭据、个人路径、内网IP均零真实命中。沿用17处既定历史豁免，原已修正文档串的旧历史收据单列；新增豁免0，`scripts/pet_motion_contact.py:1`修正措辞保持。
- 按定案在mini/normal/large/4×4使用同心双环：外环最长、内环最短，剩余默认收缩；单窗口和全未知回退、稳定排序/标题+N、主读数字号和六开关权限已锁定。mini caption分两行保留常见时长/STALE，4×4中间行16px；nano、DeepSeek余额、空态原节点与像素保持。
- 旧usage双快照8051B，SHA-256 `c6797d9fda0804fb37b729ed7218bd469a7f18689bf9e5ac81f7e5e02eb503e1`；旧v0171及v0181项目脚本往返原字节，不自动迁移。usage.rs/解析器、JPEG 20ms断言与渲染生产逻辑未改。
- 最终完整单线程Rust **304 passed/27 ignored/0 failed**，前端27项/构建、cargo check、原生1项/构建、CLI 0.18.4、两包deep/strict与内容核验、七项ops合成检查及四脚本dry-run全过。3841项素材/模板基线仅usage主模板变化及usage legacy新增；宠物25动作/2866帧与七份宠物legacy不动，两包含全部8份legacy。
- CLI：`target/usage-rings-cli/release/trofeo-studio`；新原生包：`target/usage-rings-native/staging-0.18.4/release/bundle/macos/Trofeo Studio.app`（147.81MiB、arm64/ad-hoc）。运行目录未写。
- [40组前后对照与全部after总览](artifacts/usage-rings/previews/contact-after.png)及4张开关预览已目检；8组nano与余额/空态等共20组PNG逐字节一致。两份result.json的validation_complete/preview_complete均true；监督者独立复核与用户目检已通过（据第8轮任务书）。
- 第7轮ops仅备dry-run/合成自测；随后监督者于17:45完成backup→switch→usage-draft-upgrade→live-smoke，四项均有complete收据（`artifacts/release-0184/real-operations.jsonl`）；运行App已切换0.18.4，草稿用量模板一次PUT，applied/saved不变，仍由用户界面自行审核后应用。第8轮仅git与扫描，未操作真实App/项目/API、运行包、save/apply、USB/音频/屏幕设置，origin未动。
- 第8轮中文发布报告`CODEX_REPORT.md`，第7轮报告逐字节存于`previous-CODEX_REPORT.md`；发布机读收据`artifacts/release-0184/result.json`，门禁`round8-c6-gate.json`及全部`round8-*`日志。第7轮实现/预览机读收据`artifacts/usage-rings/result.json`保持。

## 2026-12-04：0.18.3 已发布（第 6 轮 C6 裁决收口）

- 公开仓库：`NicholasStone/trofeo-studio`，`main` 最终公开 SHA：`c1adcdd93f196416eb6ce4d960a2c8d7f05091b2`；推后独立 `ls-remote` 确认 HEAD/main 一致，相对 `baa1eb7` 恰新增 1 个提交。
- C6 停点：第 5 轮 18 处命中 → 监督者裁决 → 改写当前树 1 处文档串 + 豁免仅历史 17 处；未重写已公开历史。
- 候选 SHA 映射：`0b923a9dd05950c1315d813b4462fa892330c9ed` → `c1adcdd93f196416eb6ce4d960a2c8d7f05091b2`；amend 仅作用于从未推送的本地候选。
- 门禁：当前树和新提交新增内容零真实命中，凭据/个人路径/内网 IP 全历史零真实命中；18 行位置收据均完成 blob 候选树不可达及所在提交为 `baa1eb7` 祖先的机械验证。修正前文档串也存在于 `baa1eb7`，其历史 blob 同样验证通过。
- 本轮仅修改一行 Python 文档串；`compile()`、零引用复核及 `git diff --check` 通过，未重建产物或重跑测试；仅通过 `ssh.github.com:443` 推送 `studio`。
- 收口报告：`CODEX_REPORT.md`；最终检查：`artifacts/release-0183/round6-final-checks.json`；逐条收据：`artifacts/release-0183/round6-exemption-receipts.json`。

## 2026-12-04：第5轮0.18.3本地归档完成，C6全树／历史扫描阻断（未推送）

- 工作仓库源码提交：`6420bad400341971928697370d3fb458a66f0459`（v0.15–v0.18.3累积主题），384文件／+448 −65，包含原HANDOFF未提交历史及监督者后验证修正；提交前后diff检查通过。origin上游未动。
- 0.18.3新增摇摆舞、吹笛子、小提琴各120帧／12fps；总25动作／2866帧，源时长10042ms、播放10秒。音乐池idle／idle_hum／idle_sway／idle_flute／idle_violin权重2:5:5:1:1，排除上一整段后归一化，保留完整片段与间隔。
- 既有验证保持有效：`artifacts/release-0183/result.json.validation_complete=true`；双包deep/strict验签与隔离验收已完成。本轮不重建、不重跑测试。监督者后验证修正已归档：如实说明吹笛子乐句侧身和小提琴弓尖越界，失败标签同步为“音乐段越界包络”；断言语义及素材字节不变，监督者记录两测试bin单线程15／3项通过。
- 既有现场收据记录backup → switch → pet-draft-upgrade → live-smoke全部完成：运行0.18.3，新PID94110，旧包`Trofeo Studio.pre-0.18.3.app`及备份保留；草稿pet.lua一次PUT为8888B／SHA-256 `63f87c92ff1b5684e924d017854097122cb665048b11186a041b57ce460d84f2`。操作后revision／valid=2／2、applied／saved=1／0，其余项目状态未改，六项目文件仅draft.zip变化。本轮未访问运行实例或执行ops／save／apply；上述值取自现有收据，不代表本轮重新观测。
- 发布副本`target/publish-source-0183/`从公开`baa1eb7`全新克隆；单提交候选 **`0b923a9dd05950c1315d813b4462fa892330c9ed`**，383文件／+433 −65（22M＋361A），公开4104文件与工作仓库除HANDOFF外逐项一致。全部过程文件、artifacts／target／日志未进入副本。
- **C6不通过，未执行push，无0.18.3公开发布提交。** 全树＋42个可达提交扫描发现18处真实内部过程命中：当前`scripts/pet_motion_contact.py:1`含supervisor（与既有公开基线相同）；历史17处为README“本轮／this cycle”及CHANGELOG／STUDIO_README指向内部报告的引用。真实凭据、个人绝对路径、现场内网IP零命中。详见`artifacts/release-0183/round5-sensitive-findings.md`及CODEX_REPORT.md。
- `git ls-remote studio`复核远端HEAD／main仍为 **`baa1eb7615e76b0178fec1174dfded9ddc26251b`**。候选和公开历史均未改写；监督者须处理当前树命中并明确历史命中与“不重写历史”边界的处置，之后才能继续发布。
- 用户已在草稿设置`media_state → media.state`；界面待办：**审核预览 → 自行应用 → 播放音乐观察哼歌／摇摆／吹笛／小提琴**。实际播放观察仍由用户完成。

以下为历史记录，以本条最新状态为准。

## 2026-12-04：第4轮0.18.3隔离发布验收完成（待监督者目检与现场四步）

- 监督者裁剪合同已落实：25动作统一[71,0,178,175]，摇摆[95,29,236,167]、吹笛子[36,11,273,169]、小提琴[68,29,235,173]；原22段及摇摆沿用共享视口断言，另外两段逐帧查冻结装饰包络。联系表artifacts/release-0183/contact-music.png及逐帧JSON交监督者先目检主体／乐器。
- 全量25动作／2866帧／97,149,000B（92.65MiB），三段各120帧／12fps，源元数据10042ms、尾差42ms；3359项原基线重建前后零漂移，第七份8200B旧模板快照哈希不变。
- Rust单线程301 passed／27 ignored／0 failed（JPEG 20ms原断言）、音乐11项、前端27项／构建、cargo check、原生release1项、CLI／原生独立构建、deep/strict验签及25动作／七份legacy／许可包核验全部通过；四dry-run与七合成检查通过。result.json.validation_complete=true，详情CODEX_REPORT.md第4轮。
- CLI target/pet-0183-cli/release/trofeo-studio；原生target/pet-0183-native/staging-0.18.3/release/bundle/macos/Trofeo Studio.app，154,962,788B（147.78MiB）、arm64/ad-hoc。监督者顺序：目检联系表 → backup → switch → pet-draft-upgrade → live-smoke；旧草稿须匹配8200B／d5be97db…dab6，只一次PUT、未知结果不重试、不save/apply。
- 本轮未执行真实四步、读写真实实例／API、启动或退出App、写运行包、commit/push；用户原7行保留，initial-handoff.diff不变。原裁剪阻断历史与证据已保存在报告及artifacts/release-0183/。

## 2026-12-04：0.18.2 已推送公开仓库（发布链完成）

- 公开仓库 NicholasStone/trofeo-studio main：8e816b1 → **`baa1eb7615e76b0178fec1174dfded9ddc26251b`**（"v0.18.2: pet companion system, animation packs, subscription usage redesign, music-following pet"），ssh 快进推送，`git ls-remote` 复核一致；非 force、历史未改写、origin 上游未动。
- 工作仓库开发记录已落：HEAD `73b1465` → **`331f13e`**（"v0.15-v0.18.2: pet companions, animation packs, subscription usage, music-following pet"，3438 files / +9697 −155，含清理后文档），`git diff --check` 零输出。
- 推送前完成第3轮文档清理与复扫（见下条）：候选即推送的 `baa1eb7`。CI 将随推送触发，Linux/macOS 预期通过（本地全量已过）；Windows 既有 now_playing/windows.rs:101 E0308 维持既定记录不修。
- 待用户完成：界面启用宠物 media_state → @default（或 media.state）、预览后自行应用、播放音乐观察哼歌。

## 2026-12-04：第3轮0.18.2发布文档已清理并复扫通过（未推送）

- 新候选`baa1eb7615e76b0178fec1174dfded9ddc26251b`，父提交`8e816b1`；旧候选`ecc7af49805d297ef0c8129d27d8fe3e509e51d9`仅amend一次，作者/作者日期/信息保持，diff --check零输出，副本工作树干净。
- 监督者裁决7处阻断+38处内部引用及“初轮”候选已逐条处理。英文README工作区版补清8处引用/1处轮次并带入；印尼文零命中且与基线一致，两份均已同步候选。
- 新HEAD相对基线完整文本复扫86个blob/1,548,178字节，C1/C2/C3/C5及内部引用零真实命中。23处instance.json为产品/测试形态，5处npm版本/URL为误报；3351个PNG及全部非目标文档blob未变，继承第2轮二进制结论。
- 相对第2轮只改6份文档，无新增/删除文件；相对公开基线3403 A+34 M/零D，共3437文件。英文README撤销基线保护新增1 M，解释任务书旧计数33 M的偏差；LICENSE/.github未改。
- 推送待监督者；工作仓库开发提交仍待监督者，HEAD保持`73b14654952879fa33e17a57f20e002614aad823`，本轮未尝试git add/commit。未构建/跑测试、未操作真实App或草稿/save/apply。报告`CODEX_REPORT.md`第3轮，逐项处置/复扫及证据`artifacts/release-0182/round3-*`。以下为历史记录。

## 2026-12-04：0.18.2 定版构建与脚本交接完成（未切换真实 App）

- 9个版本/锁文件升0.18.2，CHANGELOG及三份README同步音乐行为与迁移决定；不新增宠物自动迁移，旧脚本/素材/生产校验/既有断言保留。新模板follow_music默认开启、media_state→media.state；播放中idle/idle_hum约半，Agent/独占/终态/冻结语义不变。
- 离线cargo check、全量Rust单线程299 passed/27 ignored/0 failed（含音乐9项）、前端27项与生产构建、CLI release/version、原生1项/release/staging全部通过。CLI/原生deep/strict ad-hoc验签与22动作2506帧、旧845帧、6份legacy（含pet-native-v0181.lua）、usage标记和许可核验通过。
- 独立原生包`target/pet-music-native/staging-0.18.2/release/bundle/macos/Trofeo Studio.app`，arm64/ad-hoc、142,182,664字节/135.60MiB；CLI `target/release/trofeo-studio`，随包目录`artifacts/release-0182/cli-package/`。运行包目录未写入。
- supervisor顺序：`ops-backup.py --execute` → `ops-switch.py --execute` → `ops-pet-draft-upgrade.py --execute` → `ops-live-smoke.py --execute`，均位于`artifacts/release-0182/`；七项/旧包备份、动态PID/端口、严格六文件/指纹/组件比较、一次精确pet.lua PUT及revision/valid+1、applied/saved不变、ZIP仅一条目变化；不匹配跳过，不save/apply。语法/4项dry-run/7项合成验证通过，审计real-operations.jsonl、收据result.json，精确顺序与预期见SUPERVISOR.md。
- 真实只读GET实测revision/valid/applied26、saved0、13组件/2场景，媒体paused、帧197517→197523，USB/音频/显示/诊断健康；场景数与任务书旧快照6不同，脚本重新捕获相对基线。真实宠物media_state未绑定，旧实例需用户界面启用@default或media.state再自行应用；API不公开动作节点，真实哼歌待用户播放观察。
- 本轮未真实备份/切换/PUT，未退出或启动真实App，未save/apply、接USB或改音频/显示，无commit/push。报告`CODEX_REPORT.md`、全部日志/机器收据`artifacts/release-0182/`；上一轮报告副本previous-CODEX_REPORT.md。以下为历史记录。

## 2026-12-04：宠物音乐联动已完成（源码与隔离验证，未发布）

- 新模板增加默认开启的“跟随音乐哼歌”及 `media_state → media.state` 默认绑定；音乐播放、待机且非独占时使用 idle/idle_hum 两段池，沿用完整片段、不重复及待机间隔，哼歌约半。暂停/停止/缺失/关闭恢复原池；音乐起停进入 identity，Agent/独占优先，终态完成标记、回待机边界与冻结时钟保留。
- Rust VM 与前端的 provider 默认来源仅改写 state/needs_attention，媒体保留自身绑定。新增9项 SceneVm/Renderer 音乐回归及1项前端测试；保存修改前模板 `legacy/pet-native-v0181.lua` 仅作回归基准。旧精确迁移链/旧脚本字节原样，未新增自动宠物迁移；旧项目需后续显式升级草稿、启用音乐绑定并由用户自行应用。PNG/manifest/CLIPS/校验、最小mini及旧nano合同均保留。
- cargo check、完整Rust单线程 299 passed/27 ignored/0 failed、前端27项与生产构建通过。首次默认并行测试的既有JPEG 20ms断言测得22ms失败，原断言在完整单线程复跑通过，未修改测试阈值。报告 `CODEX_REPORT.md`，日志/汇总 `artifacts/pet-music/`。
- 全部验证使用临时 `TROFEO_AGENT_HOME` 与图片输出目录；未读写真实Trofeo用户项目、未调用或重启运行App、未接USB、未发布或升级真实草稿、无commit/push。以下为历史记录。

## 2026-12-04：0.18.1发布、切换与订阅Lua草稿升级完成

- usage16、SceneVm8/9600组合、Lua核心5、前端26/check/构建、CLI release、原生1项/release、两套deep/strict验签与diff全过。新包142,108,168字节（135.52MiB），arm64/ad-hoc；0.18.1同路径新PID25826/127.0.0.1:62047，旧22692正常退出，约3.143秒就绪。
- 切换备份target/codexbar-fit-backup-20261204-081430含七项+旧0.18.0包全哈希；旧包另保留pre-0.18.1.app。即时基线13组件/revision11/applied11/saved0、指纹c922332f...12a0，切换后六文件/指纹/组件数完全相同，内存计数重建1/1/0。USB输出、音频true、屏幕非黑/亮度100、诊断空；预览289→293/live286→294。用户当前两定时开关均关闭，原样保留，无显示恢复/控制。
- 切换终验后另备份target/codexbar-fit-backup-20261204-081650七项；一次PUT project精确替换subscription_usage.lua（7dd66ca4...3e7→c6797d9f...03e1），371 ZIP条目仅此变化。revision1→2/valid2、applied1/saved0不变；除draft外六文件相同、13组件，指纹c922332f...12a0→75541e52...48ff。六开关boolean/default=false已核对，新预览1485→1489/live1482→1490。
- 仅草稿升级，用户界面确认后自行应用。无save/apply/手改ZIP/主动供应商查询/CodexBar私有访问/浏览器或硬件控制/commit/push。报告与机器收据artifacts/usage-redesign/（release-0.18.1与project-script-upgrade子目录）；发布任务完成。以下为历史记录。

## 2026-12-03：0.18.0发布与切换完成

- 全量22段2506帧/80.5117MiB；最小mini，旧nano加载原样渲染。Rust286/27ignored、人物像素5、前端26、Chrome60、原生1项、cargo check、两套deep/strict验签与diff通过。冒烟以单一预览Frame.seq计数11.6127fps验证渲染，传输6.0214fps独立记录，定格2.00836fps/JPEG不变；截图均等两个新帧。
- 0.18.0 arm64/ad-hoc包142,026,008字节（135.45MiB），同路径target/codexbar-fit-native/release/bundle/macos/Trofeo Studio.app；旧87603正常退出，新22692/127.0.0.1:58979，约2.66秒就绪。
- 备份target/codexbar-fit-backup-20261203-235826含七项/旧包全部哈希，pre-0.18.0.app也保留。即时13组件→13，六文件/草稿指纹fa7ed665...95f6一致；重启内存计数41/41/0→1/1/0，未保存/应用。USB输出、音频true、预览105→109/live102→110、显示原设置、诊断空；23:59核验屏幕非黑，00:00–08:00黑屏按原设置运行，未控制显示。
- 真实审计10项HTTP全GET，无供应商采集请求或控制写入。真实pet.lua/素材与1旧nano未升级，需另行批准项目升级及确认fps后才可获得12fps。无commit/push，当前待办为空。artifacts/pet-12fps/report.md/result.json/commands.json/backup.json为交付收据。以下为历史记录。

## 2026-12-03：0.17.1已切换，末次基线变化待确认

- 用户确认12组件草稿为基线后恢复发布：七项/旧包备份`target/codexbar-fit-backup-20261203-173847`，原生arm64/ad-hoc包82,023,880字节（78.22MiB），两套deep/strict验签和切换前diff通过。既有Rust59/3ignored、前端24、Chrome57与cargo check保留。
- 旧PID74429正常退出，原路径新0.17.1 PID87603/127.0.0.1:60773，切换2.14秒。首轮六文件字节/指定草稿指纹均不变，12组件；重启计数1/applied0/saved0，保留未应用草稿语义；USB输出、音频启用、屏幕未黑、亮度100/00:00–08:00未激活、诊断空，两个新预览帧推进。
- 末次复核exit1：指纹变为c5b40f2ebcfb23f0f6f64c6a782c0cffe393e4ea6787a1a9ffbb12a5096cdf16，revision7/applied7/saved0；只读文件比较为draft.zip/applied.zip不同，其余四项仍一致。来源未判定，本轮未调用保存/应用或写回真实数据；遵令停止，未回退/重试。新App保留运行，旧包/备份保留，需监督者确认后局部复验。无commit/push。
- `artifacts/codexbar-fit/release-0.17.1/`包含report.md、result.json、commands.json、backup.json、切换前后状态/PNG/JPEG及final-file-differences.json。以下为历史记录。

## 2026-12-03：0.17.1发布暂停（现场12组件，与要求11不符）

- 源码/9处版本与锁文件已升0.17.1；cargo check、Rust59 passed/3既有ignored、前端24/build、release CLI、隔离Chrome57通过。
- 备份前现场检查exit1：PID74429/端口57781，真实草稿revision8/valid8/applied1/saved0、12组件；USB输出中、音频启用、屏幕未黑屏/亮度100、00:00–08:00黑屏未激活、诊断为空。与本轮明确11组件基线冲突，遵守“任一失败即停止”。
- 失败发生复制前：未创建七项数据/旧包备份，未打包/覆盖原生bundle，未退出或切换真实App；当前运行包仍0.17.0。未保存/应用草稿、未改显示、无commit/push；后续两套包验签/diff/切换未执行。
- 需确认是否以当前12组件草稿为新基线后继续，不能擅改断言或项目。报告、result.json、commands.json、现场状态：`artifacts/codexbar-fit/release-0.17.1/`。以下为历史记录。

## 2026-12-03：CodexBar三供应商扩展（源码验收完成，未打包/切换）

- 保持0.17.0，CodexBar 16项与OpenUsage 13项白名单分离；官方v0.85.0生成清单逐项核实kimi/opencodego/deepseek。DeepSeek仅严格人民币金额，匿名最多4账号，无百分比/进度条；失败保留余额与时间并stale。
- 隔离usage单元15、SceneVm/Lua5、前端24、前端build、cargo check与测试CLI debug build通过。真实三家各一次、刷新3600秒：Kimi3窗口、OpenCode Go4窗口、DeepSeek1余额/0窗口，隐私扫描通过；数据就绪后2预览帧的PNG/JPEG已目视确认。脚本/机器收据/中文报告：`artifacts/codexbar-fit/provider-extend/`。
- 当前真实App仅只读ps：PID74429、启动16:15:13、codexbar-fit-native路径前后一致；未调用其API/发信号，未读写真实项目/草稿/设置、CodexBar私有文件/凭证/缓存或操作USB/音频/显示/黑屏，不启动CodexBar App。临时Studio PID81357正常退出0并清理。未构建原生App、不commit/push；后续发布由监督者安排。以下为历史切换记录。

## 2026-12-03：0.17.0 合并contain/cover与CodexBar（已验收并切换）

- 监督者独立复跑：cargo check、宠物28 passed/1既有ignored、usage后端12＋SceneVm4、原生1、前端24、隔离Chrome宠物29＋usage28、两套deep/strict验签与git diff --check全部通过。收据在 `artifacts/codexbar-fit/supervisor/`。
- 当前运行 `target/codexbar-fit-native/release/bundle/macos/Trofeo Studio.app`，PID **72174**，webserver，127.0.0.1:56213；0.17.0 arm64，82,041,272字节，ad-hoc／未公证。旧PID59114经系统退出事件正常停止。切换前备份 `target/codexbar-fit-backup-20261203-153509`。
- 切换前现场为草稿revision7／applied4、11个组件；未保存或应用草稿。切换后project/draft/applied.zip及display/runtime/ui.json逐字节一致，草稿SHA `6fd4f574c5b94d3bba09fd3426510246d69cf6de0bd855cbc8c5a931b612b610`不变，新进程revision/applied=1/1。
- USB“输出中”、音频启用、帧808→880、诊断为空；内置宠物22动作生效且thinking_deep已移除。屏幕未黑屏、亮度100，00:00–08:00定时黑屏当前未激活，显示设置未改。无Git commit。最终收据 `artifacts/codexbar-fit/live/switch-result.json`。

### Codex实现与隔离验收记录（切换前历史）

- 已核对0.16.1真实完成状态：22动作845帧统一主体修正与独立包已完成、未由监督者切换。本轮继承素材和全部语义，不重建。未发布合并版本使用0.17.0。
- 新增宠物fit默认contain/可选cover，自动crop按min/max与底部锚定，图片区clip保护状态栏；精确0.16.1Lua内存迁移，定制脚本不改。
- CodexBar使用官方usage JSON、固定路径与核实ID，规范化公开窗口/套餐/时间字段，匿名多账号和stale保留，不读私有文件/凭证、不启动App；CLI可刷新，文档/UI明确此信任边界。
- 最终隔离验收：Rust55 passed/3既有ignored（宠物28、usage后端12/SceneVm4、场景/外部10、原生1），前端24，Chrome57（宠物29/usage28）、隐私产物扫描、cargo check、CLI/App构建和两套deep/strict验签通过。最终diff检查随commands.json记录。
- 独立App：target/codexbar-fit-native/release/bundle/macos/Trofeo Studio.app，0.17.0 arm64，82,041,272字节/78.24MiB，ad-hoc、未公证；22动作845帧847文件及当前Lua/前端/许可、CodexBar编译标记均核验。前两套App不覆盖，本轮不启动/安装/切换。
- 12:45官方额度导致自动审批未完成、准备中的命令未执行；15:14（晚于14:35）从真实断点恢复。只修旧文案断言，补完未完成宠物回归。复核发现CodexBar spawn NotFound误报OpenUsage，回归修复前exit101，修复后重建并验收，未删断言/放宽隐私要求。
- 报告artifacts/codexbar-fit/implementation-report.md，机器结果result.json、commands.json、privacy.json及两套package.json；contain/cover对比图已目视检查，主动裁切和CodexBar刷新/凭证信任边界已明确。所有运行验收仅临时项目/数据/Agent home/Chrome profile、--no-usb和合成额度，不查询真实账号、不碰真实App/项目/数据/USB/音频/显示、不commit。交监督者复验、备份并自动切换。

## 2026-12-03：0.16.1 人物主体尺度修复（全部完成，未切换）

- 本轮只读本地WebM离线重建，thinking_deep从内置素材/清单/随机池/生成目标与转换收据移除；22动作845帧，28,496,884字节（27.18MiB）。
- 源人物共享坐标/尺度，统一视窗[72,0,176,175]、中轴160/落脚174，固定相同顶部特效余量；全部保留RGBA像素与装饰完整，旧导入素材/脚本兼容语义不变。普通idle稍小是保守留白取舍。
- 测量用躯干连通域高度/有效面积及蓝色人物材质，非crop框或整图alpha；4×4中位高度最大/最小1.1845→1.0426，蓝色人物材质1.5589→1.1433；idle高度-14.86%是保守留白取舍。全动作4×4、四档、前后及六页边缘极值图已目视复核，上游爱心平顶原样保留。报告artifacts/pet-visual-consistency/implementation-report.md。
- 隔离验收：Rust68 passed/3既有ignored、Python4、前端24/生产build、Chrome41，cargo check、CLI/release及独立原生build、两套deep/strict验签通过。App 0.16.1 arm64，81,990,952字节/78.19MiB，ad-hoc未公证；全部847素材/22源SHA、当前Lua/前端/许可及usage编译标记核验。完整命令/失败修正/结果见新目录commands.json、result.json与两套package.json。
- 独立构建目标target/pet-visual-consistency-native；不覆盖运行包target/subscription-usage-native，不启动/安装/切换，不访问真实用户数据/项目/账号或操作USB/音频/显示。后续备份与切换由监督者执行，无git commit。

以下为历史记录，旧计数/运行状态不代表本轮现场检查。

## 2026-12-03：订阅用量与宠物待机间隔已验收并切换（0.16.0）

- 新增手动组件 `usage.subscription`：Codex官方app-server只读额度，可选OpenUsage v2缓存；套餐、剩余／已用、动态窗口、重置／更新时间和stale，适配四档。没有Claude/Kimi原生适配，不读取或保存Cookie、Token、账号ID；未安装／未配置不伪造百分比。
- 宠物 `idle_interval` 默认 **5秒**、0–60秒可调；完整段后停最后一帧再随机切换，0秒恢复旧行为。工作／思考等Agent状态无间隔；旧stock精确内存升级，自定义Lua及项目字节保留。
- 监督者独立复跑：宠物 **26 passed／1既有ignored**，usage后端7＋SceneVm3，前端24，cargo check、git diff --check及两套包内容／deep/strict验签全部通过。真实Codex经产品链路在隔离临时项目中返回Plus、5小时／7天窗口并成功渲染新帧；API无账号标识，未请求USB／音频。证据 `artifacts/subscription-usage/live-smoke/`、`supervisor/`。
- 当前运行 `target/subscription-usage-native/release/bundle/macos/Trofeo Studio.app`，PID **59114**，webserver，127.0.0.1:53287；0.16.0 arm64，83,566,995字节，ad-hoc／未公证。切换前备份 `target/subscription-usage-backup-20261203-114233`。
- 切换前后project/draft/applied.zip与display/runtime/ui.json逐字节一致，草稿SHA `dc4c64202a5a8afe15dedc9f3a56c2b87a6426eafa43ea7f641eff10af7b01b3`不变；现有10个组件不变，未自动添加用量组件或启动额度采集。USB“输出中”、音频启用、帧27→62、诊断为空；宠物23段与默认5秒属性已上屏生效。最终快照已目视复核。
- 屏幕未黑屏、亮度100，00:00–08:00定时黑屏当前未激活，未改显示设置。无Git commit。切换收据 `artifacts/subscription-usage/live/switch-result.json`，完整实现与测试历史见下节和V0_16_REPORT。

### Codex实现记录（历史）

- 宠物时间轴支持冻结恢复与晚tick跳过整周期，最新shipped Lua精确旧副本为 `studio-templates/zen/legacy/pet-motion-pack-v015.lua`。实现轮隔离Chrome宠物25＋usage22通过，全程临时数据、--no-usb。
- 订阅用量首轮Rust库138／7 ignored、相关集成35／3 ignored、原生1、API58、模式14、Chrome22通过；128幅四档／亮暗／状态／四向图像已检查。数据合同 `docs/subscription-usage-v1.md`，机器收据 `artifacts/subscription-usage/result.json` 与commands.json。

## 2026-12-03：订阅用量组件首轮完成（历史收据，0.16.0，未启动/切换）

- 新增可选 `usage.subscription` Lua 与 `usage.providers` 脱敏数据。仅当前已应用播放场景的启用/可见/有效绑定组件采集；打开旧项目不改字节/实例，不自动保存或应用。显式布局添加时物化可编辑Lua，保留同名定制文件，支持四档/亮暗/旋转/多场景/快照。
- Codex仅官方app-server额度读取；OpenUsage仅v2缓存，不刷新/登录/读凭证/启动App。本机OpenUsage未安装，实际配置提示已测；没有Claude/Kimi原生适配或真实账号查询。账号ID、OpenUsage账号键/显示标签在解析边界丢弃；动态窗口、单flight、取消代次、超时/输出限额及stale保留已测试。
- Rust库138/7 ignored、相关集成35/3 ignored、原生1、前端24与生产构建、API58、模式14、隔离Chrome22通过；128幅四档/亮暗/状态/四向SceneVm像素与节点断言，代表图已目视复核。所有运行验收临时cwd/数据/Agent home/profile、禁USB，usage Chrome音频关闭；零浏览器异常/console.error。
- 新包 `target/subscription-usage-native/release/bundle/macos/Trofeo Studio.app`，0.16.0 arm64，83,550,563字节（79.68MiB），deep/strict ad-hoc验签通过，未公证。最终Lua/前端/usage编译标记和依赖文件、两二进制内宠物23动作/885帧/887文件、许可全部核验。CLI `target/release/trofeo-studio`，0.16.0。
- **本轮只构建验收，不启动/安装/切换App**；用户指定运行包`target/pet-motion-pack-migration-native`、PID7280未访问/覆盖，真实项目/草稿与USB/音频/显示/黑屏未操作。历史自动切换授权不适用于本轮实现者，交监督者验收与后续切换。未git commit。
- 数据合同`docs/subscription-usage-v1.md`；报告`V0_16_REPORT.md`；机器收据`artifacts/subscription-usage/result.json`，含全部命令/退出码/日志/截图/包路径，未完成项为空。真实账号与物理LCD验收留给监督者，未虚构本机账号额度。

## 2026-12-03：早期原版宠物迁移修复已验收并切换（0.15.0）

- 根因是实际项目仍含更早期 stock Lua，`component_source` 白名单漏认其头部和空默认值，导致23段清单存在却仍走旧七段逻辑。修复仅增加由LEGACY精确派生的全文候选，在内存升级；自定义Lua、项目脚本及Bundle字节不改写。
- 监督者独立复跑：相关Rust **19 passed／1既有ignored**，`cargo check --offline --features studio --bin trofeo-studio`、`git diff --check`通过；新包deep/strict验签、887文件／885帧／23动作、23源WebM SHA、许可、Lua与前端逐字节核验通过。独立收据 `artifacts/pet-motion-pack/migration-supervisor-package/package.json`。
- 已切换至 `target/pet-motion-pack-migration-native/release/bundle/macos/Trofeo Studio.app`，当前PID **7280**，webserver，127.0.0.1:51518。切换前完整备份在 `target/pet-motion-pack-migration-backup-20261203-103738`。
- 切换前后 project.zip／draft.zip／applied.zip／display.json／runtime.json／ui.json 六文件逐字节一致；草稿SHA仍为 `dc4c64202a5a8afe15dedc9f3a56c2b87a6426eafa43ea7f641eff10af7b01b3`，revision／saved／applied=1／0／1，未自动放弃或应用草稿。
- 实机USB“输出中”、音频启用、帧序号24→60推进、诊断为空；`builtin:dsh` 23段与七类分组完整。最终LCD快照已目视复核，旧stock项目已实际使用新版较大主体。屏幕未黑屏、亮度100，00:00–08:00定时黑屏当前未激活，未改显示设置。未提交Git。

### Codex实现验收记录（历史）

- 新增自构造、无需artifacts/live的回归：三种原版×两种默认，实际SceneVm在 `builtin:dsh` 下使用新idle/working groups与每动作crop；追加注释或修改FPS默认的定制源码拒绝升级。修复前exit101，修复后19项通过。
- 新包0.15.0 arm64，83,297,027字节（79.4382MiB），ad-hoc、未公证。Codex实现轮未启动或切换App、未操作真实用户数据与硬件；完整命令和日志见CODEX_PROGRESS末节、`artifacts/pet-motion-pack/result.json`。

## 2026-12-03：DSH-PET多动作与逐动作裁剪（0.15.0，已完成，未切换）

- 在既有默认DSH/任意Agent聚合/随机待机/第三方独占上扩展。精选本地上游bea9f734ae540a5815db0dacee38093fd79c9a02的115段中23段，885帧/30,065,211字节（28.67MiB）；idle五段，其余六态各三段。原349帧逐字节未变；23段原始SHA-256、中文名、作者/来源/CC BY-NC-SA 4.0、NOTICE和转换说明保留，WebM不打包。离线复现scripts/build_pet_motion_pack.py。
- v1可选groups、clips.<id>.crop、source_commit；旧清单按动作计算一次，旧随包脚本仅在内存升级（legacy/pet-standalone-v015.lua），定制Lua与项目字节保持。完整片段随机非重复、同组别名不重启、终态一次后休闲、Agent抢占、独占无值普通idle、关闭响应、黑屏冻结/恢复跳帧、8帧/64MiB缓存均保留。用户dsh优先、builtin:dsh固定及40MiB项目配额语义不变。
- 每动作alpha>4全帧并集+3px，固定中轴160/落脚174（必要扩展）；宽动作底部对齐消除contain居中抬升，所有23动作×6尺寸落脚误差<3px。透明通道和完整画面保留。实际4×4待机同帧面积较上一版+33.45%，mini/nano约+34%；原工作段为保留高处特效约-2.3%，写代码/记录更紧凑。不能把所有动作都按待机尺寸放大，宽/高特效须保留完整安全范围。
- 最终专项Rust18/1既有ignored（动作5、默认3、独立3、独占3、v015 4）；Studio库109/6 ignored、场景6/1 ignored、外部4/1 ignored，相关唯一用例137 + 原生1。前端24/类型检查/构建、API58、模式14；Chrome最终导入20/默认19/独立20/独占24，外部54，共137，零页面异常；采集console.error的套件零错误。所有测试临时数据/Agent home/profile、--no-usb，进程与目录均清理。
- 沙箱内Chrome首次无调试端口/无stderr，退出清理后，已授权沙箱外的独立headless Chrome通过；没有访问主浏览器profile。用户测试Chrome启动崩溃明确不纳入本轮。外部jsonschema工具未安装，JSON字段兼容与Rust serde/语义边界已测，未加依赖。
- 最终独立包：target/pet-motion-pack-native/release/bundle/macos/Trofeo Studio.app，0.15.0 arm64，83,296,995字节（79.4382MiB），deep/strict ad-hoc验签通过。887素材文件/885帧、23源SHA、无WebM、App许可与当前Lua/全部前端在CLI/原生内逐字节核验通过；未公证。收据artifacts/pet-motion-pack/result.json和package.json，完整命令/日志见CODEX_PROGRESS末节。
- 监督者目视入口：artifacts/pet-motion-pack/contact-all-actions-4x4.png、comparison-previous-vs-current.png、contact-four-sizes-native-pixels.png；pixels/有212张PNG，覆盖全部动作×六尺寸、七态四向、四档默认状态字与前图；pixels.json有逐态指标。实现未完成项为空，实机大小/动作切换与验收后的自动切换交监督者。
- 本轮未启动/安装/切换新App；不操作真实PID85260、live App、真实用户数据/凭证/服务、USB/音频/显示/黑屏，不做Git提交，无额度/限流中断。历史保留如下。

## 2026-12-03：独立宠物收尾与第三方独占控制（0.15.0 未发布）

- 独立宠物原失败原因是Renderer强制不透明场景背景，透明像素统计把整画布当主体；已保留背景alpha，原断言/逻辑网格分支未改。320×308及311×295的4×4主体面积提升3.263/3.114倍，四档/四向/349帧安全范围/缓存通过。
- 队列1验收：独立专项3、单独裁剪1、相关宠物7/Agent16、前端24与构建、隔离API/Chrome20、release CLI build/check通过。Chrome夹具使用真实StopFailure终态与query刷新参数。独立包0.15.0 arm64/61.97MiB，deep/strict验签和351文件内容检查通过；只构建，未启动/安装/切换。
- 第三方独占实现位于external.rs/lua.rs/pet.lua：管理认证GET/PUT `/api/v1/external/pet-control`，选择已有启用应用的string状态与可选boolean关注字段；复用凭证/权限/TTL/原子快照。pet.dsh和agent.card跳过原绑定，Agent运行/关注等不能覆盖；无值/过期/撤销时普通idle，保持独占。原场景提供方/自定义绑定/响应开关原样保留，退出恢复。
- UI入口“第三方数据”，显示来源/TTL状态；提供方、响应开关、默认/自定义绑定禁用。配置独立于项目保存/应用，第三方凭证不能管理模式、场景、布局、绑定或组件。合同见STUDIO_README和docs/external-api-v1.md；新专项 `tests/studio_pet_control.rs` / `scripts/test_studio_pet_control.mjs`。
- 队列2专项Rust3、独立宠物3、外部Rust4、Lua5通过（原显式基准ignored）；最终前端24/构建、CLI build/check、隔离API/Chrome24通过，零浏览器异常/console.error/渲染诊断，原配置与三个项目快照保持。最终独立包同路径，包含两个队列最终源码，65,091,452字节（62.08MiB），0.15.0 arm64、deep/strict验签/351素材/最终脚本与前端内容核对通过。收据 `artifacts/standalone-pet/result.json` / `artifacts/pet-control/result.json`，完整命令在CODEX_PROGRESS。本轮测试进程与临时目录已清理，禁USB；不访问真实用户目录、凭证、服务或PID20445实例，不做Git提交、不启动/安装/切换App。

## 2026-12-03：内置默认 DSH-PET 已完成并切换（0.15.0）

- 正式源码 `studio-assets/pets/dsh/` 纳入七段349帧透明PNG、manifest/NOTICE，11,918,107字节；CLI与原生App二进制均内嵌全部351文件。与指定artifacts来源逐字节一致，七段WebM来源SHA-256匹配，原始WebM不打包。CC BY-NC-SA 4.0作者/来源/许可链接、非商业/相同方式共享及转换说明保留；App另附licenses/DSH-PET-NOTICE.txt。
- 透明宠物新实例默认 `dsh`，新/旧项目无需导入即用；旧脚本的空默认只在内存描述符更新，不改原Lua或已有显式选择。没有自动向场景添加组件、保存/应用或批量改写草稿。
- `dsh` 优先项目显式导入的同名素材，缺省回内置；`builtin:dsh` 固定内置，可从属性下拉框恢复且保留用户素材。内置运行路径 `pets/@builtin/dsh/` 只读内嵌字节；同路径用户资源保留但不能遮蔽内置。内置不进入Bundle/ZIP/快照，不占项目40MiB/1024条目/4套导入额度，缓存仍8帧/64MiB。
- 完整Rust234 passed/27 ignored；最终默认素材专项3 passed（含349帧RGBA/alpha、默认实际渲染、用户着色像素优先、保留路径碰撞及快照往返）。前端23/类型检查/构建、默认API/Chrome18、既有导入Chrome20、原API58、模式14、原生1全部通过。默认/同名用户/固定内置均保存/应用/重启通过，零浏览器异常与console.error；截图已目视检查。
- 独立App：`target/default-dsh-pet-native/release/bundle/macos/Trofeo Studio.app`，0.15.0 arm64，64,893,516字节（61.89MiB），严格deep/strict ad-hoc验签通过，未公证。监督者已独立复跑cargo check、专项3项、签名与351文件包内核验，并目视复核默认/旧项目/固定内置截图。复验：`python3 scripts/verify_default_pet_package.py`。完整记录 `artifacts/default-dsh-pet/result.json`、package.json与日志/PNG。
- Codex实现轮未操作真实PID86611、用户数据、USB/音频/显示或live App；测试全在临时数据/Agent home和隔离Chrome，禁USB，无额度/限流中断、无Git提交。
- 监督者随后按用户持续授权自动切换：当前PID 3030，Web Server端口51790。切换前备份在`artifacts/default-dsh-pet/live-switch-backup/`；draft/project/applied与display/runtime/ui切换前后逐字节一致。真实项目dsh与固定builtin:dsh均含七段动作，USB输出中、音频启用、诊断为空；屏幕未黑屏、亮度100%、定时黑屏禁用。未自动放弃/应用草稿，未提交Git。以下为历史记录。

## 2026-12-02：放弃草稿恢复已应用已完成（独立包，未切换）

- 新管理 API `POST /api/v1/discard-draft` 严格要求 revision，先校验全部已应用场景再提交，冲突 409；无已应用/校验失败 422，均不改草稿或快照。完整恢复场景/脚本/资源/绑定并保存，applied.zip 字节和 live VM/播放/运行设置保持。
- Studio 顶部中文按钮与二次确认，支持丢弃尚未验证的本地代码；成功清理撤销/网格/规则编辑并原地更新，冲突和失败保留代码并提示。
- Rust 231 passed / 27 ignored（专项 3），API/Chrome 30、旧 API 58、模式 14、前端 23、原生 1，check/前端构建/release CLI 全通过。零未捕获浏览器异常与 console.error，全部隔离禁 USB；详情 `artifacts/discard-draft/result.json`、STUDIO_README.md。
- 新 App：`target/discard-draft-native/release/bundle/macos/Trofeo Studio.app`，0.15.0 arm64，严格 ad-hoc 验签通过，未公证/启动/安装/替换。未读取真实数据目录或访问真实 App/API，真实草稿未触碰；未提交 Git。原 0.15.0 交付与天气修复记录保留如下。

## 2026-12-02：v0.15 透明宠物动画已完成

- 版本0.15.0；PC2005-cloud/dsh-pet正式来源为640×360 VP9-alpha WebM（替代历史atlas假设）。本地目录UI/CLI仅转换待机与六段工作动画；ffprobe/ffmpeg校验并离线输出320×180 RGBA PNG、类型化清单、原始SHA-256及NOTICE。
- 可选pet.dsh Lua组件复用image.asset/contain/图片缓存，四档、亮暗/主题、旋转、透明度和多场景；手动添加，旧场景不自动插入。复用agents.<provider>.state/needs_attention，完成与错误一次后idle；工作6fps上限12、idle2fps、单调时钟跳帧与黑屏冻结，沿用LCD调度。
- 素材来源/作者/CC BY-NC-SA 4.0（署名、非商业、相同方式共享）随项目保存/导出；原作者仓库 https://github.com/PC2005-cloud/dsh-pet 。代码MIT单列，App不包含动画。七段原始WebM及349 PNG仅保留artifacts/v0.15或隔离临时区。
- Rust228 passed/27 ignored；实际素材release专项另1通过，前端23/构建、原API58、模式14、HTTP/Chrome20、原生1、all-targets检查全部通过。144张四档状态快照代表图已检查；60帧开启平均5.91ms/p95 6.13ms（关闭3.64ms），宠物缓存1.76MiB，实际LCD11.89/2.00fps。RSS与测量边界见报告。
- 独立App：target/v015-native/release/bundle/macos/Trofeo Studio.app（50.46MiB），0.15.0、严格ad-hoc验签，未公证/安装/启动。报告V0_15_REPORT.md；导入与状态合同docs/pet-animation-v1.md、Schema同目录。
- 本轮未读取/修改真实Trofeo用户目录、未干扰当前App/USB/显示/黑屏，未启动DSH或接私有运行时，未访问真实凭证，未提交Git。已有外部API文档/测试改动原样保留。所有临时服务与隔离Chrome已清理，必做项完成。以下为历史记录。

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
