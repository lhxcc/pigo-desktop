# 桌面端 Rust/Go 重叠审计修复核查报告

- **核查日期**：2026-12-12
- **核查对象**：当前工作区未提交改动（43 个修改文件 + 7 个新增文件）
- **核查依据**：`docs/desktop-go-overlap-audit.html`（已同步至 v2.6）
- **基线版本**：HEAD `91c5542`（Merge pull request #9）
- **核查方式**：`git diff` 逐项对照报告声明 → 源码验证 → `go test` 验证 → HEAD 基线 worktree 对照排除既有失败

---

## 一、总体结论

**修复完成度高，可以进入提交流程，但仍有 2 处需决策、1 处建议清理。**

报告 v2.6 声明的处置项中，绝大多数能在未提交代码里找到对应实现，新增契约测试全部通过；4 个失败测试经 HEAD 基线对照证实为既有 Windows 路径问题，与本次修复无关。剩余问题是：Skill 工具名/参数名跨端未统一（影响 A2 核心目标）、工具输出预算仍是旧值且未在规格里声明为已知差异、Provider 侧留下两个无调用点的死代码函数。

| 维度 | 结论 |
|---|---|
| 报告声明项落地率 | 14/16 完全到位，2/16 部分到位 |
| 新增契约测试 | 全部通过 |
| 既有测试回归 | 无（4 个失败在 HEAD 基线同样失败） |
| 是否可以提交 | 可以，建议先处理或书面声明第四节残留项 |
| 当前安装包时效 | **已过时**（14:22 构建早于 16:40 的代码改动） |

---

## 二、逐项核查结果

### 2.1 报告 §8 处置项（R1–R7）

| 编号 | 问题 | 报告声明的处置 | 代码证据 | 结论 |
|---|---|---|---|---|
| R1 | 工具契约分叉 | Read offset 0-based；Glob→`pattern`；Grep 补 `include/outputMode/headLimit/caseInsensitive`；Bash `timeoutMs`/默认 60s/上限 6h | `internal/agenttool/read_tool.go`、`search_tool.go`、`bash_tool.go` + `contract_test.go` | **到位**（Edit 为报告明示豁免；输出预算见 4.2） |
| R2 | Skill 语义冲突 | 改为文档型 + `skill` 工具，移除「每技能派生一个子代理」死代码 | `internal/runtime/skills.go` 删除 `SubAgentSpec`/`SkillTool`/`filterToolsByName`；新增 `internal/agenttool/skill_tool.go`；`run.go` 注册；`skills_test.go` | **基本到位**（参数名残留见 4.1） |
| R3 | Plan/Goal 两套状态机 | 写入规格声明 | `desktop/docs/spec/08-meta/decisions-log.md` 及 zh-CN 版 2026-12-12 条目 | **到位** |
| R4 | 调度两套模型 | 同上 | 同上 | **到位** |
| R5 | 检查点手工镜像 | 小窗口推导收进 `internal/compaction.SettingsForWindow`；契约测试钉住字段镜像 | `internal/compaction/tokens.go`、`desktop/sidecar/internal/runtime/compaction.go`（删本地副本）、`compaction_record_test.go` | **到位** |
| R6 | Provider 结构重复 | 类型别名 + 委托 `providercfg` | `desktop/sidecar/internal/protocol/protocol.go`、`provider.go` | **到位**（死代码见 4.3） |
| R7 | 子代理/插件模型差异 | 写入规格声明 | decisions-log 2026-12-12 条目（含子代理上限 16、插件风险审批） | **到位** |

### 2.2 报告 §10 补充问题（D1–D9）

| 编号 | 问题 | 处置声明 | 代码证据 | 结论 |
|---|---|---|---|---|
| D1 | 定时任务无自动触发 | 补 runner，仅 `permissionMode=auto` 自动运行 | 新增 `src-tauri/src/scheduler.rs`；`rpc/mod.rs::scheduled.due`；`scheduled.rs`、`router.rs`、`boot.rs` 接线 | **到位** |
| D2 | Plan 非只读 | 移除 Bash | `sidecar/internal/runtime/tools.go` 的 `hostToolNamesByMode["plan"]` | **到位**（Goal 保留 Bash，符合报告） |
| D3 | MCP 零审批 | 按声明风险，缺省 Medium | `host-core/src/permissions.rs::tool_risk_with_declared` | **到位** |
| D4 | 协议版本不协商 | `sidecar.configure` 校验版本 | `server.go` 返回 `PROTOCOL_MISMATCH`；`boot.rs:203-214` 双向校验；`server_test.go` | **到位** |
| D5 | 记忆双轨 | 规格声明：桌面不注入 pigo memory | decisions-log + 8 语言 `/dream` 文案 | **到位** |
| D6 | OAuth 刷新 | 核实无需改代码，规格声明 | decisions-log（每请求 `GetAPIKey`、60s 提前刷新、401 终止） | **到位** |
| D7 | 会话存储不互通 | 单向导入 + 声明不互通 | decisions-log | **到位** |
| D9 | 默认 shell 不同 | 结果回显 `details.shell` | `bash_tool.go::shellName` + `bash_tool_test.go` | **到位** |

### 2.3 报告文档本身

报告已同步更新到 v2.6，§8 的 R1/R2/R3/R4/R5/R6/R7 和 §10 的 D1–D9 都补写了「v2.4/v2.5/v2.6 已完成/收口」标记，落地顺序也已移除被否定的「Skill 128/256KiB」动作，v2.1 补记了 catalog 上限 16 与全路径。**报告与代码状态基本一致。**

---

## 三、测试验证

### 3.1 新增/修改的契约测试（全部通过）

| 测试 | 结果 |
|---|---|
| `TestToolSchemaContract` | PASS |
| `TestReadOffsetIsZeroBased` | PASS |
| `TestSettingsForWindowKeepsSmallWindowsUsable` | PASS |
| `TestShellNameIsTheExecutableBase` | PASS |
| `TestSkillIsDocumentStyle` | PASS |
| sidecar `./internal/runtime`、`./internal/server` 全量 | PASS |

### 3.2 失败测试责任归属

以下 4 个测试在当前工作区失败，但在 HEAD 基线 worktree 中**同样失败**，确认为既有 Windows 路径分隔符问题，非本次修复引入：

- `internal/agenttool`: `TestFindGlob`（期望 `sub/deep.go`，实际 `sub\deep.go`）
- `internal/agenttool`: `TestBashToolGuardBlocksEscapeAndNamesRoot`（`/tmp/leaked.txt` 在 Windows 上未被 pathguard 拒绝）
- `internal/runtime`: `TestFormatSkillsForPrompt`、`TestFormatSkillsForPromptAbsoluteLocation`（期望 `/skills/weather.md`，实际 `D:\skills\weather.md`）

> 注：`TestFormatSkillsForPrompt` 的断言文案已由用户同步改为「Use the skill tool...」，改动本身正确；失败仅在 location 的既有路径断言上。

---

## 四、残留问题（需处理或书面声明）

### 4.1 Skill 工具名/参数名跨端未统一 —— 影响 A2 核心目标

| 端 | 工具名 | 参数 |
|---|---|---|
| 桌面（sidecar `skill.go` / host-core catalog） | `Skill` | `id` |
| CLI（新增 `internal/agenttool/skill_tool.go`） | `skill` | `name` |

语义已经统一为文档型，但提示词/技能里若写「调用 `Skill` 工具、传 `id`」，在 CLI 侧不被识别，反之亦然。这正是 A2「跨端复用技能、提示词、工具调用示例」要解决的问题。

**建议**：CLI 侧参数同时接受 `name`/`id` 别名；工具名按产品决策择一或注册别名；在 `contract_test.go` 增加对应断言。

### 4.2 工具输出预算未对齐且未声明

| 维度 | host-core | Go CLI（当前） |
|---|---|---|
| Read 单行 | ≤16,384 字符 | `readToolMaxLines = 2000` |
| 搜索上限 | Grep 默认 200 条 | `searchMaxResults = 1000` |
| Bash 输出 | 96KB + spill 512KB | `bashMaxOutputBytes = 30000` |

报告 §8 落地顺序在 v2.5 把这三项移出了待修清单，但 decisions-log 里**也未将其声明为已知差异**。属于无声遗漏。

**建议**：二选一——按 host-core 对齐（改 3 个常量），或在 decisions-log 补一条「输出预算为有意差异」并说明理由。

### 4.3 Provider 侧死代码

`desktop/sidecar/internal/runtime/provider.go` 的 `resolveAPIStyle` 和 `providerBaseURL` 两个 wrapper 已无调用点（`buildProvider` 直接调用 `providercfg.ResolveAPIStyle` / `cfg.EffectiveBaseURL()`）。功能无影响，但与 R2 中主动清理死代码的标准不一致。

**建议**：直接删除这两个函数及其注释。

### 4.4 Edit 未移植 —— 可接受

`edit` 仍为 `old_string/new_string/replace_all`，未移植 host-core 的 `tag+ops` hashline 机制。这是报告 v2.4 **明示**的已知差异（移植成本远高于其余四项，需单独立项），不计为遗漏。

---

## 五、时效与后续动作

1. **安装包已过时**：14:22 构建的版本早于 16:40 的代码改动（`build.rs` +305 行、新增 `app.manifest`、`permissions.rs` 等），当前未提交代码尚未被打进任何包。
2. **建议顺序**：
   - 处理 4.1 / 4.2 / 4.3（或书面声明为已知差异）
   - 跑一次完整 `go test`（注意既有 4 个 Windows 路径失败）
   - 重新构建安装包并同步便携目录
   - 提交（当前所有改动均未暂存、未提交）

---

## 附：未提交改动分类

| 类别 | 文件 |
|---|---|
| 工具契约 | `internal/agenttool/{read_tool,search_tool,bash_tool}.go` + 测试 + `contract_test.go` |
| Skill | `internal/runtime/{skills.go,skills_test.go,orchestration_test.go}`、`internal/agenttool/skill_tool.go`、`internal/cli/run/run.go` |
| 压缩 / Provider | `internal/compaction/{tokens.go,tokens_test.go}`、`desktop/sidecar/internal/runtime/{compaction.go,provider.go,subagent.go,tools.go}`、新增 `compaction_record_test.go` |
| 桌面调度 / 权限 / 协议 | `src-tauri/{scheduler.rs,build.rs,boot.rs,main.rs,router.rs,events.rs}`、`host-core/{scheduled.rs,permissions.rs,rpc/mod.rs}`、`app.manifest`、sidecar `server.go` + 测试 |
| 规格 / i18n | `decisions-log.md` 中英双份、`06-host-rpc-protocol.md` 中英双份、8 个语言文件 |
| 构建配置 | `desktop/apps/desktop-tauri/src-tauri/build.rs`、新增 `app.manifest` |
| 非代码 | `docs/desktop-go-overlap-audit.html`（v2.6，未跟踪）、`.trae-html-share-packages/`（未跟踪） |
