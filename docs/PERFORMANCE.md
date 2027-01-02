# Performance spec · 性能规范

Every change to Lumtub must keep to the rules below. A change that breaks
one needs a measured reason in its pull request (see
[Measure before and after](#measure-before-and-after-先测再改)).

Lumtub 的每一处改动都要守下面这些规则。要破例，必须在 PR 里给出实测理由（见 [先测再改](#measure-before-and-after-先测再改)）。

The rules come from the earlier performance roadmap, how comparable apps do
it (NewPipe, PipePipe, LibreTube, PiliPlus, SmartTube) and what Lumtub
already measured. Numbers in **bold** are the current limits in the code.

规则来自之前的性能路线图、同类应用（NewPipe、PipePipe、LibreTube、PiliPlus、SmartTube）的做法，以及 Lumtub 自己测过的数据。**粗体**数字是代码里现在的上限。

## 1. Work only for what is on screen 只为屏幕上的东西干活

- Lists are built lazily (slivers, builders). A page never builds every
  item it has loaded.
  列表按需构建（sliver、builder），页面不会一次构建所有已加载的条目。
- A loaded page of results is committed once, not once per item.
  一页结果加载完只提交一次，不逐条刷新。
- Panels, sheets and dialogs (comments, chat, subtitles, AI summary, cast)
  are created when opened and release their controllers, timers and
  subscriptions when closed.
  评论、聊天、字幕、AI 总结、投屏这些面板在打开时才创建，关闭时释放控制器、定时器和订阅。
- Nothing animates or polls while hidden: a closed panel, a minimised or
  tray window, a page under another. Timers stop with what they serve.
  看不见的东西不动画、不轮询：关掉的面板、最小化或在托盘里的窗口、被盖住的页面。定时器随服务对象一起停。
- Prefetch runs only for what the user is likely to open next, and never
  on battery, while a video is playing, or in Low resource mode.
  预取只针对用户很可能马上打开的内容；用电池时、正在播放时、低占用模式下都不预取。

## 2. Budgets 资源上限

| What 项目 | Limit 上限 |
| --- | --- |
| Interface translations 界面翻译 (`nsh-shell/src/app/l10n.ts`, `nsh-shell/ext/lumtub-native/src/languages.rs`) | only the language shown and the English keys stay in memory; a language is unpacked when chosen, at most **8 MiB** 只常驻当前界面语言和英语键；选中某种语言时才解包，最多 8 MiB |
| Language names 语言名称 (`crates/lumtub-subtitle/src/language_names.rs`) | CLDR tables are built in deflated (about **0.6 MiB** for all interface languages); at most **2** are opened (the language shown and English, about 50 KiB each) CLDR 表压缩内置（全部界面语言约 0.6 MiB）；最多同时展开 2 张（当前界面语言和英语，各约 50 KiB） |
| Explore search phrases 探索搜索词 (`nsh-shell/ext/lumtub-native/src/explore_words.rs`) | only **1** language is kept (about **45–80 KiB** of the file's 2.4 MiB), read on a blocking thread; a zone of the user's own asks the translator for at most **30** phrases in **1** request, waited for **8 s** 只留 1 种语言（文件 2.4 MiB 中约 45–80 KiB），在阻塞线程读取；自建分区最多 30 个词一次请求问翻译，最多等 8 秒 |
| One remote image 单张网络图片 | **4 MiB**, decoded at the size it is drawn 按显示尺寸解码 |
| Thumbnail downloads at once 同时下载的缩略图 | **6** |
| Home feed sources at once 首页推荐同时请求的来源 | **3** |
| Downloads at once 同时下载 | **2** |
| Player demuxer cache 播放器缓冲 | **60 s**; default **100 MiB** on computers, **64 MiB** on phones and small-memory devices, **32 MiB** on low-memory ones (`nsh-shell/ext/lumtub-native/src/playback.rs`; the user may set 16–1024), `cache-on-disk=no`; with the playback strategy 低资源占用优先 **30 s / 64 MiB** |
| Subtitle and danmaku text cache 字幕和弹幕的文字缓存 (`crates/lumtub-player/src/engine.rs` `text_cache_options`, NSH) | drawn text kept by libass: **32 MiB** for each subtitle and **64 MiB** for the danmaku, **16 / 32 MiB** with 低资源占用优先 or on a low-memory device, and half as much again of whole lines; the text drawn longest ago leaves first (`sub-bitmap-max-size`, `osd-bitmap-max-size`; libass alone keeps 128 + 64 MiB for each of the three). Measured with libmpv 0.41 drawing 2560x1280 in software. Two subtitles of 220 different lines each: **+102 MB** before, **+75 MB** at 32, **+64 MB** at 16, with 5.5 ms of drawing a frame in all three. 68 danmaku lines on screen for 15 s: **+52 MB** and 16.1 ms a frame before, **+40 MB** and 16.5 ms at 64, **+24 MB** and 17.2 ms at 32 libass 保留的已画文字：每条字幕 **32 MiB**，弹幕 **64 MiB**，低资源占用优先或小内存设备 **16 / 32 MiB**，另加一半的整行图像；最久以前画的先丢（libass 默认三者各 128 + 64 MiB）。用 libmpv 0.41 软件绘制 2560x1280 实测。两条字幕各 220 句不同的话：之前 **+102 MB**，32 时 **+75 MB**，16 时 **+64 MB**，每帧绘制都是 5.5 ms。屏幕上 68 条弹幕 15 秒：之前 **+52 MB**、每帧 16.1 ms，64 时 **+40 MB**、16.5 ms，32 时 **+24 MB**、17.2 ms |
| Automatic quality 自动画质 (`crates/lumtub-player/src/format_policy.rs`) | at most the tallest **16:9 picture a display shows full screen** (2560x1600 → **1440p**, 1920x1200 → 1080p, 4K → 2160p; a phone by its long side), and only as tall as hardware decoding was verified; a quality the person chose, 画质优先, and casting (投屏画质) are not capped 不超过屏幕全屏能显示的最高 16:9 画面（2560x1600 → 1440p，1920x1200 → 1080p，4K → 2160p；手机按长边），且不超过已验证的硬解高度；手动选的画质、画质优先和投屏不受限 |
| Player cache while the app is away 应用在后台时的播放缓冲 (`nsh-shell/ext/lumtub-native/src/engine_options.rs` `background`, `crates/lumtub-player/src/engine.rs`) | phones and tablets only, a TV keeps the full cache: **30 s / 24 MiB** ahead and **4 MiB** behind; the full cache returns when the app is back 只限手机和平板，电视保留完整缓冲：向后 30 秒 / 24 MiB、回看 4 MiB；回到前台恢复完整缓冲 |
| Player cache of a paused video nobody sees 看不见的窗口里暂停的视频 (`nsh-shell/ext/lumtub-native/src/parking.rs`) | computers only: after **10 minutes** paused with the window minimised, in the tray or behind the lock screen, what was read ahead is let go and **24 MiB** ahead and **4 MiB** behind are kept, read again once; the full cache returns when the window shows or the video plays; looked at by the player's event thread, no timer of its own 只限电脑：窗口最小化、在托盘或锁屏时暂停满 10 分钟，放掉已读入的缓冲，只保留向后 24 MiB、回看 4 MiB（重新读取一次）；窗口显示或继续播放时恢复完整缓冲；由播放器事件线程检查，没有单独的定时器 |
| Reading ahead in bursts 分段预读 (`crates/lumtub-player/src/engine.rs` `cache_options`) | a full player cache is topped up again once half its seconds are left, so the network rests in between. Measured with the shipped libmpv, 720p at 4 Mbit/s, 20 s of cache, seconds with traffic out of 45: **8** before, **4** after; CPU unchanged (3.5 s and 3.4 s). No gain where the size cap fills first (4K) 缓冲读满后，剩一半时间时才继续读，网络中间可以休息。用发布的 libmpv 实测（720p 4 Mbit/s、缓冲 20 秒）：45 秒里有流量的秒数从 8 降到 4，CPU 不变。大小上限先到时（4K）没有收益 |
| Hardware decoder's threads 硬解线程 (`engine_options.rs`, `hwdec_threads`) | **1** on Windows, macOS and iOS, where FFmpeg decodes one frame at a time whatever their number and each thread only holds one more picture (4 before); Vulkan, Linux and Android as libmpv has it. By calculation **about 36 MiB** less for 8-bit 4K and **71 MiB** for 10-bit, not measured 在 Windows、macOS、iOS 上用 1 个：这些平台本来就逐帧硬解，多一个线程只多占一张画面（以前 4 个）；Vulkan、Linux、安卓不变。按计算 4K 8 位省约 36 MiB，10 位约 71 MiB，未实测 |
| The computer short of memory 系统内存紧张 (`nsh-shell/ext/lumtub-native/src/memory_pressure.rs`, `parking.rs`) | Windows' low-memory notice and Linux' pressure trigger, waited for by **1** sleeping thread; the kept pictures are let go and paused players keep **24 MiB** ahead until there is enough again 等 Windows 的低内存通知或 Linux 的压力触发，一个休眠的线程；放掉保留的图片，暂停的播放器只留向后 24 MiB，直到内存够用 |
| Headphones pulled out 拔下耳机 (`nsh-shell/ext/lumtub-native/src/output_watch/`, `SoundFocus.java`, `player_ios.rs`) | computers: **1** sleeping thread per player, woken by the system's own notices; phones: the system's calls, no thread. Nothing polls 电脑上每个播放器一个休眠线程，由系统通知唤醒；手机由系统回调，没有线程。没有轮询 |
| The Right arrow held 按住右方向键 (`nsh-shell/ext/lumtub-native/src/held_key.rs`) | looked at every **10 ms** for at most **300 ms** after a press, every **30 ms** while it is held, at most **10 min**; nothing between presses 按下后每 10 毫秒看一次、最多 300 毫秒，按住时每 30 毫秒一次、最多 10 分钟；不按时什么都不做 |
| Pictures of covered pages on Android 安卓上被盖住页面的图片 (`nsh-shell/ci/nsh-android-covered-images.patch`) | let go after **3 s** under another page, loaded again when the page shows 被别的页面盖住 3 秒后放掉，页面再显示时重新加载 |
| Downloads while the app is away on Android 安卓后台下载 (`DownloadService.java`, `downloads.rs` `keep_awake`) | one foreground service with one notification, only while a download runs, told of a new whole percentage at most once a second 一个前台服务和一条通知，只在有下载时存在，整数百分比变了才更新，每秒最多一次 |
| Pending video renders per output 每个画面待渲染帧 | **1**: the newest frame wins 只画最新帧 |
| Subtitled picture-in-picture frames on iOS 画中画字幕帧 (`nsh-shell/ext/lumtub-native/src/pip_compose.rs`) | only while picture in picture is on: drawn from a pool, at most **720** lines tall 只在画中画时绘制：缓冲来自缓冲池，最高 720 行 |
| yt-dlp's answers reused yt-dlp 回答的复用 (`nsh-shell/ext/lumtub-native/src/account.rs` `recent_info`) | the download dialog and casting take the last **3** answers, **8 MiB** together, in memory only, until 5 min before their addresses expire 下载对话框和投屏复用最近 **3** 个回答，共不超过 **8 MiB**，只在内存里，地址过期前 5 分钟起不再用 |
| yt-dlp kept waiting 待命的 yt-dlp (`nsh-shell/ext/lumtub-native/src/ytdlp.rs` `standby`) | computers only, **1** process for **5 min** after a run, so the next video does not wait for it to start; none on battery or in Low resource mode 只在电脑上，跑完后留 1 个待命 5 分钟，下一个视频不用等它启动；用电池或低占用模式下不留 |
| One request to YouTube 向 YouTube 的一次请求 (`nsh-shell/ext/lumtub-native/src/youtube.rs`, `web_session.rs`) | the whole answer within **20 s**; a signed-in one within **60 s** in all, the system's prompt to open the sign-in included; then it fails and can be tried again 整个回答不超过 20 秒；登录后的请求连同系统的解锁提示共不超过 60 秒；超时算失败，可以重试 |
| Lists that failed 加载失败的列表 (`nsh-shell/ext/lumtub-native/src/network.rs`) | asked again after **5, 15, 45 and 120 s** while they are looked at, then only when pressed; not when the answer is final 看着时隔 5、15、45、120 秒重试，之后只在按下时；明确不会变的结果不重试 |
| Wander looks for more 漫游找新视频 (`crates/lumtub-discover`, `nsh-shell/ext/lumtub-native/src/wander_pages.rs`) | at most **56** searches a round, **one** at a time, **40 s** each 每轮最多 56 次搜索，一次一个，每个 40 秒 |
| Search phrases kept 保存的搜索词译文 (`nsh-shell/ext/lumtub-native/src/explore_words.rs`) | **2,000** per language on disk, asked **30** at a time, **15 s** each 每种语言最多 2000 条存盘，一次问 30 条，15 秒超时 |
| Subtitle lines translated as they play 边播边译的字幕 (`nsh-shell/ext/lumtub-native/src/translate.rs`) | gathered for **80 ms**, at most **25** lines or **1,800** characters a request; a study line not there yet is asked for at most **12** times, 5 s apart (`nsh-shell/src/features/study.ts`) 攒 80 毫秒，每次最多 25 行或 1800 字；缺的行最多再问 12 次，间隔 5 秒 |
| Whole sentences translated 整句译文 (`nsh-shell/src/features/subtitle-list.tsx`) | **500** kept 最多留 500 句 |
| Lines the player stops at 逐句暂停点 (`nsh-shell/ext/lumtub-native/src/player.rs`) | **200,000**, found by halving 最多 20 万行，二分查找 |
| Bullet chat positions 弹幕位置 (`nsh-shell/ext/lumtub-native/src/danmaku.rs`) | moved once a display frame, every second one past **120 Hz**, **16 ms** where the display does not say; the thread sleeps while bullet chat is off or the video is paused 每个显示帧移动一次，超过 120 Hz 时隔帧移动，屏幕不报告刷新率时每 16 毫秒一次；弹幕关闭或视频暂停时线程休眠 |
| Picture for the system's media controls 系统播放控件的封面 (`nsh-shell/ext/lumtub-native/src/media_art.rs`) | **1** request a video, **2 MiB**, **15 s** 每个视频 1 次请求，2 MiB，15 秒 |
| Channel names completed 补全的频道名 (`nsh-shell/ext/lumtub-native/src/video_facts.rs`) | old history rows without one: at most **50** a run 旧历史里没有频道名的，每次运行最多补 50 条 |
| Playlists of an account 账号的播放列表 (`nsh-shell/ext/lumtub-native/src/account_web.rs`) | an opened playlist **50** pages or **5,000** videos; its copy in the library **10** pages or **500** 打开的播放列表 50 页或 5000 个视频；资料库里的副本 10 页或 500 个 |
| A list's page 列表的一页 (`nsh-shell/ext/lumtub-native/src/search.rs`) | **200** rows; yt-dlp's stand-in list **60** a run, read on to **5,000**; a search page the rules hide whole is read on, **5** pages at most 200 行；yt-dlp 代读的列表一次 60 行，最多读到 5000；整页被规则隐藏的搜索结果接着读，最多 5 页 |
| Marks of Shorts Shorts 标记 (`nsh-shell/ext/lumtub-native/src/filters.rs`) | **10,000** in memory, the oldest out first 内存里 1 万个，先进先出 |
| Marks of members-only videos 会员专属标记 (`nsh-shell/ext/lumtub-native/src/account.rs`) | **500** in memory, the oldest out first 内存里 500 个，先进先出 |
| Rites told by a description 简介判断出的礼仪 (`nsh-shell/ext/lumtub-native/src/church.rs`) | **2,000** videos 2000 个视频 |
| Page pictures of the landscapes 皮肤风景画 (`nsh-shell/ext/lumtub-native/src/skin_scene*.rs`) | at most **192 KiB** of drawing each, painted once for a window's size 每张绘制指令最多 192 KiB，每个窗口尺寸只画一次 |
| Quitting 退出 (`nsh-shell/src/app/sync.ts`) | waits at most **5 s** for what is still being saved 等待保存最多 5 秒 |
| Retries after a playback failure 播放失败重试 | **3 per 2 min**, recovery counts only after decoded progress 解码前进才算恢复 |
| Decoded pictures scrolled away 滚出屏幕的已解码图片 (`nsh-shell/ext/lumtub-native/src/looks.rs` `keep_pictures`) | thumbnails and avatars, the copy for the graphics counted too: **64 MiB** on computers, **32 MiB** on phones, **24 MiB** in Low resource mode and on low-memory devices, the least recently used out first; pictures on screen always stay; all others go when the window hides on Windows 封面图和头像，显卡用的副本也算在内：电脑 64 MiB、手机 32 MiB、低占用模式和小内存设备 24 MiB，最久没用的先出；屏幕上的始终保留；Windows 上窗口隐藏时其余全部释放 |
| Skin pictures 皮肤图片 | decoded at window size; none in Low resource mode 按窗口尺寸解码；低占用模式不画 |
| Skin fills drawn 画好的皮肤表面 (`nsh-shell/src/ui/Surface.tsx`) | at most **160** fills, the least recently used out first; each ≤ **64 KiB** as text, since every box that shows one reads it again 最多 160 个，按最近使用淘汰；每个文本 ≤ 64 KiB，因为每个显示它的方框都要再读一遍 |
| Hints of controls 控件的提示气泡 (`nsh-shell/src/ui/Tip.tsx`) | made when the pointer has rested **500 ms** on the control (at once within **300 ms** of the last one) or the keyboard comes to it, not with the page; one timer, ended when the pointer leaves 指针在控件上停 500 毫秒（上一个气泡消失 300 毫秒内则立即）或键盘移到时才创建，不随页面创建；一个定时器，指针离开即结束 |
| Menus of video cards 视频卡片的菜单 (`nsh-shell/src/ui/VideoMenu.tsx`) | made as they open and gone once closed: a list has two for each card, and each cost more than the card's picture 打开时才创建，关闭后即销毁：列表里每张卡片有两个，每个都比卡片图片更费时间 |
| What is out of sight as a page opens 页面打开时看不见的部分 (`nsh-shell/src/app/first-frame.ts`) | settings rows below the window and the end of Learning are built one frame after the page 设置里窗口以下的行和学习页末尾在页面出现后的下一帧才创建 |
| Refresh rate on Android 安卓刷新率 (`FrameRate.java`) | the highest the screen has at its size while the app is looked at; the video's own rate while one is fitted; the system's choice in Low resource mode and on a TV 应用在前台时用屏幕同分辨率下的最高刷新率；匹配视频帧率时用视频的；低占用模式和电视上由系统决定 |
| AI requests at once AI 同时请求数 (`nsh-shell/ext/lumtub-native/src/speech.rs`, `summary.rs`) | recognition **2** parts 语音识别 2 段; summary **3** transcript parts 总结 3 段字幕 |
| PO tokens PO 令牌 (`nsh-shell/ext/lumtub-native/src/po_token.rs`) | made only after YouTube refused every client, **1** at a time, **3** failed tries per run; the WebView (a hidden WKWebView that loads no address on iPhone and Mac) is closed as soon as the token is minted, and the token is kept on disk for at most **6 h** 只在所有客户端都被拒后才做，同时一个，每次启动最多失败 3 次；令牌铸完立刻关 WebView，令牌在磁盘上最多留 6 小时；iPhone 和 Mac 上用不加载任何网址的隐藏 WKWebView |
| YouTube notifications 通知铃铛 (`nsh-shell/ext/lumtub-native/src/bell.rs`, `crates/lumtub-extractor/src/notifications.rs`) | the unread count every **15 min**, one at a time, only while signed in, the window shows and the sign-in is already open; failures wait twice as long each time up to **2 h** (±10 %); nothing while hidden or when the count is turned off in Settings › Account. A page keeps at most **200** notices 登录且窗口可见时每 15 分钟问一次未读数，同时一个；失败后间隔翻倍，最长 2 小时（±10%）；窗口隐藏或在设置里关掉数量时不问。每页最多 200 条 |
| Stream settings and yt-dlp checks 取流配置和 yt-dlp 检查 (`nsh-shell/ext/lumtub-native/src/published.rs`, `components.rs`) | at the start and every **12 h**, yt-dlp every **24 h**; after a video failed at most once an **hour** 启动时和每 12 小时一次，yt-dlp 每 24 小时；视频放不出来时最多每小时一次 |
| Trust policy 信任策略 (`nsh-shell/ext/lumtub-native/src/published.rs`) | once a **day**, at most **2 MiB**, **30 s** a file 每天一次，最多 2 MiB，每个文件 30 秒 |
| Emoji pictures in 弹幕 弹幕里的表情图 (`nsh-shell/ext/lumtub-native/src/danmaku_pictures.rs`) | **200** kept (least recently used out first), **6** fetched at once, one file ≤ **4 MiB** from YouTube's image hosts only, decoded to **64 × 64**; at most **24** drawn at once, one libmpv overlay each, moved with the text's frame (once a display frame, only while 弹幕 is on and shows) 最多留 200 张（最近最少用的先丢）、同时取 6 张、单个文件 ≤ 4 MiB 且只来自 YouTube 图片主机、解码为 64 × 64；同时最多画 24 张，每张一个 libmpv 叠加层，随文字帧移动（每秒约 30 次，只在弹幕开启且有显示时） |
| AirPlay speakers AirPlay 音箱 (`crates/lumtub-cast/src/airplay/audio.rs`) | one group at a time, at most **16** speakers 一次一组，最多 16 台; one decoder 一个解码线程 with **96** packets (≈0.75 s) decoded ahead and **64** waiting to be sent 预解码 96 包、待发 64 包; **8 s** of sent packets kept for pausing 保留 8 秒已发包用于暂停; per realtime speaker **512** packets (≈4 s, ≈0.75 MiB) for resends 每台实时音箱留 512 包供重传; per buffered speaker (`buffered.rs`) at most **256** packets (≈2 s, ≈0.37 MiB) waiting for its TCP connection, more and it is dropped from the group 每台缓冲音箱的 TCP 待写队列最多 256 包，超出即退出该组; one PTP master (`ptp.rs`) for all groups, two threads, Sync and Follow_Up **8** times a second and Announce once a second to each buffered speaker, at most **16** 全进程一个 PTP 主时钟、两个线程，每秒向每台缓冲音箱发 8 次 Sync/Follow_Up、1 次 Announce，最多 16 台; an answer head ≤ **16 KiB**, the stream given up after **30 s** of silence 回复头 ≤ 16 KiB，流 30 秒无数据即放弃 |
| Data pack downloads 数据包下载 (`nsh-shell/ext/lumtub-native/src/packs.rs`) | **1** at a time 同时一个; catalog reply ≤ **4 MiB**, each file exactly its listed size 目录回复 ≤ 4 MiB，每个文件必须等于清单里的大小 |
| Fonts a system lacks 系统缺少的字体 (`font_packs.rs`) | each language or script asked about **once** a run, off the UI thread, `fc-list` ends within **3 s**; at most **4** packs (≤ **12 MB** each), only when a text needs one; libass is given only those in use 每种语言或文字每次运行只问**一次**，在界面线程之外，`fc-list` **3 秒**内结束；最多 **4** 个包（每个 ≤ **12 MB**），文字用到时才下载；只把用到的字体交给 libass |
| What a phone's subtitle fonts have 手机字幕字体有哪些字 (`sub_style.rs`) | the character lists of at most **4** fonts (≤ **12 MB** each, one in memory at a time), read once off the UI thread and again when a font came; **32 KB** kept for each 至多 4 个字体的字符表，在后台线程逐个读一次，下载了新字体再读；每个留 32 KB |
| Pixel fonts 像素字体 (`font_packs.rs`, `FontPacks.for_skin`) | only for a skin with a pixel face and an interface in Chinese, Japanese or Korean; **1** pack (≤ **3 MB**), asked about **once** a run 只在用像素字体的皮肤且界面是中日韩文字时；**1** 个包（≤ **3 MB**），每次运行只问**一次** |
| Backup brought in 导入备份 (`nsh-shell/ext/lumtub-native/src/backup_zip.rs`, `crates/lumtub-settings/src/backup_merge.rs`) | file ≤ **512 MiB**, its settings document ≤ **64 MiB**; read and merged once off the UI thread, linear in the entries 文件 ≤ 512 MiB，设置文档 ≤ 64 MiB；在 UI 线程之外读取并合并一次，耗时与条目数成正比 |
| Known words and exam lists brought in 导入的已会词和考级词表 (`word_import.rs`) | file ≤ **32 MiB**, ≤ **200,000** words; Anki notes ≤ **50,000**, read **200** per request 每次读 200 条 |
| AI 讲这句 answers kept 讲解缓存 (`nsh-shell/ext/lumtub-native/src/learning_card.rs`, `crates/lumtub-subtitle/src/sentence_explanation.rs`) | **2,000** files, oldest out first; a reply read up to **64 KiB**, each part cut to a bound in the core 回复最多读 64 KiB，各部分在 core 里截断 |
| Japanese and Chinese indexes 日语和中文词典索引 (`nsh-shell/ext/lumtub-native/src/learning.rs` `read_text`) | built once for a downloaded dictionary, saved in `cache/learn-index` and from then on mapped, so the system pages in what is looked up; **1** index a language, dropped when the dictionary is updated or deleted, built again when damaged or of an older layout 每个下载的词典只建一次索引，存到 `cache/learn-index`，之后内存映射读取，系统按查词分页载入；每种语言 1 个，词典更新或删除时丢弃，损坏或旧版本时重建 |
| Review schedule written 复习进度写盘 (`learning_review.rs`) | on **1** thread of its own after a grade, changes made meanwhile together; at once for a sync, a backup and an app going out of sight 打分后在单独线程写，期间的改动合并写一次；同步、备份和应用退到后台时立即写 |
| Word sounds on disk 单词发音缓存 (`learning_voice.rs`) | at most **1,000** files and **100 MiB**, the oldest out first, none older than **30 days** after a start 最多 1000 个文件、100 MiB，最旧的先删；启动时删掉超过 30 天的 |
| Word forms looked up 词形查询缓存 (`nsh-shell/ext/lumtub-native/src/learning.rs`) | **8,192** words, emptied when the dictionaries change 词典变化时清空 |
| Titles of lists translated 列表标题翻译 (`nsh-shell/ext/lumtub-native/src/titles.rs`, `title_batches.rs`) | at most **40** titles on screen at once, up to **16** to a request, **3** requests of a page under way; a busy service pauses every title for 15 s to 5 min; the last **4,000** answers are kept in memory, the oldest out first 同时最多 40 条屏幕上的标题，每个请求最多 16 条，每页最多 3 个请求同时进行；服务繁忙时全部暂停 15 秒到 5 分钟；内存中保留最近 4,000 条译文，最旧的先移除 |
| For You's searches 为你推荐的搜索 (`nsh-shell/ext/lumtub-native/src/youtube.rs`) | the answers of the last **16** searches are kept **30 minutes** in memory, so gathering the feed again asks YouTube nothing twice 最近 16 次搜索的结果在内存中保留 30 分钟，重新汇总首页时不重复请求 |
| Saved translations 已保存的译文 (`nsh-shell/ext/lumtub-native/src/translate_store.rs`) | at most **3,000** subtitle lines and comments and **6,000** list titles, in two files, each kept a week, the least recently used out first 字幕行与评论最多 3,000 条、列表标题最多 6,000 条，分两个文件保存一周，最久未用的先移除 |
| Pictures on disk 磁盘上的图片 (NSH's image cache; `nsh-shell/ext/lumtub-native/src/local_files.rs`) | at most **256 MiB**, the least recently shown out first; one not shown for **30 days** goes at the next start; counted and emptied with the cache 最多 256 MiB，最久未显示的先移除；30 天未显示的在下次启动时删除；随缓存一起统计和清除 |
| Dictionaries 词典 (`nsh-shell/ext/lumtub-native/src/learning.rs` `read_text`, `crates/lumtub-learning/src/lexicon.rs`) | Japanese and Chinese are read through a saved index (below), the first time subtitles in the language show; the others are SQLite files looked up on disk 日语和中文词典在第一次出现该语言字幕时通过保存的索引读取（见下）；其他语言是 SQLite 文件，在磁盘上查 |
| Search suggestions 搜索建议 (`nsh-shell/ext/lumtub-native/src/suggest.rs`) | **200** answers kept (least recently asked out first), each for **10 min**; one request on the way at a time, waited for **4 s**, and a newer request ends the older one (nothing waits for a text typed over); after a 429 nothing is asked for **60 s** 最多留 200 条（最近最少用的先丢），每条 10 分钟；同一时刻只有一个请求在途，最多等 4 秒，新请求会终止较旧的（被后续输入覆盖的文本不再等待）；收到 429 后 60 秒内不再请求 |
| Translation services at rest 翻译服务的休息 (`nsh-shell/ext/lumtub-native/src/translate.rs`) | a service that says there were too many requests is left alone for **5 s**, then **15**, **45** and **120 s** while it goes on refusing; the next one in the chain translates meanwhile, and the log says it once per rest 服务说请求太多后，先歇 5 秒，仍被拒绝就歇 15、45、120 秒，其间由下一个服务翻译，每次休息只记一行日志 |
| Explore's language check 探索页的语言检查 (`nsh-shell/ext/lumtub-native/src/learning_level_language.rs`, `explore_listening.rs`, `crates/lumtub-discover/src/list_lookups.rs`) | only with a language picked: one `/player` request for each listed video not asked before, **8** at once (**4** on phones), started **15 ms** apart, with a pause of **6 s** after each **50** and at most **800** an hour, a video that answer does not tell by captions or audio also asked as the TV app and the website (after **20** that told nothing, one video in 20); level videos ask those apps too for subtitles the first does not give, within the same limits, none while a video starts or for **3 s** after; **20 000** answers kept on disk, **5000** more for the run; a load stops after **240** videos with none kept, or **60** nearly all in another language; the NSH version shows the videos kept in rounds of up to **20**, **500 ms** after the first is found, for at most **15 s** a round (**40 s** with none found), keeps at most **4** lists being checked and asks nothing more for a list that was left; a video only its text tells is held back for a surer one, **12** at most and **2 s** at longest; a field mask asks YouTube for the needed parts of an answer alone; linear in the videos listed; a refused video is asked about once; after **5** refused in a row, or half of 20 answers without the video, nothing is asked for **10 min** and the listings decide 只在选了语言时：列表里每个没问过的视频一个 `/player` 请求，同时 8 个（手机 4 个），相隔 15 毫秒，每 50 个停 6 秒，每小时最多 800 个，视频启动时和之后 3 秒内不问；第一个回答看不出字幕或声音语言时再按电视端和网页端各问一次（连续 20 个无果后只每 20 个问一次）；按水平找视频时，第一个回答拿不到字幕也会问这两端，受同样限制；磁盘留 20 000 条答案，本次运行另留 5000 条；查了 240 个一个没留、或 60 个几乎都是别的语言就停；NSH 版边查边显示，每轮最多 20 个，找到第一个后 500 毫秒就显示，一轮最多 15 秒（一个都没找到时 40 秒），最多留 4 个没查完的列表，离开的列表不再问；只靠文字判断的视频先等更可靠的，最多压 12 个、最久 2 秒；请求带字段掩码，YouTube 只回所需部分；耗时与视频数成正比；被拒绝的视频不再问；连续 5 个被拒，或 20 个答案里一半没有视频信息，则 10 分钟内不再问，改按列表标题判断 |
| YouTube visitor page 访客页面 (`nsh-shell/ext/lumtub-native/src/visitor.rs`) | one request at a time, waited for **15 s**, the visitor kept **30 min**, after a failure not asked again for **5 min** 同时只有一个请求，最多等 15 秒，访客信息保留 30 分钟，失败后 5 分钟内不再请求 |
| Video facts 卡片补全的视频信息 (`crates/lumtub-discover/src/facts_book.rs`, `nsh-shell/ext/lumtub-native/src/video_facts.rs`) | asked only for cards on screen whose listing left out the length, views or day, each video once a session; **2** lookups at once, **40** waiting (the longest waiting dropped), **5000** answers kept (the oldest out first), written **2 s** after the first new one; views are asked again after **2 days**, a missing length after **20 min**; once YouTube wants sign-in, `/player` is left alone for **30 min** 只为屏幕上缺时长、播放量或日期的卡片查询，每个视频每次启动一次；同时 2 个，最多排队 40 个（等得最久的先丢），最多留 5000 条（最旧的先丢），首个新结果 2 秒后写盘；播放量 2 天后重查，缺时长 20 分钟后重查；YouTube 要求登录后 30 分钟内不再问 `/player` |
| Opening a video or live stream 打开视频或直播 (`nsh-shell/ext/lumtub-native/src/youtube.rs`, `crates/lumtub-extractor/src/live_start.rs`) | one `/player` request, asked again once as a new visitor; for a live stream its playlist too (**4 s**, at most **512 KiB** and **2,000** lines), for one that just ended **2** `HEAD` requests side by side (**4 s**); only then yt-dlp. Streams YouTube would cut short leave starts to yt-dlp for **1 min**. After a refusal Piped and Invidious get **12 s**, and finding no server of theirs stands for **10 min**. The video before stops when the answer takes longer than **0.3 s** 一次 `/player` 请求，可换访客再问一次；直播再读一次播放列表（4 秒、512 KiB、2000 行以内），刚结束的直播并行发 2 个 `HEAD` 请求（4 秒）；都不行才用 yt-dlp。流会被截断时 1 分钟内改用 yt-dlp。被拒后 Piped 和 Invidious 最多等 12 秒，找不到可用服务器的结果保留 10 分钟。超过 0.3 秒没有答案就停掉上一个视频 |
| Videos asked for ahead 提前准备的视频 (`crates/lumtub-extractor/src/ahead.rs`, `nsh-shell/ext/lumtub-native/src/ahead.rs`) | when a pointer rests **0.7 s** on a card and nothing plays: what opening it asks YouTube (the row above), never yt-dlp; **1** at a time and only the last one asked for waits; **4** answers kept, **30 min** each, used once; a failure is not asked again for **30 s**; none on battery, on a metered network, in Low resource mode, for a downloaded video, or for **10 min** after YouTube refused this network 指针在卡片上停 0.7 秒且没有视频在播时，只做打开时向 YouTube 发的请求（见上一行），不启动 yt-dlp；同时 1 个，只有最后要的那个排队；最多留 4 个结果，各 30 分钟，用一次就丢；失败后 30 秒内不重试；用电池、按流量计费、低占用模式、已下载的视频，以及 YouTube 拒绝后 10 分钟内都不做 |
| Subscriptions feed 订阅动态 (`nsh-shell/src/app/feed.ts`, `crates/lumtub-discover/src/live_looks.rs`) | **8** channel feeds read at once, where they fail the pages of up to **12** channels, **2** at once; the newest **1500** videos shown, the first **60** kept on disk for the next launch; after a read, up to **120** videos of the last two days are asked whether they are live, **6** at once and **12** to an update; up to **60** channels without a picture asked for it, **3** at once, each once a session; none in Low resource mode or while `/player` is left alone 同时读 8 个频道，读不到时改读最多 12 个频道的页面、同时 2 个；最多显示最新 1500 个视频，前 60 个存盘供下次启动先显示；读完后最多查询两天内的 120 个视频是否在直播，同时 6 个、每 12 个更新一次；没有头像的频道最多查 60 个、同时 3 个，每次启动只查一次；低占用模式或 `/player` 休息期间不查 |
| Streams in the watch history 历史里的直播 (`nsh-shell/src/app/history.ts`) | up to **20** videos kept as live or upcoming are asked whether they still are, **6** at once, when Home or History opens and at most every **10 min**; none while `/player` is left alone 打开首页或历史时，最多查询 20 个标为直播或预告的视频是否仍在直播，同时 6 个，至少间隔 10 分钟；`/player` 休息期间不查 |
| Card preview 卡片悬停预览 (`nsh-shell/src/ui/VideoCard.tsx`) | only the card the pointer rests on, after **700 ms**: YouTube's **3** frames of the video (320 wide), one each **1 s**; one timer, ended when the pointer leaves, the card goes or the window hides; none on touch screens, in Low resource mode, for a live or a playlist; with reduced motion one frame, no timer 只有指针停留的那张卡片，停 700 毫秒后才开始：YouTube 的 3 张视频帧（宽 320），每秒换一张；只有一个定时器，指针离开、卡片消失或窗口隐藏即停；触屏、低资源模式、直播和播放列表不预览；减少动画时只显示一帧，不用定时器 |
| Sections at rest 留在后台的栏目页 (`nsh-shell/src/shell/PageStack.tsx`) | a section left for another (Home, Explore, Subscriptions, History, Playlists, Downloads, Learning) stays built but is neither drawn nor read out, so coming back builds nothing and keeps its place: at most **2** besides the page shown and the one under it, the longest unseen out first; one at rest for **10 min** is built again; **none** in the background or in Low resource mode. Its timers stop while it rests 最多留 2 个，最久没看的先走；留满 10 分钟重建；进后台或低资源模式一个不留 |
| Explore load 探索加载 (`explore.rs`) | a load reads at most **25** result pages (**8** for upcoming streams and replays) and stops once it has **8** videos to show (**4** upcoming, **1** with no filter); For you learns from the last **600** history entries 一次加载最多读 25 页结果（直播预告和回放 8 页），凑够 8 个视频（预告 4 个，无筛选 1 个）就停；为你推荐只读最近 600 条历史 |
| Explore lists shown lately 刚看过的探索列表 (`explore_kept.rs`) | **48** pages in memory, about four lists, the oldest out first; shown again for **15 min**, streams **2 min**, unless asked for by hand 内存里最多 48 页，约四个列表，最旧的先删；15 分钟内（直播 2 分钟）再打开直接显示，手动刷新除外 |
| yt-dlp runs 运行 yt-dlp (`ytdlp.rs`) | one process tree each, stopped after **45 s**; what it prints ≤ **32 MiB**, a list of fragments cut off after **101** as it comes (`yt_answer.rs`, O(n); a live that just ended lists every fragment in every format, 74 MiB for two hours), and the rest read and dropped; its error output: the first **64 KiB** kept, the rest read and dropped so the pipe never fills; the log shows its last **8** lines, without addresses, paths or proxies 每次一个进程树，45 秒后结束；标准输出 ≤ 32 MiB，碎片清单边读边截，只留前 101 段，超出的读出后丢弃；错误输出只留前 64 KiB，其余读出后丢弃，管道不会写满；日志只显示最后 8 行，且不含地址、路径和代理 |
| Download toast 下载提示 (`src/app/download-toast.ts`) | one poll every **2.5 s**, only while a download runs 每 2.5 秒查一次，只在有下载运行时 |
| Upcoming stream wait 直播预告等待 (`src/features/upcoming-card.tsx`) | one **1 s** tick per card showing the countdown 每张卡片一个每秒一次的倒计时 |
| Explore's count over a list 探索列表的计数 (`explore_listening.rs`, `filters.rs`) | a list with a few videos of each channel is kept with the lists being checked (**4**); it remembers **20,000** videos and counts **10,000** channels 限制每个频道条数的列表和正在检查的列表一起保留（4 个）；最多记 20 000 个视频、10 000 个频道 |
| A channel's picture looked up 单独查的频道头像 (`nsh-shell/ext/lumtub-native/src/youtube.rs`) | once a channel a run, **2** at once, **2,000** kept in memory 每个频道每次运行查一次，同时 2 个，内存里留 2000 个 |
| Verdicts and labels saved 竖屏判断和 AI 标签的保存 (`portrait.rs`, `ai_filter.rs`) | **20,000** thumbnail verdicts, written off the async threads at most once every **5 s**; AI labels at most once every **10 s** 竖屏判断最多 20 000 条，最多每 5 秒写一次，不占异步线程；AI 标签最多每 10 秒写一次 |
| Comments "Load all" 加载全部评论 (`src/features/comments.tsx`) | at most **3,000** comments, **100** a request, until stopped 最多 3000 条，每次请求 100 条，可随时停止 |
| Skin import 导入皮肤 (`skins.rs`, `zip.rs`) | file ≤ **32 MiB**; a zip unpacks to ≤ **500** files, one file ≤ **16 MiB**, all ≤ **64 MiB**, then `skin.jsonc` ≤ **1 MiB**; done off the UI thread 文件 ≤ 32 MiB；zip 解压最多 500 个文件、单个 ≤ 16 MiB、总共 ≤ 64 MiB，`skin.jsonc` ≤ 1 MiB；在 UI 线程之外进行 |
| The Flutter app's data brought over 带过来的 Flutter 版数据 (NSH; `flutter_library.rs`, `flutter_settings.rs`) | once, at the first start, off the UI thread; files only read. Library: history ≤ **5000**, positions ≤ **500**, channels ≤ **5000**, groups ≤ **200**, playlists ≤ **200** with ≤ **5000** videos each list, searches ≤ **50**; a JSON file ≤ **64 MiB**, a row ≤ **64 KiB**; **1 MiB** of storage left free. Settings: three files ≤ **4 MiB** each, channel orders ≤ **500**; only entries the app does not hold are written 只在首次启动时做一次，在 UI 线程之外，只读文件。资料库：历史 ≤ 5000、进度 ≤ 500、频道 ≤ 500、分组 ≤ 200、播放列表 ≤ 200（每个 ≤ 5000 个视频）、搜索 ≤ 50；JSON 文件 ≤ 64 MiB，单行 ≤ 64 KiB；存储留出 1 MiB。设置：三个文件各 ≤ 4 MiB，频道排序 ≤ 500；只写入本版还没有的条目 |
| System fonts 系统字体 (`system_fonts.rs`) | read once on another thread (calls made meanwhile wait for it), at most **4,000** families, a name ≤ **64** characters 在另一线程读一次（期间的调用都等它），最多 4000 个字体族，名称 ≤ 64 个字符 |
| Pauses after YouTube refusals 被 YouTube 拒绝后的暂停 (`cooldowns.rs`) | a file ≤ **64 KiB** with at most **32** names, each pause ≤ **1 h** and held on the monotonic clock; written whole and atomically, at most once a **minute** per pause 文件 ≤ 64 KiB、最多 32 个名称，每个暂停 ≤ 1 小时，按单调时钟计时；整份原子写入，同一暂停每分钟最多写一次 |
| Updates 更新 (`updater.rs`) | a release page or feed read ≤ **32 MiB** within **15 s**, a signature within **30 s**; the package copy is synced to disk before it replaces the AppImage; the relaunch script waits **60 s** at most for Lumtub to end; Android gives up an earlier install session before it opens another 发布页或订阅源读取 ≤ 32 MiB、15 秒内，签名 30 秒内；AppImage 的副本先同步到磁盘再替换；重启脚本最多等 Lumtub 退出 60 秒；Android 开新安装会话前放弃之前的 |
| Storyboard sheets 缩略图精灵图 (`crates/lumtub-player/src/resolved.rs`) | at most **100** sheets of at most **100** frames, https on YouTube's image hosts only 最多 100 张精灵图、每张最多 100 帧，只收 YouTube 图片主机的 https 地址 |
| Cloud voices 云端语音 (`learning_card.rs`) | one sound file per voice, language and text in `cache/word-sounds`, written atomically; at most **1000** files and **100 MiB** together, the oldest deleted first; a voice's reply ≤ **4 MiB** 每个声音、语言和文本一个声音文件，存于 `cache/word-sounds`，原子写入；合计最多 1000 个文件和 100 MiB，先删最旧的；语音服务的回复 ≤ 4 MiB |
| Account playlists 账号播放列表 (`account_web.rs`, `google_api.rs`) | the list of playlists over at most **20** pages (web) or **100** pages of 50 (Google API); one playlist's videos ≤ **500** 播放列表清单最多读 20 页（网页）或 100 页、每页 50 个（Google API）；单个播放列表的视频 ≤ 500 个 |
| Moving a folder 移动文件夹 (`components.rs`, `move_folder`) | a denied rename is tried **7** more times at **0.2, 0.5, 1, 2, 4, 8 and 15 s** (about **30 s** in all), then fails 重命名被拒时再试 7 次，间隔 0.2、0.5、1、2、4、8、15 秒（共约 30 秒），然后报错 |
| Newer libmpv on Windows 新版 libmpv（Windows） (`libmpv_copies.rs`) | asked with the daily component check: **1** list of releases (at most **8 MiB**), the archive only when it is newer; the running copy and the next one stay on disk, older ones go; one timer, **60 s** after libmpv loads, runs once 随每日组件检查请求 1 次发布列表（最多 8 MiB），有新版才下载；磁盘上只留正在用的和下次用的；libmpv 载入 60 秒后只触发一次的计时 |
| Play queue 播放队列 (`queue.rs`) | at most **500** videos; adding another is refused with a message 最多 500 个视频，再添加会被拒绝并提示 |
| Sync across devices 多设备同步 (`learning_sync.rs`, `crates/lumtub-settings/src/synced_storage.rs`) | first **15 s** after start, then **30 s** after a change and every **10 min**, **2 min** after the service was busy, **20 s** while more recordings and pictures wait; one run at a time off the UI thread, no timer while sync is off 启动 15 秒后第一次，改动 30 秒后和每 10 分钟一次，服务忙时 2 分钟后，还有录音和图片时 20 秒后；同时只跑一次，不在 UI 线程上；没开同步时没有定时器 |
| Signing in to a service 登录服务 (`crates/lumtub-net/src/oauth.rs`) | one at a time, the browser waited for **5 min**; a request to the loopback page ≤ **8 KiB**, a token answer ≤ **1 MiB** 同时一个，最多等浏览器 5 分钟；回环页面的请求最多 8 KiB，令牌回复最多 1 MiB |
| Likes and votes pressed 点过的赞和投票 (`nsh-shell/src/app/ratings.ts`) | **500** comments and posts, **500** polls, oldest out first, for the run; one request a press 本次运行里评论和帖子、投票各留 500 个，最旧的先丢；每按一次发一个请求 |
| Android's picture without a GPU pass 安卓不经 GPU 的画面 (`nsh-shell/ext/lumtub-native/src/android_output.rs`) | MediaCodec decodes into the screen's surface unless mpv has to draw the picture; its decoder is looked for every **1.5 s** while playing, up to **3** times without one before mpv draws again 除非要由 mpv 画，MediaCodec 直接解码到屏幕的表面；播放时每 1.5 秒看一次解码器，连续 3 次没有就回到 mpv |
| HDR on Wayland Wayland 上的 HDR (`nsh-shell/ext/lumtub-native/src/linux_hdr.rs`) | up to **4** 10-bit textures of the picture's size, made only while an HDR video shows on an HDR screen and freed **1 s** after; one frame waits for GTK's next at most, none while hidden; the compositor is asked about the screen when such a video starts, the window changes screens or the statistics show 最多 4 张画面大小的 10 位纹理，只在 HDR 视频显示在 HDR 屏幕上时才有，结束 1 秒后释放；最多只有一帧在等，隐藏时不画；只在这类视频开始、窗口换屏幕或统计显示时询问合成器 |
| Log lines written 日志写盘 (`app_log.rs`) | **1** writer thread; at most **1,024** lines wait, more are dropped and counted in the log; waited for at most **2 s** before the app quits 一个写日志线程；最多排队 1024 行，超出的丢弃并在日志里记数；退出前最多等 2 秒 |
| Live chat kept 直播聊天的保留 (`nsh-shell/ext/lumtub-native/src/chat.rs`) | **2,000** rows of a live; the ids of the last **4,000** messages of a live and **20,000** of a replay are remembered so that none comes twice 直播保留 2000 行；记住直播最近 4000 条、回放最近 20 000 条消息的编号，避免重复 |
| Skippable parts asked for 可跳过片段的查询 (`extras.rs`) | the answers of the last **200** videos are kept in memory, so opening one again asks nothing 内存里保留最近 200 个视频的回答，再次打开时不重复请求 |
| Channel feeds that are gone 已不存在的频道订阅源 (`youtube.rs`) | one that answers 404 is not asked again for **1 day** 返回 404 的一天内不再请求 |
| Listens not sent yet 未发出的收听记录 (`scrobble.rs`) | a save that fails is tried **4** more times, **50 ms** to **1 s** apart 保存失败时再试 4 次，间隔 50 毫秒到 1 秒 |
| Subtitles served to a television 投屏字幕的本地服务 (`cast_subtitles.rs`) | **8** requests at once, each **2 s** to ask and **8 KiB** long at most; more are refused 同时最多 8 个请求，每个最多 2 秒、8 KiB，超出的拒绝 |
| Log export 导出日志 (`app_log.rs`) | each log ≤ **1 MiB** (the previous and this one), an export keeps the newest **4 MiB**, never replaces a file, runs off the UI thread 每份日志 ≤ 1 MiB（上一份和当前一份），导出最多保留最新 4 MiB，不覆盖已有文件，在 UI 线程之外进行 |

A new feature that makes requests or starts processes joins an existing
limit or adds its own, written here. Nothing starts an unbounded number
of requests, processes or timers.

新功能发请求或起进程时，要么用现有上限，要么新增一个并写进这张表。任何东西都不能无上限地发请求、起进程或开定时器。

## 3. Keep the UI thread free 别占 UI 线程

- A frame has 16 ms at 60 Hz. Work that can take more than a few
  milliseconds (parsing large JSON, ranking a long list, reading a folder)
  runs in the Rust core or off the UI thread. Prefer Rust.
  60 Hz 下一帧只有 16 毫秒。可能超过几毫秒的活（解析大 JSON、给长列表排序、读文件夹）放到 Rust 核心或 UI 线程之外，优先放 Rust。
- No synchronous file system calls on the UI thread outside startup.
  除了启动阶段，UI 线程上不做同步文件操作。
- Update the smallest part that changed: read the specific signal where it
  is shown, not high up in the page.
  只更新变化的最小部分：在显示处读取具体的 signal，不要在页面高层读。
- No blur or opacity layer over large areas. Use a translucent colour.
  The system's glass is for menus and a phone's bottom bar only, and is left
  out in Low resource mode.
  大面积不用模糊层和透明度图层，改用半透明颜色。系统玻璃只用在菜单和手机底部栏，低占用模式下不用。
- Never await player calls inside an mpv property callback.
  不在 mpv 属性回调里 await 播放器调用。
- Whatever stays still over a large area (a skin's background) is drawn
  once and kept, and nothing under or beside the video is updated per frame
  or per subtitle line beyond what changed.
  大面积不动的东西（皮肤背景）画一次后保留；视频周围的东西不随每帧或每句字幕更新，只改变化的部分。

## 4. Processes, files and network 进程、文件和网络

- Every yt-dlp, ffmpeg or helper process belongs to the process tree in the
  Rust core, so closing Lumtub ends it. Its output is read with a size cap.
  每个 yt-dlp、ffmpeg 或辅助进程都挂在 Rust 核心的进程树下，Lumtub 关闭时一起结束；读取它的输出要有大小上限。
- Settings and state files are written atomically (temporary file, then
  rename).
  设置和状态文件原子写入（先写临时文件再改名）。
- Responses are read with a size cap. Redirects follow the same host rules
  as the first request.
  读取网络响应要有大小上限；跳转要遵守和第一次请求相同的主机规则。
- Retries are bounded and back off. A permanent failure shows a retry
  button; it doesn't loop in the background.
  重试有次数上限并逐步拉长间隔。永久性失败显示重试按钮，不在后台反复重试。
- Stream addresses expire, so they are never stored on disk.
  视频流地址会过期，不写入磁盘。

## 5. Every device 各设备

- Phones, tablets and TVs follow the same budgets. Low resource mode is
  the lever for weak devices and must stay correct: same features, no
  pictures or decorations, smaller caches.
  手机、平板、电视用同一套上限。低占用模式是弱设备的开关，必须一直可用：功能不少，只是不画图片和装饰、缓存更小。
- Touch targets are at least 44 dp on touch screens; a TV shows focus on
  every control a remote can reach.
  触屏上的点按区域至少 44 dp；电视上遥控器能到的每个控件都要显示焦点。
- Honour the system's reduce-motion setting (`motionReduced`).
  遵守系统的“减少动态效果”设置（`motionReduced`）。

## Measure before and after 先测再改

A change made for speed or memory compares a baseline and the change on
the same video, network, display mode and quality, and puts the numbers in
the pull request:

为速度或内存做的改动，要在同一视频、同一网络、同一显示模式和画质下对比改前改后，并把数字写进 PR：

| Scenario 场景 | Measure 测量 |
| --- | --- |
| 1080p H.264, hardware decode 硬解 | first frame, dropped frames, CPU, memory (private, working set, GPU) 首帧、丢帧、CPU、内存 |
| 1440p VP9, hardware and software decode 硬解和软解 | the same, plus GPU 3D, video decode, the picked height and codec 另加 GPU、解码占用、实际分辨率和编码 |
| Resize, full screen, mini player, loop 反复切换窗口大小、全屏、小窗 | memory trend, black frames, render queue 内存趋势、黑帧、渲染队列 |
| Long scroll of home and search 首页和搜索长列表滚动 | frame build and raster time, items loaded, image cache size, requests in flight 帧构建和光栅时间、已加载条目、图片缓存、在途请求 |

Lumtub logs most of these already (Settings › About › Error log, the
player's statistics overlay). CI cannot measure GPU playback; those numbers
come from a real machine and are reported as such.

这些数据 Lumtub 大多已经记在日志里（设置 › 关于 › 错误日志、播放器的统计信息浮层）。CI 测不了 GPU 播放，这部分数字要在真机上测，并注明是真机数据。

## Pull request checklist 提交前自查

- [ ] Lists stay lazy; results commit once per page. 列表仍是按需构建，每页只提交一次。
- [ ] New requests, processes and timers have a limit, and stop when their screen goes. 新的请求、进程、定时器都有上限，页面离开就停。
- [ ] No slow work or synchronous file access on the UI thread. UI 线程上没有慢操作或同步文件读写。
- [ ] Panels release what they hold when closed. 面板关闭时释放占用的资源。
- [ ] Low resource mode and reduce-motion still work. 低占用模式和减少动态效果仍然有效。
- [ ] For a speed or memory change: before and after numbers. 速度或内存相关改动附上前后数据。

## Known gaps 已知差距

Places where the code does not yet meet this spec, most important first.
Each is fixed in its own change; remove the line when it is.

代码里还没达到本规范的地方，按重要程度排列。逐条单独修，修完就删掉对应行。

1. The player cache defaults (60 s / 100 MiB, 64 MiB on Android) and `demuxer-hysteresis` are untested against a 96 MiB budget. They need measurements first.
   播放器缓冲默认值（60 秒 / 100 MiB，Android 64 MiB）和 `demuxer-hysteresis` 还没按 96 MiB 的目标测过。要先实测。
