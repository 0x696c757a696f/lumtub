# Lumtub skins · Lumtub 皮肤

A skin changes how Lumtub looks: colours, shapes, the window frame, the menu
bar, cards, buttons, the player and decorations such as bubbles or a neon
grid. A skin is one text file, `skin.jsonc`, plus any fonts or pictures it
uses. Anyone can make one, and no programming is needed.

皮肤决定 Lumtub 的样子：颜色、形状、窗口边框、菜单栏、卡片、按钮、播放器，还有泡泡、霓虹网格这类装饰。
一套皮肤就是一个文本文件 `skin.jsonc`，外加它用到的字体或图片。谁都可以做，不需要会编程。

## Contents 目录

- [Use a skin 使用皮肤](#use-a-skin-使用皮肤)
- [Make a skin 制作皮肤](#make-a-skin-制作皮肤)
- [Design a skin 设计皮肤](#design-a-skin-设计皮肤)
- [The file 文件结构](#the-file-文件结构)
- [Avoid these 避坑](#avoid-these-避坑)
- [Check a skin 检查皮肤](#check-a-skin-检查皮肤)
- [Phones, tablets and TVs 手机、平板和电视](#phones-tablets-and-tvs-手机平板和电视)
- [Skins in TypeScript 转成 TypeScript](#skins-in-typescript-转成-typescript)
- [Share a skin 分享皮肤](#share-a-skin-分享皮肤)
- [Built-in skins 内置皮肤](#built-in-skins-内置皮肤)

## Use a skin 使用皮肤

Settings › Appearance › Skins. Pick one. **Mint** is the default;
**Legacy** is Lumtub's earlier look with no skin at all. The colour schemes
at the top (Mint, Rice Paper…) are skins too, quieter ones: colours, and here
and there a faint texture.
Choosing an app theme (an accent colour) goes back to Legacy.

设置 › 外观 › 皮肤，点一个即可。默认是 **薄荷**；**旧版** 是不带任何皮肤的早期样子。
最上面的配色方案（薄荷、宣纸……）也是皮肤，更素净：以颜色为主，个别带淡淡的纹理。选应用主题（强调色）时会回到旧版。

To install someone else's skin, put its folder into your skins folder
(the **Open skins folder** button), so that you have
`skins/<their-skin>/skin.jsonc`. It shows up at once.

装别人做的皮肤：把它的文件夹放进你的皮肤文件夹（点 **打开皮肤文件夹**），变成
`skins/<皮肤名>/skin.jsonc`，马上就会出现。

| System 系统 | Skins folder 皮肤文件夹 |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Lumtub\skins` |
| macOS | `~/Library/Application Support/Lumtub/skins` |
| Linux | `~/.local/share/lumtub/skins` |

On computers a skin draws its own title bar and menu bar in place of the
system's window frame. Settings › Appearance has three switches for every
skin:

- **Use the system title bar** keeps the system's frame and drops both bars.
- **Hide the title bar** merges the two: the menus and the window buttons
  share one bar, drawn in the menu bar's look. Under Legacy, which has no
  bars of its own, it puts a plain bar in the theme's colours there.
- **Hide the menu bar** keeps only the title bar; Alt, or a button beside
  the window buttons, shows the menus for a moment. Not offered under
  Legacy.

Minimize, maximize and close are always there; on Windows 11 pointing at
maximize still shows the snap layouts. On macOS the system's red, amber and
green buttons and its menu bar take their place, unless the title bar says
`"buttons": { "onMac": "own" }` (for skins that copy a Windows desktop).

在电脑上，皮肤会画自己的标题栏和菜单栏，替换系统的窗口边框。设置 › 外观 里有三个对所有皮肤都有效的开关：

- **使用系统标题栏**：保留系统边框，两条栏都不画。
- **隐藏标题栏**：两条栏合成一条，菜单和窗口按钮在同一条栏里，用菜单栏的样子画。
  旧版没有自己的栏，会在那里画一条主题颜色的朴素栏。
- **隐藏菜单栏**：只留标题栏；按 Alt 或窗口按钮旁的按钮可以临时显示菜单。旧版下没有这个开关。

最小化、最大化、关闭三个按钮一直都在；Windows 11 上把鼠标放到最大化按钮上照样会出现贴靠布局。
macOS 上改用系统的红黄绿按钮和系统菜单栏，除非标题栏写了 `"buttons": { "onMac": "own" }`（给模仿 Windows 桌面的皮肤用）。

### Lumtub 0.3 and 0.2 两代 Lumtub

Lumtub 0.3 and later (made with NSH) and Lumtub 0.2 up to 0.2.96 (made with
Flutter) read the same `skin.jsonc` from the same skins folder, and the Skins
page of both lists what is wrong with a skin. A skin made for one works in the other, and nothing in the file
says which it is for. 0.3 is made to draw every skin as 0.2 does; where a
skin looks different there, that is a bug to
[report](https://github.com/0x696c757a696f/lumtub/issues), not something to
work around in the skin.

Lumtub 0.3 及以后（用 NSH 制作）和到 0.2.96 为止的 Lumtub 0.2（用 Flutter 制作）读的是同一个
`skin.jsonc`、同一个皮肤文件夹，两代的皮肤页都会列出皮肤的问题。给其中一代做的皮肤在另一代也能用，文件里不用写是给哪一代的。
0.3 的目标是把每个皮肤画得和 0.2 一样；如果哪里不一样，那是 bug，请到
[Issues](https://github.com/0x696c757a696f/lumtub/issues) 反馈，不用在皮肤里绕开。

The [skin designer](https://lumtub.app/skin-preview/) on the website draws
with the code of Lumtub 0.3 (NSH), the same files the app is built from.

网站上的 [皮肤设计页](https://lumtub.app/skin-preview/) 用的是 Lumtub 0.3（NSH 版）的绘制代码，和应用是同一份文件。

## Make a skin 制作皮肤

1. Settings › Appearance › Skins › **New skin**. Lumtub copies
   [`template/skin.jsonc`](template/skin.jsonc) into a new folder in your
   skins folder and opens it.
   点 **新建皮肤**，Lumtub 会把样板复制到皮肤文件夹里的新文件夹并打开它。
2. Open `skin.jsonc` in any text editor. VS Code is a good choice: thanks to
   the `"$schema"` line it completes names and underlines mistakes.
   用任何文本编辑器打开 `skin.jsonc`。推荐 VS Code：有 `"$schema"` 这一行，它能自动补全、标出错误。
3. Change `"id"`, `"name"` and colours, and save. Lumtub shows every change
   the moment you save, so keep it open next to the editor.
   改 `"id"`、`"name"` 和颜色，保存。每次保存 Lumtub 立刻显示效果，可以开着它边改边看。
4. Look under **Problems found** at the bottom of the Skins page.
   看皮肤页最下面的 **发现的问题**。

The template explains every field in English and Chinese. Start from it, or
from a built-in skin in this folder that is close to what you want.

样板里每个字段都有中英文说明。可以从样板开始，也可以从这个文件夹里风格接近的内置皮肤改起。

## Design a skin 设计皮肤

This part is for designers: what to draw, at what size, and what the skin
must survive. Lumtub draws every part from `skin.jsonc` in code, so a skin
is a set of colours, gradients, patterns and at most a couple of background
pictures, not a set of screen images.

这一部分写给设计师：画什么、多大、皮肤要经得起哪些情况。Lumtub 按 `skin.jsonc` 用代码画出每个部分，
所以皮肤是一组颜色、渐变、花纹，最多加一两张背景图，而不是一套界面截图。

### Workflow 流程

1. Collect references and decide the era or mood. Draw your own take; never
   trace another product (see [Avoid these](#avoid-these-避坑)).
   收集参考，定下年代或气质。画你自己的版本，不要照描别的产品。
2. Mock up two screens in your design tool, each light and dark: the home
   page (rail, top bar, video cards) and the watch page (player, Up next
   list, buttons, chips). Use the [parts](#parts-on-screen-界面各部分) and
   [sizes](#sizes-and-limits-尺寸和范围) below so the mock-up can be built.
   在设计工具里画两屏，各有浅色和深色：首页（侧栏、顶栏、视频卡片）和播放页（播放器、接下来播放列表、按钮、标签）。
   按下面的部件和尺寸来画，才能做得出来。
3. Write down the colour of every text on every surface and check each pair
   (text 4.5:1, icons 3:1) before building.
   先列出每个表面上每种文字的颜色，逐对检查对比度（文字 4.5:1，图标 3:1），再动手做。
4. Build it: **New skin** on the Skins page, then edit `skin.jsonc` with
   Lumtub open beside the editor; every save shows at once.
   动手：在皮肤页点 **新建皮肤**，开着 Lumtub 编辑 `skin.jsonc`，每次保存立刻看到效果。
   Without Lumtub at hand, open the skin folder in the
   [skin preview](https://lumtub.app/skin-preview/) in a browser: it draws the
   skin with the app's own code on desktop, tablet, phone and TV, light and
   dark, and lists the check's warnings.
   手边没有 Lumtub 时，在浏览器里用 [皮肤预览](https://lumtub.app/skin-preview/) 打开皮肤文件夹：
   它用应用自己的代码画出皮肤，可看电脑、平板、手机、电视和浅色、深色，并列出检查警告。
5. Go through the [checklist](#before-you-share-it-分享前检查) in both modes.
   两种模式下都走一遍检查清单。

### Parts on screen 界面各部分

| On screen 界面上 | Key 字段 | Notes 说明 |
| --- | --- | --- |
| Window behind everything 最底层窗口 | `window.background`, `window.decorations`, `window.veil` | Pictures and scenes here only. 图片和景色只能放这里。 |
| Title bar (computers) 标题栏（电脑） | `window.titleBar` | Title, app icon, window buttons. 标题、图标、窗口按钮。 |
| Menu bar (computers) 菜单栏（电脑） | `window.menuBar` | File, View, Play, Tools, Help. Give every skin with a title bar a menu bar too: **Hide the title bar** moves the window buttons into it. 有标题栏的皮肤也要有菜单栏：**隐藏标题栏** 会把窗口按钮移进它里面。 |
| Search row 顶部搜索栏 | `window.topBar`, `topBarText`, `controls.field` | Logo, back, search box, account. 标志、返回、搜索框、账号。 |
| Side rail 侧边导航栏 | `window.sideBar`, `controls.navSelected`, `navSelectedText`, `navText` | Icon above a short name; users may hide the names (**Side rail icons only**), so the chosen item must read from its icon and surface alone. 图标在上、名称在下；用户可以只显示图标，所以选中项光靠图标和底色也要认得出。 |
| Phone tabs 手机标签栏 | `window.tabs` | Four pages at the bottom or under the top bar. 底部或顶栏下的四个页面。 |
| Video cards 视频卡片 | `cards.video`, `cards.padding`, `shape.thumbnailRadius`, `cards.durationBadge`, `durationText` | Thumbnail, title, channel, views and age, the length on the picture. 缩略图、标题、频道、播放量和时间、画面上的时长。 |
| Panels 面板 | `cards.panel` | Comments, Up next, subtitles, settings groups, dialogs. 评论、接下来播放、字幕、设置分组、对话框。 |
| Buttons 按钮 | `controls.button`, `primaryButton` and their text | The primary one is the main action of a page (Subscribe, Download). 主按钮是一页里的主要操作（订阅、下载）。 |
| Chips 标签 | `controls.chip`, `chipSelected` and their text | Filters above lists; a mark glides to the chosen one. 列表上方的筛选；选中标记会滑过去。 |
| Fields 输入框 | `controls.field` | Search, comments, settings. 搜索、评论、设置。 |
| Status bar 状态栏 | `window.statusBar`, `statusBarText` | The line at the bottom of the window. 窗口底部那一行。 |
| Player 播放器 | `player` | Frame, progress bar, `lcd` display or a whole `deck`. 边框、进度条、液晶屏或整个机身。 |
| Logo 标志 | `logo` | Word mark at the top left. 左上角的文字标志。 |
| Icons 图标 | `icons` | Outline or filled, and an effect. 线框或实心，以及效果。 |

Menus, tooltips, dialogs and the page under lists take `colors.page`,
`colors.card` and `colors.border`; the selected row takes `colors.selected`.

菜单、提示、对话框和列表下的页面用 `colors.page`、`colors.card`、`colors.border`；选中的行用 `colors.selected`。

### Sizes and limits 尺寸和范围

Sizes are logical pixels (at 100 % scaling; a 4K screen at 200 % shows
each one as 2 physical pixels). Values outside a range are pulled into it.

尺寸是逻辑像素（100% 缩放；200% 缩放的 4K 屏上每个是 2 个物理像素）。超出范围的值会被拉回范围内。

| What 项目 | Size or range 尺寸/范围 | Default 默认 |
| --- | --- | --- |
| Title bar height 标题栏高度 | 20–60 | 30 |
| Window buttons 窗口按钮 | `buttons.size` [width, height] | 40 × 24 |
| Menu bar height 菜单栏高度 | 18–40 | 26 |
| Phone tabs height 手机标签栏高度 | 32–80 | 56 at the bottom, 44 at the top 底部 56，顶部 44 |
| Side rail width 侧栏宽度 | fixed 固定 | 84; icons only 56 只显示图标时 56. TV: menu 64, opened 232 电视：菜单 64，展开 232 |
| Rail icons 侧栏图标 | fixed 固定 | 22–24 |
| Card padding 卡片内边距 | `cards.padding` | 8 |
| Corner radius 圆角 | `shape.cardRadius`, `controlRadius`, `thumbnailRadius`, or `radius` on a surface | Lumtub's: 8 cards, 6 controls 卡片 8，控件 6 |
| Veil 遮罩 | `window.veil` 0–0.9 | 0 |
| Clearest glass 最透明的玻璃 | `window.glass.min` 0.3–1 | 0.3 |
| Gloss 高光 | 0–1 | 0 |
| Shadow blur, spread 阴影模糊、扩展 | 0–100, −100–100 | 0 |
| Field and menu tint 输入框和菜单染色 | `colors.tint` 0–0.3 | 0 |
| Bubbles, sparkles 泡泡、闪光 | `count` 1–40 | 8, 6 |
| Pattern spacing 花纹间距 | 1–200 (dots from 3 点阵最小 3) | 4 |
| Paint layers 填充层数 | up to 8 per list 每个列表最多 8 层 | |
| Pictures 图片 | 2560 px on the long side is plenty; JPEG or WebP for photos, PNG for flat art 长边 2560 像素足够；照片用 JPEG/WebP，平面图用 PNG | |

Text sizes are not part of a skin: they follow the user's font and text
size (up to 200 %). Choose the faces (`text.font`, `displayFont`,
`monoFont`), not the sizes.

字号不属于皮肤：跟随用户的字体和字号设置（最大 200%）。皮肤只选字体（`text.font`、`displayFont`、`monoFont`），不定字号。

### Pictures 背景图

- A picture goes only in `window.background`, under the whole window. Bars,
  cards and buttons are drawn from colours, gradients and patterns.
  图片只能放在 `window.background`，铺在整个窗口下面。栏、卡片、按钮用颜色、渐变、花纹画。
- Give a day and a night picture for a skin with both sides: the light
  side's `window.background` and `overrides.dark.window.background` (as the
  built-in `aero`, `meadow` and `city` do with `day.jpg` and `night.jpg`).
  两面都有的皮肤给一张白天图、一张夜晚图：浅色那份的 `window.background` 和
  `overrides.dark.window.background`（内置的 `aero`、`meadow`、`city` 就是 `day.jpg`、`night.jpg`）。
- Draw for 16:9 and keep what matters in the middle; a phone held upright
  sees only the middle third, a wide monitor crops the top and bottom.
  按 16:9 画，重要的东西放中间；竖拿的手机只看得到中间三分之一，宽屏显示器会裁掉上下。
- Lists lie on the picture under `veil`: keep the picture calm where text
  goes, or raise `veil`. Night pictures must be dark enough for light text.
  列表直接盖在图片上（中间隔一层 `veil`）：有文字的地方图要安静，否则调高 `veil`。夜晚图要暗到浅色字看得清。
- Fit the picture's brightness to the text instead of hiding it under a
  thick veil: lift the shadows of a day picture until nothing is darker
  than a mid tone, press the highlights of a night picture down, and keep
  the colours. The built-in picture skins then need a `veil` of only 0.3
  by day and 0.2 by night; a veil of 0.6 or more turns any picture milky.
  与其盖一层很厚的 `veil`，不如把图片的明暗调到适合文字：白天图把暗部提亮到没有比中间调更暗的地方，
  夜晚图把高光压暗，颜色保留。这样内置的图片皮肤白天只要 0.3、夜晚只要 0.2 的 `veil`；
  `veil` 到 0.6 以上，什么图都会发白。

### What users change 用户会改的设置

A skin is seen through these settings; check it with each of them.

用户看到的皮肤会经过这些设置，每一项都要试一下。

| Setting 设置 | What happens to the skin 对皮肤的影响 |
| --- | --- |
| Theme mode 主题模式 | `"brightness": "auto"` skins show `overrides.dark` in dark mode. 深色模式显示 `overrides.dark`。 |
| Warm light 护眼暖色 | Every colour multiplied by a warm tint; blue fades most. 所有颜色乘上暖色，蓝色降得最多。 |
| Low resource mode 低占用模式 | No pictures, decorations or surface patterns. 不画图片、装饰和表面花纹。 |
| Glass 玻璃 | With `window.glass`, bars, rail, cards and panels down to 30 % solid. 有 `window.glass` 时，栏、侧栏、卡片、面板最低 30% 不透明。 The menus and a phone's bottom bar are Liquid Glass on iOS and macOS 26 and Android 13 and later. 在 iOS 26、macOS 26、Android 13 及以上，菜单和手机底部栏用液态玻璃。 |
| See the desktop through the window 窗口透明 | The desktop shows through under any skin. 任何皮肤下都能透出桌面。 |
| Text size 字号 | Up to 200 %: chips, tabs and buttons grow. 最大 200%，标签、页签、按钮会变大。 |
| Compact mode 紧凑模式 | Smaller rows, menus and fields. 行、菜单、输入框变小。 |
| Side rail icons only 侧栏只显示图标 | Rail at 56 px, names as tooltips. 侧栏 56 像素，名称变成提示。 |
| Title bar switches 标题栏开关 | See [Use a skin](#use-a-skin-使用皮肤). 见上文。 |
| Reduce animations 减少动画 | Hover and selection changes happen at once. 悬停和选中变化立即完成。 |

### Before you share it 分享前检查

- [ ] No warnings on the Skins page, in light and dark. 浅色、深色下皮肤页都没有警告。
- [ ] Home, watch page, settings, a dialog and a menu look right in both modes. 首页、播放页、设置、对话框、菜单在两种模式下都正常。
- [ ] Every card state (hover, pressed, focused) keeps its text readable, on both sides. 卡片每种状态两边都看得清字。
- [ ] Keyboard focus (Tab) is plain to see on cards, buttons, chips and the rail. 用 Tab 移动时，卡片、按钮、标签、侧栏的焦点都很明显。
- [ ] It still reads with warm light on, in low resource mode, at 200 % text and with the rail as icons only. 打开护眼暖色、低占用模式、200% 字号、侧栏只显示图标时仍然清楚。
- [ ] With **Hide the title bar** the merged bar looks right, and window buttons are visible. **隐藏标题栏** 时合并后的栏好看，窗口按钮看得见。
- [ ] The title bar has one unbroken look from edge to edge, behind the window buttons too (on a Mac, the red, amber and green ones). 标题栏从头到尾是完整的，窗口按钮后面也是（Mac 上是红黄绿按钮）。
- [ ] Glows fade out round icons and the logo, on every bar and in a menu. 图标和标志的光晕在每条栏和菜单里都自然淡出。
- [ ] With `window.glass`, menus and the phone's bottom bar look right with and without Liquid Glass. 有 `window.glass` 时，菜单和手机底部栏有没有液态玻璃都好看。
- [ ] A narrow window (phone tabs) and, if you can, a TV-sized window look right. 窄窗口（手机标签栏）以及电视大小的窗口也正常。
- [ ] `author`, `license`, and font licence files are in the folder. 写好作者、许可证，字体许可文件放进文件夹。

## The file 文件结构

`skin.jsonc` is JSON that allows `//` and `/* */` comments and trailing
commas. Only `lumtubSkin`, `id`, `name` and `brightness` are required; leave
anything else out and Lumtub draws it the usual way.

`skin.jsonc` 是允许 `//`、`/* */` 注释和结尾逗号的 JSON。必填的只有 `lumtubSkin`、`id`、`name`、
`brightness`，其余不写就按默认样子画。

| Part 部分 | What it is 是什么 |
| --- | --- |
| `name`, `description` | In whichever language you choose. Optional `names` and `descriptions`, by language tag, show other names in other interface languages; without them the one name shows everywhere. 用哪种语言由你决定；可选的 `names`、`descriptions` 按语言代码给其他界面语言显示别的名字，不写就到处显示同一个。 |
| `brightness` | `light`, `dark`, or `auto` to follow light/dark mode with `overrides.dark`. 浅色、深色，或 `auto` 跟随模式。 |
| `colors` | `page`, `text`, `muted` (secondary text), `accent` (chosen, playing, progress) and `onAccent`, `border`, `card` (fields, menus), `selected` and `onSelected` (chosen row), `chrome` (top bar and rail where they have no surface), `reason` (why a video is recommended), `tint` 0–0.3 (accent in fields and menus), `strong` (strongest borders and secondary text). 底色、文字、次要文字、强调色及其上的文字、边框、输入框和菜单底色、选中行及其文字、顶栏侧栏底色、推荐理由颜色、强调色染色程度、最强边框。 |
| `text` | `font`, `displayFont` (headings, logo), `monoFont` (times). 字体。 With `VT323`, `Press Start 2P` or `Silkscreen`, Chinese, Japanese and Korean are drawn in pixels too: the app downloads a pixel font for the interface's language. 用这三种像素字体时，中日韩文字也会画成像素字，字体按界面语言自动下载。 |
| `fonts` | Font files in the skin folder: `{ "My Font": "fonts/my.ttf" }`. 自带字体文件。 |
| `shape` | Corner radius of cards, controls and thumbnails. 圆角。 |
| `window.background` | One paint or a list: colours, gradients, a picture, patterns. 窗口背景。 |
| `window.decorations` | `bubbles`, `sparkles`, `perspectiveGrid`, `beam`, `waves` (glossy ribbons, `position` 0–1), `pattern`. 装饰。 |
| `window.titleBar` | The window frame drawn by Lumtub (computers only): `height`, `surface`, `inactive`, `text`, `align`, `icon`, `titlePlate`, and `buttons` with `size`, `surface`, `close`, `minimize`, `maximize`, `placement` (`right`, `left`, `split`), `glyphs` (`hover`, `classic`) and `onMac: "own"`. 标题栏（仅电脑）；`onMac: "own"` 在 macOS 上也用自己的按钮。 |
| `window.menuBar` | File, View, Play, Help with Alt keys (computers only); `position: "top"` puts it above the title bar, `appMenu` adds a bold app menu first. 菜单栏（仅电脑）；`position: "top"` 放到标题栏上面，`appMenu` 在最前面加粗体应用菜单。 |
| `window.topBar`, `sideBar`, `statusBar` | The search row, navigation, status line; `topBarText` and `statusBarText` colour what is on them. A skin with `sideBar` or `controls.navSelected` draws the rail itself; the user can show it as icons only. 顶栏、侧栏、状态栏及其文字颜色。写了 `sideBar` 或 `controls.navSelected` 的皮肤自己画侧栏；用户可以让它只显示图标。 |
| `window.decorations` `scene` | A whole painted landscape behind everything: `meadow`, `sky`, `underwater`, `aurora`, `city`, `collage`, `dunes`; `"night": true` for the night version. 整幅背景景色：草原、蓝天、水下、极光、未来城、千禧拼贴、沙丘；`"night": true` 是夜晚版。 |
| `window.veil` | 0–0.9 of the page colour laid over the backdrop under the pages, so text reads over a busy picture; it thins when the glass is clearer than `glass.min`. 在页面下面垫一层页面底色，景色再花文字也看得清；玻璃比 `glass.min` 更透明时它会变淡。 |
| `window.glass` | `true` (or `{"min": 0.6}`, the clearest glass at which all text still reads) lets users make the bars, rail, cards and panels clearer, down to 30%, so the background shows through; text must read on the background too. `true` 时用户可以把栏、侧栏、卡片、面板的不透明度调低到 30%，透出背景；`min` 是文字仍然都看得清的最透明程度。 |
| `window.tabs` | Tabs for the pages on a phone or in a narrow window, at the bottom or under the top bar (`position`), with `selected`, `indicator`, `labels: "text"` and `caps`. 手机或窄窗口的页面标签栏，在底部或顶栏下面（`position`），可设 `selected`、`indicator`、`labels: "text"`、`caps`。 |
| `controls` | Buttons, the main button, chips, fields, navigation. 按钮、标签、输入框、导航。 |
| `cards` | `video` (cards), `padding` (inside a card, default 8), `panel`, `durationBadge` and `durationText`. 视频卡片、卡片内边距、面板、时长角标。 |
| `logo` | The word mark: text, font, gradient, outline, glow, badge. 标志。 |
| `icons` | `style`: `regular`/`fill`; `effect`: `none`, `emboss`, `engrave`, `gel`, `glow`. 图标实心与拟物效果。 |
| `controls.press` | `wash`, `ripple` or `glow`: what a click looks like. 点击效果：变暗、水波纹、发光。 |
| `player` | Frame, progress bar; `"style": "lcd"` for a 90s media player display; `"style": "deck"` with `deck` for a player body of its own under the picture (shape capsule, slab, wave, boombox or oval; body colours, screen, gel buttons; the screen text and button signs are checked for contrast). 播放器；`deck` 是画面下方的播放器机身。 |
| `overrides` | Changes for `desktop`, `mobile`, `tablet` or `tv`. 按设备覆盖。 |

Colours are `#RGB`, `#RRGGBB` or `#RRGGBBAA` with alpha **last**, as in CSS.
A *surface* (anything boxed) has `fill`, `border`, `bevel`, `radius`,
`shadow`, `gloss`, `glow`, and `hover`, `pressed` and `focused` versions of
itself. The template's header lists every value form.

颜色写 `#RGB`、`#RRGGBB` 或 `#RRGGBBAA`，透明度在**最后**，和 CSS 一样。
*表面*（所有带框的东西）有 `fill`、`border`、`bevel`、`radius`、`shadow`、`gloss`、`glow`，
以及 `hover`、`pressed`、`focused` 三种状态。所有值的写法见样板开头。

[`skin.schema.json`](skin.schema.json) describes the whole format for
editors and checkers.

[`skin.schema.json`](skin.schema.json) 给编辑器和检查工具描述了完整格式。

## Avoid these 避坑

1. **Contrast is checked in pairs.** Lumtub measures every text and icon
   colour against the surface it is really drawn on, every stop of a
   gradient included: text needs 4.5:1, icons and the accent 3:1. A colour
   that fails is replaced by black or white and listed under Problems
   found. So a white label on a gradient that starts light fails, even if
   it ends dark. Pairs to watch: `colors.text`/`colors.page`,
   `buttonText`/`button`, `primaryButtonText`/`primaryButton`,
   `chipText`/`chip` (the page where the chip is see-through), `chipSelectedText`/`chipSelected`, `navText`/`sideBar`,
   `titleBar.text`/`titleBar.surface`, `titleBar.buttons.icon`, `topBarText`/`topBar`, `statusBarText`/`statusBar`,
   `menuBar.text`/`menuBar.surface`, `tabs.text`/`tabs.surface`, `tabs.selectedText`/`tabs.selected`.

   **对比度按「一对」检查。** Lumtub 会拿每个文字、图标颜色去比它实际所在的底色，渐变的每一段都算：
   文字要 4.5:1，图标和强调色要 3:1。不合格的会换成黑或白，并列在「发现的问题」里。
   所以浅色开头的渐变上放白字，即使结尾是深色也不合格。

   Links and times in descriptions and comments are text, so they need
   nearly the contrast of `colors.text`, not the accent's 3:1. They take
   `colors.accent` only where it has that on the page and on cards; on a
   skin with a picture behind a veil, or with a dark accent on a dark page,
   they take `colors.text`, underlined in the accent. Pick an accent light
   enough on dark skins (dark enough on light ones) if you want links in it.

   描述和评论里的链接、时间点也是要读的文字，对比度要接近 `colors.text`，不是强调色的 3:1。
   只有强调色在页面和卡片上都够清楚时，链接才用强调色；背景是图片加遮罩的皮肤，
   或者深色页面配深色强调色时，链接改用 `colors.text`，再加一条强调色的下划线。
   想让链接显示强调色，深色皮肤的强调色要够亮，浅色皮肤的要够深。

2. **Dark skins: give every surface a foreground.** Icons disappear when a
   light, half-transparent fill lies over a light picture, or when you make
   a background dark but leave its text at the default. Keep translucent
   fills dark in a dark skin, and set the text colour next to each surface
   you add.

   **深色皮肤：每个表面都配好前景色。** 图标看不见，通常是浅色半透明填充叠在浅色图片上，
   或者背景改深了文字却还是默认色。深色皮肤里的半透明填充要保持深色，每加一个表面就写上它的文字颜色。

   **States are merged too.** With `"brightness": "auto"`, `overrides.dark`
   is merged into the light side field by field, `hover`, `pressed` and
   `focused` included. A `hover` with a light `fill` on the light side
   therefore stays on the dark side unless `overrides.dark` gives that
   state a `fill` of its own; a card then turns white under light text
   while pointed at. Whenever the light side's `hover`, `pressed` or
   `focused` has a `fill`, write one for the dark side as well. Lumtub
   checks `colors.text` on video cards in every state and lists a card
   state under 4.5:1.

   **状态也会合并。** `"brightness": "auto"` 时，`overrides.dark` 是逐个字段合并到浅色那份上的，
   `hover`、`pressed`、`focused` 也一样。浅色那边的 `hover` 写了浅色 `fill`，深色这边如果没给这个状态
   写自己的 `fill`，就会沿用浅色的，鼠标一指卡片就变白、浅色字看不清。所以浅色那边的 `hover`、`pressed`、
   `focused` 只要写了 `fill`，深色那边也要各写一个。Lumtub 会检查视频卡片在每种状态下 `colors.text`
   的对比度，低于 4.5:1 的状态会列出来。

3. **Warm light (护眼暖色) tints skins too.** It multiplies every colour by
   a warm tint, so blue drops the most and red not at all. Never tell two
   states apart by blue alone; change brightness or shape as well.

   **护眼暖色同样作用于皮肤。** 它给所有颜色乘上暖色，蓝色降得最多，红色不变。
   不要只靠蓝色区分两种状态，同时改亮度或形状。

4. **Low resource mode drops decorations.** `window.decorations` are left
   out to save power. Never put anything the user needs in one.

   **低占用模式不画装饰。** 为了省电会去掉 `window.decorations`，有用的信息不要只放在装饰里。

5. **A picture needs a colour under it.** Always set a solid
   `colors.page`; it shows while the picture loads and if it is missing.

   **图片背景下要有纯色兜底。** 一定要写纯色的 `colors.page`，图片加载中或丢失时会显示它。

6. **Pixel fonts are for big text.** Use them as `displayFont` or for the
   logo and numbers. Body text should stay in the user's font: pixel fonts
   are hard to read at 12 px. With `VT323`, `Press Start 2P` or
   `Silkscreen` as `displayFont`, headings are drawn in one weight (made
   bolder, the pixels run together) and Chinese, Japanese and Korean come
   from a matching pixel font. A pixel font of your own needs those
   characters itself, or they show in the usual font beside it.

   **像素字体只给大字用。** 用作 `displayFont`、logo 或数字。正文保持用户字体：12 像素的像素字不好读。
   `displayFont` 用 `VT323`、`Press Start 2P` 或 `Silkscreen` 时，标题只有一种粗细（加粗后像素会糊在一起），
   中日韩文字会用配套的像素字体。自带的像素字体要自己包含这些字，否则它们会用普通字体显示，夹在中间不协调。

7. **Keep it light.** A skin cannot ask for blur, on purpose; gradients,
   glows and a few decorations cost almost nothing. Keep pictures under a
   few megabytes. An effect made with a shader (a mesh gradient, liquid
   metal, paper grain) goes in as a still picture, with its licence in the
   folder.

   **保持轻量。** 皮肤里有意不能写实时模糊；渐变、光晕和少量装饰几乎不耗性能。图片尽量控制在几 MB 以内。
   用着色器做的效果（网格渐变、液态金属、纸纹）请导出成静止图片，并把许可证放进文件夹。

8. **Era-inspired, not copied.** Don't copy another product's artwork,
   logos or trademarked look; draw your own take on the era.

   **致敬年代风格，不要照抄。** 不要复制别的产品的图片、标志或商标外观，画你自己的版本。

9. **Surface patterns may be left out.** A pattern on a surface (`lines`,
   `scanlines`, `grid`, `dots`, `checker`) is drawn as one small tile
   repeated, and each surface is recorded once per look and size, so they
   cost little. But in low resource mode, and while frames keep running
   late, surfaces are drawn plain: their patterns are left out until frames
   keep time again. Text and icons must stay readable on the surface's own
   colours without the pattern, and nothing the user needs may live only in
   a pattern.

   **表面花纹可能被省掉。** 表面上的花纹（`lines`、`scanlines`、`grid`、`dots`、`checker`）
   是一小块图案平铺出来的，每个表面按样式和尺寸只录制一次，开销很小。但在低占用模式下，
   以及画面持续掉帧时，表面会画成纯色，花纹先省掉，等帧率稳住再画回来。所以文字和图标
   在没有花纹的底色上也要清楚，需要用户看到的信息不要只放在花纹里。

10. **Focus must be seen.** Keyboard and TV remote users only know where they
    are by the focus. The focus ring is drawn from `colors.accent`, made
    stronger until it has 3:1 against the page; a card's focused border is
    the accent itself, so the accent needs 3:1 against `colors.page` on each
    side. A `focused` look you write (a border or a glow) needs the same 3:1
    against what lies around it, must differ from `hover` by more than
    colour, and must keep `colors.text` at 4.5:1 on the card. Every built-in
    skin is tested for this in both modes (`nsh-shell/ext/lumtub-native/src/skin_theme.rs`).
    More in [docs/ACCESSIBILITY.md](../docs/ACCESSIBILITY.md).

    **焦点必须看得见。** 用键盘或电视遥控器的人，只靠焦点知道自己在哪。焦点框取自
    `colors.accent`，会自动加深直到与页面对比度达到 3:1；卡片获焦时的边框就是强调色本身，
    所以浅色、深色两边的强调色与 `colors.page` 都要有 3:1。你自己写的 `focused` 样式
    （边框或光晕）也要和周围有 3:1，和 `hover` 的区别不能只是颜色，卡片上 `colors.text`
    仍要保持 4.5:1。所有内置皮肤的两种模式都会在测试里检查（`nsh-shell/ext/lumtub-native/src/skin_theme.rs`）。
    详见 [docs/ACCESSIBILITY.md](../docs/ACCESSIBILITY.md)。

11. **Large text.** People may set text to 200 %. Don't rely on a label
    fitting a fixed shape: chips, tabs and buttons grow with the text, and
    pictures behind them should still look right when they do.

    **大字号。** 用户可能把字号调到 200%。不要指望文字刚好塞进固定形状：
    标签、页签、按钮会随文字变大，背后的图案在变大后也要好看。

12. **A bar is painted from edge to edge.** The title bar's `surface` also
    lies behind the window buttons, on macOS behind the system's red, amber
    and green ones at the left, which turn grey while the window is not in
    front. Keep the first 80 pixels calm: no plate, picture or strong
    pattern there, and not a red, amber or green close to the buttons' own.

    **栏从头到尾都要有底色。** 标题栏的 `surface` 也会画在窗口按钮后面；在 macOS 上，左边是系统的红黄绿按钮，
    窗口不在最前面时会变灰。最左边 80 像素要安静：不放铭牌、图片或强烈花纹，也不要用和按钮相近的红、黄、绿。

13. **Liquid Glass is a bonus, not the look.** With `window.glass`, the
    menus and a phone's bottom bar are drawn by the system as glass in the
    skin's `colors.page`, on iOS and macOS 26 and Android 13 and later.
    There is nothing to set. Everywhere else, in Low resource mode and with
    the system's Reduce Transparency, the same parts are plain, so design
    the plain look first. On macOS a menu looks more solid than on a phone.
    Pages, cards, panels and bars on a computer are never Liquid Glass.

    **液态玻璃是锦上添花，不是皮肤的主体。** 写了 `window.glass` 的皮肤，在 iOS 26、macOS 26、Android 13
    及以上，菜单和手机底部栏由系统画成玻璃，颜色取自 `colors.page`，不用另外设置。其他系统、低占用模式，
    以及系统打开“降低透明度”时，这些部分是普通样子，所以先把普通样子设计好。macOS 上的菜单看起来比手机上更实。
    页面、卡片、面板和电脑上的各条栏不会用液态玻璃。

14. **A glow is light, not a box.** `icons.effect: "glow"` reaches 6 pixels
    past an icon and `logo.glow` 10 past the logo, and both fade out there.
    Use a colour that belongs to the bar, and look at it on every bar and
    in a menu, in both modes: a dark glow on a light bar reads as dirt.

    **光晕是光，不是方块。** `icons.effect: "glow"` 会向图标外延伸 6 像素，`logo.glow` 向标志外延伸 10 像素，
    然后淡出。颜色要和所在的栏相配，并在每条栏和菜单里、浅色深色两种模式下都看一遍：浅色栏上的深色光晕看起来像污渍。

15. **On dark skins 4.5:1 is the floor, not the goal.** That measure is too
    kind to mid-tone text on dark surfaces. Give `colors.text` clearly more
    and check `muted` and `accent` by eye on `page` and `card`, or with an
    APCA calculator: aim for Lc 75 for text you read, 60 for secondary text
    and 45 for icons and large text. The check warns below Lc 65 for `text`
    and below 50 for `muted`.

    **深色皮肤里 4.5:1 是底线，不是目标。** 这个算法对深色底上的中间调文字太宽松。`colors.text` 要明显更高，
    `muted` 和 `accent` 要在 `page` 和 `card` 上用眼睛看一遍，或用 APCA 计算器量：正文以 Lc 75 为目标，
    次要文字 60，图标和大字 45。`text` 低于 Lc 65、`muted` 低于 50 时，检查工具会给出警告。

## Check a skin 检查皮肤

The Skins page lists every warning, and so does the
[skin preview](https://lumtub.app/skin-preview/) on the website. Every
built-in skin is read and checked in CI too (the tests of
`nsh-shell/ext/lumtub-native/src/skins.rs`, `skin_theme.rs` and
`skin_check.rs`, where the warnings are written).

皮肤页会列出所有警告，网站上的 [皮肤预览](https://lumtub.app/skin-preview/) 也会。所有内置皮肤在 CI 里也会检查。

## Phones, tablets and TVs 手机、平板和电视

One file serves every device. Lumtub on a phone, tablet or TV ignores
`titleBar`, `menuBar` and window edges, and uses everything else. The
check in [Check a skin](#check-a-skin-检查皮肤) reads the skin as each
device would, so a skin that passes it works on all of them; the points
below are what the check cannot see.

一份文件通用于所有设备。手机、平板、电视会忽略 `titleBar`、`menuBar` 和窗口边缘，其余照用。
[检查皮肤](#check-a-skin-检查皮肤) 会按每种设备读一遍皮肤，通过了就能在各设备上用；下面几条是检查看不出来的。

**Phones 手机**

- The pages are four tabs along the bottom (or under the top bar with
  `"position": "top"`): Home, Explore, Subscriptions and Library. Long
  words are shrunk or scrolled, never cut, but short ones look best.
  页面是底部的四个标签（`"position": "top"` 时在顶栏下）：首页、探索、订阅、媒体库。
  长词会缩小或滚动，不会被截断，但短一点更好看。
- A phone held upright shows only a narrow middle slice of a wide picture,
  because `"fit": "cover"` crops it to fill the screen. Keep what matters
  in the middle third, or say where it is with `"focus": [x, y]` (0 to 1
  from the top left), or give an upright picture just for phones in
  `overrides.mobile`.
  竖着拿手机时，宽图只露出中间窄窄一条，因为 `"fit": "cover"` 会裁切铺满。重要的内容放在中间三分之一，
  或用 `"focus": [x, y]`（0 到 1，从左上角算）指定要保留的位置，或者在 `overrides.mobile` 里给手机单独一张竖图。
- Lists and settings lie straight on `window.background`, under `veil` of
  the page colour. A plain-colour background is checked like any other
  pair; a picture cannot be, so a busy one needs `"veil"` of about 0.5 to
  0.8.
  列表和设置直接画在 `window.background` 上，上面盖一层 `veil` 的页面色。纯色背景会像其他配色一样检查对比度；
  图片没法检查，花哨的图片要把 `"veil"` 设到 0.5 到 0.8 左右。

**Tablets 平板**

- From 720 logical pixels wide the side rail comes back, as on a computer;
  narrower, the phone's tabs. Turning the tablet switches between them, so
  give both `sideBar` and `window.tabs` a look that fits the skin.
  宽度到 720 逻辑像素就改用侧边导航栏（和电脑一样），更窄就用手机的标签栏。平板一转就会切换，所以
  `sideBar` 和 `window.tabs` 都要配好。

**TVs 电视**

A TV has its own layout for the remote (see
[docs/TV.md](../docs/TV.md)): a side menu of icons that opens with names,
rows of large cards, an on-screen keyboard and a player with large round
buttons. It takes from the skin:

电视有专为遥控器设计的布局（见 [docs/TV.md](../docs/TV.md)）：只显示图标、获得焦点时展开名字的侧边菜单，
大卡片横排，屏幕键盘，以及大圆按钮的播放器。它从皮肤里取：

| Part of the TV layout 电视界面部分 | Skin keys 皮肤字段 |
| --- | --- |
| Page 页面 | `window.background`, `veil`, decorations 装饰 |
| Side menu panel 侧边菜单面板 | `window.sideBar` |
| Menu rows 菜单行 | `controls.navText`; the page shown 当前页：`controls.navSelected`, `navSelectedText` |
| Video cards 视频卡片 | `cards.video` with its `focused` state 及其 `focused` 状态, `cards.padding`, `shape.cardRadius`, `thumbnailRadius` |
| Lengths on pictures 时长角标 | `cards.durationBadge`, `cards.durationText` |
| Text 文字 | `colors`, fonts 字体, palette 配色 |

- There is no pointer, only a remote, so the focused item is the only
  thing that says where you are. Lumtub always marks it itself (the card
  grows and gets a ring, a row or button is filled with the text colour);
  a skin's `"focused"` look on `cards.video` is drawn under that mark and
  can add to it, a glow or a 3 to 4 pixel border, but not replace it.
  电视没有鼠标只有遥控器，焦点是唯一的位置提示。Lumtub 总会自己标出焦点（卡片放大加一圈描边，菜单行和按钮用文字色填满）；
  皮肤给 `cards.video` 写的 `"focused"` 样式画在下面，可以再加光晕或 3 到 4 像素边框，但不能替代它。
- TVs are watched from a sofa. Lines of 1 pixel and small grey text
  disappear; use `overrides.tv` for thicker borders, larger radii and
  stronger contrast.
  电视是坐在沙发上看的，1 像素的线和小号灰字会看不见；用 `overrides.tv` 加粗边框、加大圆角、提高对比度。
- `titleBar`, `menuBar`, `window.tabs` and window edges are not drawn on a
  TV, and the player's bars are Lumtub's own.
  电视上不画 `titleBar`、`menuBar`、`window.tabs` 和窗口边缘，播放器控制条也是 Lumtub 自己的。
- Lumtub keeps the edges of the screen clear itself, for TVs that crop
  them. Don't add your own margin.
  Lumtub 会自己在屏幕四周留出安全边距（有些电视会裁掉边缘），不用再自己加。

**Pictures and fonts on every device 各设备上的图片和字体**

- Lumtub decodes a picture at the size it is drawn, so a large file costs
  only loading time, not memory. 2560 pixels on the long side is plenty.
  Lumtub 按实际显示大小解码图片，大文件只多花加载时间，不多占内存。长边 2560 像素就够了。
- Low resource mode (Settings › Appearance) draws a skin without its
  pictures and decorations. A skin must still read well that way.
  低占用模式（设置 › 外观）下皮肤不画图片和装饰，这时也要能看清。

For what should differ by device, add `overrides`:

需要按设备区分的，写 `overrides`：

```jsonc
"overrides": {
  "mobile": {
    "window": { "background": [{ "image": "pictures/upright.webp", "focus": [0.5, 0.3] }] },
    "cards": { "padding": 4 }
  },
  "tv": {
    "shape": { "cardRadius": 20 },
    "cards": { "video": { "focused": { "border": { "color": "#0873ad", "width": 4 }, "glow": "#0873ad" } } }
  }
}
```

Each override is merged into the skin key by key, down to single fields
of a surface's `hover`, `pressed` and `focused`: what an override leaves
out is kept from the rest of the file. The devices are `desktop`,
`mobile`, `tablet` and `tv`.

覆盖会逐项合并进皮肤，一直合并到表面的 `hover`、`pressed`、`focused` 里的单个字段：
覆盖里没写的，沿用文件其余部分的。设备名是 `desktop`、`mobile`、`tablet`、`tv`。

## Skins in TypeScript 转成 TypeScript

`lumtub-skin-tsx` turns a skin into a TypeScript module for a TSX front end
(React, or any other that takes CSS):

`lumtub-skin-tsx` 把皮肤转成 TypeScript 模块，给 TSX 前端用（React 或其他能用 CSS 的框架）：

```sh
cargo run --release --manifest-path native/lumtub_core/Cargo.toml \
  --bin lumtub-skin-tsx -- skins/aero -o aero.skin.tsx [--react]
```

The module holds every side of the skin already merged as Lumtub merges it
(device overrides, then the dark side of an `auto` skin), so
`sideFor("tv", "dark")` gives exactly what Lumtub reads on a TV in dark mode.
`surfaceStyle(surface, "hover")` and `paintStyle(paint)` turn surfaces and
paints into CSS (fill, border, bevel, shadow, gloss, glow), `colorVariables`
gives the colours as `--lt-*` properties, and `fontFaces` the `@font-face`
rules. With `--react` it adds `SkinProvider` and `useSkin()`. Scenes,
decorations and the `stitch`, `grain` and `noise` patterns are kept as data
only: they are Lumtub's own drawing. Convert again after changing the skin;
`skin.jsonc` stays the source.

模块里有皮肤的每一面，已经按 Lumtub 的方式合并好（先设备覆盖，再 `auto` 皮肤的深色面），
`sideFor("tv", "dark")` 就是 Lumtub 在电视深色模式下读到的样子。`surfaceStyle`、`paintStyle`
把表面和填充转成 CSS，`colorVariables` 给出 `--lt-*` 颜色变量，`fontFaces` 给出字体规则；
加 `--react` 还有 `SkinProvider` 和 `useSkin()`。景色、装饰和 `stitch`、`grain`、`noise` 花纹只保留数据，
由 Lumtub 自己画。改了皮肤要重新转换，`skin.jsonc` 才是源文件。

## Share a skin 分享皮肤

Zip the skin's folder and share it anywhere. To add it to Lumtub itself,
open a pull request that adds `skins/<id>/` with:

把皮肤文件夹打包成 zip 就能分享。想收进 Lumtub 自带的皮肤，提交一个 PR，添加 `skins/<id>/`，并且：

- `"author"` and a `"license"` that lets us ship it (CC0-1.0 or CC-BY-4.0
  for the skin; fonts under the SIL Open Font License with their licence
  file). 写上作者和允许我们分发的许可证；字体要带 OFL 许可文件。
- No warnings (the tests of `nsh-shell/ext/lumtub-native/src/skin_check.rs` pass). 没有任何警告。
- An English `name` and `description` only: built-in skins carry no
  `names` or `descriptions` translations. 内置皮肤只写英文名称和简介，不带翻译。
- The id added to `skins/order.txt`. 把 id 加进 `skins/order.txt`。

## Built-in skins 内置皮肤

**Colour schemes 配色方案** follow light and dark mode and keep Lumtub's
own shapes; only the colours change. 跟随浅色/深色模式，保留 Lumtub 原本的形状，只换颜色：
`mint` 薄荷 (the default, in the app icon's colours 默认皮肤，取自应用图标配色), `rice-paper` 宣纸, `candlelight` 烛光, `ink-bamboo` 墨竹, `rime` 雾凇, `pine-soot` 松烟,
`night-voyage` 夜航, `dusk-hills` 暮山, `falling-petals` 樱落, `sandstone` 砂岩,
`high-contrast` 高对比.

**Era skins 年代皮肤**:

| id | Name | 名称 | Era 年代 |
| --- | --- | --- | --- |
| `aero` | Bubble Gel | 泡泡凝胶 | glossy aqua and green, 2006–2010 |
| `ocean` | Ocean Glass | 海洋玻璃 | teal water glass, bubbles and waves |
| `meadow` | Sunny Meadow | 晴空草原 | blue sky, green grass, lens glints |
| `city` | Green Tomorrow | 绿色未来城 | glass towers with terrace gardens, wind turbines and a train over green hills |
| `azure` | Azure Tomorrow | 蔚蓝未来城 | glass spires by a clear lake and a maglev train; a glowing city under the moon at night |
| `aquarium` | Millennium Aquarium | 千禧水族箱 | a 2000s collage: shining discs, a crystal ball with fish, gel balls and a silver boombox |
| `aurora` | Aurora Glass | 极光玻璃 | dark glass under northern lights |
| `chrome` | Chrome Cyber | 镀铬赛博 | chrome, neon, perspective grid, ~2000 |
| `candy` | Candy Shell | 糖果壳 | translucent coloured plastic, 1998–2001 |
| `disc` | Disc Menu | 光碟菜单 | DVD and game console menus, ~2002 |
| `messenger` | Millennium Chat | 千禧聊天 | instant messengers, ~2003 |
| `player` | Millennium Player | 千禧播放器 | skinnable media players with an LCD, ~1999 |
| `desktop` | Millennium Desktop | 千禧桌面 | grey bevelled desktops, 1995–2000 |
| `sixteen` | Sixteen Colours | 十六色 | 16-colour desktops, ~1990 |
| `onebit` | One Bit | 黑白点阵 | black and white bitmap screens, ~1984 |
| `platinum` | Platinum | 白金灰 | late-90s platinum grey |
| `pinstripe` | Pinstripe Gel | 细条纹凝胶 | early-2000s pinstripes and gel, menus along the top |
| `silver` | Brushed Silver | 银色一体 | late-2000s grey bars joined into one, light menu bar on top, blue-grey sidebar |
| `metal` | Brushed Metal | 金属拟物 | first touch phones: steel, gloss, orange glow |
| `holo` | Ice Neon | 冰蓝霓虹 | dark panels and ice-blue lines, ~2012 phones |
| `paper` | Paper Cards | 纸片阴影 | paper cards, coloured bar and ripples, ~2015 phones |
| `linen` | Linen & Leather | 亚麻皮革 | linen, stitched leather and glass buttons |
| `shelf` | Wooden Shelf | 木纹书架 | wood grain, cream paper, a metal slider |
| `handheld` | Handheld | 点阵掌机 | green dot-matrix handhelds, ~1989 |
| `scholar` | Star Atlas | 学术星图 | star charts, a wireframe globe and gold rules, late-90s encyclopedia discs |
| `softclub` | Soft Club | 柔光俱乐部 | a soft band of teal, pink and lilac haze, the calm side of the late 90s |
| `obsidian` | Obsidian Glass | 黑曜玻璃 | glossy black glass with blue edges, late-2000s media players |
| `hexatron` | Honeycomb Data | 蜂巢数据 | glowing hexagon grids, cyan lines, orange selection, mid-2000s |
| `bento` | Bento | 便当格 | rounded boxes fitted side by side, today's product pages |
| `livingroom` | Living Room | 白色客厅 | white and light grey rounded tiles, late-2000s game consoles |
| `silkwave` | Silk Waves | 丝绸波浪 | a silky wave across a calm colour, late-2000s console menus |
| `flourish` | Flourish | 花藤剪影 | vines, flowers and butterflies from the corners, mid-2000s wallpapers |
| `homepage` | Homepage | 个人主页 | rainbow text, stars and pop-up windows, 2000s personal pages |
| `cassette` | Cassette Future | 磁带未来 | beige hardware, amber terminal text, 1970s–80s visions of the future |
| `clay` | Clay | 软陶 | soft puffy clay shapes, ~2021 |
| `brutal` | Neo-Brutal | 新粗野 | thick black outlines, flat clashing colours, square corners |
| `dunes` | Dunes | 沙丘 | wind-carved dunes, a hazy sun, two moons by night, sand grain and soft shadows |
| `prism` | Prism | 棱镜 | frosted glass over soft pools of colour, large round corners, today's translucent interfaces |
| `lacquer` | Lacquer & Gold | 漆金 | vermilion and black lacquer with gold lines on ivory paper, a seal for a logo, a gold-lit display under the player |
| `afterglow` | Afterglow | 晚霞 | a warm sky from lilac to peach by day; after dark a sun setting behind a glowing grid |

Fonts in [`fonts/`](fonts/) are under the SIL Open Font License 1.1; each
licence is next to its font.

[`fonts/`](fonts/) 里的字体使用 SIL Open Font License 1.1，许可文件和字体放在一起。
