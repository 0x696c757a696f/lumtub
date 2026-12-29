# Lumtub Wander — 软件设计说明（SDD）

状态：提案 v0.1 | 对应 WANDER-REQUIREMENTS.md

本文为建议架构，不代表已检查现有实现、数据库或真实模块路径。集成时以仓库实际接口及 `REQUIREMENTS.md`、`SECURE-CODING.md`、`PERFORMANCE.md`、`ACCESSIBILITY.md`、`RUST-STYLE.md` 为准。

## 1. 架构与责任

```mermaid
flowchart TD
  A[内置精选清单] --> C[Rust Catalog Service]
  B[用户主动导入或订阅 HTTPS 清单] --> N[现有受限 HTTP 客户端]
  N --> C
  C --> D[(本地有效清单与订阅状态)]
  D --> E[Rust 过滤与公平抽样]
  E --> F[NSH 探索页 Wander]
  F -->|用户明确播放| G[现有播放器]
  F -->|用户明确收藏| H[现有本地收藏服务]
```

Rust：外部数据解析与验证、存储事务、候选过滤、去重与随机抽样；复用现有异步 FFI 和网络安全机制。
界面（TSX）：状态展示、设备布局、交互和焦点管理、调用现有播放器；不复制业务规则。任何具体文件路径须在实现前映射到实际仓库。

一个功能模块即可，不新增微服务、消息系统、用户账户、独立数据库引擎或推荐 ML 模型。内置清单由正式发布包提供；首版网络更新仅由用户主动触发。GitHub 社区清单作为普通外部数据，不被视为签名发布包的一部分。

## 2. UI / UX

入口：探索页的「漫游」，不占据主要导航栏新席位。桌面单个主内容卡片及主题/收藏集筛选；移动端单列；TV 复用已有卡片与焦点系统。

内容：封面（异步、可选）、视频标题、推荐理由、语言/主题、策展来源。主操作「播放」，辅助「换一个」「收藏」「选择主题」。候选尚未加载前不抢焦点；不把鼠标悬停或焦点移动解释成播放。

状态：idle → loading → ready / empty / offline / error；ready → 用户播放或换一个；播放结束不自动换一个。离开页面取消相关请求并丢弃过期结果。返回页面尽量恢复焦点与候选；私密模式仅在内存保留。候选的封面或视频元数据加载失败不阻塞基本文本。

## 3. 数据协议 v1

收藏集是 UTF-8 JSON，格式由 Lumtub 自定义并发布 JSON Schema；首版不实现 ActivityPub、登录、联邦写操作或订阅发现协议。示例使用占位视频 ID，不声称视频真实存在。

```json
{
  "schema_version": 1,
  "title": "Small wonders",
  "author": "Example curator",
  "description": "Short films and ordinary life",
  "entries": [
    {
      "video_id": "EXAMPLE0001",
      "title": "Example title",
      "note": "A small moment worth noticing",
      "languages": ["it"],
      "topics": ["daily-life", "culture"],
      "published_at": "2020-05-01T10:00:00Z"
    }
  ]
}
```

字段语义：schema_version、title、author、entries 必需；条目 video_id、title 必需；note、languages、topics、published_at 可选。语言使用 BCP 47 标签（未知用空数组），主题采用稳定 ASCII slug，日期使用带时区的 ISO 8601 时间并归一化 UTC；作者名仅是自声明，不用于身份认证。YouTube 视频 ID 验证为当前支持的 11 位 ASCII 字母、数字、下划线、连字符。展示标题是策展快照，播放器实际信息来自既有服务。未知字段在已知版本中忽略但不执行；不支持的主版本拒绝并保留旧数据。字段缺失和错误严格区分。

初始限制（项目值，需压测）：每个解码后清单 ≤1 MiB、≤500 条；最多 32 个外部订阅、最多 16,000 条外部记录；标题/作者各 256 Unicode 标量、描述/推荐理由各 2,048、主题和语言分别最多 16 个，每个标签最多 64 ASCII 字符；JSON 深度≤8。官方内置清单也经过相同条目验证；缓存总上限暂定 64 MiB（含索引，不含现有封面缓存）。超过限制拒绝整个更新并说明原因。UI 不因无效字段显示任意 HTML。

首版每个来源按订阅 URL 的本地内部 ID 区分；本地文件使用导入 ID。清单不允许嵌入任意封面地址、媒体地址、认证头、自动订阅地址。封面地址通过既有受信构造逻辑由 video_id 生成。P2 才增加显式可订阅的相关来源字段。

## 4. 本地数据与状态

建议在现有数据库新增逻辑表（名称仅为提案）：

| 表 | 内容 |
|---|---|
| wander_sources | source_id、kind、url（如有）、enabled、last_success_utc、etag、last_modified |
| wander_entries | source_id、video_id、title、note、languages、topics、published_at |
| wander_source_meta | source_id、schema_version、title、author、description |

唯一键 (source_id, video_id)，同一视频允许被多位策展人推荐，保留各自理由。同源重复 ID 在导入时拒绝，避免任意覆盖。网络 URL 不含用户信息、密码或查询参数；需带 token 的私有源不支持首版。用户收藏复用原有数据模型，移除源时只删除其缓存，不删除用户收藏。

同步更新：下载到有界缓冲 → 完整验证 → 单事务替换该源条目/元数据 → 更新缓存验证器 → 发布新快照；失败回滚。删除订阅要取消相关更新，避免过期回调重新写入。官方内置源是只读逻辑来源，升级由正式发布包替换。会话见过的候选 ID 仅存内存；不新建行为日志。

## 5. 抽样算法（无个性画像）

首版默认策略：对当前明确筛选后的不同视频 ID 等概率抽样（不是每条策展记录等概率），重复推荐不增加被抽中概率。候选集合先应用现有可判定的屏蔽规则，再应用主题、语言、来源；元数据不足导致规则无法验证时按既有屏蔽策略处理，不能宣称已检查全部内容。

```text
build_pool(snapshot, explicit_filters, block_rules):
    eligible_records = filter(snapshot.records, explicit_filters, block_rules)
    groups = group_by_video_id(eligible_records)
    return groups

next(session, pool):
    remaining = pool.keys - session.seen
    if remaining is empty: return Exhausted
    id = uniform_random_choice(remaining)
    session.seen.add(id)
    return pool[id]  // include all eligible curator references
```

实际实现可用按需生成的 Fisher–Yates 洗牌数组：构建池 O(n)，会话内下一条摊销 O(1)，内存 O(n)。来源/过滤变动时显式重建会话。随机数使用 Rust 现有 RNG，测试注入固定 seed；不使用设备 ID、历史、用户画像或访问时间构造权重。视频无法播放时仅在本次会话保持已见，用户可主动再抽，不自动循环请求。默认等概率是视频层面公平，并不保证每个创作者/语言等量；后续若需要平衡抽样，应公开规则并由用户选择。

## 6. 网络与信任边界

初始只有三类路径：随包清单零请求；用户主动更新某订阅源一次条件 GET（ETag / Last-Modified 可用则使用）；候选显示及播放复用现有按需封面/播放器请求。不得批量调用 /player、获取所有缩略图或扫描 YouTube 以构建池。

建议初始项目值：同时最多 2 个源更新，每源总超时 20 s（连接、首字节、读空闲继承现有更严格预算），自动重试至多 1 次，仅对可重试的幂等瞬时失败；429/反机器人挑战遵循现有退避，不在本操作内强行重试。以解压后的字节计上限；重定向最多 3 次，每一跳重新执行地址限制和 HTTPS 验证。

公网源须防 SSRF：拒绝 loopback、私网、链路本地及其他非允许的目标，包括 DNS 解析结果和 IPv6 映射地址；连接目标须与验证结果绑定，避免 DNS rebinding，代理远端解析无法提供等效保证时拒绝该请求并提示。不绕过项目网络配置。禁止向订阅源转发 YouTube 登录 token、cookie、Referer 中的用户信息、设备 ID 或授权码。用户明确订阅前显示域名和隐私提示。发布包继承现有签名信任链；第三方 HTTPS 只提供传输层保护，不认证策展者身份或保证内容可信。

## 7. 接口草案（语言无关）

```text
list_sources() -> SourceSummary[]
import_collection(bytes, origin) -> ImportPreview
commit_import(preview_handle) -> SourceId
refresh_source(source_id, cancellation) -> RefreshResult
remove_source(source_id) -> Result
start_session(filters) -> SessionId
next_candidate(session_id) -> Candidate | Exhausted | Error
close_session(session_id) -> Result
export_collection(selection, destination) -> Result
```

预览句柄由服务持有、有限数量、可取消、单次使用；确认时只提交已验证的快照。FFI 所有权、错误码、并发、取消与线程约束沿用现有项目约定，不新定义不兼容的 ABI。导出使用明确选中的收藏数据，排除来源 URL、历史、秘密及本地路径；用户可查看将写出的内容。所有异步操作附生命周期标识，拒绝 stale response。

## 8. 测试与需求追踪

| 测试 | 覆盖需求 |
|---|---|
| 全新安装、无登录、离线内置清单、空集合 | W-F01, F06, F07 |
| 播放结束不自动续播，按键才换一个，离开后取消页面工作 | W-F02, F08, N04 |
| 固定 seed、去重、筛选、耗尽、重建、抽样统计测试（非脆弱随机 CI 阈值） | W-F03, F10, P01 |
| 不同来源同一视频，删除来源保留本地收藏，导出无私密数据 | W-F04, F05, P06 |
| 过大/深层/畸形 JSON、未知版本、无效 ID、Unicode、重复键及 fuzz | W-P03, N02 |
| HTTP 重定向至私网、DNS rebinding、IPv6、压缩炸弹、429、代理失败、取消 | W-N01, N02, N04, P02 |
| 更新失败/中断/并发删除、ETag 304、断电事务、旧版本恢复 | W-F06, N02 |
| 日志检查、请求抓包、未同意无请求、私密模式 | W-P01, P02, P06, N08 |
| 主题与字号、屏幕阅读器、键盘/遥控器导航、减少动画 | W-N05, N06 |
| 参考设备 P95 与资源预算测量；确认无新增依赖播放器 | W-N03, N07 |

## 9. 交付顺序与维护

1. 固化 JSON Schema、示例及 Rust 验证器，内置一份人工清单；测试抽样与屏蔽。
2. 探索页接入候选卡片，复用播放与收藏，验证桌面、手机和 TV 的操作与状态。
3. 增加本地导入、导出；完成外部源网络安全边界后接入手动订阅及更新。
4. 公开清单协议及贡献模板，现有 GitHub PR 用 CI 做纯本地格式、重复、大小检查；人工审核内容。CI 不默认批量请求 YouTube；失效视频由报告、人工复核或用户播放失败发现。
5. P0 稳定后再做日期胶囊、电台、明信片及来源发现；若无足够策展者，不做漂流瓶写入服务。

上线前需确认：仓库真实模块/数据模型和同步兼容、网络预算与上述提案值是否一致、实际发布包清单更新机制、素材及平台条款（不再分发视频本身）。本文不声称已完成代码级验证，不修改现有仓库。

---

## Implementation in Lumtub

This design was written before the code. Where Lumtub differs, the code is the reference; the differences are listed here.

| Part | Where |
|---|---|
| Collection format, checks and limits | `crates/lumtub-discover/src/wander.rs` (`parse`, `write`); [`wander/schema.json`](../wander/schema.json) |
| Pool, de-duplication, filters | `wander.rs` (`pool`, `Filters`) |
| Sampling, the three modes, exact chances | `wander.rs` (`Mode`, `Strata`, `Tree`, `Session`, `chances_by`) |
| Daily and weekly picks | `wander.rs` (`daily`): SHA-256 of the date and collection id |
| Fetching subscribed collections | `crates/lumtub-discover/src/wander_fetch.rs` |
| Followed channels (collections grow by themselves) | `wander.rs` (`Channel`, `with_followed`); `wander_store.rs` (`lumtub_wander_follow`): each channel's public feed every 12 hours, newest 150 kept, Shorts left out |
| Postcards | `crates/lumtub-discover/src/postcard.rs`; `website/public/postcard/index.html` |
| App state and persistence | `nsh-shell/ext/lumtub-native/src/wander.rs`, `crates/lumtub-discover/src/wander_store.rs` (`wander.json` in the data folder) |
| Pages | `nsh-shell/src/features/wander*.tsx` |
| Built-in collections and their monthly check | [`wander/`](../wander/), `.github/workflows/wander.yml`, `.github/scripts/wander_check.py` |
| Fuzzing | `native/lumtub_core/fuzz/fuzz_targets/wander.rs` |

Differences from the design above:

- **Storage.** User collections, choices and the cached copies of updated built-in collections are one JSON file, `wander.json`, written atomically, instead of database tables. The only thing kept about what was seen is `wander_shown.json`: the IDs of the last 5,000 videos Wander showed, on the device. A new wander leaves them out while at least 50 others are left under the user's choices, so wanders rarely repeat; they never weigh a pick, and the rules panel clears them.
- **Sampling.** Instead of a single uniform shuffle, three public rules: Pure chance (uniform, repeats allowed), Diverse wander (default: language, then topic, then channel, each group equally likely, then a video; each video once) and Free wander (the user's dimensions, in the user's order). A wander builds its strata once (O(n × levels × log groups)); each pick walks one path, O(levels), and a given video leaves by swap-remove, cutting empty groups. The Pool and rules page shows each group's exact chance, computed from the same rule. Picks use `getrandom` with rejection sampling; a failing random source fails the pick.
- **What is hidden.** The app's block rules, filters and the AI filter apply to Wander as to every list. A video found hidden after it was picked (an AI label learned on demand, a rule changed) is dropped from the session, Pure chance included. The day's and week's picks pass over hidden videos. The built-in collections take no video YouTube labels as made with AI and no channel on the KillSlop or AiSList lists; CI refuses both.
- **Regions.** Entries can name ISO 3166-1 regions, one of the seven dimensions (language, region, channel, decade, topic, collection, popularity).
- **Videos Wander finds by itself** (`wander_found.rs`). Every 6 hours a round of searches is drawn with `getrandom`: 24 topic searches (48 while fewer than 2,000 finds are kept), each a uniformly random language (79), topic (8), word of that pair and kind, plus 4 live-camera and 4 time-capsule searches, no two alike. Half the topic searches ask YouTube for the most viewed of all time and keep only videos with at least 100K views (`hot`); the other half ask by relevance and keep only videos with 1K–50K views, at least 4 minutes long and at least a month old (`cold`, as Explore's Hidden gems). Shorts, vertical and members-only videos are left out, and a find is filed under a language only once the video itself tells it is spoken in it. At most 20 videos a search and 15,000 finds are kept; the oldest leave first.
- **Popularity weights.** The user sets a weight from 0 to 10 for `hot`, `cold` and everything else (videos people chose, uploads of followed channels, and the live cameras and old videos Wander's own searches found). When they differ, the first level of every pick is the popularity group, each as likely as its weight among those still holding a video, and the rule (Pure, Diverse, Free) applies inside it; a group weighing 0 is left out. Equal weights (the default) pick exactly as without them. View counts weigh in only through these weights, which the user sets.
- **Before generative AI.** A setting keeps every way but World window to videos published before 30 November 2022, when ChatGPT came out. A video without a date is left out. Explore offers the same choice for its video zones, in the time list (see docs/specs/explore-before-ai.md).
- **Fetching through a proxy.** Every address of a collection's host must be public before any request. A direct connection is bound to the addresses checked. Through a proxy the same check runs first, and the proxy, which the user chose, then makes the connection. Redirects are checked at each hop (https only, at most 3).
- **Built-in updates.** The built-in collections ship with the app. Newer copies are fetched from GitHub only when the user asks.
