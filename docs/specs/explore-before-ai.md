# Explore: before generative AI

What Explore's "Before generative AI" choice promises and how it keeps
the page full. Code: `beforeAiOperator`, `publishedAfterAi`,
`exploreWhens` and `exploreParams` in `lib/explore_topics.dart`;
`setExplore` and `_loadExplore` in `lib/app/explore_controller.dart`; the
time list in `lib/ui/pages/explore_page.dart`. Tests:
`test/explore_filters_test.dart`.

## Promise

With it chosen, a video zone shows only videos published before
30 November 2022, when ChatGPT came out, and fills the page with them as
any other list does: 热门 is the most watched of those years, 最新 the
newest before the day, and scrolling keeps loading.

## How

- **YouTube bounds the search.** Every search the list makes, translated
  and wider ones included, ends with `before:2022-11-30`. Dropping newer
  videos from an unbounded search afterwards left a handful: a most
  watched search of all time is mostly newer videos (one 热门 page read
  494 entries and dropped 473).
- **No period inside it.** 为你推荐 (past month), 冷门宝藏 (past year) and
  前沿研究's 精选 (past year) search a period of their own; with the bound
  they search all time instead, as a period ending now would find nothing.
- **One time list.** The bound and 今天/本周/本月/今年 are one choice in the
  time list, never both. Lists without periods show the list with only
  不限时间 and the bound. Live streams and 新人新作 (this week's videos)
  have no bound.
- **A second check, never a guess.** In case YouTube does not keep to the
  bound, a video that surely came out on or after the day is left out. A
  listing's "4 years ago" is the latest the video could be, and it may be
  one such unit older, so only a video whose earliest possible date is not
  before the day is surely newer. A video without a date stays: the search
  was bounded.
- What runs out goes on as every Explore list does (wider searches, time
  limits, "Without Before generative AI"): see `explore-language.md`.
