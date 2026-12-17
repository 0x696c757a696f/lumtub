<div align="center">

<img src="website/public/icon.png" alt="" width="104">

# Lumtub

**按你的方式看 YouTube。**<br>
受够了广告、看不懂的推荐和卡顿的网页播放器？<br>
Lumtub 是免费的原生客户端：没有广告，mpv 播放，推荐写明原因，双语字幕，直播聊天变弹幕。不用登录也能看。

[English](README.md) · **简体中文**

[![版本](https://raw.githubusercontent.com/0x696c757a696f/lumtub/badges/release-zh.svg)](https://github.com/0x696c757a696f/lumtub/releases/latest)
[![下载量](https://raw.githubusercontent.com/0x696c757a696f/lumtub/badges/downloads-zh.svg)](https://github.com/0x696c757a696f/lumtub/releases)
[![Build](https://github.com/0x696c757a696f/lumtub/actions/workflows/build.yml/badge.svg)](https://github.com/0x696c757a696f/lumtub/actions/workflows/build.yml)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue)](LICENSE)
[![翻译状态](https://hosted.weblate.org/widget/lumtub/svg-badge.svg)](https://hosted.weblate.org/engage/lumtub/)
[![GitHub Star](https://img.shields.io/github/stars/0x696c757a696f/lumtub?style=flat&logo=github&label=Star&color=E3B341)](https://github.com/0x696c757a696f/lumtub/stargazers)
<a href="#支持-lumtub"><img src="docs/sponsor/sponsor-zh.svg" alt="赞助" height="20"></a>

#### 下载

<a href="https://github.com/0x696c757a696f/lumtub/releases/latest"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Windows-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="下载 Windows" height="36"></a>
<a href="https://github.com/0x696c757a696f/lumtub/releases/latest"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-macOS-000000?style=for-the-badge&logo=apple&logoColor=white" alt="下载 macOS" height="36"></a>
<a href="https://github.com/0x696c757a696f/lumtub/releases/latest"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="下载 Linux" height="36"></a>
<a href="https://github.com/0x696c757a696f/lumtub/releases/latest"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Android-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="下载 Android" height="36"></a>
<a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22io.github.lumtub.lumtub%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2F0x696c757a696f%2Flumtub%22%2C%22author%22%3A%220x696c757a696f%22%2C%22name%22%3A%22Lumtub%22%7D"><img src="docs/obtainium-badge.png" alt="从 Obtainium 获取" height="36"></a>
<a href="https://github.com/0x696c757a696f/lumtub/releases/latest"><img src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-iPhone%20%E5%92%8C%20iPad-555555?style=for-the-badge&logo=ios&logoColor=white" alt="下载 iPhone 和 iPad" height="36"></a>

<sub>免费开源，不收集遥测数据。不知道选哪个文件？看<a href="#下载">下载</a>一节。iPhone 和 iPad 版为预览版。</sub>

⭐ **觉得好用？在 GitHub 右上角点个 Star 吧。** 不花一分钱，却是新用户发现 Lumtub 的主要途径。

🆕 **学习包**：点字幕里的词，用任何视频学日语、英语、韩语等外语。[看看效果](#-用真实视频学外语) · 早鸟价 ¥69，到 1 月 3 日。

[学外语](#-用真实视频学外语) · [截图](#截图) · [功能](#功能) · [下载](#下载) · [数据来源](#数据来源) · [隐私](#隐私哪些留在本机哪些会发出去) · [常见问题](#常见问题) · [支持](#支持-lumtub)

</div>
---

## 有什么不同

- **推荐看得懂、调得动。** “为你推荐”在你自己的电脑上，根据你自己的观看记录计算。每张卡片都写着推荐它的原因，点“不感兴趣”会去掉这个原因，而不是被无视。
- 🆕 **漫游：纯粹的偶然，人类的选择，没有用户画像。** 探索 › 漫游在你的电脑上，从真人整理的收藏集里一次为你挑一个视频：日常生活、诗歌、世界之窗直播、世界电台、星期日电影院、时光胶囊。没有热搜、没有排行、没有无限滚动、没有打卡和小红点，抽选从不看你的观看记录、播放量或点赞。可以选纯粹随机，也可以选兼顾各种语言和主题的多元漫游；能订阅任何人的收藏集，也能把视频做成明信片发给朋友。
- **mpv 播放，先看你的硬件。** 视频由 mpv 和 libmpv 播放，不是网页。Lumtub 会测试你的显卡真正能硬解哪些编码，优先选这些格式，能硬解就不用软解。统计信息里能看到实际用的是什么。实际的处理器、内存和耗电取决于你的硬件、视频格式和打开的功能。
- **用任何语言看。** 优先播放原声音轨。可以同时显示两种字幕（原文和你的语言），结合上下文翻译，还能给没有字幕的视频生成字幕。标题、简介、评论和聊天也能翻译。翻译、语音转字幕和总结都是可选的，可能用到第三方服务或你自己的 API 密钥。
- **直播聊天上屏。** 直播聊天和聊天回放可以像 B 站一样变成弹幕从画面上飞过，也可以放在侧栏里，阅读时不会乱跳。
- **不用账号也能看。** 搜索、播放、订阅和推荐都不需要登录。只有点赞、评论、播放列表、会员专属视频等互动才需要登录。

Lumtub 免费开源，没有广告，没有自己的账号体系，也不收集遥测数据。

## 🆕 用真实视频学外语

**把喜欢的视频，变成自己的外语教材。** 不用再暂停视频、复制单词、切去查词典：点字幕里的词就能看释义、听发音，连同原句存进生词本，之后用视频里的原声复习。

<p align="center">
<img src="docs/screenshots/learning/lookup-zh.gif" alt="在京都旅行视频的字幕里点一个日语词，弹出读音、释义和发音，再加入生词本" width="80%">
</p>
<p align="center"><sub>Lumtub 真实录屏，不是效果图。▶ <a href="https://lumtub.app/learn/zh/#demo">看 40 秒带声音的演示</a></sub></p>

<div align="center">

**早鸟价 ¥69**，到 2027 年 1 月 3 日，之后 ¥89 · 一次买断，不订阅 · 最多 5 台设备<br>
**先试再买**：前 30 次查词所有功能全部开放，不用注册。

<a href="https://afdian.com/item/1257acd0e5cc11f1a9d05254001e7c00"><img src="https://img.shields.io/badge/%E8%B4%AD%E4%B9%B0%E5%AD%A6%E4%B9%A0%E5%8C%85-%E6%97%A9%E9%B8%9F%E4%BB%B7%20%C2%A569-E53935?style=for-the-badge" alt="购买学习包，早鸟价 ¥69" height="32"></a>
<a href="https://lumtub.app/learn/zh/"><img src="https://img.shields.io/badge/%E5%AE%89%E8%A3%85%E8%AF%B4%E6%98%8E%E5%92%8C%E9%80%80%E6%AC%BE-555555?style=for-the-badge" alt="安装说明和退款" height="32"></a>

</div>

<table>
<tr>
<td width="50%"><img src="docs/screenshots/learning/zh/1-lookup-ja.jpg" alt="看日本视频，点字幕里的词就能查：读音、释义和原句，一键加入生词本" width="100%"></td>
<td width="50%"><img src="docs/screenshots/learning/zh/2-kana.jpg" alt="汉字上面自动标假名，视频字幕和字幕列表都有" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/learning/zh/3-lookup-en.jpg" alt="英语视频也一样：难词标黄，点了就懂" width="100%"></td>
<td width="50%"><img src="docs/screenshots/learning/zh/4-video-words.jpg" alt="看之前就知道这个视频你认识多少词，先学出现最多的生词" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/learning/zh/5-study.jpg" alt="精学：每段四步，盲听、带字幕精读、难句跟读、无字幕复听" width="100%"></td>
<td width="50%"><img src="docs/screenshots/learning/zh/6-vocab.jpg" alt="生词本记住原句和时间点，可以一键送进 Anki" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/learning/zh/7-review.jpg" alt="复习时听视频里的原声，按记忆曲线安排" width="100%"></td>
<td width="50%" align="center"><sub>以上都是真实视频里的真实截图，<br>授权码已打码。</sub></td>
</tr>
</table>

**学习包包含**（Windows、macOS、Linux）：

- **点词就查**：词典下载一次，之后查词不用联网。中文、英语、日语、韩语；西班牙语、法语、德语、意大利语、俄语为测试版。日语动词变形后也能按原形查到。
- **字幕上方注音**：中文拼音、日语假名、韩语罗马音。
- **比你水平难的词自动标出来**，只在不认识的词上停下。开始看之前，就能知道这个视频你认识多少，哪些生词出现最多。
- **听得到**：单词能朗读，每个收藏的词都带着那句话的原声。
- **生词本**：记下原句、原声和视频里的时间点，点一下再听一遍。
- **复习**：按记忆曲线安排，每张卡片播放视频里的原声，不是机器朗读。
- **精学一个视频，每段四步**：盲听、带字幕精读、难句跟读、无字幕复听。
- **一键送进 Anki**，也可以导出 CSV。

**有免费工具，为什么还要买？** asbplayer、Yomitan 加 Anki 是很好的免费组合，用得顺手就继续用。学习包把同样的流程放进一个软件里：不用装浏览器扩展，词典内置、离线可用，那句话的原声会跟卡片一起进 Anki。你买的是这份省事，钱也用来支持 Lumtub 继续开发。

**价格**：早鸟价 ¥69，到 2027 年 1 月 3 日；之后 ¥89。在[爱发电](https://afdian.com/item/1257acd0e5cc11f1a9d05254001e7c00)一次付款（支付宝或微信）。一份授权最多 5 台设备，软件大约每 30 天联网确认一次授权。30 次免费查词用完后，不买也每天能查 3 个词。[安装说明和退款](https://lumtub.app/learn/zh/)。

**所有人免费**，在字幕菜单 › **学外语** 里：

- **每句说完暂停**（Q）：一句字幕结束就停下，听懂了再往下看。
- **模糊翻译**（V）：第二行字幕先模糊，鼠标移上去、点一下或按键才显示。先猜，再对答案。
- **重听、单句循环、上一句和下一句**（R、Shift+R、A、D）：都按字幕一句一句跳，跳完直接播放。
- **跟读**（E）：录下自己说这句话，然后原声和你的录音先后播放，方便对比。录音只留在你的设备上。
- **字幕列表导出 CSV**：每句原文带翻译，可以导入 Anki 或表格。

配合双语字幕和「按视频实际语言找视频」，任何视频都能拿来练听力。触屏和电视遥控器也有对应的按钮。

## 截图

<table>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/cards/watch-zh.jpg" alt="没有广告，点开就看：mpv 播放 4K" width="100%"></td>
<td align="center" width="50%"><img src="docs/screenshots/cards/subtitles-zh.jpg" alt="双语字幕：中文译文在上，英文原文在下" width="100%"></td>
</tr>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/cards/danmaku-zh.jpg" alt="直播聊天变成弹幕从画面上飞过，右边是聊天栏" width="100%"></td>
<td align="center" width="50%"><img src="docs/screenshots/cards/reasons-zh.jpg" alt="每条推荐都写明原因" width="100%"></td>
</tr>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/cards/search-zh.jpg" alt="搜索结果里有频道，还能按类型筛选" width="100%"></td>
<td align="center" width="50%"><img src="docs/screenshots/cards/skins-zh.jpg" alt="四套皮肤并排" width="100%"></td>
</tr>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/cards/download-zh.jpg" alt="下载时自己选编码和画质" width="100%"></td>
<td align="center" width="50%"><img src="docs/screenshots/cards/cast-zh.jpg" alt="投屏到电视，最高 8K" width="100%"></td>
</tr>
</table>

## 功能

### 🧠 推荐与发现
- **本机计算的“为你推荐”**，混合长期兴趣、近期兴趣、探索和热门，每个视频都标明推荐原因。
- **按分区探索**，类似 B 站，可按为你推荐、热门、最新、宝藏、新人和长视频排序。可按视频实际说的语言（从音频和字幕判断）、地区、画质、时长和类型筛选，也能添加自己的分区。
- 🆕 **漫游**：在本机从真人整理的收藏集里随机挑视频，一次一个。三种抽选规则都公开：纯粹随机（每个视频概率相同）、多元漫游（先等概率抽语言，再抽主题、频道和视频）、自由漫游（按你选的维度来平衡）。任何人都能把收藏集发布成一个小 JSON 文件，任何人都能订阅；不用账户，也没有服务器。屏蔽规则和 AI 过滤对每次抽选都生效。
- **频道页**包括视频、Shorts、直播、专辑和单曲、播放列表、播客和社区帖子，可按最新、热门、最早、最近添加视频以及最长、最短排序，并可在频道内搜索。
- **订阅分组**，播放列表显示总时长和剩余时长，稍后观看和播放队列。
- 🆕 **订阅随时搬家**：不用登录就能导入 NewPipe、FreeTube、Google Takeout 或 OPML 的订阅，也能再导出；还可以连同设置把整个媒体库一起备份。
- **专注模式**隐藏首页推荐、评论和相关视频。**观看统计**只留在你的电脑上。

### 🎬 播放器
- 按你的显卡选择硬件解码；直播以最高画质从最新处开始播放。
- 剧场模式、小窗播放、无边框画中画、关灯模式、A-B 循环、进度条预览图和“最常重播”热度曲线。画中画和应用内小窗里的字幕可以单独关掉。
- 按频道记住播放速度和音量；后台播放，支持媒体键和托盘图标。
- **音量均衡**（默认关闭）：根据 YouTube 测得的响度，拉平不同视频之间和同一视频内的音量差。
- 视频上的鼠标滚轮可以按需设为调音量或亮度（设置 › 控制与快捷键），默认只滚动页面。Ctrl + 滚轮调倍速。
- **投屏**到 Chromecast、DLNA 电视，以及 AirPlay 设备（预览版）；也可以只把声音投到 AirPlay 2 音箱，多台同步播放（多房间）。
- 🆕 **下载**：可选 YouTube 提供的任意格式，合并时不重新编码，并可在 Lumtub 里离线播放。
- **诊断**：网络诊断逐项检查代理、出口地址和各类请求；内置播放测试比较 H.264、VP9 和 AV1 在这台电脑上的处理器占用、内存和丢帧。

### 💬 字幕与翻译
- **双语字幕**，样式可边看边调，章节名一键翻译。
- **AI 翻译**，可用机器翻译服务（🆕 包括免费、不用密钥的 MyMemory），或你选择的任何兼容 OpenAI 的模型。
- 🆕 **标题用你的语言显示**：首页、探索、订阅、历史、搜索和频道页里的视频与播放列表标题会翻译成你读的语言，鼠标悬停可看原文。设置 › 翻译里可以关掉，或者译文原文一起显示。
- **语音转字幕**（Groq、OpenAI 或你自己的接口）和基于字幕的 **AI 视频总结**。这些需要你自己提供服务或 API 密钥，部分服务商会收费。

### 🔴 直播
- 直播和回放的弹幕，按屏幕刷新率逐帧滑动，或跟得上的聊天栏：最新消息在底部，任意消息可翻译，登录后可以发言。
- 🆕 可以选 YouTube 的精选聊天或全部消息；慢速模式、仅订阅者、仅会员都会标出，被管理员删除的消息会消失。
- 订阅列表里标出正在直播的频道。
- Super Chat 和加入会员会在浏览器中打开 YouTube 的付款页面。

### ♿ 无障碍
- 🆕 **读屏软件**（讲述人、NVDA、JAWS、VoiceOver、TalkBack、Orca）把每张视频卡片当成一项来读：标题、直播或会员专属、频道、播放量、发布时间、时长、看了多少、推荐理由。标题层级、错误、加载，以及快进、倍速、音量的变化都会读出来。
- 🆕 读屏软件运行时或键盘焦点在控制栏里时，播放控件不会隐藏；也可以在「播放控件显示时间」里选**一直显示**。**朗读字幕**会让读屏软件读出每一句新字幕。
- 🆕 **口述影像**：带口述影像的音轨会列在音轨菜单里，打开 Lumtub 的设置，或 Android、iOS 的系统设置，就会优先播放。
- 🆕 **字号最大 200%**，叠加在系统字号之上；手机、平板、电视和电脑上的布局会提前换行换列。所有控件都能用键盘或电视遥控器操作，焦点框在每套皮肤里都清楚可见，动画跟随你的减少动态效果设置。
- 给贡献者的规则和真机测试表：[docs/ACCESSIBILITY.md](docs/ACCESSIBILITY.md)。

### 🔐 账号只在你需要时使用
- 🆕 **一次登录全搞定**：在浏览器窗口里登录一次，首页推荐、观看记录、稍后观看、播放列表、点赞、评论、订阅、社区帖子、投票，以及你有权观看的**会员专属视频**就都能用。用自己的 Google 客户端登录仍可选。
- 登录凭据加密保存在你的电脑上：Windows 用 TPM 或 Windows Hello 保护，Linux 和 macOS 用系统钥匙串。
- 🆕 **抗量子加密**：Lumtub 自己发起的 HTTPS 连接（YouTube 页面和数据、视频中转、加密 DNS、更新）在服务器支持时使用 X25519MLKEM768 混合密钥交换，YouTube 已经支持。设置 › 网络里能看到每个网站商定的方式，也可以改成必须或关闭。播放器和 yt-dlp 自己的连接不在其中。

### 其他内置功能
这些在别的 YouTube 客户端里也有，在这里都需要手动开启：
- **SponsorBlock**、**DeArrow** 标题和缩略图、**Return YouTube Dislike**、隐藏所有 Shorts，以及隐藏标注为 AI 生成的视频和社区 AI 垃圾内容名单上频道的 AI 过滤。
- 代理（系统、HTTP 或 SOCKS5）、可选的加密 DNS，以及作为备用的 Piped 或 Invidious 服务器。🆕 YouTube 弹出机器人验证时，Lumtub 会自己在 IPv4 和 IPv6 之间切换。
- 🆕 电脑版用内置的 QuickJS 直接解 YouTube 的 JavaScript 验证，Deno 作为备用。
- **82 种界面语言**，包括从右到左的文字，默认跟随系统语言。欢迎在 [Weblate](https://hosted.weblate.org/engage/lumtub/) 上改进翻译。
- **皮肤**：换掉整个界面的样子，内置三十六套，从千禧年的光泽风格、Frutiger Aero 风景到黑白点阵、软陶和新粗野主义，还可以用皮肤自己的标题栏和菜单栏。人人都能做皮肤：写一个带注释的 `skin.jsonc` 就行，颜色对比度会自动检查。见 [skins/README.md](skins/README.md)。
- 十套配色，浅色深色，可选护眼暖光、字体和卡片大小。
- 🆕 **三款应用图标**：经典、他泊之光、金底光环（设置 › 外观设置 › 应用图标）。
- 🆕 **滚轮平滑滚动**，速度均匀，低占用模式下也有。画面一卡，特效会先让路，等流畅了再回来。
- 🆕 **窗口透明**：像玻璃一样透出桌面，任何皮肤都能用，可加模糊。
- 屏蔽任意频道，或只是不再推荐它。
- **屏蔽列表**：争议宗教团体和官方宣传媒体，默认不开，自己在设置里打开。列表是 [lists/](lists/) 里公开的文件，每天带签名自动更新，谁都可以建议加入频道或报告误列。见 [lists/README.md](lists/README.md#怎么贡献)。
- 应用、yt-dlp 和 libmpv 都有签名的自动更新，新组件出问题时会自动回退。

## 下载

<div align="center">

**[⬇ 下载最新版本](https://github.com/0x696c757a696f/lumtub/releases/latest)**

</div>

| 安装包 | 适用于 | 下载 |
|---|---|---|
| `windows-x64-v3` | 2015 年以后的大多数电脑（支持 AVX2）。**不确定就选这个** | [⬇ 安装程序](https://lumtub.app/get/?windows-x64-v3-setup.exe) · [便携版 ZIP](https://lumtub.app/get/?windows-x64-v3.zip) |
| `windows-x64` | 较老的 x64 处理器 | [⬇ 安装程序](https://lumtub.app/get/?windows-x64-setup.exe) · [便携版 ZIP](https://lumtub.app/get/?windows-x64.zip) |
| `windows-arm64` | Windows on ARM 笔记本 | [⬇ 安装程序](https://lumtub.app/get/?windows-arm64-setup.exe) · [便携版 ZIP](https://lumtub.app/get/?windows-arm64.zip) |
| `linux-x64-v3` AppImage | 2015 年以后的大多数 64 位电脑（AVX2），glibc 2.35 或更新——**拿不准就选这个** | [⬇ AppImage](https://lumtub.app/get/?linux-x64-v3.AppImage) |
| `linux-x64` AppImage | glibc 2.35 或更新的 64 位电脑（Ubuntu 22.04、Debian 12、Fedora 36 及以后） | [⬇ AppImage](https://lumtub.app/get/?linux-x64.AppImage) |
| `linux-arm64` AppImage | ARM64 Linux，例如树莓派 5 | [⬇ AppImage](https://lumtub.app/get/?linux-arm64.AppImage) |
| `linux-x64` / `linux-arm64` Flatpak | 同上，Flatpak 包（不会自动更新，新版本需要手动安装） | [发布页](https://github.com/0x696c757a696f/lumtub/releases/latest) |
| `macos-arm64` DMG | Apple 芯片的 Mac（M1 及以后） | [⬇ DMG](https://lumtub.app/get/?macos-arm64.dmg) |
| `macos-x64` DMG | Intel 芯片的 Mac | [⬇ DMG](https://lumtub.app/get/?macos-x64.dmg) |
| `android-arm64-v8a` APK | 大多数 Android 手机、平板和电视（Android 7.0 及以上）。**不确定就选这个** | [⬇ APK](https://lumtub.app/get/?android-arm64-v8a.apk) |
| `android-armeabi-v7a` APK | 较老的 32 位 Android 设备和不少廉价电视盒子 | [⬇ APK](https://lumtub.app/get/?android-armeabi-v7a.apk) |
| `android-x86_64` APK | Android 模拟器和 x86 Chromebook | [⬇ APK](https://lumtub.app/get/?android-x86_64.apk) |
| `ios` IPA | iOS 15 及以上的 iPhone 和 iPad（预览版，自签安装） | [⬇ IPA](https://lumtub.app/get/?ios.ipa) |
| `ios-trollstore` TIPA | 同上，给 [TrollStore](https://github.com/opa334/TrollStore) 用：iOS 26.2 之前也会向系统要 VP9 硬件解码 | [⬇ TIPA](https://lumtub.app/get/?ios-trollstore.tipa) |

表格里的链接总是下载最新版本。发布页上的文件名格式为 `Lumtub_<版本>_<平台>`，例如 `Lumtub_<版本>-abc1234_windows-x64-v3-setup.exe`。<br>
**Windows**：用安装程序安装，或解压便携版后运行 `lumtub.exe`。不需要管理员权限。也可以用包管理器（正在审核，通过后可用）：`winget install Lumtub.Lumtub`。<br>
第一次打开时 Windows 可能提示「Windows 已保护你的电脑」，因为安装程序还没有买付费的代码签名证书。点「更多信息」，再点「仍要运行」。只对从下面官方渠道下载的文件这样做。<br>
**Linux**：给 AppImage 加上执行权限（`chmod +x Lumtub_*.AppImage`）后运行。它会原地自动更新，也可以用 AppImageUpdate、AppImageLauncher 或 Gear Lever 更新（只下载变化的部分）。如果提示缺少 FUSE，请安装发行版的 `fuse3` 软件包，或用 `--appimage-extract-and-run` 参数启动。想用 Flatpak 的话：`flatpak install --user Lumtub_*_linux-x64.flatpak`。<br>
第一次启动时会从 GitHub 下载 yt-dlp 和 Deno，之后 Lumtub 会自己保持更新。<br>
**Android（预览版）**：打开 APK，按提示允许浏览器或文件管理器安装应用。新版本可以在 Lumtub 里直接安装，Android 会请你确认一次。也可以用 [Obtainium](https://obtainium.imranr.dev) 直接从 GitHub 发布页获取更新：在手机上点上面的 **Get it on Obtainium** 按钮即可。直播和下载也都能用，靠的是应用里自带的 yt-dlp；会员专属视频在 Android 上暂时还不能看。<br>
**iPhone 和 iPad（预览版，尚未在真机上测试）**：Lumtub 没有上架 App Store，请用 [SideStore](https://sidestore.io)、[AltStore](https://altstore.io) 或 Sideloadly 配合你自己的 Apple ID 安装 IPA，也可以用 TrollStore。在 SideStore 或 AltStore 里添加源 `https://github.com/0x696c757a696f/lumtub/releases/latest/download/altstore-source.json`，就能收到新版本。yt-dlp 用应用自带的 Python 在应用内运行。

**macOS**：打开 DMG，把 Lumtub 拖进“应用程序”。Lumtub 还没有经过 Apple 公证，所以第一次打开时会被 macOS 拦下。可以在终端里运行一次：

```sh
xattr -dr com.apple.quarantine /Applications/Lumtub.app
```

或者先打开一次，点“完成”，再到 **系统设置 › 隐私与安全性** 里 Lumtub 旁边点“仍要打开”。之后的更新都能正常打开。

### 只认官方渠道

Lumtub 是免费的，只从以下渠道发布：
- 本仓库的 [GitHub Releases](https://github.com/0x696c757a696f/lumtub/releases)；
- 官网 [lumtub.app](https://lumtub.app/)（下载的是同一批文件）；
- Lumtub 内置的自动更新（也从上面的 Releases 下载）；
- 上面的 SideStore/AltStore 源，以及审核通过后的 `winget install Lumtub.Lumtub`。

想确认下载的文件没被改过：把它的 SHA-256 和 [Release 页面](https://github.com/0x696c757a696f/lumtub/releases/latest)上文件旁边显示的对比。Windows 在 PowerShell 里运行 `Get-FileHash <文件>`，macOS 和 Linux 运行 `shasum -a 256 <文件>`。

可选的[学习包](#-用真实视频学外语)只通过爱发电和 Ko-fi 出售，链接只在本 README、官网和软件里。除此之外，如果有人向你收费出售 Lumtub，或者换个名字卖却不提供源代码，那就不是本项目发布的，安装包也可能被动过手脚。Lumtub 的许可证（AGPL）允许别人转发甚至出售副本，但必须把完整源代码以同样的许可证一并提供给你，并保留版权声明。收费又闭源的副本违反了许可证。遇到这种情况，请把链接[提交到 issue](https://github.com/0x696c757a696f/lumtub/issues/new)，以便发起下架。

## 数据来源

- **视频、搜索、频道、评论和直播聊天**直接来自 YouTube，通过 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 和 YouTube 自己的网页接口获取。看视频不需要 API 密钥。
- **账号功能**（点赞、评论、播放列表、订阅）用你自己的登录，通过 YouTube 的 API 或 YouTube 网站完成。
- **Piped 或 Invidious** 服务器只在需要时作为备用，可以关掉。
- **SponsorBlock、DeArrow 和 Return YouTube Dislike** 在你打开后使用它们的公开接口。
- **AI 频道名单**来自 [KillSlop](https://killslop.app) 和 [AiSList](https://github.com/Override92/AiSList)，只在打开 AI 过滤后下载。
- **翻译、语音转字幕和总结**用你自己选的服务或模型。

## 隐私：哪些留在本机，哪些会发出去

留在你电脑上的：观看记录、统计、“不感兴趣”的选择，以及推荐模型本身。推荐在本机计算。Lumtub 从不读取浏览器的 Cookie 或配置文件。可选的浏览器登录会打开一个独立的临时窗口，只保留 YouTube 的 Cookie，加密保存在你的电脑上，其余全部删除。观看记录同步到 YouTube 默认关闭，除非你自己打开。

因为功能需要而发出去的：
- **YouTube** 会收到搜索、加载和播放视频所需的请求，登录后还有你的账号操作。你的搜索词和任何搜索一样会发给 YouTube。
- **Piped 或 Invidious 服务器**只有在你选择了它，或 YouTube 拒绝后 Lumtub 改用它时，才会知道你在看哪个视频。
- **翻译、语音转字幕和 AI 总结**会把相关的文字或音频发给你设置的服务。这些都是可选的，设置之前不会启用。
- **SponsorBlock、DeArrow 和 Return YouTube Dislike** 开启后会连接它们自己的服务器，服务支持的话只发送视频 ID 的一小段哈希前缀。
- **学习包的授权服务器**只在你买了学习包后才会收到：授权码、首次使用时随机生成的设备号和系统名称（例如 Windows），大约每 30 天一次，用来统计设备数。你看了什么、查了什么词都不会发送。连不上服务器时，学习包还能照常用 14 天。
- **更新**从 GitHub 下载。

所有代码都以 AGPL 开源，这些都不需要只靠信任。

## 常见问题

**免费吗？** 免费。看视频、下载、订阅、推荐和播放器的其他功能都免费，没有广告，也不卖数据，以后也一样。唯一收费的是给学外语的人准备的可选[学习包](#-用真实视频学外语)。开发靠[赞助](#支持-lumtub)和学习包的收入。

**学习包是什么？多少钱？** 一个可选的学外语功能包：字幕里点词就查、字幕上方注音、带原声的生词本、复习和导出到 Anki。前 30 次查词所有功能全部开放；之后不买也每天能免费查 3 个词。早鸟价 ¥69，到 2027 年 1 月 3 日，之后 ¥89，在爱发电一次付款，最多 5 台设备。

**学习包能退款吗？** 这是数字商品，激活后因为改变主意不退款。如果是软件问题导致用不了、又修不好，会退款。在爱发电发私信申请即可。详情见 [lumtub.app/learn/zh](https://lumtub.app/learn/zh/)。

**YouTube 改了东西会不会用不了？** 有时会短暂失效。Lumtub 会自动更新 yt-dlp，通常几天内就会修好。

**需要 Google 账号吗？** 不需要。除了点赞、评论、同步这些账号功能，其他都能在不登录时使用。

**AI 功能免费吗？** 软件这边免费。部分可选的 AI 功能（翻译、语音转字幕、总结）使用第三方服务或你自己的 API 密钥，这些服务商可能收费。

**数据存在哪里？** Windows 在 `%LOCALAPPDATA%\Lumtub`，便携版在 `lumtub.exe` 旁边的 `userdata` 文件夹。Linux 在 `~/.local/share/lumtub`，macOS 在 `~/Library/Application Support/Lumtub`。设置、订阅和媒体库都可以导出和导入。

**为什么在旧电脑或手机上最高只有 1080p？** YouTube 在 1080p 以上只有 VP9 和 AV1 两种格式。Lumtub 每次启动都会检查设备能不能硬件解码它们；两种都不能时，自动画质会停在 1080p（H.264，所有设备都能硬件解码），并提示你一次。你仍然可以手动选 1440p 或 4K，或把播放策略改成「画质优先」，这时画面用软件解码，更耗电、更容易发热。iPhone 和 iPad 上，iOS 26.2 及以上会让 Lumtub 用芯片自带的 VP9 和 AV1 硬件解码（AV1 要 iPhone 15 Pro 及更新机型）；26.2 之前只有 TrollStore 版能向系统要 VP9 硬解。播放器的「播放信息」会显示实际用的是哪种。

**支持哪些 Linux？** glibc 2.35 或更新的发行版：Ubuntu 22.04、Debian 12、Fedora 36 及以后。不支持 Ubuntu 20.04 及更早版本，也不支持 Alpine 等 musl 系统。NixOS 上请用 `appimage-run` 启动。

**为什么 GNOME 上没有托盘图标？** GNOME 只有装了 AppIndicator 扩展才显示托盘图标。Ubuntu 已经自带；Fedora 等原版 GNOME 请安装 [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)。没有它时，关闭或最小化到托盘会改为普通的最小化。

**为什么 Linux 上会忘记登录？** Lumtub 把登录信息加密存在系统钥匙串（GNOME Keyring 或 KWallet）里。没有钥匙串的桌面，例如只装了窗口管理器的系统，需要安装并运行 `gnome-keyring` 或 `kwallet`。

**它以前叫 YTPlus 吗？** 是的，2026 年 10 月之前叫 YTPlus。更新后设置、媒体库和登录都会保留。

## 参与翻译

Lumtub 支持 82 种界面语言，全部由志愿者在 [Weblate](https://hosted.weblate.org/engage/lumtub/) 上翻译。缺你的语言，或者发现翻错了？直接去那里改，不用会编程。详见 [TRANSLATING.md](TRANSLATING.md)。

[![翻译状态](https://hosted.weblate.org/widget/lumtub/multi-auto.svg)](https://hosted.weblate.org/engage/lumtub/)

## 支持 Lumtub

<div align="center">

<a href="https://afdian.com/a/linmuqingfeng"><img src="docs/sponsor/banner-zh.svg" alt="让 Lumtub 一直免费下去。没有广告，没有追踪，没有订阅。一个人开发，完全开源。" width="100%"></a>

<a href="https://afdian.com/a/linmuqingfeng"><img src="docs/sponsor/afdian-zh.svg" alt="在爱发电上赞助" height="64"></a>
<a href="https://github.com/sponsors/0x696c757a696f"><img src="docs/sponsor/github-zh.svg" alt="在 GitHub 上赞助" height="64"></a>
<a href="https://ko-fi.com/0x696c757a696f"><img src="docs/sponsor/kofi-zh.svg" alt="在 Ko-fi 上赞助" height="64"></a>

赞助用来支付构建服务器、测试设备和开发者账号。第一个目标是付费的 Apple 开发者账号，这样侧载安装的 iOS 版能用一整年，不用每 7 天重装。<br>
赞助者提的功能建议会打上 **sponsor priority** 标签，优先处理。<br>
任何金额的一次性赞助同样欢迎。应用里的 设置 › 关于 › 支持开发 也是同一个页面。<br>
感谢[支持者](SPONSORING.md#supporters)：jay。

</div>

国内用户可以用[爱发电](https://afdian.com/a/linmuqingfeng)，支持支付宝和微信支付。爱发电**不会自动续费**：页面上写的“每月 6、15、30 或 100 元”其实是付一次、管一个月，到期就结束，不会再扣钱；也可以选“自选金额”，随便给多少都行，就是一次性打赏。名字会写进 [支持者名单](SPONSORING.md#supporters)。海外用户也可以用 [Ko-fi](https://ko-fi.com/0x696c757a696f)，PayPal 或银行卡一次性赞助，不需要 GitHub 账号。其他赞助方式（包括加密货币）见 [SPONSORING.md](SPONSORING.md)。

不方便出钱？给仓库点个 ⭐，推荐给朋友，[报告问题或提建议](https://github.com/0x696c757a696f/lumtub/issues)，[给屏蔽列表推荐频道](lists/README.md#怎么贡献)，或者[帮忙翻译 Lumtub](https://hosted.weblate.org/engage/lumtub/)，都很有帮助。

## 免责声明

Lumtub 是独立项目，与 YouTube 或 Google 无关，未获得其认可或赞助。Lumtub 不托管任何视频，它和浏览器一样，只是显示 YouTube 提供给你的内容。下载仅限在法律和 YouTube 条款允许的范围内个人使用。如果可以，请通过会员、Super Chat 或 YouTube Premium 支持你喜欢的创作者。本软件按“原样”提供，不附带任何担保，详见 [LICENSE](LICENSE)。

---

开发者说明（构建、Google OAuth 客户端、翻译）见[英文 README](README.md) 末尾的 “For developers” 部分。

## 许可与致谢

Lumtub 以 GNU Affero 通用公共许可证第 3 版或更新版本（`AGPL-3.0-or-later`）发布。修改后的 Lumtub 如果作为网络服务提供给别人使用，也必须向这些用户提供源代码。0.2.51 及更早的版本以 `GPL-3.0-or-later` 发布。

`vendor/media_kit_video/` 是修改过的 media_kit_video（见其中的 `LUMTUB.md`）。

基于 [media_kit](https://github.com/media-kit/media-kit)、[mpv](https://mpv.io)、[yt-dlp](https://github.com/yt-dlp/yt-dlp) 和 [FFmpeg](https://ffmpeg.org) 构建。AI 频道名单来自 [KillSlop](https://killslop.app)（CC BY-SA 4.0）和 [AiSList](https://github.com/Override92/AiSList)（CC BY-NC 4.0），在运行时下载，不随 Lumtub 分发。内置的 Noto Sans SC 字体采用 SIL Open Font License 1.1（`assets/fonts/OFL.txt`）；Phosphor 图标字体采用 MIT 许可证（`assets/fonts/phosphor/LICENSE`）。其他软件包和组件保留各自的许可证；再分发前请参阅 `NOTICE`。
