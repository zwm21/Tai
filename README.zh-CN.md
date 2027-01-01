<div align="center">
    <p><a href="README.md">English</a> | 简体中文</p>
    <img src="rust/app/public/logo.png" alt="Tai" width="96"/>
    <h1>Tai - Windows 与 macOS 软件与网站使用时长统计</h1>
    <p>在 Windows 与 macOS 上统计软件使用时长和网站浏览时长，数据只存在本地。</p>
    <p>2.0 用 Rust + Tauri 重写：更轻、更快，换上了全新的界面，可以直接读取 1.x 的数据。</p>
    <p>加入 TG 群：<a href="https://t.me/+ui-Mz3rf_UwzYmEx">https://t.me/+ui-Mz3rf_UwzYmEx</a></p>
</div>

## 界面预览

<table>
  <tr>
    <td align="center" colspan="2"><b>概览</b>：屏幕时间、洞察、时段热力、分类、网站、应用排行、走势和时间线，一屏看完</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/overview.png" alt="概览" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>深色模式</b>：跟随系统，也可以手动切换</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/overview_dark.png" alt="深色模式" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>明细 · 应用</b>：用过的全部应用，按小时分组；右侧看几点用、常一起用的、零碎程序、从哪天开始用的</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/apps.png" alt="明细 · 应用" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>明细 · 网站</b>：直接显示看过的网页标题</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/sites.png" alt="明细 · 网站" width="800"/></td>
  </tr>
  <tr>
    <td align="center"><b>应用详情</b></td>
    <td align="center"><b>网站详情</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/app_detail.png" alt="应用详情" width="400"/></td>
    <td><img src="docs/screenshots/site_detail.png" alt="网站详情" width="400"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>分类</b>：时间花在哪几类、近 13 个月占比、分类大事记、每天用得最多的是哪类，左下帮你先归大头</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/categories.png" alt="分类" width="800"/></td>
  </tr>
  <tr>
    <td align="center"><b>分类成员</b></td>
    <td align="center"><b>设置</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/members.png" alt="分类成员" width="400"/></td>
    <td><img src="docs/screenshots/settings.png" alt="设置" width="400"/></td>
  </tr>
</table>

## 1.x 风格

不想一屏看那么多图表，可以用「1.x 风格」（2.7.0 里叫「极简」）。它照着 Tai 1.x 做：页面、布局、配色和操作方式都和 1.x 一样，记录和数据用的是新版。

<table>
  <tr>
    <td align="center"><b>概览</b></td>
    <td align="center"><b>统计</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/simple_overview.png" alt="1.x 风格 · 概览" width="400"/></td>
    <td><img src="docs/screenshots/simple_stats.png" alt="1.x 风格 · 统计" width="400"/></td>
  </tr>
  <tr>
    <td align="center"><b>详细</b></td>
    <td align="center"><b>应用详情</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/simple_data.png" alt="1.x 风格 · 详细" width="400"/></td>
    <td><img src="docs/screenshots/simple_app.png" alt="1.x 风格 · 应用详情" width="400"/></td>
  </tr>
</table>

| 页面 | 内容 |
| --- | --- |
| 概览 | 用得最多的应用和网站，下面是「更多」。各显示几个可以在 设置 → 常规 → 概览页 里改 |
| 统计 | 总时长、应用量和最长使用；柱状图有默认、汇总、分类三种视图，点一根柱子就列出那段时间用了什么；下面是分类占比和最为频繁 |
| 详细 | 这段时间用过的全部应用或网站，可以搜索 |
| 分类 | 每个分类一张卡片，点进去看成员；点「选择」打勾就能归类 |
| 应用和网站详情 | 时长统计和按月的日历；网站还会列出看过的每个网页 |

**怎么切换**：第一次打开 2.7.0 或更新的版本时会问你用「1.x 风格」还是「完整」，以后随时能换：「完整」里是 设置 → 外观 → 界面，「1.x 风格」里是 设置 → 常规 → 界面。两种界面用的是同一份数据，换来换去不会丢东西。

**和「完整」的区别**：洞察、时段热力、时间线、自定义概览、分类只看工作时间、窗口明细、分类整理、AI 判断、AI 工具查询、提醒、自动备份和多套配色只在「完整」里有；「1.x 风格」和以前一样，可以选一个主题色。记录和深色模式两边都有。

## 功能

| 功能 | 说明 |
| --- | --- |
| 软件时长 | 记录前台窗口的使用时长，按小时汇总（同时支持识别正在操作的无焦点置顶快捷面板，如 Windows 上的 Quicker、macOS 上的 Raycast / Alfred）；离开电脑时自动停止计时（可关闭，多久算离开可以自己选），Windows 下用手柄操作也算在用 |
| 网站时长 | 配合浏览器扩展（Chrome / Edge / Firefox）记录每个网页的浏览时长和标题 |
| 窗口明细 | 同一个软件里每个窗口（文档、小程序、模拟器等）各用了多久；可以按标题把窗口算进别的分类（macOS 如需记录窗口标题，可在系统设置中授予「辅助功能」权限） |
| 时间范围 | 所有页面都可以按 日 / 周 / 月 / 年 / 自定义 查看，并和上一段时间对比；一天可以从 0 到 6 点开始算，熬夜的时间算进前一天 |
| 洞察 | 用大白话告诉你今天和平时有什么不同，比如"比平时多用了 1.5 小时" |
| 自定义概览 | 概览上的卡片可以添加、删除、移动，想多大就多大；也可以自己组合图表：选看什么、按什么分、哪段时间，再从 33 种图里挑一种。点概览左上角的方格按钮，或者 设置 → 外观 → 自定义概览，随时可以恢复默认 |
| 分类 | 给应用和网站分类；按名称、运行目录或网址写规则自动归类；网站可以算进应用分类，时间从浏览器里分出来；未分类的大头一目了然，可批量归类、拖拽归类、撤销；可以只看每天的工作时间，几点到几点自己定 |
| 分类整理 | Tai 自带一份分类库，认识常用的软件和网站，可以帮你归类：只整理还没分类的、新出现的自动归类并弹通知告诉你归到哪里，或者全部重新整理，改动前先看清单。也可以一次删除自己的分类，直接换成系统分类。之后都可以撤销。默认关闭，在 设置 → 分类整理 里使用 |
| AI 判断 | 分类库认不出来的，可以用你自己的 OpenAI 或 Jev key 让 AI 判断该归到哪里，也可以填别的平台或本机模型的地址（兼容 OpenAI 接口的都行，如 DeepSeek、Ollama），已经有分类的不会发送。看名字认不出来的，会先看网站首页，再问你选的模型，缺少的分类按你的使用情况新建（后两步要用 OpenAI 的 key 或自定义服务）。点一次就全部做完，还是认不出来的归到「其他」，过程看得见，确认后才会归类。ChatGPT 和 Codex 的订阅不包含 API，不能当 key 用 |
| 后台计时与任务接口 | 统计音乐播放器、副屏软件等在后台运行或发声的时长；同时开放本机任务计时接口（HTTP JSON 与内置命令行 / Hooks），支持 Claude Code、Codex、Alma 等多个 AI 智能体或仿真渲染脚本在后台并行上报有效工作时长（推理执行时计时，等待确认或空闲驻留时不计时，锁屏期间仍可统计），记入各应用的后台计时且不算进屏幕总时长。默认关闭，在 设置 → 行为 → 外部任务计时接口 里开启并一键复制配置 |
| AI 工具查询 | 支持 MCP 的 AI 工具（Claude、Codex、Cursor、Cherry Studio 等）可以直接问 Tai：今天用了多久、某天几点在做什么、哪个文档花的时间最多，以及各个后台应用或并行 AI 智能体的后台有效工作时长。只能读取，不能修改。默认关闭，在 设置 → 数据 → 允许 AI 工具查询 里打开，再把显示的配置填进 AI 工具 |
| 合并应用 | 软件改名后变成两个时，右键并成一个，以后用旧名字启动也算在一起；合并前自动备份 |
| 过滤与白名单 | 按进程名、网址或正则表达式忽略不想统计的软件和网站；也可以只统计白名单里的软件或网站 |
| 关联进程 | 多屏工作时，让一组软件同步累计时长 |
| 使用时长提醒 | 给应用、网站或分类设每天的分钟数，当天用到了就弹系统通知 |
| 实时显示 | （Windows）在任务栏上看正在用的应用用了多久，在桌面上放一块今天的总时长、分类和每小时用量；两个默认都关闭，在 设置 → 实时显示 里打开 |
| 备份与合并 | 自动备份到你选的文件夹（可以放在网盘里）；另一台电脑的记录可以合并进来，不会重复计算 |
| 数据导出 | 把指定时间段的数据导出为 CSV（UTF-8 带 BOM，Excel 可直接打开），也可以复制成表格直接粘贴 |
| 语言 | 简体中文和英文。新安装时跟随系统语言，可以在 设置 → 常规 里切换 |
| 两种界面 | 「完整」一屏放很多图表，「[1.x 风格](#1x-风格)」是 1.x 的那几页；两种用的是同一份数据 |
| 外观 | 浅色 / 深色 / 跟随系统，有多套配色，图表颜色取自各应用和网站的图标；可以调界面缩放、字体和圆角 |

## 快速开始

### 1. 安装

#### 下载安装包（推荐）

1. 打开 Release 页面：https://github.com/woijfwefw/Tai/releases
2. 在最新版本的 `Assets` 里任选一个下载：
   - `Tai_x.y.z_x64-setup.exe`：Windows 安装版（x64），装到当前用户目录，不需要管理员权限；手动升级时直接覆盖安装，数据会保留
   - `Tai_x.y.z_x64_portable.zip`：Windows 免安装版（x64），解压到任意文件夹后运行 `tai-app.exe`，数据保存在 exe 同目录
   - Windows on Arm 设备：`Tai_arm64_x.y.z-setup.exe` 或 `Tai_arm64_x.y.z_portable.zip`
   - macOS（Apple Silicon，M1–M5）：`Tai_macos_x.y.z_arm64.dmg`
   - macOS（Intel）：`Tai_macos_x.y.z_x64.dmg`
3. 启动后系统托盘（或 macOS 菜单栏）里会出现 Tai 图标

> **macOS 首次启动说明**：打开 `.dmg` 将 `Tai.app` 拖入「应用程序」文件夹。由于开源构建暂未附加付费 Apple 开发者公证签名，首次打开若提示“无法验证开发者”，可在 **系统设置 → 隐私与安全性** 底部点击 **仍要打开**，或在终端执行 `xattr -cr /Applications/Tai.app`。基础软件与网站时长统计无需任何隐私权限；如需按窗口标题拆分明细，可在 **设置 → 记录 → 窗口标题** 中按提示开启「辅助功能」权限。

以后的新版本可以在 Tai 里检查：设置 → 关于 → 检查更新。Windows 版点「下载并更新」会自动下载安装并重新打开（2.7.0 之后支持，更早版本需先手动覆盖安装一次）；macOS 版会打开对应 Release 页面，下载新的 `.dmg` 拖入「应用程序」覆盖即可（`~/Library/Application Support/Tai` 中的记录会完整保留）。Windows 下用 Scoop 安装的见下面。

#### 用 Scoop 安装（Windows）

```powershell
scoop bucket add tai https://github.com/woijfwefw/Tai
scoop install tai/tai
```

升级前先退出 Tai（托盘图标右键退出），再运行 `scoop update tai`。数据保存在 Scoop 的 `persist\tai` 文件夹里，升级不会丢。

winget 还在准备中，暂时不能用它安装。

> **Windows 提示**：不需要以管理员身份运行 Tai，以管理员权限运行的软件也能统计。给 Tai 勾选「以管理员身份运行」后，Windows 登录时会拦下它，开机自启会失效。
>
> Windows 版需要 Microsoft Edge WebView2 运行时（Windows 10 / 11 一般已自带，安装包检测到缺少时会自动下载）；macOS 版直接使用系统自带的 WebKit。

### 2. 启用网站统计（可选）

1. 在 设置 → 网站统计 中打开「启用网站浏览统计」
2. 安装浏览器扩展：
   - Chrome / Edge：在 Chrome 应用商店安装 [Tai 网页时长](https://chromewebstore.google.com/detail/tai-web-time/lojcjfcbehkdeflbmjjannobpongigdn)。Edge 第一次从这里安装时，会问是否允许来自其他商店的扩展，选「允许」
     - 装过旧的扩展 Tai Sentry，或者用压缩包装过的话，把旧的移除，只留商店里的这个
     - 打不开 Chrome 应用商店：在 [Releases](https://github.com/woijfwefw/Tai/releases/latest) 下载 `Tai_extension_chrome_x.y.z.zip`，解压到一个固定的文件夹（装好后不要删）；打开 `chrome://extensions`（Edge 是 `edge://extensions`），打开「开发者模式」，点「加载已解压的扩展程序」（Edge 叫「加载解压缩的扩展」），选择这个文件夹。这样装的扩展不会自动更新，要更新就下载新的压缩包覆盖这个文件夹，再在扩展页面点一下扩展上的刷新按钮
   - Firefox：在 Mozilla 扩展商店安装 [Tai Sentry](https://addons.mozilla.org/firefox/addon/tai-sentry/)（社区维护）。商店里的 0.2 版在你离开电脑再回来后，要切换一次标签页或窗口才会继续计时；仓库里的 [WebExtensions/Firefox](WebExtensions/Firefox) 已经改好这一点，但还没有上架
3. 扩展通过本机的 `ws://127.0.0.1:8908/TaiWebSentry` 把当前网页的浏览时长发给 Tai，不经过任何外部服务器。[扩展会发送什么](WebExtensions/PRIVACY.md#隐私说明tai-网页时长)

### 3. 导入旧数据、换电脑

**从 1.x 迁移**

1. 先退出 1.x（托盘图标右键退出）
2. 第一次启动 2.0 时，会自动找到 1.x 的数据并询问是否导入（记录、图标、设置）。导入只是复制，旧版的文件不会改动
3. 没有自动找到时，可以在 设置 → 数据 → 导入数据 里选择 1.x 的文件夹
4. 导入后记得关掉 1.x 的开机自启，否则两个版本会同时运行（导入完成时也会提示）
5. 若旧版 1.5.0.x 数据库存在个别日期的日总计虚高（高于当日分时记录之和），在 **设置 → 数据** 中会出现一键「校准旧版异常日总计」按钮，自动备份数据库后将异常日总计与当日分时记录对齐

**合并还是替换**

2.0 里已经有记录时，导入前可以选：

- **合并**：把那份数据里这里没有的记录加进来，设置保持不变。同一份数据导入多次也不会重复计算。两台电脑同一时段都在用时，时长会相加，每个应用每小时最多算 1 小时
- **替换**：用那份数据换掉现在的全部记录和分类

两种方式都会先把现在的记录备份到 `Data/backup`。

**备份和恢复**

在 设置 → 数据 → 自动备份 里选一个文件夹，Tai 会定期把记录另存一份，放在网盘同步文件夹里也可以。要恢复时，在 导入数据 里选那个备份文件，再选「替换」。备份只含记录和分类，不含设置、图标和窗口标题。

**只带走分类**

设置 → 数据 → 分类 可以把分类、归类规则和各应用、网站的归类导出成一个文件，在另一台电脑上导入。文件里有应用名、网站域名和按窗口标题归类的文字，没有时长。

### 4. 卸载

1. 在 设置 → 启动 中关闭「开机自启动」（如果开了）
2. Windows 下卸载程序或直接删除程序目录；macOS 下将「应用程序」中的 `Tai.app` 移到废纸篓（如需连同本地记录一起删除，再删掉 `~/Library/Application Support/Tai`）

## 从源码运行（开发者）

### 环境要求

- Windows 10 / 11（x64 或 Arm64），或 macOS 11+（Apple Silicon 或 Intel）
- [Rust](https://www.rust-lang.org/tools/install)：版本由 `rust/rust-toolchain.toml` 固定，rustup 会自动安装
- [Node.js](https://nodejs.org/) 20.19+ 或 22.12+
- Windows 需 Microsoft C++ 生成工具和 WebView2；macOS 需 Xcode Command Line Tools（`xcode-select --install`），参考 [Tauri 环境准备](https://tauri.app/start/prerequisites/)
- Tauri CLI（可选）：`cargo install tauri-cli --version 2.13.1 --locked`（更旧的版本不认识安装程序的部分设置）；不装的话把下面的 `cargo tauri` 换成 `npm run tauri`

### 克隆项目

```bash
git clone https://github.com/woijfwefw/Tai.git
cd Tai/rust/app
```

### 安装前端依赖

```bash
npm ci
```

### 启动开发模式

```bash
cargo tauri dev
# 或者用项目自带的 Tauri CLI，不用另外安装：
npm run tauri dev
```

开发时建议把数据目录指到一个单独的文件夹，以免影响正在使用的 Tai：

```powershell
# Windows (PowerShell)
$env:TAI_ROOT = "D:\tai-dev"; cargo tauri dev
```

```bash
# macOS
TAI_ROOT=/tmp/tai-dev npm run tauri dev
```

### 运行测试

```bash
cd rust
cargo test -p tai-core
cargo clippy -p tai-core -p tai-app
```

### 打包

```bash
cd rust/app
cargo tauri build
```

Windows 输出位置：`rust/target/release/bundle/nsis/Tai_<version>_x64-setup.exe`，程序本体是 `rust/target/release/tai-app.exe`；macOS 输出位置：`rust/target/release/bundle/macos/Tai.app` 与 `rust/target/release/bundle/dmg/Tai_<version>_<arch>.dmg`

### 构建便携目录

仓库根目录的 `Publish-Portable.ps1` 用于构建 Tauri 免安装目录。

1. 按上面的环境要求准备好 Rust、Node.js、C++ 生成工具和 WebView2，并在 `rust/app` 目录执行 `npm ci`。
2. 在仓库根目录运行：

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\Publish-Portable.ps1
   ```

3. 脚本会校验 `tauri.conf.json`、`package.json`、`rust/Cargo.toml` 三处版本一致，调用 `npm run tauri -- build --no-bundle --ci` 构建前端与 Release 版 `tai-app.exe`，并在 `publish\Tai-<版本>-x64-portable\` 下生成便携目录（数据保存在 `tai-app.exe` 同目录，无需压缩；运行仍需 WebView2 运行时）。

如需覆盖 `rust/rust-toolchain.toml` 指定的工具链，可通过 `-Toolchain` 参数指定（例如 `-Toolchain stable`）。如需构建保留的 1.x C# / WPF 版本便携包，旧版脚本保留在提交 `80b96ef` 中。

### 发布新版本

1. 改版本号（同时改 `tauri.conf.json`、`package.json`、`package-lock.json`、`Cargo.toml` 和 `Cargo.lock`）：

   ```bash
   node rust/scripts/set-version.mjs x.y.z
   ```

2. 提交改动并推送，然后打标签并推送标签：

   ```bash
   git push
   git tag vx.y.z
   git push origin vx.y.z
   ```

3. GitHub Actions 会自动打包，并创建一个草稿 Release，附带 Windows 安装版与免安装版、macOS `.dmg` 安装镜像（各有一个 `.sha256` 校验文件）和浏览器扩展
4. 到 Release 页面检查说明和文件，没问题就点发布
5. 发布后更新 Scoop 和 winget 的清单，步骤见 [packaging/README.md](packaging/README.md)

> 只想试打包、不发布：在 GitHub 的 Actions → Release 里点 Run workflow（workflow 文件要先合并到 master 才有这个按钮），打包好的文件在这次运行的 Artifacts 里下载。
>
> 标签和三处版本号对不上时，打包会直接失败并提示。

### 项目结构

| 目录 | 内容 |
| --- | --- |
| `rust/crates/tai-core` | 核心：前台窗口追踪、SQLite 存储、统计查询、配置、网站扩展的 WebSocket 服务 |
| `rust/app/src-tauri` | Tauri 外壳：窗口、托盘 / 菜单栏、单实例、开机自启、命令接口 |
| `rust/app/src` | 界面：Vue 3 + TypeScript |
| `rust/app/locales` | 各语言的界面文字 |
| `rust/app/design` | 各页面的设计说明 |
| `WebExtensions` | Chrome / Edge 与 Firefox 浏览器扩展 |
| `bucket`、`packaging` | Scoop 和 winget 的安装清单 |
| `Core`、`UI`、`Updater` | 1.x 的 C# / WPF 版本源码 |

## 数据与隐私

- Windows 版所有数据保存在本机程序目录下的 `Data\data.db`（不加密的 SQLite）和 `Data\AppConfig.json` 里；macOS 版保存在 `~/Library/Application Support/Tai/Data/`（`data.db` 和 `AppConfig.json`）
- 窗口标题（如文档名、聊天窗口名）只保存在本机，可在设置里关闭，也可以排除单个应用。浏览器和密码管理器默认不记录。自动备份不含窗口标题；导出的 CSV 和分类文件可能含有
- 时间线（每个应用从几点用到几点）只保存在本机，可在设置里关闭。自动备份和导出的 CSV 里含有时间线
- 用自带的分类库整理时全部在本机完成，不发送也不下载任何东西。默认关闭，你不用它就什么都不做
- 只有填了自己的 key 或自定义服务并点「让 AI 判断」，才会把没有分类的程序名、文件说明、产品名、公司名或网站域名，以及你的分类名称发给你选的服务（OpenAI、Jev 或你自己填的地址）。看域名认不出来的网站，Tai 会自己打开它的首页，把标题和简介一起发送；已经不存在的域名只发送主域名。填了 OpenAI 的 key 或自定义服务，还认不出来或没有合适分类的会再问它，并发送你的分类名称和各个分类占用时间的百分比。不发送窗口标题、文件路径、时长、内网名字和已忽略的应用、网站。key 在本机加密保存，不会进备份、导出和日志
- Tai 只在四种情况下联网：开启网站统计后下载网站图标（先向网站下载，下载不到再向 DuckDuckGo 要，它会因此知道网站的域名，但不知道具体网页）；你点「检查更新」或打开「启动时检查更新」（默认关闭）时，向 GitHub 查询最新版本和更新内容；你点「下载并更新」时，从 GitHub 下载新版本；你保存 key、设置自定义服务或点「让 AI 判断」时，向 OpenAI、Jev 或你自己填的地址提问，点「让 AI 判断」时还会打开没有分类的网站的首页
- 只有打开「允许 AI 工具查询」（默认关闭），你添加了 Tai 的 AI 工具才能读取使用时长、时间线、窗口标题和网址。Tai 只在本机回答它，它会不会再发给自己的服务商，由那个工具决定
- 除此之外，Tai 不会收集或上传你的任何信息
- 网站扩展与外部任务计时接口（默认关闭，仅监听本机 `127.0.0.1:8909` 并拦截浏览器网页跨站请求）都只和本机的 Tai 通信

## 免责声明

1. 本项目为开源工具，按现状提供，不对统计结果的准确性、完整性作任何保证。
2. 统计数据可能包含个人隐私（如网页标题、窗口标题、软件使用记录），请妥善保管 `Data` 目录，分享截图或导出文件前请自行检查。
3. 请在遵守所在地法律法规和单位规定的前提下使用本项目。

## 致谢

1. **[Planshit/Tai](https://github.com/Planshit/Tai)**：Tai 1.x 原作者
2. **[Tauri](https://tauri.app/)**
3. **[Vue](https://vuejs.org/)**
4. **[rusqlite](https://github.com/rusqlite/rusqlite)**

## 贡献

欢迎提交 Issue 和 Pull Request 来改进这个项目，中文、英文都可以。想增加一种语言，见 [docs/translating.md](docs/translating.md)。

提交 PR 前请看一下这几点：

- 改了界面，就在 PR 里放上改动前和改动后的对比图。[#452](https://github.com/woijfwefw/Tai/pull/452) 是一个好例子
- 用 AI 写代码没有问题，但要先在自己电脑上运行过，并且亲眼看过效果
- 自己要清楚这个 PR 改了什么、为什么改，不要让 AI 生成完就直接提交
