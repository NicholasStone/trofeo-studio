# Agent 状态与 Hook 接入

Studio v0.10.5 的 Agent 组件在属性顶部直接选择自动、Kimi、Codex、Claude Code、Cursor 或 DSH，选择后自动设置全部默认绑定。原始数据绑定收在“高级绑定”中，默认折叠；旧项目的自定义绑定仍保留。显示当前项目、工具、简短的可见任务摘要、状态和更新时间。自动模式优先显示等待授权、等待回答的会话，其次是授权审核和执行中的会话。

## 接入 Codex / Claude Code

1. 选中 Agent 组件并选择 Codex 或 Claude Code；未接入时点击面板中的“安装 Hook”，会自动选择对应客户端。也可从左侧组件库打开“Agent 接入”。
2. 选择客户端，在引导界面点击 **自动安装**。Codex 使用 `~/.codex/hooks.json`，Claude Code 使用 `~/.claude/settings.json`；命令使用当前正在运行的 App/CLI 的绝对路径和数据目录。
3. 安装器备份原文件后合并配置，保留其他设置和 Hook，只替换指向本 Studio 数据目录的接收命令。安装结果显示配置和备份路径；备份位于 Studio 数据目录的 `backups/hooks/`。重复点击不会重复添加；配置无效或超过 1 MiB 时停止，不覆盖原文件。也可下载/复制 JSON，手动合并 `hooks` 字段。
4. 在客户端审核并启用配置，重新开始会话。Codex 可使用 `/hooks` 审核和信任。页面中的来源变为 **Hook** 表示已经收到事件。

Studio 只读检查 `~/.codex/hooks.json` 或 `~/.claude/settings.json` 中指向当前 Studio 数据目录的接收命令，配置内容不会放入数据源。未接入时显示安装提示；有配置但没有近期事件时显示“Hook 已配置，等待事件”，不将其当作已工作。最近 15 分钟收到本机 Hook 事件时显示“已收到 Hook 事件”，支持自行接入的客户端。无法读取/解析配置时提示检查；模拟数据不检测真实配置。Kimi、Cursor、DSH 使用本地会话适配时无需安装 Hook。只有在引导界面点击“自动安装”才写入所选客户端的配置；打开引导、选择 Agent 或启动 Studio 不会安装。安装器不更改客户端的权限、信任和审批设置。

App 移动到其他位置后，在新位置打开并再次点击“自动安装”，即可更新当前 Studio 的命令路径。CLI 也可导出配置：

```sh
./target/release/trofeo-studio agent-hooks-config --provider codex
./target/release/trofeo-studio agent-hooks-config --provider claude
```

接收命令读取 stdin JSON，向本机 Studio 数据目录中的 `agent-hooks/<provider>/` 写入小型状态文件。App 未运行时也能接收，打开后读取最后状态。命令正常及失败时均不向 stdout 输出审批结果，退出码为 0；只记录状态，客户端继续原有审批流程。无需监听新端口或配置 API 密钥。

## 事件与状态

| 事件 | 状态 |
|---|---|
| SessionStart | 等待输入 |
| UserPromptSubmit | 处理中，记录截断的任务摘要 |
| PreToolUse | 执行中，记录工具名和描述或文件名 |
| PermissionRequest | Claude：等待授权；Codex：授权审核中 |
| Notification: permission_prompt | 等待授权，需要处理 |
| Notification: idle_prompt / elicitation_dialog、Elicitation | 等待回答 |
| PostToolUse / PostToolUseFailure | 优先按 tool_use_id 移除相应工具和授权等待，继续处理 |
| ElicitationResult | 清除对应的问答等待 |
| Stop / StopFailure | 已完成 / 执行失败 |
| Interrupt / SessionEnd | 已中止 / 未运行 |

Codex 的 PermissionRequest 在审批路由确定之前触发，可能由自动审核处理，因此默认不标记“需要用户处理”。发送方提供 `requires_user_input: true`、`approval_route: "user"` 或 `approvals_reviewer: "user"` 时才显示等待授权。客户端只暴露授权请求和工具结束事件时，两者之间不能单靠 Hook 判断授权是否已经通过；Claude 可用其实时会话状态补充，其他情况保留“授权审核中”直至后续明确事件。

接收端只接受已知的事件名。状态文件仅保存会话 ID、状态、项目名、工具名和截断摘要；原始命令、环境变量、工具输出及思考内容不落盘，也不读取账号密钥文件。记录按会话隔离，子 Agent 使用独立 ID，文件锁与原子替换保护并发上报。长期没有后续事件的执行/等待记录会标记状态未知。

## 其他 Agent 与日志回退

| Agent | 本地来源 | 授权识别 |
|---|---|---|
| Kimi | Kimi Work、`~/.kimi-code/sessions`、`~/.kimi/sessions` 的主 Agent wire.jsonl | interaction.request 的 approval/question 与 interaction.resolved |
| Codex | `~/.codex/sessions` | 明确的审批请求事件；普通未返回工具调用只表示执行中 |
| Claude Code | `~/.claude/projects`，及 `~/.claude/sessions/<pid>.json` | 有效 PID 对应实时状态的 permission prompt / sandbox request |
| Cursor | `~/.cursor/projects/*/agent-transcripts` | 会话结束和 AskUserQuestion；缺少明确权限事件时不推断授权等待 |
| DSH | `~/.dsh/sessions` 的 session.v4.jsonl.zstd 或 JSONL | approval/asked、approval/decided |

新 Hook 优先于同一会话的日志；更新的明确客户端实时状态或明显更新的会话记录可接管过期 Hook。多个会话中，等待处理的会话优先于仅仅更忙、更常写日志的会话。已结束的旧会话保留最后上下文，过期的未结束记录显示状态未知。

日志扫描、增量读取和 DSH zstd 解压在后台进行；预览及 USB 渲染只读取快照。默认每秒检查。扫描目录数、最近会话数、单行、压缩窗口和解压总量都有上限。模拟模式使用明确标注的示例数据。

数据源包含 `agents.snapshots` 数组和 `agents.<provider>.state/status/project/activity/tool/model/detail/stats/source/needs_attention`。新增 `hook_status`、`hook_message` 字符串字段，同时存在于数组对象和各 provider 的独立来源中；状态为 not_installed / configured / connected / unreadable / not_required / demo，初始化时可为 unknown。内置 LCD Agent 组件在缺 Hook 时显示提示，普通尺寸继续保留实际运行状态和任务信息。旧 `agents.kimi.*` 字符串绑定继续有效。

测试或自定义安装可设置 `TROFEO_AGENT_HOME` 替代主目录，也可设置 `TROFEO_KIMI_SESSIONS`、`TROFEO_CODEX_SESSIONS`、`TROFEO_CLAUDE_SESSIONS`、`TROFEO_CURSOR_SESSIONS`、`TROFEO_DSH_SESSIONS` 指定单独日志根目录。Hook 的 `--data-dir` 应与 Studio 使用同一个目录。

## 自定义 Hook

支持其他客户端时，将其事件转换为同一 JSON 格式即可。例如：

```json
{
  "session_id": "my-session",
  "hook_event_name": "PermissionRequest",
  "cwd": "/workspace/my-project",
  "tool_name": "Bash",
  "tool_use_id": "tool-1",
  "requires_user_input": true,
  "tool_input": { "description": "运行测试" }
}
```

将 JSON 通过 stdin 传给 `trofeo-studio agent-hook --provider dsh`（或 kimi/codex/claude/cursor）。macOS App 可执行文件使用 `--agent-hook` 参数；“Agent 接入”生成的配置已经处理路径引号和数据目录。

参考：[Codex Hooks](https://learn.chatgpt.com/docs/hooks)、[Claude Code Hooks](https://code.claude.com/docs/en/hooks)、[MacTR AI](https://github.com/m1ng-li/mac-thermalright-ai-monitor)。Kimi/DSH 适配依据本机日志结构；Windows/Linux 路径和安装包尚未实机验证。

关联建议：PreToolUse、PermissionRequest 和 PostToolUse 应传入相同的 `tool_use_id`；没有 ID 时使用工具名与参数摘要回退关联。异步 `request_user_input_async` 工具与同步问答一样显示等待回答。
