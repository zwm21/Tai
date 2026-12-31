# Privacy: Tai Web Time

[中文](#隐私说明tai-网页时长)

This page is about the browser extension Tai Web Time for Chrome, Edge and Firefox. Last change: 29 December 2026.

**In short:** the extension tells the Tai app on your own computer which page you are looking at and for how long. It sends nothing to a server. We, the developers, get no data.

## What the extension handles

While a browser window is in front, for the page you are looking at:

- the address (URL)
- the title
- the address of its icon
- when you started looking at it, and for how many seconds

It does not read the content of pages, what you type, passwords, cookies or your browser history. By default browsers do not run extensions in private windows; it works there only if you allow it.

## What it is used for

Only to show you in Tai how much time you spend on which website.

## Where the data goes

- The extension sends it over `ws://127.0.0.1:8908` to Tai. `127.0.0.1` is your own computer.
- While Tai is not running, the extension keeps up to 500 records in memory and sends them when Tai is back. It writes nothing to the disk. Closing the browser deletes them.
- Tai stores the records in a database on your computer. They stay there until you delete them in Tai (Settings → Data) or delete Tai’s data folder.
- Only if you entered your own OpenAI or Jev key, or a service of your own, in Tai and click “Let AI decide”, Tai (not the extension) sends to the service you chose, for websites without a category that its library does not know or is not sure of: the domain, the titles of up to 10 pages you viewed most there, what the website’s start page says about it, and the names of your categories. The service you chose is also asked about what is still not recognized or fits no category; if that is Jev, OpenAI is asked instead or else your own service, if you entered one. It also gets the share of each category in your time, in percent.
- Only if you turned on “Let AI tools ask Tai” in Tai (off by default), AI tools on your computer that you added Tai to can read website times, page titles and addresses from Tai (not from the extension).

## What Tai itself loads from the internet

To show the icon of a website, Tai (not the extension) loads it from that website. If this fails, Tai asks the icon service of DuckDuckGo. DuckDuckGo then receives the domain, such as `example.com`, but not the address or the title of the page. Tai does not ask it about addresses in your local network.

## What does not happen

- We do not collect, sell or share your data. There is no account, no advertising and no analytics.
- The extension loads no code from the internet.
- Nobody but you can read the records, unless you pass them on yourself, for example as an export or with “Let AI decide”.

The use of information received from Google APIs will adhere to the [Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq), including the Limited Use requirements.

## Stop it

Remove the extension in your browser, or turn off “Track websites” in Tai (Settings → Websites). Neither deletes earlier records; you can do that in Tai.

## Questions

[Open an issue](https://github.com/woijfwefw/Tai/issues). The source code of the extension is in [this folder](https://github.com/woijfwefw/Tai/tree/master/WebExtensions). When this page changes, you can see it in its [history](https://github.com/woijfwefw/Tai/commits/master/WebExtensions/PRIVACY.md).

---

# 隐私说明：Tai 网页时长

这里说的是 Chrome、Edge 和 Firefox 的浏览器扩展「Tai 网页时长」。最近修改：2026 年 12 月 29 日。

**一句话：** 扩展把你正在看哪个网页、看了多久告诉你自己电脑上的 Tai，不会发到任何服务器，开发者拿不到任何数据。

## 扩展会处理什么

浏览器窗口在前台时，你正在看的那个网页的：

- 网址
- 标题
- 图标的地址
- 从什么时候开始看，看了多少秒

它不读取网页内容、你输入的文字、密码、Cookie 和浏览器的历史记录。浏览器默认不在无痕窗口里运行扩展，只有你自己允许以后才会统计那里的网页。

## 用来做什么

只用来在 Tai 里告诉你，你在每个网站上花了多少时间。

## 数据发到哪里

- 扩展通过 `ws://127.0.0.1:8908` 发给 Tai。`127.0.0.1` 就是你自己的电脑。
- Tai 没有运行时，扩展在内存里最多留 500 条记录，等 Tai 启动后补发。扩展不往硬盘写任何东西，关掉浏览器这些记录就没了。
- Tai 把记录存在你电脑上的数据库里。你在 Tai 里清空（设置 → 数据）或者删掉 Tai 的数据文件夹之前，它们一直在那里。
- 只有你在 Tai 里填了自己的 OpenAI、Jev key 或自定义服务，并且点了「让 AI 判断」时，Tai（不是扩展）才会把没有分类、分类库又认不出来或拿不准的网站发给你选的服务：域名、你在那里看得最多的网页的标题（最多 10 个）、网站首页上的介绍，以及你的分类名称。还认不出来或没有合适分类的，会再问一次你选的服务；选的是 Jev 时改问 OpenAI，没有填 OpenAI 的 key 就问自定义服务，都没有就不问。它还会收到各个分类占用时间的百分比。
- 只有你在 Tai 里打开了「允许 AI 工具查询」（默认关闭），你电脑上添加了 Tai 的 AI 工具才能从 Tai（不是从扩展）读取网站时长、网页标题和网址。

## Tai 自己会从网上取什么

要显示网站的图标，Tai（不是扩展）会去那个网站下载。下载不到时，Tai 会去问 DuckDuckGo 的图标服务。这时 DuckDuckGo 会收到域名，比如 `example.com`，不会收到网页的完整网址和标题。局域网里的地址不会去问。

## 不会发生什么

- 我们不收集、不出售、不分享你的数据。没有账号，没有广告，没有统计分析。
- 扩展不从网上加载任何代码。
- 除了你自己，没有人能看到这些记录，除非你自己把它们交给别人，比如导出后发给别人，或者使用「让 AI 判断」。

从 Google API 收到的信息，使用时遵守 [Chrome 应用商店用户数据政策](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq)，包括其中的「有限使用」要求。

## 怎么停掉

在浏览器里移除扩展，或者在 Tai 里关掉「启用网站浏览统计」（设置 → 网站统计）。这两种做法都不会删除以前的记录，要删除请在 Tai 里清空。

## 有问题

到 [Issues](https://github.com/woijfwefw/Tai/issues) 提出来。扩展的源码在[这个文件夹](https://github.com/woijfwefw/Tai/tree/master/WebExtensions)，这一页改过什么可以看它的[修改记录](https://github.com/woijfwefw/Tai/commits/master/WebExtensions/PRIVACY.md)。
