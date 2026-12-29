# Wander collections

[中文说明在下面](#漫游收藏集)

Wander (Explore › Wander) shows one video at a time, picked at random on your device from collections people made. These files are the collections built into Lumtub:

| File | Used by |
|---|---|
| `daily-life.json` | Walks and ordinary life around the world |
| `windows.json` | Window on the world: cameras that are live all the time |
| `radio.json` | World radio, and the day's music |
| `poems.json` | The day's poem |
| `curiosities.json` | Something worth knowing, each day |
| `cinema.json` | Sunday cinema, one film a week |
| `archive.json` | Old videos for the time capsule |
| `bottles.json` | Drift bottles: videos strangers sent in |

[`schema.json`](schema.json) describes the format. Anyone can publish a collection in the same format at any https address and others can subscribe to it in the app (Manage my collections › Subscribe).

## What goes in

- A video someone would be glad to meet by chance: made with care, not made to be clicked.
- Public, and still there: CI checks every video each month.
- Not labeled by YouTube as made with AI, and not from a channel on the KillSlop or AiSList AI channel lists. CI refuses both.
- No channel on Lumtub's block lists, no advertising, nothing paid for.
- `note` says what the video is, as a fact. It does not praise it.
- `topics` on every entry, from the topic names the app knows (see `wanderTopicLabel` in [`nsh-shell/src/features/wander-cards.tsx`](../nsh-shell/src/features/wander-cards.tsx)).
- `channels` lists whole channels a person vouches for. The app reads each one's public feed about twice a day and adds its newest uploads by itself (no Shorts, at most 150 per channel), so a collection grows without anyone editing it. CI checks that each channel still exists, is on no AI list, and that its newest videos carry no AI label; the app checks every video again against the user's block rules and AI filter before showing it.

## Suggesting a video

**Without code:** open an issue with the [Drift bottle form](https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml). Give the video's link and a few words. A person reads every one before it is added.

**With a pull request:** add an entry to the right file, with `video_id`, `title`, `languages`, `topics`, `regions`, `published_at`, `channel` and `channel_id`. The Wander collections check runs on the pull request.

## How picks are made

Nothing here weighs a video by views, likes, watch history or payment. The rules are in [`docs/WANDER-DESIGN.md`](../docs/WANDER-DESIGN.md) and in the code (`crates/lumtub-discover/src/wander.rs`); the app's Pool and rules page shows each one's exact chances.

---

# 漫游收藏集

漫游（探索 › 漫游）一次只给你一个视频，从别人整理的收藏集里，在你自己的设备上随机抽取。这个文件夹里是 Lumtub 内置的收藏集，格式见 [`schema.json`](schema.json)。任何人都可以把同样格式的收藏集放在任意 https 地址上，别人在 App 里订阅即可（管理我的策展收藏集 › 订阅）。

## 收录标准

- 值得偶然遇见的视频：用心做的，而不是为了点击做的。
- 公开、仍然存在：CI 每月检查每一个视频。
- 没有被 YouTube 标为 AI 制作，频道也不在 KillSlop 或 AiSList 的 AI 频道名单上。CI 遇到这两种情况都会不通过。
- 不收 Lumtub 屏蔽列表里的频道，不收广告，不收付费推广。
- `note` 只写事实，说明这是什么视频，不写夸赞。
- 每一条都要有 `topics`。
- `channels` 列出有人担保的整个频道。应用大约每天两次读取这些频道的公开订阅源，自动加入最新上传的视频（不收 Shorts，每个频道最多保留 150 个），不用人手动更新收藏集。CI 会检查频道仍然存在、不在 AI 名单上、最新的视频没有 AI 标注；应用在展示前还会用用户的屏蔽规则和 AI 过滤再查一遍每个视频。

## 推荐视频

**不写代码：** 用[漂流瓶表单](https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml)开一个 issue，写上视频链接和几句话。每一条都会有人看过再加入。

**提交 PR：** 在对应文件里加一条，带上 `video_id`、`title`、`languages`、`topics`、`regions`、`published_at`、`channel` 和 `channel_id`。PR 上会自动运行收藏集检查。

## 怎么抽

抽取不按播放量、点赞、观看记录或付费给视频加权。规则写在 [`docs/WANDER-DESIGN.md`](../docs/WANDER-DESIGN.md) 和代码里（`crates/lumtub-discover/src/wander.rs`）；App 的“内容池与规则”页面会显示每个视频的精确概率。
