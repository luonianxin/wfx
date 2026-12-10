# WFX

秒开的 Windows 轻量文件浏览器 / 目录选择器。全局热键呼出，Miller 列浏览，键盘直达。

灵感来自 dsh-Desktop 的「选择工作区」弹窗：只做浏览与选择，不加载 Windows Shell 扩展、不生成缩略图、不逐项读取文件属性，所以打开大目录不会被资源管理器那套拖慢。

架构说明与交互式架构图见 [docs/architecture.md](docs/architecture.md)。

## 功能

- 全局热键 `Ctrl+Alt+Space` 呼出 / 收起，无边框悬浮置顶，托盘常驻
- 双击标题栏或点按钮最大化 / 还原
- Miller 列浏览：选中文件夹即预览其内容，`Enter` / `→` 深入，`←` / `Backspace` 返回
- 地址栏支持 `~`、`%USERPROFILE%` 与正反斜杠
- 当前列前缀过滤：直接输入字符即可筛选
- 文件与隐藏文件显示开关
- 复制绝对路径、在资源管理器中定位、用系统默认程序打开
- 文件复制/剪切/粘贴与 Windows 资源管理器互通（系统文件剪贴板）
- 右键菜单：新建文件夹 / 新建文件 / 重命名 / 复制 / 剪切 / 粘贴 / 属性 / 删除 / 打开命令提示符 / 打开 PowerShell
- 删除走回收站，删除前有确认；可从回收站还原
- 属性以内置面板展示（类型、大小、创建/修改/访问时间、只读/隐藏/系统/存档），可一键转系统属性对话框
- 底栏显示选中项的大小与修改时间（按需懒加载，不影响列表速度）
- 应用内设置面板（`Ctrl+,`）：热键、失焦自动隐藏、隐藏文件、是否列出文件、工作区命令、默认文件浏览器
- 目录列表 Rust 侧 LRU 缓存（64 条），返回上一层不重新读盘
- 可设为默认文件浏览器：按当前用户接管文件夹/驱动器打开与 Win+E，带恢复日志与一键恢复
- 单实例：再次启动只唤出已运行窗口

## 快捷键

| 按键 | 行为 |
| --- | --- |
| `Ctrl+Alt+Space` | 呼出 / 收起 |
| `Ctrl+,` | 打开设置 |
| 双击标题栏 | 最大化 / 还原 |
| `↑` `↓` | 当前列上下移动 |
| `→` `Enter` | 进入文件夹 / 打开文件 |
| `←` `Backspace` | 返回上一层 |
| 直接输入字符 | 当前列前缀过滤 |
| `Esc` | 清空过滤 → 收起窗口 |
| `Ctrl+L` | 编辑路径 |
| `Ctrl+H` | 显示 / 隐藏隐藏文件 |
| `Ctrl+C` | 复制选中项（应用内剪贴板） |
| `Ctrl+X` | 剪切选中项 |
| `Ctrl+V` | 粘贴到当前文件夹 |
| `Ctrl+Shift+C` | 复制选中绝对路径 |
| `F2` | 重命名 |
| `Ctrl+Shift+N` | 新建文件夹 |
| `Ctrl+Shift+T` | 在当前目录打开命令提示符 |
| `Alt+Enter` | 打开属性面板 |
| `Delete` | 移到回收站 |
| `Ctrl+Enter` | 在资源管理器中显示 |
| `F5` | 刷新当前列 |
| `Home` `End` `PgUp` `PgDn` | 跳首尾 / 翻页 |

## 命令行

```powershell
wfx.exe "<path>"                 # 打开文件夹；若是文件则打开父目录并选中
wfx.exe --shell-open "<path>"    # 默认文件浏览器接管使用；无路径时回到上次目录
wfx.exe --enable-shell           # 按当前用户启用接管（等同于设置页）
wfx.exe --disable-shell          # 恢复 Windows 资源管理器
```

默认文件浏览器接管只写 `HKCU\Software\Classes`，不需要管理员，也不修改
`explorer.exe`、`HKLM` 或 IFEO。启用信息记录在
`%APPDATA%\wfx\shell-integration.json`，应急恢复脚本在同目录的
`restore-shell.reg`。

## 开发

环境要求：Node ≥ 22.13、pnpm、Rust `x86_64-pc-windows-msvc`、Visual Studio C++ Build Tools（含 Windows SDK）、WebView2 Runtime。

构建脚本会自动通过 `vswhere` 找到 C++ 工具链并注入 `VsDevCmd` 环境（见 `scripts/windows-build-env.ps1`、`scripts/native-env.mjs`），无需手动开 Developer Command Prompt。

```powershell
pnpm install
pnpm icon            # 生成 assets/app-icon.png 与 src-tauri/icons/*
pnpm native:check    # cargo check（注入 MSVC 环境）
pnpm native:test     # cargo test（文件操作单元测试）
pnpm native:dev      # tauri dev
pnpm native:build    # 产出便携 exe（不打包安装器）
pnpm build           # 仅前端：vue-tsc + vite build
```

产物：`src-tauri/target/x86_64-pc-windows-msvc/release/wfx.exe`。`pnpm native:build` 成功后会自动把它复制到 `release/WFX-<version>-x64-portable/wfx.exe`，并打成同名 zip（`release/WFX-<version>-x64-portable.zip`）。产品名与版本号取自 `src-tauri/tauri.conf.json`。

## 配置

`%APPDATA%\wfx\settings.json`：

```json
{
  "hotkey": "Ctrl+Alt+Space",
  "showHidden": false,
  "includeFiles": true,
  "hideOnBlur": false,
  "lastDir": "C:\\Users\\you\\Desktop",
  "workspaceCommand": "code \"{path}\""
}
```

`workspaceCommand` 非空时，底栏会出现「工作区」按钮，把当前选中路径交给该命令（不经过 shell，`{path}` 会被替换为绝对路径）。

## 已知限制

- 从 ZIP、库、搜索结果等虚拟位置复制的内容暂不支持粘贴（只处理真实文件路径）
- 目标已存在同名项时直接报错，不提供覆盖/跳过对话框
- 复制大目录没有进度条与取消，拷贝在后台线程执行、界面不冻结
- 不支持复制符号链接、目录联接（会明确报错，避免递归成环）
- 暂不支持多选：WFX 发起的复制/剪切一次一项；从资源管理器复制的多个文件可以粘贴
- 删除只能整项移到回收站，没有永久删除入口，也没有撤销栈
- 属性面板不统计文件夹的递归大小（只显示文件大小）
- 默认文件浏览器接管只影响当前用户；打开/另存为对话框、已固定的任务栏入口仍由资源管理器处理
- 便携版移动位置后需要在设置页点击「修复入口」，让注册表命令指向新路径

## 设计约束

- 不调用 `SHGetFileInfo`：图标按扩展名在本地映射
- 不在 Rust 侧逐项 `stat`：列表只返回名称 / 是否目录 / 是否隐藏
- 大目录最多返回 20000 项，超出时底部提示
- 窗口常驻隐藏，热键只做 `show + focus`，不重建 WebView
