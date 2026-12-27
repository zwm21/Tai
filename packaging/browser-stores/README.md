# 浏览器扩展上架

**现在的状态**：[Chrome 应用商店](https://chromewebstore.google.com/detail/tai-web-time/lojcjfcbehkdeflbmjjannobpongigdn) 已上架（2026-12-27，1.0.0 版）。Edge 和 Firefox 自己的商店暂时不上架，下面的内容留着以后用。

三个商店分开提交，互不影响。要填的文字都在下面，直接复制；图片在 [`images`](images)。

| 商店 | 提交入口 | 上传哪个包 | 费用 |
| --- | --- | --- | --- |
| Chrome 应用商店 | [开发者后台](https://chrome.google.com/webstore/devconsole/) | [Releases](https://github.com/woijfwefw/Tai/releases/latest) 里的 `Tai_extension_chrome_x.y.z.zip` | 一次性注册费，金额在付款页显示 |
| Edge 加载项 | [合作伙伴中心](https://partner.microsoft.com/dashboard/microsoftedge/public/login) | 同一个 `Tai_extension_chrome_x.y.z.zip` | 免费 |
| Firefox 附加组件 | [提交附加组件](https://addons.mozilla.org/developers/addon/submit/) | `Tai_extension_firefox_x.y.z.zip` | 免费 |

压缩包不用解压，直接上传。

## 提交前要知道的

- **三个商店里都已经有别人发布的「Tai Sentry」**，是 1.x 时期的旧扩展，只有原作者能更新：[Chrome](https://chromewebstore.google.com/detail/tai-sentry/fmjgafoilnpanbpgdkljkjfjgainboim)、[Edge](https://microsoftedge.microsoft.com/addons/detail/tai-sentry/fiaambpciaejcpkfgmjmoaejnocbdeaa)、[Firefox](https://addons.mozilla.org/firefox/addon/tai-sentry/)。所以我们的扩展改名叫 **Tai Web Time（Tai 网页时长）**，不会和它们混淆。
- Chrome 要求账号先打开两步验证。注册后开发者邮箱不能改，官方建议专门用一个新邮箱。
- Edge 要用个人 Microsoft 账号注册，不支持公司或学校账号。账号类型选 Individual（个人）。
- Chrome 会问你是不是「交易者（Trader）」，这是欧盟的规定。免费的个人开源项目一般属于非交易者，请按自己的情况选。
- Chrome 官方说大多数扩展几天内审完，也可能要几周。

## 三个商店都要用到的

**隐私政策网址**

```
https://github.com/woijfwefw/Tai/blob/master/WebExtensions/PRIVACY.md
```

**主页**

```
https://github.com/woijfwefw/Tai
```

**支持网址**

```
https://github.com/woijfwefw/Tai/issues
```

**详细介绍（英文）**

```
Tai Web Time counts how long you look at each website and shows it in Tai, a free and open source app for Windows that tracks the time you spend in apps and on websites.

This extension works only together with the Tai app on the same PC. Without Tai it does nothing useful.

How to start
1. Install Tai: https://github.com/woijfwefw/Tai/releases/latest
2. In Tai, open Settings > Websites and turn on "Track websites"
3. Click the icon of this extension. It says "Connected to Tai" when everything works

What it counts
• Only the page in front of you, not the tabs in the background
• It stops when you leave the PC, lock it or pause Tai

What it sends
• The address, title and icon address of the page in front of you, and how long you look at it
• Only to Tai on your own PC (127.0.0.1), never to a server
• No account, no ads, no analytics

Source code and privacy policy: https://github.com/woijfwefw/Tai
```

**详细介绍（中文）**

```
Tai 网页时长统计你在每个网站上看了多久，并在 Tai 里显示出来。Tai 是一款免费开源的 Windows 软件，统计你花在各个应用和网站上的时间。

这个扩展要和同一台电脑上的 Tai 一起用，没有安装 Tai 时，它起不到任何作用。

怎么开始
1. 安装 Tai：https://github.com/woijfwefw/Tai/releases/latest
2. 在 Tai 里打开 设置 > 网站统计，打开「启用网站浏览统计」
3. 点一下这个扩展的图标，显示「已连接 Tai」就可以了

统计什么
• 只统计你正在看的网页，后台的标签页不算
• 你离开电脑、锁屏或者在 Tai 里暂停时，会停止计时

发送什么
• 你正在看的网页的网址、标题、图标地址，以及看了多久
• 只发给你自己电脑上的 Tai（127.0.0.1），不会发到任何服务器
• 没有账号，没有广告，没有统计分析

源代码和隐私说明：https://github.com/woijfwefw/Tai
这个扩展适用于 Tai 2.x。如果装过旧的扩展 Tai Sentry，可以把它移除，只留这一个。
```

**给审核人员的说明（英文）**

Chrome 填在 Test instructions，Edge 填在 Notes for certification，Firefox 填在 Notes for Reviewers。

```
This extension is the companion of Tai, a free and open source time tracker for Windows. It has no use without the app. No account is needed.

To test it on Windows 10 or 11:
1. Install Tai from https://github.com/woijfwefw/Tai/releases/latest (Tai_x.y.z_x64-setup.exe) and start it.
2. In Tai, open Settings > Websites and turn on "Track websites". On the first start Tai asks you to choose a layout: take "Full", the names in these steps belong to it.
3. Click the icon of the extension. The popup says "Connected to Tai" and the icon has colours. After a failed attempt the extension tries again every 10 seconds.
4. Look at any website for one minute, then open Activity > Websites in Tai. The website and the time are listed there.

Without Tai the popup says "Not connected to Tai" and the icon is grey. This is the expected behaviour.

The extension sends the URL, title, icon URL and viewing time of the page in front over a WebSocket to ws://127.0.0.1:8908, which is the Tai app on the same PC. It contacts no other address. The code is not minified and loads nothing from the internet. Source: https://github.com/woijfwefw/Tai/tree/master/WebExtensions
```

## Chrome 应用商店

1. 打开[开发者后台](https://chrome.google.com/webstore/devconsole/)，登录并付注册费
2. 新建项目，上传 `Tai_extension_chrome_x.y.z.zip`
3. **商店信息（Store listing）**：语言选英语，填英文介绍，上传 `en-1`、`en-2`、`en-3` 三张截图；再切到中文（简体），填中文介绍，上传 `zh-CN-1`、`zh-CN-2`、`zh-CN-3`
   - 类别选工具（Tools）或意思最接近的一项
   - 商店图标用扩展包里的 [`icon128.png`](../../WebExtensions/Chrome/icon128.png)
   - 小宣传图 `promo-440x280.png`，大宣传图 `promo-1400x560.png`
4. **隐私权（Privacy）**：照下面填
5. **分发（Distribution）**：公开，所有地区
6. **测试说明（Test instructions）**：填上面给审核人员的说明，然后提交审核

**单一用途（Single purpose）**

```
Measure how long the user looks at each website and pass this time to the Tai app on the same PC, which shows it to the user.
```

**为什么需要 tabs 权限**

```
The extension needs the URL, title and icon address of the active tab to know which website the time belongs to. It reads them only from the selected tab of the browser window in front, and sends them only to the Tai app on the same PC (127.0.0.1).
```

**远程代码（Remote code）**：选 No, I am not using remote code。

**数据使用（Data usage）**：只勾 **Web history（网络记录）**，它包括网页的网址、标题和访问时间。其余类别都不勾。下面三条承诺（不出售数据、不用于无关用途、不用于信用评估）全部勾上，它们都符合实际情况。

## Edge 加载项

1. 打开[合作伙伴中心](https://partner.microsoft.com/dashboard/microsoftedge/public/login)，用 Microsoft 账号注册 Microsoft Edge 计划
2. 新建扩展，上传 `Tai_extension_chrome_x.y.z.zip`
3. **可用性（Availability）**：公开，所有市场
4. **属性（Properties）**：类别选 Productivity（效率）；隐私政策、主页和支持网址填上面的
5. **隐私（Privacy）**：单一用途和权限理由用 Chrome 那两段，远程代码选 No，数据只勾网页浏览记录那一项
6. **商店信息（Store listings）**：英语和中文（简体）各填一次介绍，两种语言都要上传图标 `logo-300x300.png`，截图和 Chrome 相同
   - 搜索词（可不填）：`screen time`、`time tracker`、`website time`、`屏幕时间`、`时间统计`
7. 填写给审核人员的说明，提交

## Firefox 附加组件

1. 打开[提交附加组件](https://addons.mozilla.org/developers/addon/submit/)，登录 Mozilla 账号，选 **On this site**（在本站发布）
2. 上传 `Tai_extension_firefox_x.y.z.zip`，平台只勾 **Firefox**，不勾 Android
3. 问到是否需要提供源代码时，选 **No**：代码没有压缩或混淆过
4. 名称和简介从扩展包里读取。介绍填上面的，类别选 **Other（其他）**
5. 许可证选 **MIT**，和仓库一致
6. 勾选「此附加组件有隐私政策」，粘贴下面这段：

```
Tai Web Time sends the address, title and icon address of the page in front of you, and how long you look at it, to the Tai app on your own PC (ws://127.0.0.1:8908). It is used only to show you in Tai how much time you spend on which website. Nothing is sent to a server, and the developers receive no data. While Tai is not running, up to 500 records are kept in memory and are lost when the browser is closed. Full text: https://github.com/woijfwefw/Tai/blob/master/WebExtensions/PRIVACY.md
```

7. 填写给审核人员的说明，提交

安装时 Firefox 会提示「会收集浏览活动」，这是 Mozilla 的规定：数据只要离开浏览器就算，发给本机的 Tai 也一样，所以扩展里如实声明了。

## 别的商店也上架以后

把商店地址写进这几处：

- `rust/app/src/pages/Settings.vue` 里的 `EXT_FIREFOX`；Edge 现在和 Chrome 共用 `EXT_CHROME`，要另加一个
- 两个 README 的「启用网站统计」一节
- `.github/workflows/release.yml` 里的发布说明

## 以后更新扩展

改了 `WebExtensions` 就把两个 `manifest.json` 的 `version` 加大，商店不接受重复的版本号。Tai 发新版后，在已上架的商店后台上传新的压缩包。扩展没有改动时不用上传。

图片全部来自演示数据，没有真实记录。
