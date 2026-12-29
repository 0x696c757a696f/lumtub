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
| Flutter image cache 图片缓存 | **300 images / 48 MiB**; phones **200 / 32 MiB**; Low resource and low-memory devices **120 / 24 MiB**; cleared when the window hides, except the pictures on the page, so coming back does not load them again 窗口隐藏时清空，页面上正显示的除外，回到前台不用重新加载 |
| Interface translations 界面翻译 (`lib/l10n/l10n.dart`) | only simplified Chinese and the language shown stay in memory (all 82 held about **120 MiB** of Dart heap); the others are read once on another isolate to know which are complete 只常驻简体中文和当前界面语言（82 种全留约占 120 MiB Dart 堆），其余只在后台 isolate 读一次判断是否完整 |
| Bundled assets read as text 按文本读取的内置资源 | read with `loadString(…, cache: false)` unless small and needed again: the root bundle otherwise keeps every string for good 除非又小又要反复用，否则用 `cache: false` 读，不然 rootBundle 会永久留着整段文本 |
| Language names 语言名称 (`crates/lumtub-subtitle/src/language_names.rs`) | CLDR tables are built in deflated (about **0.6 MiB** for all interface languages); at most **2** are opened (the language shown and English, about 50 KiB each); Dart keeps the names asked for, cleared when the interface language changes CLDR 表压缩内置（全部界面语言约 0.6 MiB）；最多同时展开 2 张（当前界面语言和英语，各约 50 KiB）；Dart 只缓存问过的名字，换界面语言时清空 |
| Explore search phrases 探索搜索词 (`lib/search_phrases.dart`, `nsh-shell/ext/lumtub-native/src/explore_words.rs`) | only the languages asked for are kept, read on another isolate; the NSH version keeps **1** language (about **45–80 KiB** of the file's 2.4 MiB), read on a blocking thread; a zone of the user's own asks the translator for at most **30** phrases in **1** request, waited for **8 s** 只留用到的语言，在后台 isolate 解析；NSH 版只留 1 种语言（文件 2.4 MiB 中约 45–80 KiB），在阻塞线程读取；自建分区最多 30 个词一次请求问翻译，最多等 8 秒 |
| One remote image 单张网络图片 | **4 MiB**, decoded at the size it is drawn 按显示尺寸解码 |
| Thumbnail downloads at once 同时下载的缩略图 | **6** |
| Home feed sources at once 首页推荐同时请求的来源 | **3** |
| Downloads at once 同时下载 | **2** |
| Player demuxer cache 播放器缓冲 | **60 s**; default **100 MiB** on computers, **64 MiB** on phones and small-memory devices, **32 MiB** on low-memory ones (`PlayerSettings.defaultBufferMb`; the user may set 16–1024), `cache-on-disk=no`; with the playback strategy 低资源占用优先 **30 s / 64 MiB** |
| Subtitle and danmaku text cache 字幕和弹幕的文字缓存 (`crates/lumtub-player/src/engine.rs` `text_cache_options`, NSH) | drawn text kept by libass: **32 MiB** for each subtitle and **64 MiB** for the danmaku, **16 / 32 MiB** with 低资源占用优先 or on a low-memory device, and half as much again of whole lines; the text drawn longest ago leaves first (`sub-bitmap-max-size`, `osd-bitmap-max-size`; libass alone keeps 128 + 64 MiB for each of the three). Measured with libmpv 0.41 drawing 2560x1280 in software. Two subtitles of 220 different lines each: **+102 MB** before, **+75 MB** at 32, **+64 MB** at 16, with 5.5 ms of drawing a frame in all three. 68 danmaku lines on screen for 15 s: **+52 MB** and 16.1 ms a frame before, **+40 MB** and 16.5 ms at 64, **+24 MB** and 17.2 ms at 32 libass 保留的已画文字：每条字幕 **32 MiB**，弹幕 **64 MiB**，低资源占用优先或小内存设备 **16 / 32 MiB**，另加一半的整行图像；最久以前画的先丢（libass 默认三者各 128 + 64 MiB）。用 libmpv 0.41 软件绘制 2560x1280 实测。两条字幕各 220 句不同的话：之前 **+102 MB**，32 时 **+75 MB**，16 时 **+64 MB**，每帧绘制都是 5.5 ms。屏幕上 68 条弹幕 15 秒：之前 **+52 MB**、每帧 16.1 ms，64 时 **+40 MB**、16.5 ms，32 时 **+24 MB**、17.2 ms |
| Automatic quality 自动画质 (`crates/lumtub-player/src/format_policy.rs`) | at most the tallest **16:9 picture a display shows full screen** (2560x1600 → **1440p**, 1920x1200 → 1080p, 4K → 2160p; a phone by its long side), and only as tall as hardware decoding was verified; a quality the person chose, 画质优先, and casting (投屏画质) are not capped 不超过屏幕全屏能显示的最高 16:9 画面（2560x1600 → 1440p，1920x1200 → 1080p，4K → 2160p；手机按长边），且不超过已验证的硬解高度；手动选的画质、画质优先和投屏不受限 |
| Player parked 播放器停放 (`lib/app/playback_events.dart`) | paused **10 min** with the window hidden: the file is opened again at the same spot with the background cache (**30 s / 24 MiB**) and freed memory goes back to the system; the full cache returns when the window shows 窗口隐藏且暂停 10 分钟后，用后台缓冲在原位置重新打开并把空出的内存还给系统；窗口出现时恢复完整缓冲 |
| Pending video renders per output 每个画面待渲染帧 | **1**: the newest frame wins 只画最新帧 |
| Subtitled picture-in-picture frames on iOS 画中画字幕帧 (`nsh-shell/ext/lumtub-native/src/pip_compose.rs`) | only while picture in picture is on: drawn from a pool, at most **720** lines tall 只在画中画时绘制：缓冲来自缓冲池，最高 720 行 |
| Retries after a playback failure 播放失败重试 | **3 per 2 min**, recovery counts only after decoded progress 解码前进才算恢复 |
| Skin pictures 皮肤图片 | decoded at window size; none in Low resource mode 按窗口尺寸解码；低占用模式不画 |
| Skin pattern and grain tiles, recorded surfaces 皮肤图案和颗粒贴图、录好的皮肤表面 (`lib/ui/skin_paint.dart`) | patterns **32 MiB**, grain **96** tiles (256 KiB each), surfaces **16 MiB**; least recently used out first. Room for every skin on the Skins page, so a repaint never draws them again; a box whose size animates must not hold a skin surface or pattern (each size is drawn anew) 按最近使用淘汰；皮肤页所有皮肤都放得下，重绘不再重画；尺寸在动画的盒子里不要放皮肤表面或图案（每个尺寸都要重画） |
| Skin caches after the Skins page 离开皮肤页后的皮肤缓存 | emptied **2 s** after the page closes; the skin in use draws its own again 关闭皮肤页 2 秒后清空，正在用的皮肤自己再画 |
| AI jobs on this device AI 端侧任务 (`lib/jobs.dart`) | **1** heavy (recognition, generation 识别、生成) + **1** light (embeddings 嵌入); services 云端服务 **2**. Background jobs wait on battery, power saving and Low resource 后台任务在用电池、省电、低占用时暂停 |
| PO tokens PO 令牌 (`lib/po_token.dart`, `nsh-shell/ext/lumtub-native/src/po_token.rs`) | made only after YouTube refused every client, **1** at a time, **3** failed tries per run; the WebView (a hidden WKWebView that loads no address on iPhone and Mac) is closed as soon as the token is minted, and the token is kept on disk for at most **6 h** 只在所有客户端都被拒后才做，同时一个，每次启动最多失败 3 次；令牌铸完立刻关 WebView，令牌在磁盘上最多留 6 小时；iPhone 和 Mac 上用不加载任何网址的隐藏 WKWebView |
| YouTube notifications 通知铃铛 (`lib/youtube_notifications.dart`, `crates/lumtub-extractor/src/notifications.rs`) | the unread count every **15 min**, one at a time, only while signed in, the window shows and the sign-in is already open; failures wait twice as long each time up to **2 h** (±10 %); nothing while hidden or when the count is turned off in Settings › Account. A page keeps at most **200** notices 登录且窗口可见时每 15 分钟问一次未读数，同时一个；失败后间隔翻倍，最长 2 小时（±10%）；窗口隐藏或在设置里关掉数量时不问。每页最多 200 条 |
| Stream settings and yt-dlp checks 取流配置和 yt-dlp 检查 (`lib/stream_config.dart`, `lib/tool_manager.dart`, `nsh-shell/ext/lumtub-native/src/published.rs`, `components.rs`) | at the start and every **12 h**, yt-dlp every **24 h**; after a video failed at most once an **hour** 启动时和每 12 小时一次，yt-dlp 每 24 小时；视频放不出来时最多每小时一次 |
| Trust policy 信任策略 (`lib/trust_policy.dart`, `nsh-shell/ext/lumtub-native/src/published.rs`) | once a **day**, at most **2 MiB**, **30 s** a file 每天一次，最多 2 MiB，每个文件 30 秒 |
| Emoji pictures in 弹幕 弹幕里的表情图 (`nsh-shell/ext/lumtub-native/src/danmaku_pictures.rs`) | **200** kept (least recently used out first), **6** fetched at once, one file ≤ **4 MiB** from YouTube's image hosts only, decoded to **64 × 64**; at most **24** drawn at once, one libmpv overlay each, moved with the text's frame (about 30 a second, only while 弹幕 is on and shows) 最多留 200 张（最近最少用的先丢）、同时取 6 张、单个文件 ≤ 4 MiB 且只来自 YouTube 图片主机、解码为 64 × 64；同时最多画 24 张，每张一个 libmpv 叠加层，随文字帧移动（每秒约 30 次，只在弹幕开启且有显示时） |
| AirPlay speakers AirPlay 音箱 (`crates/lumtub-cast/src/airplay/audio.rs`) | one group at a time, at most **16** speakers 一次一组，最多 16 台; one decoder 一个解码线程 with **96** packets (≈0.75 s) decoded ahead and **64** waiting to be sent 预解码 96 包、待发 64 包; **8 s** of sent packets kept for pausing 保留 8 秒已发包用于暂停; per realtime speaker **512** packets (≈4 s, ≈0.75 MiB) for resends 每台实时音箱留 512 包供重传; per buffered speaker (`buffered.rs`) at most **256** packets (≈2 s, ≈0.37 MiB) waiting for its TCP connection, more and it is dropped from the group 每台缓冲音箱的 TCP 待写队列最多 256 包，超出即退出该组; one PTP master (`ptp.rs`) for all groups, two threads, Sync and Follow_Up **8** times a second and Announce once a second to each buffered speaker, at most **16** 全进程一个 PTP 主时钟、两个线程，每秒向每台缓冲音箱发 8 次 Sync/Follow_Up、1 次 Announce，最多 16 台; an answer head ≤ **16 KiB**, the stream given up after **30 s** of silence 回复头 ≤ 16 KiB，流 30 秒无数据即放弃 |
| Data pack downloads 数据包下载 (`lib/packs.dart`) | **1** at a time 同时一个; catalog reply ≤ **4 MiB**, each file exactly its listed size 目录回复 ≤ 4 MiB，每个文件必须等于清单里的大小 |
| Fonts a system lacks 系统缺少的字体 (`font_packs.rs`) | each language or script asked about **once** a run, off the UI thread, `fc-list` ends within **3 s**; at most **4** packs (≤ **12 MB** each), only when a text needs one; libass is given only those in use 每种语言或文字每次运行只问**一次**，在界面线程之外，`fc-list` **3 秒**内结束；最多 **4** 个包（每个 ≤ **12 MB**），文字用到时才下载；只把用到的字体交给 libass |
| Backup brought in 导入备份 (`nsh-shell/ext/lumtub-native/src/backup_zip.rs`, `crates/lumtub-settings/src/backup_merge.rs`) | file ≤ **512 MiB**, its settings document ≤ **64 MiB**; read and merged once off the UI thread, linear in the entries 文件 ≤ 512 MiB，设置文档 ≤ 64 MiB；在 UI 线程之外读取并合并一次，耗时与条目数成正比 |
| Known words and exam lists brought in 导入的已会词和考级词表 (`word_import.rs`) | file ≤ **32 MiB**, ≤ **200,000** words; Anki notes ≤ **50,000**, read **200** per request 每次读 200 条 |
| AI 讲这句 answers kept 讲解缓存 (`lib/learning/sentence_explainer.dart`) | **2,000** files, oldest out first; a reply read up to **64 KiB**, each part cut to a bound in the core 回复最多读 64 KiB，各部分在 core 里截断 |
| Word forms looked up 词形查询缓存 (`Learning.basesOf`) | **8,192** words, emptied when the dictionaries change 词典变化时清空 |
| Japanese and Chinese dictionaries 日语、中文词典 (`lib/learning/learning.dart`, `crates/lumtub-learning/src/mapped.rs`) | the index (ja **31 MiB**, zh **16 MiB**) is built once into `cache/learn-index` and read in place through the core's file maps, not the Dart heap; built in memory only when the core cannot map files 索引只建一次存到 cache/learn-index，经 core 的文件映射原地读取，不进 Dart 堆；core 不能映射时才在内存里建 |
| Search suggestions 搜索建议 (`nsh-shell/ext/lumtub-native/src/suggest.rs`) | **200** answers kept (least recently asked out first), each for **10 min**; one request on the way at a time, waited for **4 s**, and a newer request ends the older one (nothing waits for a text typed over); after a 429 nothing is asked for **60 s** 最多留 200 条（最近最少用的先丢），每条 10 分钟；同一时刻只有一个请求在途，最多等 4 秒，新请求会终止较旧的（被后续输入覆盖的文本不再等待）；收到 429 后 60 秒内不再请求 |
| Translation services at rest 翻译服务的休息 (`nsh-shell/ext/lumtub-native/src/translate.rs`) | a service that says there were too many requests is left alone for **5 s**, then **15**, **45** and **120 s** while it goes on refusing; the next one in the chain translates meanwhile, and the log says it once per rest 服务说请求太多后，先歇 5 秒，仍被拒绝就歇 15、45、120 秒，其间由下一个服务翻译，每次休息只记一行日志 |
| Explore's language check 探索页的语言检查 (`lib/video_languages.dart`, `nsh-shell/ext/lumtub-native/src/learning_level_language.rs`, `explore_listening.rs`, `crates/lumtub-discover/src/list_lookups.rs`) | only with a language picked: one `/player` request for each listed video not asked before, **8** at once (**4** on phones), started **15 ms** apart, with a pause of **6 s** after each **50** and at most **800** an hour, none while a video starts or for **3 s** after; **20 000** answers kept on disk, **5000** more for the run; a load stops after **240** videos with none kept, or **60** nearly all in another language; the NSH version shows the videos kept in rounds of up to **20**, **500 ms** after the first is found, for at most **15 s** a round (**40 s** with none found), keeps at most **4** lists being checked and asks nothing more for a list that was left; linear in the videos listed; a refused video is asked about once; after **5** refused in a row, or half of 20 answers without the video, nothing is asked for **10 min** and the listings decide 只在选了语言时：列表里每个没问过的视频一个 `/player` 请求，同时 8 个（手机 4 个），相隔 15 毫秒，每 50 个停 6 秒，每小时最多 800 个，视频启动时和之后 3 秒内不问；磁盘留 20 000 条答案，本次运行另留 5000 条；查了 240 个一个没留、或 60 个几乎都是别的语言就停；NSH 版边查边显示，每轮最多 20 个，找到第一个后 500 毫秒就显示，一轮最多 15 秒（一个都没找到时 40 秒），最多留 4 个没查完的列表，离开的列表不再问；耗时与视频数成正比；被拒绝的视频不再问；连续 5 个被拒，或 20 个答案里一半没有视频信息，则 10 分钟内不再问，改按列表标题判断 |
| YouTube visitor page 访客页面 (`nsh-shell/ext/lumtub-native/src/visitor.rs`) | one request at a time, waited for **15 s**, the visitor kept **30 min**, after a failure not asked again for **5 min** 同时只有一个请求，最多等 15 秒，访客信息保留 30 分钟，失败后 5 分钟内不再请求 |
| Video facts 卡片补全的视频信息 (`lib/video_facts_lookup.dart`, `crates/lumtub-discover/src/facts_book.rs`, `nsh-shell/ext/lumtub-native/src/video_facts.rs`) | asked only for cards on screen whose listing left out the length, views or day, each video once a session; **2** lookups at once, **40** waiting (the longest waiting dropped), **5000** answers kept (the oldest out first), written **2 s** after the first new one; views are asked again after **2 days**, a missing length after **20 min**; once YouTube wants sign-in, `/player` is left alone for **30 min** 只为屏幕上缺时长、播放量或日期的卡片查询，每个视频每次启动一次；同时 2 个，最多排队 40 个（等得最久的先丢），最多留 5000 条（最旧的先丢），首个新结果 2 秒后写盘；播放量 2 天后重查，缺时长 20 分钟后重查；YouTube 要求登录后 30 分钟内不再问 `/player` |
| Videos asked for ahead 提前准备的视频 (`crates/lumtub-extractor/src/ahead.rs`, `nsh-shell/ext/lumtub-native/src/ahead.rs`) | when a pointer rests **0.7 s** on a card and nothing plays: one `/player` request, never yt-dlp; **1** at a time and only the last one asked for waits; **4** answers kept, **30 min** each, used once; a failure is not asked again for **30 s**; none on battery, on a metered network, in Low resource mode, for a downloaded video, or for **10 min** after YouTube refused this network 指针在卡片上停 0.7 秒且没有视频在播时，只发一次 `/player` 请求，不启动 yt-dlp；同时 1 个，只有最后要的那个排队；最多留 4 个结果，各 30 分钟，用一次就丢；失败后 30 秒内不重试；用电池、按流量计费、低占用模式、已下载的视频，以及 YouTube 拒绝后 10 分钟内都不做 |
| Subscriptions feed 订阅动态 (`nsh-shell/src/app/feed.ts`, `crates/lumtub-discover/src/live_looks.rs`) | **8** channel feeds read at once, where they fail the pages of up to **12** channels, **2** at once; the newest **1500** videos shown, the first **60** kept on disk for the next launch; after a read, up to **120** videos of the last two days are asked whether they are live, **6** at once and **12** to an update; up to **60** channels without a picture asked for it, **3** at once, each once a session; none in Low resource mode or while `/player` is left alone 同时读 8 个频道，读不到时改读最多 12 个频道的页面、同时 2 个；最多显示最新 1500 个视频，前 60 个存盘供下次启动先显示；读完后最多查询两天内的 120 个视频是否在直播，同时 6 个、每 12 个更新一次；没有头像的频道最多查 60 个、同时 3 个，每次启动只查一次；低占用模式或 `/player` 休息期间不查 |
| Streams in the watch history 历史里的直播 (`nsh-shell/src/app/history.ts`) | up to **20** videos kept as live or upcoming are asked whether they still are, **6** at once, when Home or History opens and at most every **10 min**; none while `/player` is left alone 打开首页或历史时，最多查询 20 个标为直播或预告的视频是否仍在直播，同时 6 个，至少间隔 10 分钟；`/player` 休息期间不查 |
| Card preview 卡片悬停预览 (`lib/ui/video_card.dart` `_startHoverWork`, `nsh-shell/src/ui/VideoCard.tsx`) | only the card the pointer rests on, after **700 ms**: YouTube's **3** frames of the video (320 wide), one each **1 s**; one timer, ended when the pointer leaves, the card goes or the window hides; none on touch screens, in Low resource mode, for a live or a playlist; with reduced motion one frame, no timer 只有指针停留的那张卡片，停 700 毫秒后才开始：YouTube 的 3 张视频帧（宽 320），每秒换一张；只有一个定时器，指针离开、卡片消失或窗口隐藏即停；触屏、低资源模式、直播和播放列表不预览；减少动画时只显示一帧，不用定时器 |
| Sections at rest 留在后台的栏目页 (`nsh-shell/src/shell/PageStack.tsx`) | a section left for another (Home, Explore, Subscriptions, History, Playlists, Downloads, Learning) stays built but is neither drawn nor read out, so coming back builds nothing and keeps its place: at most **2** besides the page shown and the one under it, the longest unseen out first; one at rest for **10 min** is built again; **none** in the background or in Low resource mode. Its timers stop while it rests 最多留 2 个，最久没看的先走；留满 10 分钟重建；进后台或低资源模式一个不留 |
| Explore load 探索加载 (`explore.rs`) | a load reads at most **25** result pages (**8** for upcoming streams and replays) and stops once it has **8** videos to show (**4** upcoming, **1** with no filter); For you learns from the last **600** history entries 一次加载最多读 25 页结果（直播预告和回放 8 页），凑够 8 个视频（预告 4 个，无筛选 1 个）就停；为你推荐只读最近 600 条历史 |
| Explore lists shown lately 刚看过的探索列表 (`explore_kept.rs`) | **48** pages in memory, about four lists, the oldest out first; shown again for **15 min**, streams **2 min**, unless asked for by hand 内存里最多 48 页，约四个列表，最旧的先删；15 分钟内（直播 2 分钟）再打开直接显示，手动刷新除外 |
| yt-dlp runs 运行 yt-dlp (`ytdlp.rs`) | one process tree each, stopped after **45 s**; what it prints ≤ **32 MiB**; its error output: the first **64 KiB** kept, the rest read and dropped so the pipe never fills; the log shows its last **8** lines, without addresses, paths or proxies 每次一个进程树，45 秒后结束；标准输出 ≤ 32 MiB；错误输出只留前 64 KiB，其余读出后丢弃，管道不会写满；日志只显示最后 8 行，且不含地址、路径和代理 |
| Download toast 下载提示 (`src/app/download-toast.ts`) | one poll every **2.5 s**, only while a download runs 每 2.5 秒查一次，只在有下载运行时 |
| Upcoming stream wait 直播预告等待 (`src/features/upcoming-card.tsx`) | one **1 s** tick per card showing the countdown 每张卡片一个每秒一次的倒计时 |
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
| Log export 导出日志 (`app_log.rs`) | each log ≤ **1 MiB** (the previous and this one), an export keeps the newest **4 MiB**, never replaces a file, runs off the UI thread 每份日志 ≤ 1 MiB（上一份和当前一份），导出最多保留最新 4 MiB，不覆盖已有文件，在 UI 线程之外进行 |

A new feature that makes requests or starts processes joins an existing
limit or adds its own, written here. Nothing starts an unbounded number
of requests, processes or timers.

新功能发请求或起进程时，要么用现有上限，要么新增一个并写进这张表。任何东西都不能无上限地发请求、起进程或开定时器。

## 3. Keep the UI thread free 别占 UI 线程

- A frame has 16 ms at 60 Hz. Work that can take more than a few
  milliseconds (parsing large JSON, ranking a long list, reading a folder)
  runs in the Rust core or off the UI isolate. Prefer Rust.
  60 Hz 下一帧只有 16 毫秒。可能超过几毫秒的活（解析大 JSON、给长列表排序、读文件夹）放到 Rust 核心或 UI isolate 之外，优先放 Rust。
- No synchronous file system calls (`listSync`, `readAsStringSync`) on the
  UI isolate outside startup.
  除了启动阶段，UI isolate 上不做同步文件操作（`listSync`、`readAsStringSync`）。
- Rebuild the smallest widget that changed: listen to the specific
  `ValueListenable` or stream, not the whole controller.
  只重建变化的最小部件：监听具体的 `ValueListenable` 或流，不要监听整个控制器。
- No `Opacity` or `BackdropFilter` over large areas. Use an image's own
  `opacity`, `FadeTransition`, or a translucent colour.
  大面积不用 `Opacity` 和 `BackdropFilter`，改用图片自带的 `opacity`、`FadeTransition` 或半透明颜色。
- Never await player calls inside an mpv property callback.
  不在 mpv 属性回调里 await 播放器调用。
- Flutter draws the whole window again for every video frame, 60 times a
  second for a 60 fps video. Whatever stays still over a large area (a
  skin's background) is kept as one picture (`isComplex`), and nothing
  under or beside the video is rebuilt per frame or per subtitle line
  beyond what changed: a line is cut into words once (`Learning.wordsOf`),
  and the subtitle list rebuilds only the rows whose playing state moved.
  播放 60 帧视频时 Flutter 每秒把整个窗口重画 60 次。大面积不动的东西（皮肤背景）做成一张缓存图（`isComplex`）；视频周围的东西不随每帧或每句字幕重建：一句字幕只切一次词（`Learning.wordsOf`），字幕列表换行时只重建播放状态变了的两行。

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
- Honour the system's reduce-motion setting (`Motion.reduced`).
  遵守系统的“减少动态效果”设置（`Motion.reduced`）。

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
- [ ] No slow work or synchronous file access on the UI isolate. UI isolate 上没有慢操作或同步文件读写。
- [ ] Panels release what they hold when closed. 面板关闭时释放占用的资源。
- [ ] Low resource mode and reduce-motion still work. 低占用模式和减少动态效果仍然有效。
- [ ] For a speed or memory change: before and after numbers. 速度或内存相关改动附上前后数据。

## Known gaps 已知差距

Places where the code does not yet meet this spec, most important first.
Each is fixed in its own change; remove the line when it is.

代码里还没达到本规范的地方，按重要程度排列。逐条单独修，修完就删掉对应行。

1. The player cache defaults (60 s / 100 MiB, 64 MiB on Android) and `demuxer-hysteresis` are untested against a 96 MiB budget; the Windows bridge now waits for each frame on a `GL_NV_fence` with a sleeping timer instead of ANGLE's busy `glFinish` (`LUMTUB_GL_FINISH=1` brings `glFinish` back), and its CPU saving is not measured yet. Both need measurements first.
   播放器缓冲默认值（60 秒 / 100 MiB，Android 64 MiB）和 `demuxer-hysteresis` 还没按 96 MiB 的目标测过；Windows 渲染桥已改为用 `GL_NV_fence` 加可休眠的定时器等待每帧，不再用 ANGLE 空转的 `glFinish`（设 `LUMTUB_GL_FINISH=1` 可退回），省下多少 CPU 还没测。两项都要先实测。
2. On Windows the runner turns the swap chain Flutter's engine asks for into a composition swap chain in a DirectComposition visual of Flutter's view (flip model, premultiplied alpha; `windows/runner/flutter_composition.cpp`), so Flutter's drawing sits above the window's own surface. Only then (WindowFrame.flutterComposed) does a playing picture go to the DirectComposition visual under the window, standard range and HDR alike, and Flutter draws only when its own drawing changes; otherwise it stays in the ring of four shared textures, which gives Flutter a new handle every frame and redraws the whole window. In 0.2.84 the visual went under the window while Flutter still drew into the window's own surface, which the visual covers, and the controls were hidden. `LUMTUB_FLUTTER_COMPOSITION=0` leaves Flutter's swap chain alone; `LUMTUB_UNDER_WINDOW=0` keeps the picture in the texture. The CI check draws a green box over the picture and passes only when it shows. Power on real GPUs is not measured yet.
   Windows 上，运行器把 Flutter 引擎要的交换链改成 Flutter 视图上一个 DirectComposition 视觉对象里的合成交换链（翻转模式、预乘 alpha；`windows/runner/flutter_composition.cpp`），让 Flutter 的画面位于窗口自身表面之上。只有这样（WindowFrame.flutterComposed），播放的画面（SDR 和 HDR）才进入窗口下层的 DirectComposition 视觉对象，Flutter 只在自身内容变化时重画；否则仍走四张共享纹理轮换，每帧交给 Flutter 新句柄并重画整个窗口。0.2.84 把视觉对象放到窗口下层时 Flutter 仍画在窗口自身表面里，被视觉对象盖住，控件因此消失。`LUMTUB_FLUTTER_COMPOSITION=0` 不改 Flutter 的交换链；`LUMTUB_UNDER_WINDOW=0` 让画面留在纹理里。CI 检查在画面上画一个绿框，只有绿框显示出来才算通过。真机 GPU 上的功耗还没测。
   On Wayland a standard range picture goes to an 8-bit subsurface placed below the window's surface, and on macOS to the system video layer (AVSampleBufferDisplayLayer) in a view under Flutter's, so Flutter draws only when its own drawing changes and its drawing stays on top; the CI checks (linux/macos packaging/under-window-check.sh) fail unless a green box the player draws shows over the moving picture.
   Wayland 上普通视频放进窗口表面下方的 8 位子表面，macOS 上放进 Flutter 视图下方的系统视频层（AVSampleBufferDisplayLayer），Flutter 只在自身界面变化时重画，且界面始终在画面上面；CI 检查（linux/macos 的 packaging/under-window-check.sh）要求播放器画的绿框显示在运动画面之上，否则失败。
