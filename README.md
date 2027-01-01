<div align="center">
    <p>English | <a href="README.zh-CN.md">简体中文</a></p>
    <img src="rust/app/public/logo.png" alt="Tai" width="96"/>
    <h1>Tai - app and website time tracker for Windows &amp; macOS</h1>
    <p>See how long you use each app and website. Your data is stored on your own computer.</p>
    <p>Version 2 is rewritten in Rust + Tauri: lighter, faster, with a new interface. It reads the data of 1.x.</p>
    <p>Join the Telegram group: <a href="https://t.me/+ui-Mz3rf_UwzYmEx">https://t.me/+ui-Mz3rf_UwzYmEx</a></p>
</div>

## Screenshots

<table>
  <tr>
    <td align="center" colspan="2"><b>Overview</b>: screen time, insights, hours, categories, websites, top apps, trends and the day as a timeline on one screen</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/overview.png" alt="Overview" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>Dark mode</b>: follows your system, or switch it yourself</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/overview_dark.png" alt="Dark mode" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>Activity · Apps</b>: every app you used, hour by hour. On the right: when you use them, which ones go together, and since when</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/apps.png" alt="Activity, apps" width="800"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>Activity · Websites</b>: with the titles of the pages you read</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/sites.png" alt="Activity, websites" width="800"/></td>
  </tr>
  <tr>
    <td align="center"><b>App details</b></td>
    <td align="center"><b>Website details</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/en/app_detail.png" alt="App details" width="400"/></td>
    <td><img src="docs/screenshots/en/site_detail.png" alt="Website details" width="400"/></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><b>Categories</b>: where your time goes, the last 13 months, what changed, and the top category of each day. The biggest uncategorized apps are listed first</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/categories.png" alt="Categories" width="800"/></td>
  </tr>
  <tr>
    <td align="center"><b>Inside a category</b></td>
    <td align="center"><b>Settings</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/en/members.png" alt="Inside a category" width="400"/></td>
    <td><img src="docs/screenshots/en/settings.png" alt="Settings" width="400"/></td>
  </tr>
</table>

## 1.x style

If you do not want that many charts on one screen, use “1.x style” (called “Simple” in 2.7.0). It is modelled on Tai 1.x: the same pages, arrangement, colors and controls, on top of the new tracking and data.

<table>
  <tr>
    <td align="center"><b>Overview</b></td>
    <td align="center"><b>Statistics</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/en/simple_overview.png" alt="1.x style, overview" width="400"/></td>
    <td><img src="docs/screenshots/en/simple_stats.png" alt="1.x style, statistics" width="400"/></td>
  </tr>
  <tr>
    <td align="center"><b>Details</b></td>
    <td align="center"><b>App details</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/en/simple_data.png" alt="1.x style, details" width="400"/></td>
    <td><img src="docs/screenshots/en/simple_app.png" alt="1.x style, app details" width="400"/></td>
  </tr>
</table>

| Page | What is on it |
| --- | --- |
| Overview | The apps and websites you used most, and more of them below. Settings → General → Overview page sets how many |
| Statistics | Total time, number of apps and the longest used one. The bars have three views: stacked by category, in total, and the categories side by side. Click a bar to list what you used then. Below are the categories and what you used most |
| Details | Every app or website you used in the period, with a search |
| Categories | A card for each category. Click it to see its members, and tick what belongs to it with “Choose” |
| App and website details | The time as bars and a calendar of the month. For a website also every page you viewed |

**How to switch**: Tai asks once whether you want “1.x style” or “Full”, when you first open version 2.7.0 or later. Change it at any time: in “Full” under Settings → Appearance → Layout, in “1.x style” under Settings → General → Layout. Both use the same data, so nothing gets lost.

**What only “Full” has**: insights, the hours heat map, the timeline, customizing the overview, counting only your working hours, the windows of an app, automatic sorting, AI decisions, questions from AI tools, reminders, automatic backups and the color themes. “1.x style” lets you pick one accent color, as Tai 1.x did. Tracking and dark mode are in both.

## Features

| Feature | What it does |
| --- | --- |
| App time | Records how long each window is in front, added up by hour (including cursor-hovered floating tool panels such as Quicker on Windows or Raycast / Alfred on macOS). It pauses when you leave the computer (you can turn this off or choose after how many minutes). On Windows, a gamepad counts as using the PC |
| Website time | With the browser extension (Chrome / Edge / Firefox) it records the time and title of each page |
| Windows of an app | Shows how long you used each document, mini program or emulator window of an app. Windows can count in another category by their title (on macOS, grant Accessibility permission in System Settings if you want window title breakdown) |
| Periods | Every page can show a day, week, month, year or your own range, compared with the period before. A day can start as late as 6 AM, so a late night counts for the day before |
| Insights | Says in plain words what is different today, such as “1.5 hours more than usual” |
| Your own overview | Add, delete, move and resize the cards of the overview, or build your own charts: pick the data, how to split it, the period and one of 33 kinds of charts. Use the grid button at the top left of the overview, or Settings → Appearance → Customize overview. The default can be restored at any time |
| Categories | Group apps and websites. Rules sort them automatically by name, folder or address. A website can count in an app category, its time is then taken out of the browser. Categorize many at once or by dragging, with undo. Can count only your working hours, from and to the hours you set |
| Automatic sorting | A built-in library knows common programs and websites and can sort them for you: only what has no category yet, new ones as they show up (a notification says where they went), or everything again, with a list to look through before anything changes. Or delete your own categories in one go and use the built-in ones. All of it can be undone later. Off by default: Settings → Sorting |
| AI decisions | For what the library doesn't know, AI can decide with your own OpenAI or Jev key, or with another platform or a model on your computer: enter the address of anything that speaks the OpenAI API, such as DeepSeek or Ollama. Nothing that has a category is sent. What the name doesn't tell is looked up on the website's own start page, then a model you choose is asked, and categories you are missing are added, based on what you use (these two need an OpenAI key or your own service). One click does all of it, what still can't be recognized goes to “Other”, you can watch every step, and nothing is sorted before you confirm. ChatGPT and Codex subscriptions don't include the API and can't be used as a key |
| Background &amp; task timing | Counts apps while they run or play sound behind other windows, and provides an optional local task-timing interface (HTTP JSON, CLI and ready-to-copy hooks) so multiple parallel AI agents (Claude Code, Codex, Alma, etc.) or batch jobs (tests, simulations, rendering) can report active execution time—pausing while idle or waiting for user confirmation, and continuing across screen lock—without inflating total screen time. Off by default: Settings → Tracking → External task timing |
| Questions from AI tools | AI tools with MCP (Claude, Codex, Cursor, Cherry Studio and others) can ask Tai how long you worked today, what you did on some day at some time, which document took the most time, or how long parallel AI agents worked in the background. They can only read. Off by default: turn on Settings → Data → Let AI tools ask Tai, then enter the configuration shown there in the AI tool |
| Merge apps | When a renamed program shows up twice, right-click to merge the two. Time under the old name counts there from then on. A backup is saved first |
| Ignore list and allowlist | Leave out apps and websites by process name, address or regular expression, or track only the apps or websites on the allowlist |
| Linked apps | For work on several screens: a group of apps counts time together |
| Reminders | Set minutes per day for an app, a website or a category and get a system notification when you reach them |
| Live display | (Windows) See how long you have used the current app on the taskbar, and today’s total, categories and hours on your desktop. Both are off by default: Settings → Live display |
| Backup and merging | Saves a copy to a folder of your choice automatically, a cloud folder works too. Records of another computer can be merged in without counting anything twice |
| Export | Saves any period as CSV (UTF-8 with BOM, opens in Excel), or copies it as a table to paste |
| Languages | English and Simplified Chinese. New installs follow your system language, and you can change it in Settings → General |
| Two layouts | “Full” shows many charts on one screen, “[1.x style](#1x-style)” has the pages of Tai 1.x. Both use the same data |
| Appearance | Light, dark or follow system, with several color themes. Chart colors come from the icons of your apps and websites. Zoom, font and corners can be changed |

## Getting started

### 1. Install

#### Download (recommended)

1. Open the releases page: https://github.com/woijfwefw/Tai/releases
2. Pick one file under `Assets` of the latest version:
   - `Tai_x.y.z_x64-setup.exe`: Windows installer (x64). It installs for your user only and needs no administrator rights. To update by hand, install over the old version, your data is kept
   - `Tai_x.y.z_x64_portable.zip`: Windows portable (x64). Unzip it anywhere and run `tai-app.exe`. The data is saved next to the exe
   - Windows on Arm: `Tai_arm64_x.y.z-setup.exe` or `Tai_arm64_x.y.z_portable.zip`
   - macOS (Apple Silicon, M1–M5): `Tai_macos_x.y.z_arm64.dmg`
   - macOS (Intel): `Tai_macos_x.y.z_x64.dmg`
3. Tai starts and shows an icon in the system tray (or macOS menu bar)

> **macOS first launch**: Open the `.dmg` and drag `Tai.app` into `Applications`. Because the open-source build is not notarized with a paid Apple Developer certificate yet, if macOS says it cannot verify the developer, open **System Settings → Privacy & Security** and click **Open Anyway**, or run `xattr -cr /Applications/Tai.app` in Terminal. Basic app & website time tracking needs no permissions; optional window title tracking uses **Accessibility** permission (Settings → Recording → Window titles).

Later versions can be checked inside Tai: Settings → About → Check for updates shows what is new. On Windows, “Download and update” gets it, installs it and opens Tai again (from versions after 2.7.0); on macOS, it opens the release page so you can download the new `.dmg` and drag `Tai.app` into `Applications` (your records in `~/Library/Application Support/Tai` are kept). If you use Scoop on Windows, see below.

#### Scoop (Windows)

```powershell
scoop bucket add tai https://github.com/woijfwefw/Tai
scoop install tai/tai
```

Quit Tai before you update (right-click the tray icon), then run `scoop update tai`. The data is in Scoop’s `persist\tai` folder and survives updates.

winget is not available yet.

> **Windows notes**: Do not run Tai as administrator. It also tracks apps that run as administrator. If you tick “Run this program as an administrator” for Tai, Windows blocks it at sign-in and it no longer starts with Windows.
>
> On Windows, Tai 2 needs the Microsoft Edge WebView2 Runtime. Windows 10 and 11 usually have it, and the installer downloads it if it is missing. (On macOS, Tai uses the built-in system WebKit.)

### 2. Track websites (optional)

1. Turn on “Track websites” in Settings → Websites
2. Install the browser extension:
   - Chrome / Edge (or other Chromium browsers): install [Tai Web Time](https://chromewebstore.google.com/detail/tai-web-time/lojcjfcbehkdeflbmjjannobpongigdn) from the Chrome Web Store. The first time, Edge asks whether to allow extensions from other stores: choose “Allow”
     - If you have the old extension Tai Sentry, or installed this one from the zip file, remove the old one and keep only the one from the store
     - If you can't open the Chrome Web Store: download `Tai_extension_chrome_x.y.z.zip` from the [latest release](https://github.com/woijfwefw/Tai/releases/latest) and unzip it into a folder that you keep. Open `chrome://extensions` (`edge://extensions` in Edge), turn on “Developer mode”, click “Load unpacked” and choose the folder. An extension installed this way does not update itself: unzip the new file over this folder and click the reload button of the extension on that page
   - Firefox: install [Tai Sentry](https://addons.mozilla.org/firefox/addon/tai-sentry/) from the Mozilla store (maintained by the community). After you come back to the computer, version 0.2 in the store counts again only once you switch tabs or windows. [WebExtensions/Firefox](WebExtensions/Firefox) in this repository has the fix but is not in the store yet
3. The extension sends the time of the current page to Tai over `ws://127.0.0.1:8908/TaiWebSentry` on your own computer. No other server is involved. [What it sends](WebExtensions/PRIVACY.md)

### 3. Import old data, change computers

**Move from 1.x**

1. Quit 1.x (right-click the tray icon)
2. On its first start, Tai 2 looks for the data of 1.x and asks whether to import it (records, icons, settings). It only copies, the old files stay as they are
3. If it finds nothing, choose the folder of 1.x yourself in Settings → Data → Import data
4. Then turn off “start with Windows” in 1.x, or both versions run at the same time. Tai reminds you of this after the import
5. If some days in your old 1.5.0.x database had inflated daily totals (above the sum of the hourly records on the same day), Settings → Data shows a one-click **Repair inflated 1.x daily totals** button that backs up the database and aligns those days with their hourly records

**Merge or replace**

When Tai 2 already has records, you can choose:

- **Merge** adds the records you do not have yet and keeps your settings. Importing the same data again counts nothing twice. If both computers were used at the same time, the time is added up, at most 1 hour per app per hour
- **Replace** puts that data in place of all your records and categories

Both save your present records in `Data/backup` first.

**Back up and restore**

Choose a folder in Settings → Data → Automatic backup, and Tai saves a copy of your records there from time to time. A cloud folder works too. To restore, choose the backup file in Import data, then “Replace”. A backup holds records and categories, but no settings, icons or window titles.

**Take only the categories**

Settings → Data → Categories exports the categories, their rules and what is sorted into them as a file for another computer. It contains app names, website domains and window title rules, but no times.

### 4. Uninstall

1. Turn off “Start at login” in Settings → Startup, if it is on
2. On Windows, uninstall Tai or delete its folder; on macOS, move `Tai.app` from `Applications` to the Trash (and delete `~/Library/Application Support/Tai` if you also want to remove your local records)

## Run from source

### What you need

- Windows 10 / 11 (x64 or Arm64), or macOS 11+ (Apple Silicon or Intel)
- [Rust](https://www.rust-lang.org/tools/install): the version is set in `rust/rust-toolchain.toml`, rustup installs it by itself
- [Node.js](https://nodejs.org/) 20.19+ or 22.12+
- On Windows: Microsoft C++ Build Tools and WebView2; on macOS: Xcode Command Line Tools (`xcode-select --install`). See the [Tauri prerequisites](https://tauri.app/start/prerequisites/)
- Tauri CLI (optional): `cargo install tauri-cli --version 2.13.1 --locked` (older versions do not know all settings of the installer). Without it, use `npm run tauri` in place of `cargo tauri` below

### Get the code

```bash
git clone https://github.com/woijfwefw/Tai.git
cd Tai/rust/app
npm ci
```

### Start in development mode

```bash
cargo tauri dev
# or with the Tauri CLI of the project, nothing else to install:
npm run tauri dev
```

Use a separate data folder, so that the Tai you use every day is not touched:

```powershell
# Windows (PowerShell)
$env:TAI_ROOT = "D:\tai-dev"; cargo tauri dev
```

```bash
# macOS
TAI_ROOT=/tmp/tai-dev npm run tauri dev
```

### Run the tests

```bash
cd rust
cargo test -p tai-core
cargo clippy -p tai-core -p tai-app
```

### Build

```bash
cd rust/app
cargo tauri build
```

On Windows, the installer is `rust/target/release/bundle/nsis/Tai_<version>_x64-setup.exe` and the program itself `rust/target/release/tai-app.exe`. On macOS, the app bundle is `rust/target/release/bundle/macos/Tai.app` and the disk image `rust/target/release/bundle/dmg/Tai_<version>_<arch>.dmg`.

### Publish a new version

1. Set the version (in `tauri.conf.json`, `package.json`, `package-lock.json`, `Cargo.toml` and `Cargo.lock` at once):

   ```bash
   node rust/scripts/set-version.mjs x.y.z
   ```

2. Commit and push, then tag it and push the tag:

   ```bash
   git push
   git tag vx.y.z
   git push origin vx.y.z
   ```

3. GitHub Actions builds everything and creates a draft release with the Windows installers & portable zips, macOS `.dmg` disk images (each with a `.sha256` file) and the browser extensions
4. Check the text and the files on the releases page, then publish it
5. Afterwards update the Scoop and winget manifests, see [packaging/README.md](packaging/README.md) (in Chinese)

> For a test build without a release, use Run workflow in Actions → Release on GitHub (the button appears once the workflow file is in master). The files are under Artifacts of that run.
>
> The build stops with an error when the tag does not match the version numbers.

### Folders

| Folder | Content |
| --- | --- |
| `rust/crates/tai-core` | The core: tracking the window in front, SQLite storage, statistics, settings, WebSocket server for the extension |
| `rust/app/src-tauri` | The Tauri shell: window, tray / menu bar, single instance, start at login, commands |
| `rust/app/src` | The interface: Vue 3 + TypeScript |
| `rust/app/locales` | The texts in each language |
| `rust/app/design` | Design notes for the pages (in Chinese) |
| `WebExtensions` | The browser extensions for Chrome / Edge and Firefox |
| `bucket`, `packaging` | Manifests for Scoop and winget |
| `Core`, `UI`, `Updater` | Source of the C# / WPF version 1.x |

## Data and privacy

- On Windows, everything is stored in the program folder on your computer (`Data\data.db` and `Data\AppConfig.json`). On macOS, data is stored in `~/Library/Application Support/Tai/Data/` (`data.db` and `AppConfig.json`, SQLite, not encrypted)
- Window titles (such as document or chat names) are stored only on this computer. You can turn this off in Settings or exclude single apps. Browsers and password managers are left out by default. Automatic backups contain no window titles; exported CSV and category files may
- The timeline (from when to when each app was in front) is stored only on this computer. You can turn it off in Settings. Automatic backups and exported CSV files contain it
- Sorting with the built-in library happens on your computer. Nothing is sent or downloaded for it. It is off by default and does nothing until you use it
- Only if you entered a key or a service of your own and click “Let AI decide”, Tai sends the program name, file description, product and company or the website domain of what has no category, and the names of your categories, to the service you chose (OpenAI, Jev or the address you entered). If the domain doesn't tell what a website is, Tai opens its start page and sends the title and description along; of a domain that no longer exists only the main domain is sent. With an OpenAI key or your own service, that one is also asked about what is still not recognized or fits no category, and gets the names of your categories and the share of your time in each, in percent. Never sent are window titles, file paths, times, names in your local network, or apps and websites you ignore. The key is encrypted and stored locally on your computer; it is not part of backups, exports or logs
- Tai goes online in four cases only: to download website icons when website tracking is on (from the website; if that fails from DuckDuckGo, which then learns the name of the website, but not the page); to ask GitHub for the latest version and its release notes when you click “Check for updates” or turn on “Check on start” (off by default); to download the new version from GitHub when you click “Download and update”; and to ask OpenAI, Jev or the address you entered when you save a key, set up a service of your own or click “Let AI decide”, which also opens the start pages of websites without a category
- Only if you turn on “Let AI tools ask Tai” (off by default), the AI tools you added Tai to can read usage times, the timeline, window titles and web addresses. Tai answers them on your computer only; whether they pass it on to their own provider is up to them
- Apart from that, Tai does not collect or upload anything about you
- Both the browser extension and the optional external task-timing endpoint (`127.0.0.1:8909`, browser requests blocked) talk only to Tai on the same computer

## Disclaimer

1. This is an open source tool, provided as is. There is no guarantee that the numbers are accurate or complete.
2. The data can be private (page titles, window titles, which apps you use). Take care of the `Data` folder, and check screenshots and exported files before you share them.
3. Follow the law and the rules of your workplace when you use it.

## Thanks to

1. **[Planshit/Tai](https://github.com/Planshit/Tai)**: the author of Tai 1.x
2. **[Tauri](https://tauri.app/)**
3. **[Vue](https://vuejs.org/)**
4. **[rusqlite](https://github.com/rusqlite/rusqlite)**

## Contributing

Issues and pull requests are welcome, in English or Chinese. To add a language, see [docs/translating.md](docs/translating.md).

Before you open a pull request:

- If it changes the interface, include pictures from before and after the change. [#452](https://github.com/woijfwefw/Tai/pull/452) is a good example
- Writing code with AI is fine, but run it on your own computer first and look at the result yourself
- Know what your pull request changes and why. Please don’t send in AI output you haven’t looked at
