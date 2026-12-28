# The category library

Tai can sort programs and websites into categories by itself. What it knows for that is in this folder: names of programs and
domains of websites, written by hand, each with one of 59 classes. Tai never goes online for it.

`tai-library.txt` is the file that becomes part of Tai. It is built, so do not edit it. Edit the other files and run

```bash
python tools/build.py     # Python 3.10 or newer, nothing else
python tools/check.py     # the cases in cases.txt, and whether every entry can be found
```

| File | Content |
|---|---|
| `src/*.txt` | the entries, one file per category |
| `taxonomy.txt` | the 14 categories and 59 classes: ids, names, colours, icons |
| `presets.txt` | the sets of categories to choose from, and the classes that can be shown as a category of their own |
| `shared.txt` | names that belong to products of several classes, and the class to suggest |
| `weak.txt` | file names that are plain words: the build refuses them without a required word |
| `whole.txt` | domains whose sub-domains all do the same. Not for companies: staff and partners have pages below them too |
| `hosting.txt` | domains where everybody publishes under a name of their own |
| `hostwords.txt` | first words of a host name that say what a page is for |
| `blocked.txt`, `allowed.txt` | what may not get in, as hashes, and the exceptions |
| `pairs.txt` | programs and websites of the same name that are in different categories for a good reason |
| `cases.txt` | inputs and the expected result, for `tools/check.py` and for the tests of the Rust part |
| `tools/build.py` | reads all of these, checks them and writes `tai-library.txt` |
| `tools/classify.py` | the look-up in Python. The Rust part of Tai does the same |

## Add or correct an entry

Find the class in the table at the end, open its file in `src/` and change one line. In the pull request, say where the name
comes from: the official site, a winget or Scoop manifest, or a screenshot of the file properties.

A section starts with `[class apps]` or `[class sites]`. Lines that start with `#` are headings.

```
[office.docs apps]
WINWORD; EXCEL; POWERPNT | Microsoft Word; Microsoft Excel
et; wps | WPS Office | need kingsoft/金山
Pages | | ask

[office.docs sites]
docs.qq.com kdocs.cn example.com! example.org?
```

**Programs**: `file names | product names | options`

- File names come without `.exe`. Big and small letters are the same. `*` at the end means "starts with".
- Product names are what the program says about itself in its file properties, as description or product name.
- `need a/b/c`: the names of this line are short or shared with other products. One of these words has to be in the description,
  the product name, the company or the folder. A name can have words of its own: `Zoom (video communications)`.
- `ask`: only suggest.

**Websites**: domains with spaces between them, in lower case, without `www.` and without a path.

- `example.com` holds for the site itself, its pages for phones, its languages and its sign-in page. Everything else below it is
  only suggested.
- `example.com!` holds only for the site itself. Nothing below it is looked at.
- `example.com?` is only suggested.
- A sub-domain can have an entry of its own. The longest one counts.

Two more kinds of section are in `src/game.txt`: `folders` (the folders of game launchers: `folder | launcher | not folder; folder`)
and `notgames` (programs with a short or shared name that launchers sell too).

An entry of the wrong kind stops the build with a message: a name that is listed twice, a plain word without a required word, a
name in several classes that `shared.txt` does not know, a blocked domain, and more.

**What does not get in**: torrent sites, shadow libraries, and sites with unlicensed comics, novels, films or music. A domain that
`blocked.txt` does not know yet is added with `python tools/build.py --block <domain>`.

Adult sites and programs get in, in `adult`. Left out are names that point to minors, animals or hidden cameras, and sites with
leaked or faked pictures of real people.

## Order of the look-up

Tai asks the library only when neither the user nor a rule of the user has decided. The answer is a class that is **applied**, a
class that is **suggested** (the user decides), or nothing. The first step that answers wins.

### Programs

Input: file name, full path with the file name, description, product name, company. Everything but the file name may be empty.

`.exe` at the end of the file name is cut off. A name is looked up twice: letter by letter in lower case among the file names, and
without spaces and signs (only letters, digits, `+` and `#`, in lower case) among the product names. Both lists of entries count,
file names first.

1. **Clear name.** An entry with the flag `!` and no required words: applied. This holds for installers and in the folder of a game
   launcher too, so Blender bought on Steam is no game.
2. **Installer.** What `is_installer` in `filter.rs` calls an installer or updater: nothing.
3. **Folder of a launcher.** The folder contains one of `@folders` and none of its exceptions: applied. Not when the name is in
   `@notgames` and has a second fact (step 4).
4. **Name with a second fact.** An entry with the flag `!` and one of its required words: applied. If no entry fits, the longest
   beginning of a name (`*`) counts, with required words or without.
5. **What the program says about itself.** The description, then the product name, is the name of a known product or file, clear or
   with a second fact: suggested. A version, a number of bits or something in brackets is cut off the end, step by step, and each
   step is looked up. Texts of three letters or fewer are left out (one letter or fewer, when there is a Chinese or Japanese one).
6. **Name only.** An entry of the file name, of its beginning or of step 5 that has no second fact: suggested. A name in several
   classes has a row for this with the flag `?`, which comes first.
7. **Unreal Engine.** The file name ends in `-Win64-Shipping`, `-WinGDK-Shipping` or `-Win32-Shipping`: suggested as a game.

**A second fact** is a required word in the description, the product name, the company or the folder, in lower case.

- The file name is cut off the path first, and so is `C:\Users\<name>\`: neither proves anything.
- A word that the name itself contains does not count either. "RStudio" does not prove that `rstudio.exe` is the R editor.
- A word of up to four letters, all ASCII, has to stand alone. Longer ones may be part of a word.

### Websites

Input: the host. A port and a dot at the end are cut off, and it is put in lower case. A host without a dot, one that ends in a
number, and an IPv6 address give nothing.

1. **The longest domain** with an entry counts. What stands before it is called the rest.
2. **Only itself** (flag `=`): the domain itself, `www` and the pages for phones are applied. Below it: nothing.
3. **Pages for staff**: a word of the kind `-` is in the rest: nothing.
4. **Another purpose**: a word of `@hostwords` in the rest belongs to another category: its class is suggested. So
   `jobs.example.com` is not what `example.com` is.
5. The flag `?`: suggested.
6. Applied, when the flag is `!`, when there is no rest, or when the rest is one label of the kind `own` or `same`.
7. Everything else below the domain: suggested.
8. **No entry at all**: a word of `@hostwords` before the last two labels gives a suggestion.

The word of a label is the label itself, then the part before its first `-`.

### Class and category

The library gives a class. What the user sees is a category: the set (`presets.txt`) says which one holds the category of the
class, and a class that is shown as a category of its own comes before that.

## Format of `tai-library.txt`

UTF-8, `\n` at the end of each line. Fields are separated by tabs. Lines that start with `#` are notes. A line `@name` starts a
section. An unknown section is skipped.

| Section | Fields |
|---|---|
| `@classes` | id, Chinese name, English name; for categories also colour and icon |
| `@sets` | id, Chinese name, English name. The lines after it that start with a tab belong to it: (empty), id, Chinese name, English name, colour, icon, categories separated by spaces. A set without such lines shows the categories of `@classes` |
| `@singles` | id, Chinese name, English name, colour, icon, classes separated by spaces |
| `@files` | class with flag, required words separated by `/` or empty, file names separated by `;` |
| `@products` | the same with product names, without spaces and signs |
| `@folders` | class, folder, launcher, exceptions separated by `;` or empty |
| `@notgames` | file names separated by `;` |
| `@sites` | class with flag, domains separated by spaces |
| `@hostwords` | class, `-`, `own` or `same`; words separated by spaces |

The flag is the last sign of the first field. Programs: `!` applied, `?` suggested. Websites: `!` with everything below, `~` itself
with languages and sign-in page, `=` only itself, `?` suggested.

A name can be in several rows. Their order counts: the rows are looked at from top to bottom.

The icon is the number of one of Tai's emoji (`rust/app/public/emoji/<number>.png`). The colours and the icons of a set differ,
also together with every `@singles` category.

Ids never change their meaning and are never used again. `rest` is taken: it is the category for what fits nowhere (`sorter.rs`). Names, colours and icons may change.

## What belongs where

What a thing is decides, not why somebody uses it. When a product has several uses, the program or the sub-domain decides. A tool
made for one subject goes with the subject.

| Class | Holds | Not here |
|---|---|---|
| **dev** 开发与数据 | | |
| `dev.code` | editors, IDEs, terminals, Git clients, API tools, AI coding IDEs | `javaw` and `python` have no entry, because the name does not say which program is running |
| `dev.docs` | code hosting, documentation, questions and forums of developers | programming courses and judges: `learn.course`. Electronics: `design.cad` |
| `dev.ops` | SSH programs, cloud consoles, hosting, domains, network checks | controlling a desktop from afar: `system.remote` |
| `dev.data` | databases, statistics, BI, web analytics, mathematics and computing (Mathematica, MATLAB, Maple, Mathcad, Octave, Scilab) | spreadsheets: `office.docs`. Maps and GIS: `design.cad` |
| **office** 办公事务 | | |
| `office.docs` | word processing, sheets, slides, PDF, forms, text recognition, signatures | novels and e-books: `media.read` |
| `office.notes` | notes, outlines, programs for writing novels and scripts | reading novels: `media.read` |
| `office.manage` | to-do lists, projects, OA, ERP, CRM, tools of recruiters | looking for a job oneself: `life.job` |
| `office.trans` | translation memories, localisation | dictionaries and quick translation: `learn.ref` |
| `office.shop` | seller desks, shop ERP, parcel labels, wholesale, shop research | buying: `life.shop`, also on the same platform |
| `office.publish` | creator centres, advertising desks, channel statistics, layout editors, SEO, newsletters | watching or reading the same platform: `media`, `social` |
| **design** 设计创作 | | |
| `design.image` | drawing, photo editing, layout, interface design | image viewers: `system.util`. AI image generators: `ai.model` |
| `design.av` | video editing, sound, making music, subtitles, conversion | players: `media.video`, `media.music` |
| `design.live` | one's own stream, screen recording, helpers for camera and microphone | watching streams: `media.live` |
| `design.3d` | modelling, rendering, animation, game engines | playing a finished game: `game.play` |
| `design.cad` | CAD, BIM, circuits and electronics, 3D printing, simulation, GIS | statistics and computing: `dev.data`. Smart home: `life.home` |
| `design.assets` | stock images, fonts, icons, templates, galleries for designers | general social networks: `social.feed` |
| **comm** 沟通会议 | | |
| `comm.chat` | personal messengers | articles on `mp.weixin.qq.com`: `social.news` |
| `comm.work` | messengers of companies, support desks. The whole program counts here, even if it holds documents too | sub-sites with an entry of their own, such as `project.feishu.cn` |
| `comm.mail` | mail programs and webmail | sending newsletters: `office.publish` |
| `comm.meet` | video meetings, internet telephony, voice rooms | streaming to an audience: `design.live` |
| **learn** 学习资料 | | |
| `learn.course` | online courses, school tools, exams, flashcards, languages, programming judges, learning sites for children | video sites stay in `media.video`, even if a lesson is watched there |
| `learn.ref` | dictionaries, quick translation, encyclopedias, web archives | game wikis: `game.info` |
| `learn.paper` | journals, paper search, submission systems, reference managers, laboratory software | general statistics: `dev.data` |
| `learn.pro` | for lawyers, doctors and others: laws, judgments, patents, company records, medical imaging | health sites for patients: `life.health` |
| **ai** AI 助手 | | |
| `ai.chat` | assistants one talks to | AI inside another product stays with that product. AI coding IDEs: `dev.code` |
| `ai.model` | model hubs, consoles, local models, image and video generators | photo editors with an AI function: `design.image` |
| **media** 影音阅读 | | |
| `media.video` | video sites, players, short videos, film databases | creator centres: `office.publish`. Adult sites of every kind: `adult` |
| `media.live` | watching streams | one's own stream: `design.live` |
| `media.music` | music, radio, podcasts, audio books | making music: `design.av` |
| `media.read` | novels, comics, e-books | papers: `learn.paper`. Office documents: `office.docs` |
| **game** 游戏 | | |
| `game.play` | games, browser games, emulators for games or phones | other software bought on Steam goes to its own class |
| `game.hub` | launchers, stores, downloads of games, mods, trainers, accelerators, item trading | general VPN programs: `system.remote` |
| `game.info` | news, guides, wikis and forums about games | watching game streams: `media.live`. A wiki about a film or a comic goes with that: `media.video`, `media.read` |
| `game.bet` | betting, casinos, lotteries, poker | sport results without betting: `social.sport` |
| **social** 社区资讯 | | |
| `social.feed` | social networks and general forums | forums about one subject go with the subject: games, code, electronics |
| `social.news` | news, general business news, articles, feed readers | news about markets and prices: `finance.market` |
| `social.sport` | sport news, results, leagues and clubs | betting: `game.bet`. One's own training: `life.health` |
| **life** 生活购物 | | |
| `life.shop` | shops, second hand, price comparison, makers' product sites, tickets for shows | seller desks: `office.shop` |
| `life.travel` | tickets, hotels, timetables, maps | GIS programs: `design.cad` |
| `life.home` | looking for a home, furnishing, smart home | hotels: `life.travel`. Plans and CAD: `design.cad` |
| `life.auto` | cars and motorcycles: news, prices, makers, owners | taxis and maps: `life.travel` |
| `life.health` | health for patients, hospitals, medicine, training, diet | reference for doctors: `learn.pro` |
| `life.service` | food delivery, recipes, weather, parcels, telephone companies, family trees, dating, faith, advice for parents | dating only for sex: `adult.social` |
| `life.gov` | public offices, visas, tenders | tax: `finance.books`. Courts, laws and patents: `learn.pro` |
| `life.job` | job boards, application pages, freelance marketplaces | tools of recruiters: `office.manage` |
| **finance** 金融财务 | | |
| `finance.market` | shares, futures, funds, crypto, market research, news about markets | banks: `finance.bank`. General business news: `social.news` |
| `finance.bank` | online banking, payment, insurance | shops that take payment: `life.shop` |
| `finance.books` | bookkeeping, invoices, tax, private budgets | ERP and OA: `office.manage` |
| **system** 系统工具 | | |
| `system.os` | Windows, drivers, antivirus, cleaning, hardware checks | installers and updaters are left alone |
| `system.files` | file managers, archives, downloads, cloud drives, backup | online documents: `office.docs` |
| `system.util` | screenshots, input methods, calculators, image viewers, passwords, parental control, screen readers and other aids | photo editing: `design.image` |
| `system.remote` | remote control, VPN and company network access, proxies, virtual machines | SSH: `dev.ops`. Phone emulators: `game.play` |
| **web** 浏览搜索 | | |
| `web.browser` | browsers | browsers for shop accounts, such as 紫鸟浏览器: `office.shop` |
| `web.search` | search engines, portals, start pages | image search for designers, paper search: with their subject |
| **adult** 成人内容 | | |
| `adult.video` | adult video sites, their databases and the programs that sort such videos | |
| `adult.comic` | adult pictures and comics, and programs to read or fetch them | comics for everybody: `media.read` |
| `adult.text` | adult stories and audio | |
| `adult.game` | adult games, and shops and forums for them | games for everybody, even with an age limit for violence: `game` |
| `adult.social` | live shows, pages of creators, forums, dating only for sex | sites with adult pages among many others: with their main subject, such as `social.feed` |
