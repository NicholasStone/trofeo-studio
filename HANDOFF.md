# HANDOFF — Trofeo Vision LCD 副屏项目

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
