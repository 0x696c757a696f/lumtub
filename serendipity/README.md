# Serendipity lists / 偶遇清单

These lists feed **偶遇世界 (Serendipity)** in Lumtub: one tap takes you to a random place from a list people chose by hand. No accounts, no server, no trending, no rankings, no endless scrolling.

这些清单用于 Lumtub 的「偶遇世界」：点一下，从人工挑选的清单里随机去一个地方。没有账户、没有服务器、没有热搜、没有排行榜、没有无限滚动。

## Lists / 清单

| file | 门 | what is picked |
|---|---|---|
| `call.txt` | 给世界拨个电话 | a random video from a channel of everyday life somewhere |
| `poem.txt` | 今日一首诗 | one poem a day, the same for everyone (the date is the seed) |
| `window.txt` | 世界之窗 | a camera that is live right now |
| `radio.txt` | 深夜电台 | a random video or live stream from a radio, music or reading channel |

## Format / 格式

```
! id: window                 list id, the file name
! name: A window on the world
! name.zh-Hans: 世界之窗
! kind: live                 live | channel
@handle  # why it is here    one channel; the comment is the reason shown in the app
v:VIDEOID  # why             one video
```

## How the pick works / 抽取规则

1. 带我去某个地方: one list at random, every list equally likely; then one entry at random, every entry equally likely.
2. The last 30 places are remembered on this device only, to avoid repeats.
3. Nothing about you is used: no watch history, no profile.

## Adding something / 推荐内容

Open a pull request that adds one line with a reason. CI opens every channel and video with yt-dlp and reports its real name and id, so a typo or a made-up id fails before it is merged. Please only add things you have watched yourself.

发 PR 加一行，并写一句推荐理由。CI 会逐条打开核对，写错或不存在的 ID 合并前就会被发现。请只推荐你自己看过的内容。
