import 'package:flutter/widgets.dart' show IconData;

import 'academic_topics.dart';
import 'explore_filters.dart';
import 'faith_topics.dart';
import 'faith_traditions.dart';
import 'l10n/l10n.dart';
import 'models.dart';
import 'search_options.dart';
import 'ui/app_icons.dart';
import 'video_repository.dart';

/// The parts of the explore page: videos, live streams, the four tabs of
/// 宗教与信仰 and the tabs of 学术.
enum ExploreSection {
  popular('Videos'),
  live('Live', isLive: true),
  faith('Traditions', isFaith: true),
  faithStudy('Study', isFaith: true),
  faithArts('Culture & art', isFaith: true),
  faithLive('Faith live', isLive: true, isFaith: true),
  humanities('Humanities', isAcademic: true),
  socialSciences('Social sciences', isAcademic: true),
  naturalSciences('Natural sciences', isAcademic: true),
  engineering('Engineering & technology', isAcademic: true),
  medicine('Medicine', isAcademic: true),
  frontier('Frontier research', isAcademic: true),
  academicLive('Academic live', isLive: true, isAcademic: true);

  const ExploreSection(this._label,
      {this.isLive = false, this.isFaith = false, this.isAcademic = false});
  final String _label;
  String get label => tr(_label);

  /// Shows streams rather than videos.
  final bool isLive;

  /// One of 宗教与信仰's tabs.
  final bool isFaith;

  /// One of 学术's tabs.
  final bool isAcademic;

  static const faithTabs = [faith, faithStudy, faithArts, faithLive];
  static const academicTabs = [
    humanities,
    socialSciences,
    naturalSciences,
    engineering,
    medicine,
    frontier,
    academicLive
  ];

  static const _faithVideoTabs = [faith, faithStudy, faithArts];
  static const _faithLiveTabs = [faithLive];
  static const _academicVideoTabs = [
    humanities,
    socialSciences,
    naturalSciences,
    engineering,
    medicine,
    frontier
  ];
  static const _academicLiveTabs = [academicLive];

  /// The tabs this section is one of, shown as a row above its zones; null
  /// for the video and live halves, whose zones are a strip. Only the
  /// tabs of the half it belongs to: videos never list a live tab, nor
  /// streams a video one.
  List<ExploreSection>? get tabs => isFaith
      ? (isLive ? _faithLiveTabs : _faithVideoTabs)
      : isAcademic
          ? (isLive ? _academicLiveTabs : _academicVideoTabs)
          : null;
}

/// A sub-category of a zone: its name, the words searched for, and its own
/// sub-categories, if it is split further.
class ExploreSub {
  const ExploreSub(this._label, this.query,
      {this.subs = const [],
      this.tradition,
      this.opensLearning = false,
      this.audience = SubAudience.all});
  final String _label;
  String get label => tr(_label);

  /// The words searched for; [SubAudience.local] searches its country's
  /// news instead when one is known (see [localNewsQuery]).
  final String query;
  final List<ExploreSub> subs;

  /// Which interfaces offer it: sub-categories about China itself are for
  /// Chinese readers, the others get their own country's instead.
  final SubAudience audience;

  /// Offered to an interface in [language]; never changes while Lumtub
  /// runs, as the language applies after a restart.
  bool shownIn(AppLanguage language) => switch (audience) {
        SubAudience.all => true,
        SubAudience.chinese => language.isChinese,
        SubAudience.local => !language.isChinese,
      };

  /// The faith tradition its videos must belong to; null to keep the
  /// enclosing zone's.
  final FaithTradition? tradition;

  /// Opens the learning page's videos at the learner's level instead of a
  /// search: 语言学习 finds videos by language and level there.
  final bool opensLearning;
}

/// Which interfaces a sub-category is offered to (see [ExploreSub.shownIn]).
enum SubAudience {
  all,

  /// Chinese interfaces only: news, music and cartoons of China, which
  /// mean little to most readers of other languages.
  chinese,

  /// Every interface but a Chinese one, which has [chinese] instead: the
  /// news of the reader's own country.
  local,
}

/// The search of [SubAudience.local]'s news: the country's English name
/// with "news", which is put into the search language like any zone's
/// words; [fallback] (YouTube's own idea of where the reader is) when no
/// country is known.
String localNewsQuery(String? gl, String fallback) {
  if (gl == null || gl.isEmpty) return fallback;
  final region = ExploreRegion.values.where((r) => r.gl == gl).firstOrNull;
  return region == null ? fallback : '${region.englishName} news';
}

/// One explore zone, as Bilibili's 分区: what it is called, the search
/// behind it and its sub-categories.
class ExploreTopic {
  const ExploreTopic(this._label, this.icon, this.query,
      {this.subs = const [], this.custom = false, this.opens, this.mix = false, this.tradition});
  final String _label;

  /// The faith tradition its videos must belong to (see [FaithTradition]).
  final FaithTradition? tradition;

  /// The name shown; a user's own is shown as typed.
  String get label => custom ? _label : tr(_label);
  final IconData icon;
  final String query;
  final List<ExploreSub> subs;

  /// Added by the user; it can be removed.
  final bool custom;

  /// A zone that leads to another part of the page, as 宗教信仰 leads to
  /// the tabs of 宗教与信仰, rather than searching itself.
  final ExploreSection? opens;

  /// 全部: a mix of the other zones, with one of the history's interests
  /// when there is a history, rather than a search of its own.
  final bool mix;

  /// [subs] offered to an interface in the language shown now.
  List<ExploreSub> get shownSubs {
    final language = currentLanguage;
    return [
      for (final s in subs)
        if (s.shownIn(language)) s
    ];
  }

  /// Names the zone in the saved order and hidden lists; custom zones as
  /// `custom:<label>`.
  String get key => custom ? 'custom:$_label' : _label;
}

/// The zone keys saved before the interface was written in English, which
/// named zones by their simplified Chinese name, and the keys of the same
/// zones now, so a saved order and hidden list keep working.
const legacyTopicKeys = {
  '全部': 'All',
  '知识教育': 'Education',
  '科技数码': 'Tech & gadgets',
  '人工智能': 'Artificial intelligence',
  '编程开发': 'Programming',
  '游戏': 'Gaming',
  '音乐舞蹈': 'Music & dance',
  '影视动漫': 'Film, TV & anime',
  '新闻时事': 'News & current affairs',
  '播客访谈': 'Podcast interviews',
  '宗教信仰': 'Religion & faith',
  '科学探索': 'Science',
  '财经商业': 'Finance & business',
  '体育健身': 'Sports & fitness',
  '汽车交通': 'Cars & transport',
  '美食旅行': 'Food & travel',
  '娱乐生活': 'Entertainment & lifestyle',
  '艺术创作': 'Art & creativity',
  '健康生活': 'Healthy living',
  '自然户外': 'Nature & outdoors',
  '游戏直播': 'Gaming live streams',
  '电竞赛事': 'Esports',
  '音乐现场': 'Live music',
  '聊天互动': 'Chat & interaction',
  '虚拟主播': 'VTubers',
  '体育赛事': 'Sports events',
  '新闻现场': 'On the scene',
  '科技活动': 'Tech & development',
  'Tech events': 'Tech & development',
  '学习工作': 'Study & work',
  '户外实况': 'Outdoor live',
  '电台助眠': '24/7 live',
  '自然实况': '24/7 live',
  'Radio for sleep': '24/7 live',
  'Nature footage': '24/7 live',
  '基督宗教': 'Christianity',
  '伊斯兰教': 'Islam',
  '佛教': 'Buddhism',
  '道教与中国传统信仰': 'Taoism & Chinese religion',
  '印度教': 'Hinduism',
  '犹太教': 'Judaism',
  '其他宗教': 'Other religions',
  '精选专题': 'Featured',
  '宗教历史': 'Religious history',
  '宗教哲学': 'Philosophy of religion',
  '比较宗教学': 'Comparative religion',
  '经典研究': 'Scripture study',
  '宗教与社会': 'Religion and society',
  '无神论与宗教批评': 'Atheism and critique',
  '宗教对话': 'Dialogue',
  '宗教艺术': 'Sacred art',
  '宗教建筑': 'Religious architecture',
  '宗教纪录片': 'Documentaries',
  '宗教音乐': 'Sacred music',
  '节日与习俗': 'Festivals & customs',
  '世界宗教文化': 'Faith around the world',
  '宗教礼仪': 'Liturgy',
  '祈祷与冥想': 'Prayer & meditation',
  '宗教讲道': 'Sermons',
  '宗教教育': 'Religious education',
  '宗教新闻': 'Religion news',
  '宗教节庆': 'Religious festivals',
  '圣地实况': 'Holy places live',
  '宗教电台': 'Religious radio',
};

/// A category the user added: its name, the words searched for, and which
/// half of the explore page it belongs to.
class CustomTopic {
  const CustomTopic(this.label, this.query, this.section);
  final String label;
  final String query;
  final ExploreSection section;

  ExploreTopic get topic => ExploreTopic(label, AppIcons.bookmarkSimple, query, custom: true);

  Map<String, dynamic> toJson() => {'label': label, 'query': query, 'section': section.name};

  static CustomTopic? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final label = raw['label']?.toString().trim() ?? '';
    final query = raw['query']?.toString().trim() ?? '';
    if (label.isEmpty || query.isEmpty) return null;
    final section = ExploreSection.values.where((s) => s.name == raw['section']).firstOrNull ??
        ExploreSection.popular;
    return CustomTopic(label, query, section);
  }
}

/// Video zones, each with about 8-14 sub-categories of one level, the most
/// watched first. Searches mix Chinese and English words so that YouTube's
/// videos from other countries come up too.
final popularTopics = <ExploreTopic>[
  ExploreTopic('All', AppIcons.squaresFour, '', mix: true),
  ExploreTopic('Education', AppIcons.graduationCap, '知识 科普', subs: [
    const ExploreSub('Popular science', '科普'),
    const ExploreSub('History', '历史 纪录片'),
    const ExploreSub('University courses', '大学 公开课 lecture'),
    const ExploreSub('Language learning', '语言学习 英语 日语', opensLearning: true),
    const ExploreSub('Math', '数学 讲解'),
    const ExploreSub('Philosophy', '哲学 philosophy'),
    const ExploreSub('Geography', '地理 geography explained'),
    const ExploreSub('Study methods', '学习方法 study tips'),
    const ExploreSub('Workplace skills', '职场技能 career skills'),
    const ExploreSub("Children's education", '儿童教育 kids learning'),
  ]),
  const ExploreTopic('Tech & gadgets', AppIcons.cpuFill, '科技 数码 评测', subs: [
    ExploreSub('Tech reviews', '数码 开箱 评测'),
    ExploreSub('Phones', '手机 评测'),
    ExploreSub('PC hardware', '电脑硬件 显卡 CPU'),
    ExploreSub('Laptops & tablets', '笔记本 平板 laptop tablet review'),
    ExploreSub('Headphones & speakers', '耳机 音响 headphones review'),
    ExploreSub('Smart home', '智能家居 smart home'),
    ExploreSub('Tech news', '科技新闻 tech news'),
    ExploreSub('Product launches', '新品发布会 keynote'),
    ExploreSub('Operating system', 'Windows Linux macOS 操作系统'),
    ExploreSub('Cybersecurity', '网络安全 cybersecurity'),
  ]),
  const ExploreTopic('Artificial intelligence', AppIcons.sparkleFill, 'AI 人工智能', subs: [
    ExploreSub('AI news', 'AI 新闻 AI news'),
    ExploreSub('AI models', 'AI 大模型 LLM'),
    ExploreSub('AI tools', 'AI 工具 教程'),
    ExploreSub('AI programming', 'AI 编程 AI coding Cursor'),
    ExploreSub('AI art videos', 'AI 绘画 AI video generation'),
    ExploreSub('Machine learning', '机器学习 深度学习 machine learning'),
    ExploreSub('Paper explanations', 'AI 论文解读 paper explained'),
    ExploreSub('Robotics', '机器人 robotics'),
    ExploreSub('Self-driving', '自动驾驶 autonomous driving'),
  ]),
  ExploreTopic('Programming', AppIcons.code, '编程 教程', subs: [
    const ExploreSub('Programming basics', '编程入门 教程 beginner'),
    const ExploreSub('Python', 'Python 教程'),
    const ExploreSub('Front-end development', 'JavaScript 前端 frontend'),
    const ExploreSub('Back-end development', '后端 backend Java Go'),
    const ExploreSub('Rust', 'Rust 编程'),
    const ExploreSub('C / C++', 'C++ 编程 教程'),
    const ExploreSub('Mobile development', 'Android iOS Flutter 开发'),
    const ExploreSub('Algorithms', '算法 数据结构 LeetCode'),
    const ExploreSub('Cloud & DevOps', '云计算 DevOps Docker'),
    const ExploreSub('Open source projects', '开源项目 GitHub'),
    const ExploreSub('Software development', '软件开发 software engineering'),
  ]),
  ExploreTopic('Gaming', AppIcons.gameController, '游戏', subs: [
    const ExploreSub("Let's plays", '游戏实况'),
    const ExploreSub('Gaming news', '游戏新闻 game news'),
    const ExploreSub('Reviews', '游戏评测'),
    const ExploreSub('Guides', '游戏攻略'),
    const ExploreSub('Indie games', '独立游戏 indie game'),
    const ExploreSub('Mobile games', '手游 mobile game'),
    const ExploreSub('Console gaming', '主机游戏 PS5 Switch'),
    const ExploreSub('Minecraft', '我的世界 Minecraft'),
    const ExploreSub('Esports', '电竞 esports'),
    const ExploreSub('Speedruns', '速通 speedrun'),
  ]),
  const ExploreTopic('Music & dance', AppIcons.musicNoteFill, '音乐', subs: [
    ExploreSub('MV', 'MV 官方'),
    ExploreSub('Live performances', '现场 live concert'),
    ExploreSub('Chinese pop', '华语流行 C-pop', audience: SubAudience.chinese),
    ExploreSub('Western pop', '欧美流行 pop music'),
    ExploreSub('Japanese & Korean music', 'J-pop K-pop 日韩'),
    ExploreSub('Rock & metal', '摇滚 rock metal'),
    ExploreSub('Rap', '说唱 hip hop rap'),
    ExploreSub('Jazz', 'jazz 爵士乐'),
    ExploreSub('Electronic music', '电子音乐 EDM'),
    ExploreSub('Classical music', '古典音乐 classical music'),
    ExploreSub('Instruments', '乐器 演奏'),
    ExploreSub('Covers', '翻唱 cover'),
    ExploreSub('Dance', '舞蹈 dance'),
  ]),
  const ExploreTopic('Film, TV & anime', AppIcons.filmSlateFill, '电影 动画', subs: [
    ExploreSub('Movies', '电影 movie'),
    ExploreSub('Film commentary', '电影解说 movie recap'),
    ExploreSub('TV series', '电视剧'),
    ExploreSub('US TV shows', '美剧 TV series'),
    ExploreSub('Korean & Japanese dramas', '韩剧 日剧'),
    ExploreSub('Animation', '动画 动漫 anime'),
    ExploreSub('Chinese animation', '国漫 国产动画', audience: SubAudience.chinese),
    ExploreSub('Comics', '漫画 manga'),
    ExploreSub('Film reviews', '影评'),
    ExploreSub('Trailers', '预告片 trailer'),
    ExploreSub('Behind the scenes', '幕后花絮 behind the scenes'),
  ]),
  ExploreTopic('News & current affairs', AppIcons.newspaper, '新闻', subs: [
    const ExploreSub('World news', '国际新闻'),
    const ExploreSub('Trending topics', '社会热点'),
    const ExploreSub('Commentary', '时事评论'),
    const ExploreSub('China news', '中国新闻', audience: SubAudience.chinese),
    const ExploreSub('HK & Taiwan news', '香港 台湾 新闻', audience: SubAudience.chinese),
    const ExploreSub('Local news', '本地新闻', audience: SubAudience.local),
    const ExploreSub('Politics', '政治 politics'),
    const ExploreSub('War & conflict', '战争 冲突 conflict news'),
    const ExploreSub('Investigative reporting', '调查报道 investigative journalism'),
    const ExploreSub('News documentaries', '新闻纪录 news documentary'),
  ]),
  ExploreTopic('Podcast interviews', AppIcons.microphoneStage, '播客 访谈', subs: [
    const ExploreSub('In-depth conversations', '深度对谈 podcast'),
    const ExploreSub('Interviews', '人物专访 interview'),
    const ExploreSub('Stand-up comedy', '脱口秀 talk show'),
    const ExploreSub('Roundtable talk', '圆桌 讨论 roundtable'),
    const ExploreSub('Book reviews', '读书 书评 book review'),
    const ExploreSub('Business podcasts', '商业 播客 business podcast'),
    const ExploreSub('Tech podcasts', '科技 播客 tech podcast'),
    const ExploreSub('History & humanities', '历史 人文 播客 history podcast'),
    const ExploreSub('Debate', '辩论 debate'),
  ]),
  ExploreTopic('Religion & faith', AppIcons.church, '宗教 信仰', opens: ExploreSection.faith),
  ExploreTopic('Academia', AppIcons.graduationCap, '学术 讲座 lecture',
      opens: ExploreSection.humanities),
  ExploreTopic('Science', AppIcons.flask, '科学', subs: [
    const ExploreSub('Universe', '宇宙 天文'),
    const ExploreSub('Physics', '物理'),
    const ExploreSub('Biology', '生物'),
    const ExploreSub('Chemistry', '化学 实验'),
    const ExploreSub('Earth science', '地球科学 地质 气候'),
    const ExploreSub('Engineering', '工程 engineering'),
    const ExploreSub('Science experiments', '科学实验 experiment'),
    const ExploreSub('Cutting-edge tech', '前沿科技 量子 quantum'),
    const ExploreSub('Energy', '能源 核聚变 energy'),
    const ExploreSub('Paleontology', '古生物 恐龙 paleontology'),
  ]),
  ExploreTopic('Finance & business', AppIcons.chartLine, '财经', subs: [
    const ExploreSub('Financial news', '财经新闻 markets'),
    const ExploreSub('Economics', '经济 分析'),
    const ExploreSub('Stocks', '股票 美股 stock'),
    const ExploreSub('Investing', '投资 理财'),
    const ExploreSub('Personal finance', '个人理财 personal finance'),
    const ExploreSub('Cryptocurrency', '加密货币 比特币 crypto'),
    const ExploreSub('Real estate', '房地产 楼市'),
    const ExploreSub('Business analysis', '商业分析 案例'),
    const ExploreSub('Entrepreneurship', '创业'),
    const ExploreSub('Marketing', '营销 品牌 marketing'),
  ]),
  ExploreTopic('Sports & fitness', AppIcons.soccerBall, '体育', subs: [
    const ExploreSub('Football', '足球'),
    const ExploreSub('Basketball', '篮球 NBA'),
    const ExploreSub('Match highlights', '赛事集锦 highlights'),
    const ExploreSub('Tennis', '网球 tennis'),
    const ExploreSub('Table tennis badminton', '乒乓球 羽毛球'),
    const ExploreSub('Baseball & football', '棒球 橄榄球 MLB NFL'),
    const ExploreSub('Combat sports', '格斗 UFC 拳击'),
    const ExploreSub('Motorsport', '赛车 F1'),
    const ExploreSub('Fitness', '健身 训练 workout'),
    const ExploreSub('Running', '跑步 马拉松 running'),
    const ExploreSub('Extreme sports', '极限运动 滑雪 冲浪'),
  ]),
  ExploreTopic('Cars & transport', AppIcons.car, '汽车', subs: [
    const ExploreSub('Car reviews', '汽车评测'),
    const ExploreSub('Electric vehicles', '电动车 EV'),
    const ExploreSub('Car buying guide', '购车 选车 buying guide'),
    const ExploreSub('Supercars & luxury cars', '超跑 豪车 supercar'),
    const ExploreSub('Modifications', '改装 tuning'),
    const ExploreSub('Car repair', '汽车维修 保养 DIY'),
    const ExploreSub('Motorcycles', '摩托车 motorcycle'),
    const ExploreSub('Aviation', '航空 飞机'),
    const ExploreSub('Railways', '铁路 火车'),
    const ExploreSub('Urban transport', '地铁 公交 subway'),
    const ExploreSub('Ships', '船舶 轮船 ship'),
  ]),
  ExploreTopic('Food & travel', AppIcons.forkKnife, '美食 旅行', subs: [
    const ExploreSub('Cooking', '烹饪 做菜'),
    const ExploreSub('Baking', '烘焙 baking'),
    const ExploreSub('Shop visits', '探店 美食'),
    const ExploreSub('Street food', '街头小吃 street food'),
    const ExploreSub('World cuisine', '各国美食 food around the world'),
    const ExploreSub('Coffee & tea', '咖啡 茶 coffee tea'),
    const ExploreSub('Travel', '旅行 vlog'),
    const ExploreSub('Travel guides', '旅行攻略 travel guide'),
    const ExploreSub('Urban exploration', '城市漫步 walking tour'),
    const ExploreSub('Road trips', '自驾游 road trip'),
    const ExploreSub('Hotel reviews', '酒店 体验 hotel review'),
  ]),
  ExploreTopic('Entertainment & lifestyle', AppIcons.smiley, '生活 vlog', subs: [
    const ExploreSub('Vlog', 'vlog 日常'),
    const ExploreSub('Comedy', '搞笑'),
    const ExploreSub('Variety shows', '综艺 variety show'),
    const ExploreSub('Challenges', '挑战 challenge'),
    const ExploreSub('Pets', '宠物 猫 狗'),
    const ExploreSub('Celebrity entertainment', '明星 娱乐 celebrity'),
    const ExploreSub('Fashion & beauty', '穿搭 美妆 fashion beauty'),
    const ExploreSub('Home renovation', '家居 装修 home'),
    const ExploreSub('Parenting', '育儿 亲子 parenting'),
    const ExploreSub('Product recommendations', '好物分享 haul'),
    const ExploreSub('Relationships & emotions', '情感 恋爱'),
  ]),
  ExploreTopic('Art & creativity', AppIcons.paintBrush, '艺术 创作', subs: [
    const ExploreSub('Photography', '摄影 教程'),
    const ExploreSub('Painting', '绘画 插画 drawing'),
    const ExploreSub('Design', '设计 design'),
    const ExploreSub('Video editing', '视频剪辑 Premiere'),
    const ExploreSub('3D modeling', '3D 建模 Blender'),
    const ExploreSub('Crafts', '手工 DIY'),
    const ExploreSub('Woodworking', '木工 woodworking'),
    const ExploreSub('Calligraphy', '书法 calligraphy'),
    const ExploreSub('Architecture', '建筑 architecture'),
    const ExploreSub('Art history', '艺术史 美术馆 museum'),
    const ExploreSub('Writing', '写作 writing'),
  ]),
  const ExploreTopic('Healthy living', AppIcons.heartFill, '健康', subs: [
    ExploreSub('Medical science', '医学科普'),
    ExploreSub('Psychology', '心理学 心理健康'),
    ExploreSub('Nutrition', '营养 饮食'),
    ExploreSub('Weight loss', '减肥 weight loss'),
    ExploreSub('Sleep', '睡眠 sleep'),
    ExploreSub('Traditional Chinese medicine', '中医 养生'),
    ExploreSub('Meditation', '冥想 正念 meditation'),
    ExploreSub('Disease prevention', '疾病 症状 预防'),
    ExploreSub('Rehab & physiotherapy', '康复 理疗 rehab'),
    ExploreSub('Lifestyle', '生活方式 lifestyle'),
  ]),
  ExploreTopic('Nature & outdoors', AppIcons.tree, '自然 纪录片', subs: [
    const ExploreSub('Animals', '动物 纪录片'),
    const ExploreSub('Ocean', '海洋 ocean'),
    const ExploreSub('Ecology', '生态 环境'),
    const ExploreSub('Scenery', '风光 4K nature scenery'),
    const ExploreSub('Camping', '露营 camping'),
    const ExploreSub('Hiking', '徒步 hiking'),
    const ExploreSub('Mountaineering', '登山 mountaineering'),
    const ExploreSub('Survival', '荒野求生 survival'),
    const ExploreSub('Fishing', '钓鱼 fishing'),
    const ExploreSub('Cycling', '骑行 cycling'),
    const ExploreSub('Gardening', '园艺 gardening'),
    const ExploreSub('Rural life', '田园 乡村 farm'),
  ]),
];

/// Live zones, streams that are on now; about 6-10 sub-categories each, as
/// fewer streams are on at a time.
final liveTopics = <ExploreTopic>[
  ExploreTopic('All', AppIcons.squaresFour, '', mix: true),
  ExploreTopic('Gaming live streams', AppIcons.gameController, '游戏 直播', subs: [
    const ExploreSub("Let's plays", 'gameplay live'),
    const ExploreSub('Single-player games', '单机游戏 直播'),
    const ExploreSub('Online games', '网游 MMO 直播'),
    const ExploreSub('Mobile games', '手游 直播'),
    const ExploreSub('FPS shooter', 'FPS live Valorant CS2'),
    const ExploreSub('MOBA', 'MOBA live LOL Dota'),
    const ExploreSub('Minecraft', 'Minecraft live'),
    const ExploreSub('Console gaming', 'console gaming live'),
    const ExploreSub('Speedruns', 'speedrun live'),
  ]),
  const ExploreTopic('Chat & interaction', AppIcons.chatsFill, '聊天 直播', subs: [
    ExploreSub('Chat', '聊天 直播 just chatting'),
    ExploreSub('Q&A', 'Q&A live'),
    ExploreSub('Talk shows', 'talk show live'),
    ExploreSub('Stand-up comedy', 'stand-up comedy live'),
    ExploreSub('Phone calls', 'call-in show live'),
    ExploreSub('Podcasts', 'podcast live'),
  ]),
  const ExploreTopic('Live music', AppIcons.musicNoteFill, '音乐 直播', subs: [
    ExploreSub('Concerts', 'concert live'),
    ExploreSub('Music festivals', 'music festival live'),
    ExploreSub('Singing streams', '唱歌 直播 singing live'),
    ExploreSub('Instrumental performance', '乐器 直播'),
    ExploreSub('DJ', 'DJ set live'),
    ExploreSub('Classical concerts', 'classical concert live'),
    ExploreSub('Street performances', 'busking 街头艺人 live'),
    ExploreSub('Song requests', '点歌 直播'),
  ]),
  ExploreTopic('Esports', AppIcons.trophy, 'esports live', subs: [
    const ExploreSub('Pro esports', '电竞 比赛 esports tournament live'),
    const ExploreSub('Match commentary', '电竞 解说 直播'),
    const ExploreSub('League of Legends', 'LoL Esports LCK LPL live'),
    const ExploreSub('Valorant CS2', 'Valorant CS2 tournament live'),
    const ExploreSub('Dota 2', 'Dota 2 tournament live'),
    const ExploreSub('Fighting games', 'fighting game tournament EVO live'),
    const ExploreSub('Mobile esports', '手游 电竞 比赛 live'),
  ]),
  ExploreTopic('Sports events', AppIcons.soccerBall, '体育 直播', subs: [
    const ExploreSub('Live sports', 'sports live'),
    const ExploreSub('Football', '足球 直播 football live'),
    const ExploreSub('Basketball', '篮球 NBA live'),
    const ExploreSub('Baseball', '棒球 MLB live'),
    const ExploreSub('Tennis', '网球 tennis live'),
    const ExploreSub('Motorsport', 'F1 racing live'),
    const ExploreSub('Combat sports', 'UFC boxing live'),
    const ExploreSub('Match commentary', '赛事 评论 直播'),
    const ExploreSub('Pre-game shows', 'pre-game show live'),
  ]),
  ExploreTopic('On the scene', AppIcons.newspaper, 'news live', subs: [
    const ExploreSub('Live news', '新闻 直播'),
    const ExploreSub('World news', 'world news live'),
    const ExploreSub('Major events', 'breaking news live'),
    const ExploreSub('Politics & parliament', '议会 国会 parliament live'),
    const ExploreSub('Financial markets', '财经 盘面 markets live'),
    const ExploreSub('Launch events', '新闻发布会 直播'),
    const ExploreSub('Weather disasters', 'weather severe live'),
  ]),
  ExploreTopic('VTubers', AppIcons.scanSmiley, 'vtuber', subs: [
    const ExploreSub('VTuber', 'vtuber live'),
    const ExploreSub('Hololive NIJISANJI', 'hololive nijisanji live'),
    const ExploreSub('Chinese VTubers', '虚拟主播 直播', audience: SubAudience.chinese),
    const ExploreSub('Singing streams', '歌回 vtuber singing'),
    const ExploreSub('Gaming VTubers', 'vtuber gaming live'),
    const ExploreSub('Virtual concerts', 'virtual concert live'),
    const ExploreSub('Virtual radio', 'vtuber radio'),
  ]),
  ExploreTopic('Lifestyle & fashion', AppIcons.smiley, '生活 直播 lifestyle live', subs: [
    const ExploreSub('Daily life', '日常 生活 直播 daily life live'),
    const ExploreSub('Fashion & beauty', 'makeup fashion 穿搭 美妆 live'),
    const ExploreSub('Home renovation', 'home decor 家居 live'),
    const ExploreSub('Pets', 'pets 宠物 live'),
    const ExploreSub('Vlogs', 'vlog live'),
    const ExploreSub('Shopping', 'shopping haul live'),
  ]),
  ExploreTopic('Food & cooking', AppIcons.forkKnife, '美食 直播 cooking live', subs: [
    const ExploreSub('Cooking', 'home cooking 家常菜 live'),
    const ExploreSub('Baking', 'baking 烘焙 live'),
    const ExploreSub('Restaurant kitchens', 'restaurant kitchen live'),
    const ExploreSub('Street food', 'street food live'),
    const ExploreSub('Mukbang', 'mukbang live'),
    const ExploreSub('Coffee', 'coffee barista live'),
  ]),
  ExploreTopic('Art & creativity', AppIcons.paintBrush, '绘画 创作 直播 art live', subs: [
    const ExploreSub('Painting', 'drawing painting 绘画 live'),
    const ExploreSub('Design', 'design live'),
    const ExploreSub('3D modeling', 'blender 3D modeling live'),
    const ExploreSub('Crafts', 'crafts 手工 live'),
    const ExploreSub('Music production', 'music production live'),
    const ExploreSub('Woodworking', 'woodworking live'),
  ]),
  const ExploreTopic('Study & work', AppIcons.bookOpenFill, 'study with me live', subs: [
    ExploreSub('Study with me', 'study with me live'),
    ExploreSub('Work-with-me streams', 'work with me pomodoro live'),
    ExploreSub('Coding streams', 'live coding'),
    ExploreSub('Online classes', '线上课堂 直播'),
    ExploreSub('Open courses', 'lecture 公开课 live'),
    ExploreSub('Language learning', 'language learning live'),
    ExploreSub('Creative process', 'drawing 绘画 创作 live'),
  ]),
  const ExploreTopic('Tech & development', AppIcons.cpuFill, '科技 直播 tech live', subs: [
    ExploreSub('Product launches', 'launch event live'),
    ExploreSub('Developer conferences', 'developer conference keynote live'),
    ExploreSub('Trade shows', 'CES MWC expo live'),
    ExploreSub('AI conference', 'AI summit keynote live'),
    ExploreSub('Tech talks', 'tech talk live'),
    ExploreSub('Security conferences', 'security conference live'),
    ExploreSub('Unboxing & reviews', 'unboxing review live'),
    ExploreSub('Coding streams', 'live coding programming'),
    ExploreSub('Open source projects', 'open source development live'),
    ExploreSub('PC hardware', 'hardware build electronics live'),
  ]),
  ExploreTopic('Outdoor live', AppIcons.mountains, '户外 直播', subs: [
    const ExploreSub('IRL streams', 'IRL 直播'),
    const ExploreSub('Travel live streams', 'travel live'),
    const ExploreSub('Street walks', 'walking live'),
    const ExploreSub('Hiking & mountaineering', 'hiking live'),
    const ExploreSub('Camping', 'camping live'),
    const ExploreSub('Fishing', 'fishing live'),
    const ExploreSub('Cycling', 'cycling live'),
    const ExploreSub('Festivals', 'festival parade live'),
  ]),
  ExploreTopic('Finance & business', AppIcons.chartLine, '财经 直播 finance live', subs: [
    const ExploreSub('Financial markets', 'stock market 股市 live'),
    const ExploreSub('Economics', 'economy analysis live'),
    const ExploreSub('Interviews', 'business interview live'),
    const ExploreSub('Live trading', 'day trading live'),
    const ExploreSub('Investing', 'investing 投资 live'),
    const ExploreSub('Entrepreneurship', 'startup entrepreneur live'),
  ]),
  const ExploreTopic('Health & fitness', AppIcons.heartFill, '健身 直播 fitness live', subs: [
    ExploreSub('Fitness', 'workout 健身 live'),
    ExploreSub('Yoga & meditation', 'yoga live'),
    ExploreSub('Sports coaching', 'sports training coaching live'),
    ExploreSub('Health talks', 'health talk live'),
    ExploreSub('Running', 'running marathon live'),
    ExploreSub('Dance workouts', 'dance workout live'),
  ]),
  ExploreTopic('Religion & faith', AppIcons.church, '宗教 直播', opens: ExploreSection.faithLive),
  ExploreTopic('Academia', AppIcons.graduationCap, '学术 直播 lecture live',
      opens: ExploreSection.academicLive),
  ExploreTopic('24/7 live', AppIcons.radio, '24/7 live', subs: [
    const ExploreSub('Radio for sleep', 'lofi radio 24/7', subs: [
      ExploreSub('Lo-Fi', 'lofi hip hop radio'),
      ExploreSub('24/7 music', '24/7 music live'),
      ExploreSub('ASMR', 'ASMR live'),
      ExploreSub('White noise', 'white noise live'),
      ExploreSub('Rain sounds', 'rain sounds live'),
      ExploreSub('Sleep music', 'sleep music live'),
      ExploreSub('Jazz radio', 'jazz radio 24/7'),
      ExploreSub('Classical radio', 'classical music radio 24/7'),
      ExploreSub('Meditation music', 'meditation music live'),
    ]),
    const ExploreSub('Nature footage', 'live cam 24/7', subs: [
      ExploreSub('Animal watching', 'animal live cam'),
      ExploreSub('Space live streams', 'space live ISS'),
      ExploreSub('City cams', 'city live cam'),
      ExploreSub('Birds', 'bird feeder live cam'),
      ExploreSub('Marine aquariums', 'aquarium ocean live cam'),
      ExploreSub('Railways', 'train cam railway live'),
      ExploreSub('Ports & ships', 'harbor ship cam live'),
      ExploreSub('Landscapes', 'scenic live cam 4K'),
      ExploreSub('Volcanoes & weather', 'volcano weather live cam'),
    ]),
  ]),
];

/// The built-in zones of [section], then the user's own.
List<ExploreTopic> exploreTopicsOf(ExploreSection section, [List<CustomTopic> custom = const []]) =>
    [
      ...switch (section) {
        ExploreSection.popular => popularTopics,
        ExploreSection.live => liveTopics,
        ExploreSection.faith => faithTraditionTopics,
        ExploreSection.faithStudy => faithStudyTopics,
        ExploreSection.faithArts => faithArtsTopics,
        ExploreSection.faithLive => faithLiveTopics,
        ExploreSection.humanities => humanitiesTopics,
        ExploreSection.socialSciences => socialScienceTopics,
        ExploreSection.naturalSciences => naturalScienceTopics,
        ExploreSection.engineering => engineeringTopics,
        ExploreSection.medicine => medicineTopics,
        ExploreSection.frontier => frontierTopics,
        ExploreSection.academicLive => academicLiveTopics,
      },
      for (final topic in custom)
        if (topic.section == section) topic.topic,
    ];

/// [topics] in the user's [order] (zone keys, the first ones pinned), with
/// [hidden] ones left out. Zones the order does not name keep their place
/// after the ones it does.
List<ExploreTopic> arrangeTopics(
    List<ExploreTopic> topics, List<String> order, Set<String> hidden) {
  final rank = {for (final (i, key) in order.indexed) key: i};
  final indexed = topics.indexed.toList()
    ..sort((a, b) {
      final ra = rank[a.$2.key];
      final rb = rank[b.$2.key];
      if (ra != null && rb != null) return ra.compareTo(rb);
      if (ra != null) return -1;
      if (rb != null) return 1;
      return a.$1.compareTo(b.$1);
    });
  final shown = [
    for (final (_, topic) in indexed)
      if (!hidden.contains(topic.key)) topic
  ];
  // Never leave the strip empty.
  return shown.isEmpty ? [indexed.first.$2] : shown;
}

/// How the explore page picks and orders a zone's videos.
enum ExploreMode {
  curated('Selected', live: false),
  forYou('For you', live: false),
  popular('Popular', live: false),
  latest('Latest', live: false),
  gems('Hidden gems', live: false),
  fresh('New creators', live: false),
  long('Long videos', live: false),
  liveViewers('Most watched', live: true),
  liveLatest('Just started', live: true),
  liveUpcoming('Upcoming', live: true),
  liveReplay('Replays', live: true);

  const ExploreMode(this._label, {required this.live});
  final String _label;
  String get label => tr(_label);
  final bool live;

  /// The modes [section] offers; 精选 is only for 宗教与信仰 and 学术.
  static List<ExploreMode> of(ExploreSection section) => values
      .where((m) => m.live == section.isLive && (m != curated || section.tabs != null))
      .toList();
  static ExploreMode defaultOf(ExploreSection section) => section.isLive
      ? liveViewers
      : section.tabs != null
          ? curated
          : popular;

  /// Whether the period chips apply: 热门 and 长视频 count views over a
  /// chosen period, all time unless picked otherwise.
  bool get hasPeriod => this == popular || this == long;

  /// Whether "before generative AI" applies: not to streams, nor to
  /// 新人新作, which is this week's videos.
  bool get hasBeforeAi => !live && this != fresh;

  /// Whether the list shows the most watched first: by views, or by
  /// people watching now for streams.
  bool get byViews => this == popular || this == long || this == liveViewers;
}

/// 冷门宝藏: videos of at least four minutes with at most this many views.
const gemMaxViews = 50000;

/// The day ChatGPT came out, as generated videos began to spread; the
/// "before generative AI" filters keep only videos published before it
/// (Wander's own is wander_store.rs `BEFORE_AI`).
final beforeGenerativeAi = DateTime.utc(2022, 11, 30);

/// What a search adds to its words to be answered only with videos
/// published before [beforeGenerativeAi]: YouTube bounds the search itself,
/// so a most-watched list is the most watched of those years rather than of
/// all time with the newer ones dropped afterwards.
const beforeAiOperator = 'before:2022-11-30';

/// Whether [item] was surely published on or after [beforeGenerativeAi].
/// A listing says only about when ("4 years ago"), read as the latest it
/// could be; the video may be up to one such unit older, so it is left out
/// only when even the earliest it could be is not before the day. Without a
/// date nothing is guessed: the search was bounded already. A list's time
/// cannot be told from an exact one, so each is read as about.
bool publishedAfterAi(VideoItem item) {
  final published = item.published;
  if (published == null) return false;
  final ago = DateTime.now().difference(published);
  // YouTube counts in the largest unit that fits: years past a year,
  // months past a month, and so on.
  final unit = ago >= const Duration(days: 365)
      ? const Duration(days: 365)
      : ago >= const Duration(days: 30)
          ? const Duration(days: 30)
          : ago >= const Duration(days: 7)
              ? const Duration(days: 7)
              : const Duration(days: 1);
  return !published.subtract(unit).isBefore(beforeGenerativeAi);
}

/// 新人新作: this week's videos of at least a minute with at most this many
/// views, from channels not followed or watched.
const freshMaxViews = 5000;

/// The periods popular videos can be counted over; [SearchUploadDate.any] is all time.
const explorePeriods = [
  SearchUploadDate.today,
  SearchUploadDate.week,
  SearchUploadDate.month,
  SearchUploadDate.year,
  SearchUploadDate.any
];

/// A choice of the explore page's time list: a [period] the most watched
/// are counted over, or only videos from before generative AI.
typedef ExploreWhen = ({SearchUploadDate period, bool beforeAi});

/// The time list of [mode]: its periods, if it counts over any, then
/// before generative AI, which bounds every period but all time, so the
/// two are one choice.
List<ExploreWhen> exploreWhens(ExploreMode mode) => [
      for (final period in mode.hasPeriod ? explorePeriods : const [SearchUploadDate.any])
        (period: period, beforeAi: false),
      if (mode.hasBeforeAi) (period: SearchUploadDate.any, beforeAi: true),
    ];

/// The upload periods 最新 asks for one after another. YouTube reads a
/// search's order by upload date no more, only its upload period, so the
/// newest are found by the period, a longer one once a shorter runs out,
/// and each page is ordered by date here.
const latestPeriods = [
  SearchUploadDate.today,
  SearchUploadDate.week,
  SearchUploadDate.month,
  SearchUploadDate.year
];

/// The periods 最新开播 asks for: a stream has no start time in a result,
/// so the live streams of the last hour are the ones that just started,
/// then today's.
const liveLatestPeriods = [SearchUploadDate.hour, SearchUploadDate.today];

/// The periods 直播回放 asks for: replays are a few among a period's
/// videos ("Streamed 4 hours ago"), today's first.
const replayPeriods = [SearchUploadDate.today, SearchUploadDate.week, SearchUploadDate.month];

/// The periods a zone shown by [mode] asks for one after another, a longer
/// one once a shorter runs out; [picked] alone where the mode has none of
/// its own or only videos from before generative AI are looked for.
List<SearchUploadDate> explorePeriodsOf(ExploreMode mode, SearchUploadDate picked,
        {bool beforeAi = false}) =>
    beforeAi
        ? [picked]
        : switch (mode) {
            ExploreMode.latest => latestPeriods,
            ExploreMode.liveLatest => liveLatestPeriods,
            ExploreMode.liveReplay => replayPeriods,
            _ => [picked],
          };

/// YouTube's `sp` for a zone shown by [mode]: the most viewed of [period]
/// (long videos too), the newest, the most relevant (of the year, or of all time for 精选;
/// ranked or filtered here afterwards), or live streams, the ones that
/// just started by their [period]. Search cannot ask for past streams, so
/// those come from a period's videos, kept here by their live status, and
/// it shows upcoming ones no more. [beforeAi] takes off the
/// periods a mode searches in: those years have none of their videos.
String exploreParams(
  ExploreMode mode, {
  SearchUploadDate period = SearchUploadDate.any,
  SearchDuration duration = SearchDuration.any,
  SearchQuality quality = SearchQuality.any,
  bool recent = false,
  bool beforeAi = false,
}) =>
    switch (mode) {
      // 前沿研究's 精选 is what is new: the most relevant of the past year.
      ExploreMode.curated => searchParams(
          type: SearchFilter.videos,
          date: recent && !beforeAi ? SearchUploadDate.year : SearchUploadDate.any,
          duration: duration,
          quality: quality)!,
      ExploreMode.popular => searchParams(
          type: SearchFilter.videos,
          sort: SearchSort.views,
          date: beforeAi ? SearchUploadDate.any : period,
          duration: duration,
          quality: quality)!,
      ExploreMode.latest => searchParams(
          type: SearchFilter.videos,
          sort: SearchSort.date,
          date: beforeAi ? SearchUploadDate.any : period,
          duration: duration,
          quality: quality)!,
      ExploreMode.forYou => searchParams(
          type: SearchFilter.videos,
          date: beforeAi ? SearchUploadDate.any : SearchUploadDate.month,
          duration: duration,
          quality: quality)!,
      ExploreMode.gems => searchParams(
          type: SearchFilter.videos,
          date: beforeAi ? SearchUploadDate.any : SearchUploadDate.year,
          duration: duration,
          quality: quality)!,
      ExploreMode.fresh => searchParams(
          type: SearchFilter.videos,
          date: SearchUploadDate.week,
          duration: duration,
          quality: quality)!,
      ExploreMode.long => searchParams(
          type: SearchFilter.videos,
          sort: SearchSort.views,
          date: beforeAi ? SearchUploadDate.any : period,
          duration: SearchDuration.long,
          quality: quality)!,
      ExploreMode.liveViewers =>
        searchParams(type: SearchFilter.live, sort: SearchSort.views, quality: quality)!,
      ExploreMode.liveLatest => searchParams(
          type: SearchFilter.live, sort: SearchSort.date, date: period, quality: quality)!,
      ExploreMode.liveReplay => searchParams(
          type: SearchFilter.videos, sort: SearchSort.date, date: period, quality: quality)!,
      ExploreMode.liveUpcoming =>
        searchParams(type: SearchFilter.videos, sort: SearchSort.date, quality: quality)!,
    };
