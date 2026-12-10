# WFX 架构与 DBX 借鉴

交互式架构图：打开 [`wfx-architecture.html`](./wfx-architecture.html)（支持明暗切换、缩放、按节点聚焦）。
图源规格：[`architecture.archify.json`](./architecture.archify.json)。

## 为什么参考 DBX

DBX（`D:\workspace\dsh\dbx-main`）是一个已经跑通的 Tauri 2 + Rust + Vue 3 桌面应用，体积控制在 25 MB 量级。WFX 要解决的是「Windows 资源管理器打开慢」，需要的是同一类形态：单进程、原生窗口、Web 技术渲染界面、Rust 直接读文件系统。

但 DBX 是数据库工具，按 100+ 数据库驱动做了大量分仓；WFX 只有一个产品面，直接照搬它的工程规模会得不偿失。所以这次是**借结构、借启动路径、借构建方式，不借体量**。

## 架构总览

```text
Vue 视图层 ── 响应式 Store ── IPC 封装 ──┬── 命令：目录读取 ──┐
                                          │                  ├── Windows 文件系统
                                          └── 命令：文件与动作 ┘
                                                   │
                                    AppState（设置 + LRU 目录缓存）
```

- **前端**只做渲染与交互：Miller 列、路径栏、右键菜单、设置/属性/输入面板都在 `src/components`，共享状态集中在 `src/store.ts`。
- **IPC 层**（`src/lib/ipc.ts`）是唯一的后端入口，所有命令都有类型化签名，页面里不出现裸字符串。
- **命令层**按域拆分：`commands/fs.rs`（读目录、驱动器、路径解析）、`commands/fileops.rs`（新建/重命名/复制/属性）、`commands/act.rs`（打开/定位/文本剪贴板）、`commands/clipboard.rs`（Windows 文件剪贴板）、`commands/shell.rs`（默认文件浏览器接管与恢复）、`commands/win.rs`（窗口显隐）。
- **状态层**只有一个 `AppState`：设置 + 64 条目录 LRU 缓存 + 热键错误槽 + 首实例待打开路径。写操作成功后整体失效缓存。
- **系统边界**清晰：文件操作走 `std::fs`，驱动器枚举和属性对话框走 `Win32`，两者都不经过资源管理器的 Shell 扩展。

## 从 DBX 借鉴并落地的做法

### 1. 单 app 结构，而不是 monorepo

DBX 用 pnpm workspace + `apps/desktop` + `crates/*`，因为要同时维护多驱动、CLI、MCP。WFX 只有一个前端和一个 Rust crate，拍平成一个 `src/` + 一个 `src-tauri/` 即可。

**收益**：依赖少、构建快、新人一眼能看懂目录。

### 2. 窗口先隐藏，前端就绪再显示

DBX 在 `tauri.conf.json` 里设 `visible: false`，前端挂载完成后调用命令再 `show()`。WFX 沿用：`win_ready` 命令里 `show + set_focus`，窗口创建到首帧之间没有白闪。

**代价**：如果前端初始化抛异常，必须保证 `finally` 里照样 `win_ready`，否则窗口永远不出现——这一点在 WFX 的 `App.vue` 里显式处理了。

### 3. 命令按域拆分并集中注册

DBX 的 `commands/` 有 80+ 个文件，但每个文件只服务一个域。WFX 照这个粒度切了 4 个域文件，全部在 `lib.rs` 的 `generate_handler!` 里注册一次。

**收益**：新增功能时只动一个文件；review 时能按域看。

### 4. capabilities 最小权限

DBX 的 `capabilities/default.json` 显式列出窗口能力，而不是给 `core:all`。WFX 只开了实际用到的窗口能力（`start-dragging`、`show/hide`、`maximize` 系列等）。大部分逻辑放在 Rust 侧，前端能碰到的系统能力很窄。

### 5. 单一 AppState + 缓存

DBX 有 `AppState` 这类集中状态。WFX 把设置、目录缓存、热键错误都收在一个 `Mutex` 包里：

- `list_dir` 命中缓存直接返回，返回上一层不重新读盘；
- **写操作（新建/重命名/复制移动）成功后清空缓存**，否则列表会显示旧数据——这是实测踩到的真 bug，不是设计时就想到的。

### 6. 默认文件浏览器接管（HKCU）

不照搬 Argus 的 IFEO：`explorer.exe` 是桌面外壳进程，劫持它会破坏任务栏与登录，且 Win+E、桌面双击等入口并不统一走 `CreateProcess`。WFX 改为按当前用户写 `HKCU\Software\Classes`：

- `Directory` / `Drive` 的默认动词设为 `open`，命令指向 `wfx.exe --shell-open "%1"`；
- 覆盖 Win+E 的 CLSID `{52205fd8-5dfb-447d-801a-d0b52f2e83e1}` 的 `opennewwindow\command`；
- 注册「用 WFX 打开」右键动词（目录、目录背景、驱动器）。

安全模型与 Argus 一致：先把每个值的原始状态写入 `%APPDATA%\wfx\shell-integration.json`（`Prepared → Active → Restoring → Restored`），写入后读回核验，恢复时只处理与本次写入完全一致的值，第三方配置保留。发现已有非 Explorer 的动词或 Win+E 配置时拒绝启用。不写 HKLM、不写 IFEO、不修改注册表权限。命令行提供 `--enable-shell` / `--disable-shell`，设置页提供同样的开关与「修复入口」；便携版路径变化后按需更新命令。

已知边界：打开/另存为对话框、已固定的任务栏入口仍由 Explorer 处理；Win+E 的 CLSID 覆盖属于未公开行为，需按 Windows 版本实测。

### 7. 构建环境注入

MSVC 不是装在 Program Files，而是便携版在 `D:\tools\Leaf-BuildTools`。`scripts/windows-build-env.ps1` 用 `vswhere` 找到安装路径、跑 `VsDevCmd.bat`，把 `LIB/PATH/WindowsSdkDir` 导出成 JSON；`native-env.mjs` 合并进 `process.env` 并追加静态 CRT 参数。

**收益**：不需要 Developer Command Prompt，CI 和本机走同一条路径。

### 8. release profile 与发布物

对标 DBX 的体积意识，WFX 的 release profile 是 `opt-level = "s"` + `lto = "thin"` + `codegen-units = 1` + `panic = "abort"` + `strip`，配合 `+crt-static`，最终 exe 约 3.98 MB。

发布物命名借了 leaf-editor 的习惯：`release/WFX-<version>-x64-portable/wfx.exe` 加同名 zip，构建成功后自动生成。

## 刻意没有照搬的

| DBX 的做法 | 为什么 WFX 不用 |
| --- | --- |
| pnpm workspace + 多 crate | 单产品，拆开只增加构建复杂度 |
| pinia / vue-router / vue-i18n | 只有一个窗口、一种语言，用 `reactive` 足够 |
| shadcn-vue 组件层 | 界面小，手写 CSS 更可控，也少一层依赖 |
| Web 版 / Docker / MCP | 与「轻量本地文件浏览器」无关 |
| IFileOperation 原生复制 | 首版用基础递归复制，先把语义跑通 |

## 实测踩到的坑（值得记住）

1. **Vue 响应式只认代理**：把 `makeColumn()` 返回的原始对象直接改属性，界面不会更新（两列一直「加载中」）。必须写入 `store.columns` 后再从数组取代理来操作。
2. **缓存必须有失效路径**：加了 LRU 缓存之后，新建文件夹成功但列表不刷新。所有写命令补上 `invalidate()` 后恢复。
3. **WebView2 默认右键菜单会漏出来**：只给行和列绑了 `contextmenu`，列区右侧空白仍会弹「返回/刷新/打印」。根节点统一 `preventDefault`，空白区改弹自己的菜单。
4. **DPI 虚拟化会骗人**：非 DPI 感知的 PowerShell 截图会把窗口坐标算歪，看起来像「最大化后按钮消失」。做 DPI 感知后再截图才看清真相。
5. **合成输入不等于真实输入**：SendKeys 会受输入法影响，测试命名操作时改用剪贴板粘贴，结果才可复现。

## 性能取舍

| 决策 | 原因 |
| --- | --- |
| 不调用 `SHGetFileInfo` | 系统图标提取是资源管理器卡顿的主要来源之一 |
| 列表不逐项 `stat` | 只返回名称/是否目录/是否隐藏，大小和时间在选中时懒加载 |
| 20000 项上限 | 超大目录截断并提示，避免一次性渲染压垮界面 |
| 窗口隐藏不销毁 | 热键只做 `show + focus`，不重建 WebView |
| 同卷移动优先 `rename` | 原子且快；跨卷才退化成复制后删源 |

## 后续演进

- 复制/剪切改用 `IFileOperation`：原生进度条、冲突对话框、可撤销
- 把文件列表写入系统剪贴板（`CF_HDROP`），实现与资源管理器互贴
- 多选（Ctrl/Shift 点选），当前一次只能操作一项
- 属性面板增加文件夹递归大小（按需计算，带超时上限）

## 图表生成方式

```powershell
# 校验（9 项制品检查 + showcase 构图检查）
node bin/archify.mjs validate architecture docs/architecture.archify.json --quality showcase --json

# 生成单文件 HTML
node bin/archify.mjs deliver architecture docs/architecture.archify.json docs/wfx-architecture.html --quality showcase --json

# 多视口包含性与截图检查
node bin/archify.mjs visual-check docs/wfx-architecture.html --json
```

当前结果：校验 9/9 通过、0 错误 0 警告；1440×900 / 1600×1000 / 1920×1080 / 2048×1320 四个视口无溢出，最小投影文字 8.4px。
