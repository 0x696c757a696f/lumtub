#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
    Es,
    Fr,
    De,
    It,
}

mod de;
mod es;
mod fr;
mod it;

impl Lang {
    pub const ALL: [Lang; 6] = [Lang::En, Lang::Es, Lang::Fr, Lang::De, Lang::It, Lang::Zh];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Zh => "zh-Hans",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::It => "it",
        }
    }

    /// The language a code like "de-AT" or "zh-CN" asks for, if the site has it.
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.to_lowercase();
        let base = code.split(['-', '_']).next().unwrap_or("");
        Lang::ALL
            .into_iter()
            .find(|l| l.code().split('-').next() == Some(base))
    }

    pub fn text(self) -> &'static Text {
        match self {
            Lang::En => &EN,
            Lang::Zh => &ZH,
            Lang::Es => &es::ES,
            Lang::Fr => &fr::FR,
            Lang::De => &de::DE,
            Lang::It => &it::IT,
        }
    }

    pub fn cjk(self) -> bool {
        self == Lang::Zh
    }

    /// The tagline split into the pieces that light up one by one.
    pub fn tagline_words(self) -> Vec<&'static str> {
        let t = self.text().tagline;
        if self.cjk() {
            t.split('|').collect()
        } else {
            t.split(' ').collect()
        }
    }
}

pub struct Highlight {
    pub title: &'static str,
    pub body: &'static str,
    pub shot: &'static str,
    pub alt: &'static str,
}

pub struct Feature {
    pub icon: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub struct Package {
    pub platform: &'static str,
    pub suffix: &'static str,
    pub label: &'static str,
    pub note: &'static str,
}

pub struct Mock {
    pub menus: [&'static str; 4],
    pub search: &'static str,
    pub nav: [&'static str; 6],
    pub for_you: &'static str,
    pub picked: &'static str,
    pub shuffle: &'static str,
    pub refresh: &'static str,
    pub chips: [&'static str; 6],
    pub videos: [(&'static str, &'static str, &'static str); 8],
    pub status: &'static str,
}

pub struct Learn {
    pub title: &'static str,
    pub lead: &'static str,
    pub demo_note: &'static str,
    pub shots_alt: &'static [&'static str],
    pub shots_note: &'static str,
    pub pack_title: &'static str,
    pub pack: [&'static str; 8],
    pub buy: &'static str,
    /// The same pack by card or PayPal, on Ko-fi.
    pub buy_card: &'static str,
    pub guide: &'static str,
    pub trial: &'static str,
    pub price: &'static str,
    pub fine: &'static str,
    pub free_title: &'static str,
    pub free: [&'static str; 5],
}

pub struct Text {
    pub title: &'static str,
    pub lang_name: &'static str,
    pub skip: &'static str,
    pub hero_alt: &'static str,
    pub menu: &'static str,
    pub nav: [&'static str; 6],
    pub nav_download: &'static str,
    pub hero_learn: &'static str,
    pub hero_title: [&'static str; 2],
    pub hero_body: &'static str,
    pub proof: [&'static str; 3],
    pub download_for: [&'static str; 5],
    pub other_systems: &'static str,
    pub mac_intel: &'static str,
    pub ios_note: &'static str,
    pub latest: &'static str,
    pub why_title: &'static str,
    pub why_lead: &'static str,
    pub highlights: [Highlight; 5],
    pub skin_mode: [&'static str; 3],
    pub skin_only: [&'static str; 2],
    pub skin_groups: [&'static str; 2],
    pub skin_loading: &'static str,
    pub skin_failed: &'static str,
    /// The link to the skin preview for skin makers.
    pub skin_make: &'static str,
    pub mock: Mock,
    pub tagline: &'static str,
    pub steps_title: &'static str,
    pub steps: [(&'static str, &'static str); 3],
    pub features_title: &'static str,
    pub learn: Learn,
    pub features: [Feature; 12],
    pub platforms_title: &'static str,
    pub platforms_body: &'static str,
    pub table_head: [&'static str; 2],
    pub packages: [Package; 14],
    pub install_notes: [(&'static str, &'static str); 5],
    pub altstore_label: &'static str,
    pub copy: &'static str,
    pub copied: &'static str,
    pub all_releases: &'static str,
    pub privacy_title: &'static str,
    pub privacy_body: &'static str,
    pub stays_title: &'static str,
    pub stays: [&'static str; 5],
    pub leaves_title: &'static str,
    pub leaves: [&'static str; 5],
    pub privacy_more: &'static str,
    pub faq_title: &'static str,
    pub faq: [(&'static str, &'static str); 13],
    pub final_title: &'static str,
    pub final_body: &'static str,
    pub support_title: &'static str,
    pub support_body: &'static str,
    pub sponsor: &'static str,
    pub afdian: &'static str,
    pub kofi: &'static str,
    pub support_eyebrow: &'static str,
    pub sponsor_note: &'static str,
    pub afdian_note: &'static str,
    pub kofi_note: &'static str,
    pub goals_label: &'static str,
    pub goals: [&'static str; 3],
    pub other_ways: &'static str,
    pub star: &'static str,
    pub footer: &'static str,
    pub footer_links: [&'static str; 4],
}

pub const ALTSTORE_SOURCE: &str =
    "https://github.com/0x696c757a696f/lumtub/releases/latest/download/altstore-source.json";

const PACKAGE_SUFFIXES: [(&str, &str); 14] = [
    ("Windows", "windows-x64-v3-setup.exe"),
    ("Windows", "windows-x64-setup.exe"),
    ("Windows", "windows-arm64-setup.exe"),
    ("macOS", "macos-arm64.dmg"),
    ("macOS", "macos-x64.dmg"),
    ("Linux", "linux-x64-v3.AppImage"),
    ("Linux", "linux-x64.AppImage"),
    ("Linux", "linux-arm64.AppImage"),
    ("Android", "android-arm64-v8a.apk"),
    ("Android", "android-armeabi-v7a.apk"),
    ("Android", "android-x86_64.apk"),
    ("iOS", "ios.ipa"),
    ("iOS", "ios-trollstore.tipa"),
    ("iOS", "altstore-source.json"),
];

const fn package(i: usize, label: &'static str, note: &'static str) -> Package {
    Package {
        platform: PACKAGE_SUFFIXES[i].0,
        suffix: PACKAGE_SUFFIXES[i].1,
        label,
        note,
    }
}

pub static EN: Text = Text {
    title: "Lumtub · Watch YouTube your way",
    lang_name: "English",
    hero_alt: "Lumtub playing a video, with Up next beside it",
    skip: "Skip to content",
    menu: "Menu",
    nav: ["Learn", "Features", "Download", "Privacy", "FAQ", "Support"],
    nav_download: "Download",
    hero_learn: "Learning Pack €12 · first 30 lookups free",
    hero_title: ["Watch YouTube", "your way"],
    hero_body: "Tired of ads, black-box feeds and sluggish browser playback? Lumtub is a free, open-source native client. No account needed to watch, with an optional Learning Pack for language learners.",
    proof: [
        "Windows, macOS, Linux, Android and iOS",
        "82 interface languages",
        "Open source, AGPL 3.0",
    ],
    download_for: [
        "Download for Windows",
        "Download for macOS",
        "Download for Linux",
        "Download for Android",
        "Download for iPhone",
    ],
    other_systems: "Other systems",
    mac_intel: "Intel Mac",
    ios_note: "iPhone and iPad are a preview: sideload the IPA with SideStore, AltStore or Sideloadly.",
    latest: "Version",
    why_title: "What makes Lumtub different",
    why_lead: "Five things the YouTube website won't do for you.",
    highlights: [
        Highlight {
            title: "Recommendations you can read and steer",
            body: "The For you feed is worked out on your computer from your own history. Every card says why it is there, and Not interested removes that reason instead of being ignored.",
            shot: "app/home.jpg",
            alt: "For you, with the reason under every video",
        },
        Highlight {
            title: "Native playback that suits your hardware",
            body: "Videos play through mpv, not a web page. Lumtub tests which codecs your graphics card really decodes and prefers those formats, up to 8K, so the fans stay quiet. Lives start at the live edge, above 1080p too.",
            shot: "app/theater.jpg",
            alt: "A video playing in theater mode",
        },
        Highlight {
            title: "Watch in any language",
            body: "The original audio plays first, never an AI dub YouTube picked for you, and a dub in your language is one click away. Show two subtitles at once, line by line, and translate titles, comments and chat.",
            shot: "app/subtitles.jpg",
            alt: "The original subtitle with a translation above it",
        },
        Highlight {
            title: "Live chat as bullet comments",
            body: "Chat and chat replays fly across the picture, Bilibili style, emoji included. Or keep the chat in a side panel that holds still while you read.",
            shot: "app/danmaku.jpg",
            alt: "Live chat flying across a live stream",
        },
        Highlight {
            title: "36 skins and 10 color schemes",
            body: "Skins change the whole look, from Y2K gloss and Frutiger Aero scenes to one bit pixels, with their own title bar and menu bar if you like. Twelve new ones, from Star Atlas and Obsidian Glass to Clay and Neo-Brutal, each have a light and a dark side. Try them right here: the window below is drawn live from the same skin files the app reads.",
            shot: "skin-aero.png",
            alt: "The home page in the Bubble Gel skin",
        },
    ],
    skin_mode: ["Light or dark", "Light", "Dark"],
    skin_only: ["This skin is light only", "This skin is dark only"],
    skin_groups: ["Skins", "Color schemes"],
    skin_loading: "Loading the skin…",
    skin_failed: "This skin could not be loaded.",
    skin_make: "Making a skin? Try yours in the skin preview",
    mock: Mock {
        menus: ["File", "View", "Tools", "Help"],
        search: "Search YouTube, or paste a video link",
        nav: [
            "Home",
            "Explore",
            "Subscriptions",
            "History",
            "Playlists",
            "Downloads",
        ],
        for_you: "For you",
        picked: "Picked on this device from what you watch",
        shuffle: "Shuffle",
        refresh: "Refresh",
        chips: ["All", "Science", "Music", "Cooking", "Travel", "Live"],
        videos: [
            (
                "How bees build a perfect hexagon",
                "Small Wonders",
                "Because you watched nature videos",
            ),
            (
                "A slow train through the northern lakes",
                "Window Seat",
                "New from a channel you follow",
            ),
            (
                "Jazz piano for a rainy afternoon",
                "Blue Room Sessions",
                "Popular with people like you",
            ),
            (
                "Folding 1000 paper cranes in one week",
                "Paper & Patience",
                "Something new to explore",
            ),
            (
                "Why the sky turns orange at sunset",
                "Curious Minutes",
                "Because you watched physics",
            ),
            (
                "Street food night market, full tour",
                "Hungry Atlas",
                "New from a channel you follow",
            ),
            (
                "Building a tiny cabin by hand",
                "Timber Diaries",
                "Popular this week",
            ),
            (
                "Beginner watercolour: a misty forest",
                "Studio Lumen",
                "Something new to explore",
            ),
        ],
        status: "libmpv ready  ·  hardware decoding on",
    },
    tagline: "Your feed, your languages, your hardware. Nothing on YouTube decides for you.",
    steps_title: "Up and running in a minute",
    steps: [
        (
            "Download and open",
            "Pick the package for your system. The first start fetches yt-dlp and the player, then Lumtub keeps them up to date.",
        ),
        (
            "Bring your channels",
            "Import your follow list from NewPipe, FreeTube, Google Takeout or OPML, or follow channels as you go. No sign in needed.",
        ),
        (
            "Watch your way",
            "The For you feed learns from what you watch on this computer. Choose a skin, subtitles and quality once and Lumtub remembers.",
        ),
    ],
    features_title: "Everything else you'd expect, and more",
    learn: Learn {
        title: "Learn languages from the videos you already love",
        lead: "No more pausing to copy a word into a dictionary. Click a word in the subtitles, see what it means, hear it, save it with its sentence and review it later with the line from the video. Offline dictionaries, one payment.",
        demo_note: "A real recording of Lumtub with sound, 45 seconds. Not a mock-up.",
        shots_alt: &[
            "Click any word in the subtitles: reading, meaning and the original line, saved in one click",
            "Kana above every kanji, in the video and in the transcript",
            "Looking up a French word in a French video",
            "Study mode: four steps per section of a video",
            "Vocabulary book: every word keeps its sentence, the video and the timestamp",
            "Review card that plays the real line from the video",
        ],
        shots_note: "Real screenshots with real YouTube videos, English interface.",
        pack_title: "Learning Pack",
        pack: [
            "Click a word for its meaning. Dictionaries download once and then work offline: Chinese, English, Japanese and Korean; Spanish, French, German, Italian and Russian in beta.",
            "Pinyin, kana and Korean romanization above the line.",
            "Words above your level are highlighted, so you only stop for new ones.",
            "Before you start a video, see how much of it you already know.",
            "Words read aloud, and every saved word keeps the original line's audio.",
            "A vocabulary book with the sentence and the moment in the video. Send it to Anki in one click, or export CSV.",
            "Review with spaced repetition, using the line from the video.",
            "Study one video in four steps: listen blind, read along, shadow the hard lines, listen again.",
        ],
        buy: "Buy on 爱发电 · ¥69",
        buy_card: "Buy with card or PayPal · €12",
        guide: "Install guide and refunds",
        trial: "Try it first: your first 30 word lookups have everything switched on, no account needed. After that, without the pack, 3 lookups a day.",
        price: "Early bird €12 until 3 January 2027, then €16. Paid once, no subscription: by card or PayPal on Ko-fi, or in China with Alipay or WeChat Pay on 爱发电 (¥69, then ¥89).",
        fine: "Windows, macOS and Linux. One license for up to 5 of your devices; the app checks it online about once every 30 days.",
        free_title: "Free for everyone",
        free: [
            "Pause after each line, so you understand it before moving on.",
            "Blur the translation until you hover it: guess first, then check.",
            "Replay, loop and step through lines.",
            "Shadowing: record yourself and compare with the original.",
            "Export the subtitle list with translations as CSV.",
        ],
    },
    features: [
        Feature {
            icon: "play-circle",
            title: "Player",
            body: "Theater mode, mini player, borderless picture in picture, A to B loop, storyboard previews, the most replayed heatmap and skip silence. Volume balance evens out loud and quiet videos, and speed and volume are remembered per channel.",
        },
        Feature {
            icon: "download-simple",
            title: "Downloads",
            body: "Any format YouTube serves, joined without encoding again, with subtitles, title and cover inside. Record lives as they air, then play offline.",
        },
        Feature {
            icon: "television-simple",
            title: "Cast to your TV",
            body: "Chromecast and DLNA from 720p up to 8K, AirPlay in preview.",
        },
        Feature {
            icon: "speaker-high",
            title: "Dubbed audio",
            body: "Original track by default, an optional dub in your language, and an audio language choice per video, on every system.",
        },
        Feature {
            icon: "subtitles",
            title: "Subtitles and AI",
            body: "Bilingual subtitles with live styling, translation through any model that speaks the OpenAI API, speech to text subtitles and summaries with your own key.",
        },
        Feature {
            icon: "shuffle",
            title: "Wander, and Explore",
            body: "Wander picks one video at a time, on your device, from collections real people made: pure chance, human curation, no profiling. No trending, rankings, infinite scroll or autoplay. Explore still sorts zones by spoken language.",
        },
        Feature {
            icon: "skip-forward",
            title: "SponsorBlock and friends",
            body: "SponsorBlock, DeArrow and Return YouTube Dislike, all off until you turn them on. Hide Shorts, members only videos or channels on AI slop lists.",
        },
        Feature {
            icon: "export",
            title: "Your library, backed up",
            body: "Export followed channels, groups, favorites, Watch later and playlists with your settings. Subscriptions also export as a NewPipe file.",
        },
        Feature {
            icon: "lock-key",
            title: "Account only if you want it",
            body: "Sign in for likes, comments, playlists and members only videos. Credentials are encrypted with TPM, Windows Hello or the system keyring.",
        },
        Feature {
            icon: "globe-hemisphere-west",
            title: "82 languages, made for everyone",
            body: "Right to left included, following your system language. Screen readers read every card, text grows to 200 %, and described audio plays when a video has it. Translations are open on Weblate.",
        },
        Feature {
            icon: "shield-check",
            title: "Proxy and post quantum TLS",
            body: "System, HTTP or SOCKS5 proxies, so Tor works. Encrypted DNS, and connections that offer X25519MLKEM768 first.",
        },
        Feature {
            icon: "arrows-clockwise",
            title: "Signed updates",
            body: "The app, yt-dlp and libmpv update themselves with signatures, and roll back if a new component breaks.",
        },
    ],
    platforms_title: "One app on every screen",
    platforms_body: "Windows, macOS and Linux on the desktop. One APK for Android phones, tablets and TVs, and an IPA for iPhone and iPad (both preview).",
    table_head: ["Package", "For"],
    packages: [
        package(
            0,
            "Windows x64 v3",
            "Most PCs from 2015 on. Pick this if unsure.",
        ),
        package(1, "Windows x64", "Older x64 processors"),
        package(2, "Windows ARM64", "Windows on ARM laptops"),
        package(3, "macOS Apple silicon", "M1 and later"),
        package(4, "macOS Intel", "Intel Macs"),
        package(
            5,
            "Linux x64 v3 AppImage",
            "Most PCs from 2015 on, glibc 2.35 or newer. Pick this if unsure.",
        ),
        package(
            6,
            "Linux x64 AppImage",
            "Older x64 processors: Ubuntu 22.04, Debian 12, Fedora 36 and later",
        ),
        package(
            7,
            "Linux ARM64 AppImage",
            "ARM64 Linux, such as a Raspberry Pi 5",
        ),
        package(
            8,
            "Android arm64 v8a",
            "Most phones, tablets and TVs, Android 7.0 or newer. Pick this if unsure.",
        ),
        package(
            9,
            "Android armeabi v7a",
            "Older 32 bit devices and many low cost TV boxes",
        ),
        package(10, "Android x86_64", "Emulators and x86 Chromebooks"),
        package(
            11,
            "iPhone and iPad IPA",
            "iOS 15 or newer, sideloaded (preview, not yet tested on a real device)",
        ),
        package(12, "TrollStore TIPA", "For TrollStore. No Apple ID needed"),
        package(
            13,
            "AltStore source",
            "Add it to SideStore or AltStore to get new versions",
        ),
    ],
    install_notes: [
        (
            "Windows",
            "Run the installer, or unzip the portable version from the releases page. No administrator rights needed. Package manager (under review): winget install Lumtub.Lumtub.",
        ),
        (
            "macOS",
            "Lumtub is not notarized yet. After dragging it into Applications, run xattr -dr com.apple.quarantine /Applications/Lumtub.app once, or choose Open Anyway in System Settings › Privacy & Security.",
        ),
        (
            "Linux",
            "Make the AppImage executable (chmod +x) and run it. It updates itself in place. If FUSE is missing, install fuse3. Or take the .flatpak from the releases page: flatpak install --user Lumtub_*.flatpak (it does not update itself).",
        ),
        (
            "Android",
            "Open the APK and allow installing from your browser or file manager. Later versions install from inside Lumtub.\nIf you already manage apps with Obtainium, you can add the GitHub repository there instead.",
        ),
        (
            "iPhone and iPad",
            "Lumtub isn't in the App Store. We recommend SideStore: after a one time setup with a computer, it refreshes Lumtub on the phone itself.\n1. Install SideStore with the guide on sidestore.io, signed in with your Apple ID.\n2. In SideStore, add the Lumtub source on this page and install Lumtub from it.\n3. Leave SideStore's refresh on. With a free Apple ID, apps need a refresh every 7 days.\nIf your iOS version supports TrollStore, install the TIPA with it instead: it stays installed with no refresh. AltStore and Sideloadly work too, but refresh from a computer.",
        ),
    ],
    altstore_label: "AltStore and SideStore source",
    copy: "Copy",
    copied: "Copied",
    all_releases: "All releases and release notes",
    privacy_title: "Private by default",
    privacy_body: "No account of its own, no telemetry, and it never reads your browser's cookies or profiles.",
    stays_title: "Stays on your device",
    stays: [
        "Watch history, statistics and Not interested choices",
        "The recommendation model, worked out locally",
        "Subscriptions, playlists and favorites when signed out",
        "Sign in credentials, encrypted",
        "Your backups, saved where you choose",
    ],
    leaves_title: "Leaves it, only when a feature needs it",
    leaves: [
        "YouTube, to search, load and play videos",
        "A Piped or Invidious server, only if YouTube refuses and you leave that fallback on",
        "Translation and AI services you set up yourself",
        "SponsorBlock, DeArrow and RYD when enabled, with hash prefixes",
        "GitHub, for updates",
    ],
    privacy_more: "Read the full list in the README",
    faq_title: "Questions",
    faq: [
        (
            "Is it free?",
            "Yes. Watching, downloads, subscriptions, recommendations and every other player feature are free, with no ads and no data sold, and they stay that way. The only paid part is the optional Learning Pack for language learners. Some optional AI features use third party services or your own API key, and those may charge.",
        ),
        (
            "What is the Learning Pack?",
            "An optional add-on for learning languages from videos: click a word in the subtitles for its meaning, readings above the line, a vocabulary book with the original audio, review, and export to Anki. Your first 30 lookups have everything switched on, no account needed. After that you can still look up 3 words a day for free.",
        ),
        (
            "How much is the Learning Pack, and can I get a refund?",
            "Early bird €12 until 3 January 2027, then €16. You pay once by card or PayPal on Ko-fi (or ¥69, then ¥89, on 爱发电 in China), with no subscription, and one license covers up to 5 of your devices. It's a digital product, so there's no refund for a change of mind after activation. If a software problem stops it working and it can't be fixed, you get your money back.",
        ),
        (
            "Someone is selling Lumtub. Is that real?",
            "No. Lumtub itself is free and comes only from GitHub Releases, this website and the built-in updater. The only thing this project sells is the Learning Pack license, through the links on this website and in the app. The AGPL lets others share copies, but they must give you the full source code under the same license. A paid closed-source copy breaks the license, so please report it on GitHub.",
        ),
        (
            "Do I need a Google account?",
            "No. Search, playback, subscriptions and recommendations work signed out. Sign in only for likes, comments, playlists and members only videos.",
        ),
        (
            "Can I bring my subscriptions from another app?",
            "Yes. Import a NewPipe, FreeTube, Google Takeout or OPML file from the Subscriptions page or Settings, without signing in. Export works the same way.",
        ),
        (
            "Will it break when YouTube changes something?",
            "Sometimes, briefly. Lumtub updates yt-dlp on its own, so most breakages are fixed without waiting for a new Lumtub version.",
        ),
        (
            "Why does Windows or macOS warn when I install it?",
            "Lumtub is not code signed by Microsoft or notarized by Apple yet. Every download is signed by the project, and donations go toward the certificates.",
        ),
        (
            "Is there an iPhone version?",
            "A preview IPA, not yet tested on a real device. It isn't in the App Store, so you sideload it with SideStore, AltStore, Sideloadly or TrollStore.",
        ),
        (
            "Does it work on a TV?",
            "The Android APK runs on Android TV and Google TV with its own layout for the remote: a side menu, rows of large cards, an on-screen keyboard with the TV's voice input, and large player buttons. OK plays, holding OK opens a video's menu, left and right seek. Every skin works there, and learning mode stays off until you turn it on.",
        ),
        (
            "Which Linux systems does it run on?",
            "Any distribution with glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Fedora 36 and later. On NixOS start it with appimage-run.",
        ),
        (
            "Where is my data?",
            "Windows: %LOCALAPPDATA%\\Lumtub. Linux: ~/.local/share/lumtub. macOS: ~/Library/Application Support/Lumtub. Settings and your library can be exported and imported.",
        ),
        (
            "Was this called YTPlus?",
            "Yes, until October 2026. Updating keeps your settings, library and sign in.",
        ),
    ],
    final_title: "Ready when you are",
    final_body: "Free, open source, and yours in a minute.",
    support_title: "Keep Lumtub free.",
    support_body: "No ads, no tracking, no subscriptions. Lumtub is built by one developer, in the open. Sponsors pay for the time it takes, and decide what comes next.",
    sponsor: "GitHub Sponsors",
    afdian: "Afdian",
    kofi: "Ko-fi",
    support_eyebrow: "Support Lumtub",
    sponsor_note: "Monthly or one-time",
    afdian_note: "Alipay · WeChat Pay · no auto-renewal",
    kofi_note: "PayPal or card, no account",
    goals_label: "Up next",
    goals: [
        "Year-long iOS installs",
        "Test devices",
        "Sponsor requests first",
    ],
    other_ways: "Other ways, crypto included",
    star: "Star on GitHub",
    footer: "Lumtub is free software under the AGPL 3.0 or later. Not affiliated with YouTube or Google.",
    footer_links: ["Source", "Report a problem", "Translate", "Privacy"],
};

pub static ZH: Text = Text {
    title: "Lumtub · 按你的方式看 YouTube",
    lang_name: "中文",
    hero_alt: "Lumtub 正在播放视频，旁边是接下来播放的列表",
    skip: "跳到正文",
    menu: "菜单",
    nav: ["学外语", "功能", "下载", "隐私", "常见问题", "支持"],
    nav_download: "下载",
    hero_learn: "学习包 ¥69 · 前 30 次查词免费",
    hero_title: ["按你的方式", "看 YouTube"],
    hero_body: "受够了广告、黑箱推荐和吃资源的网页播放器？Lumtub 是一款免费、开源的原生客户端，不登录也能看，还可选配外语学习包。",
    proof: [
        "Windows、macOS、Linux、Android 和 iOS",
        "82 种界面语言",
        "开源，AGPL 3.0",
    ],
    download_for: [
        "下载 Windows 版",
        "下载 macOS 版",
        "下载 Linux 版",
        "下载 Android 版",
        "下载 iPhone 版",
    ],
    other_systems: "其他系统",
    mac_intel: "Intel 芯片的 Mac",
    ios_note: "iPhone 和 iPad 版是预览版，需要用 SideStore、AltStore 或 Sideloadly 自签安装。",
    latest: "版本",
    why_title: "和网页版有什么不同",
    why_lead: "这五件事，YouTube 网页版不会替你做。",
    highlights: [
        Highlight {
            title: "看得懂、调得动的推荐",
            body: "「为你推荐」在本机根据你的观看记录计算，每张卡片都写着推荐理由。点「不感兴趣」会真正去掉那个理由，而不是被无视。",
            shot: "app/home.jpg",
            alt: "为你推荐，每个视频下方写着推荐理由",
        },
        Highlight {
            title: "原生播放，按你的硬件来",
            body: "视频用 mpv 播放，不是网页。Lumtub 会实测你的显卡能硬解哪些编码，优先选这些格式，最高 8K，风扇也不用狂转。直播从最新处开始，也支持 1080p 以上。",
            shot: "app/theater.jpg",
            alt: "剧场模式下播放视频",
        },
        Highlight {
            title: "什么语言都能看",
            body: "默认播放原声，不会被 YouTube 塞一条 AI 配音；想听你的语言的配音，点一下就换。两条字幕同时显示、逐句对齐，标题、评论、直播聊天都能翻译。",
            shot: "app/subtitles.jpg",
            alt: "原文字幕上方显示中文翻译",
        },
        Highlight {
            title: "直播聊天变弹幕",
            body: "直播聊天和聊天回放可以像 B 站一样从画面上飞过，表情也能显示；也可以放在侧边栏，阅读时不乱跳。",
            shot: "app/danmaku.jpg",
            alt: "直播聊天以弹幕形式飞过画面",
        },
        Highlight {
            title: "36 套皮肤和 10 套配色",
            body: "皮肤会改变整个界面，从千禧年果冻、Frutiger Aero 风景到黑白点阵都有，还能换标题栏和菜单栏。新加的十二套从「学术星图」「黑曜玻璃」到「软陶」「新粗野」，每套都有浅色和深色两面。下面就能直接试：这个窗口是用应用里同一份皮肤文件实时画出来的。",
            shot: "skin-aero.png",
            alt: "泡泡凝胶皮肤下的首页",
        },
    ],
    skin_mode: ["浅色或深色", "浅色", "深色"],
    skin_only: ["这套皮肤只有浅色", "这套皮肤只有深色"],
    skin_groups: ["皮肤", "配色方案"],
    skin_loading: "正在加载皮肤…",
    skin_failed: "这套皮肤没能加载。",
    skin_make: "在做皮肤？在皮肤预览里试试你的",
    mock: Mock {
        menus: ["文件", "查看", "工具", "帮助"],
        search: "搜索 YouTube，或粘贴视频链接",
        nav: ["首页", "探索", "订阅", "历史", "播放列表", "下载"],
        for_you: "为你推荐",
        picked: "根据你在这台设备上看的内容挑选",
        shuffle: "换一批",
        refresh: "刷新",
        chips: ["全部", "科学", "音乐", "美食", "旅行", "直播"],
        videos: [
            (
                "蜜蜂怎样造出完美的六边形",
                "小小奇观",
                "因为你看过自然类视频",
            ),
            ("坐慢车穿过北方的湖区", "靠窗座位", "你关注的频道刚发布"),
            ("下雨午后的爵士钢琴", "蓝屋现场", "和你口味相近的人爱看"),
            ("一周折完一千只纸鹤", "纸与耐心", "换换口味"),
            ("日落时天空为什么会变橙色", "好奇一分钟", "因为你看过物理"),
            ("夜市小吃一条街全程逛", "吃货地图", "你关注的频道刚发布"),
            ("亲手盖一间小木屋", "木屋日记", "本周热门"),
            ("水彩入门：雾中的森林", "微光画室", "换换口味"),
        ],
        status: "libmpv 已就绪  ·  硬件解码已开启",
    },
    tagline: "你的推荐，|你的语言，|你的硬件。|看什么、|怎么看，|由你|自己|决定。",
    steps_title: "一分钟就能用上",
    steps: [
        (
            "下载并打开",
            "选好你系统的安装包。第一次启动会下载 yt-dlp 和播放组件，之后 Lumtub 会自动保持更新。",
        ),
        (
            "带上你的频道",
            "从 NewPipe、FreeTube、Google Takeout 或 OPML 文件导入关注列表，也可以边看边关注。都不需要登录。",
        ),
        (
            "按你的方式看",
            "「为你推荐」根据你在这台电脑上看的内容学习。皮肤、字幕和画质设一次，Lumtub 会记住。",
        ),
    ],
    features_title: "该有的都有，还多一些",
    learn: Learn {
        title: "把喜欢的视频，变成自己的外语教材",
        lead: "不用再暂停视频、复制单词、切去查词典。点字幕里的词就能看释义、听发音，连同原句存进生词本，之后用视频里的原声复习。离线词典，一次买断。",
        demo_note: "Lumtub 真实录屏，带声音，约 40 秒，不是效果图。",
        shots_alt: &[
            "看日本视频，点字幕里的词就能查：读音、释义和原句，一键加入生词本",
            "汉字上面自动标假名，视频字幕和字幕列表都有",
            "英语视频也一样：难词标黄，点了就懂",
            "看之前就知道这个视频你认识多少词，先学出现最多的生词",
            "精学：每段四步，盲听、带字幕精读、难句跟读、无字幕复听",
            "复习时听视频里的原声，按记忆曲线安排",
        ],
        shots_note: "真实视频里的真实截图，授权码已打码。",
        pack_title: "学习包",
        pack: [
            "点词就查。词典下载一次，之后查词不用联网：中文、英语、日语、韩语；西班牙语、法语、德语、意大利语、俄语为测试版。",
            "字幕上方注拼音、假名和韩语罗马音。",
            "比你水平难的词自动标出来，只在生词上停下。",
            "看视频之前，就知道自己认识多少词。",
            "单词能朗读，每个收藏的词都带着那句话的原声。",
            "生词本记下原句和视频里的时间点，一键送进 Anki，也可以导出 CSV。",
            "按记忆曲线复习，用的是视频里的原声。",
            "精学一个视频，每段四步：盲听、带字幕精读、难句跟读、无字幕复听。",
        ],
        buy: "在爱发电购买 · ¥69",
        buy_card: "银行卡或 PayPal 购买（Ko-fi）· €12",
        guide: "安装说明和退款",
        trial: "先试再买：前 30 次查词所有功能全部开放，不用注册。之后不买的话，每天能查 3 个词。",
        price: "早鸟价 ¥69，到 2027 年 1 月 3 日；之后 ¥89。一次付款，不订阅。",
        fine: "支持 Windows、macOS、Linux。一份授权最多 5 台设备，软件大约每 30 天联网确认一次授权。",
        free_title: "所有人免费",
        free: [
            "每句说完自动暂停，听懂了再往下。",
            "翻译先模糊，鼠标移上去才显示：先猜，再对答案。",
            "重听、单句循环、上一句和下一句。",
            "跟读：录下自己说的，和原声对比。",
            "字幕列表连同翻译导出 CSV。",
        ],
    },
    features: [
        Feature {
            icon: "play-circle",
            title: "播放器",
            body: "剧场模式、小窗、无边框画中画、A-B 循环、进度条预览图、「最多重播」热度图和跳过静音。音量均衡让忽大忽小的视频听起来一样响，每个频道单独记住倍速和音量。",
        },
        Feature {
            icon: "download-simple",
            title: "下载",
            body: "YouTube 提供的任何格式都能下，不重新编码直接合并，字幕、标题和封面写进文件。直播可以边播边录，下完离线播放。",
        },
        Feature {
            icon: "television-simple",
            title: "投屏到电视",
            body: "Chromecast 和 DLNA 从 720p 到 8K，AirPlay 为预览版。",
        },
        Feature {
            icon: "speaker-high",
            title: "配音音轨",
            body: "默认原声，可选你的语言的配音，每个视频还能单独选音轨语言，所有平台都支持。",
        },
        Feature {
            icon: "subtitles",
            title: "字幕与 AI",
            body: "双语字幕样式实时可调，翻译可接任何兼容 OpenAI 接口的模型，用自己的 key 还能语音转字幕、生成视频摘要。",
        },
        Feature {
            icon: "shuffle",
            title: "漫游与分区",
            body: "「漫游」在本机从真人整理的收藏集里，一次为你挑一个视频：纯粹的偶然，人类的选择，没有用户画像。没有热搜、排行、无限滚动和自动播放。分区照样能按实际语言筛选。",
        },
        Feature {
            icon: "skip-forward",
            title: "SponsorBlock 等",
            body: "SponsorBlock、DeArrow 和 Return YouTube Dislike，全部需要手动开启。可隐藏 Shorts、会员专属视频和 AI 垃圾频道。",
        },
        Feature {
            icon: "export",
            title: "媒体库备份",
            body: "导出设置时一并备份关注的频道、分组、收藏、稍后观看和自建播放列表；订阅还能单独导出成 NewPipe 文件。",
        },
        Feature {
            icon: "lock-key",
            title: "想登录再登录",
            body: "登录后可点赞、评论、管理播放列表、看会员专属视频。凭据用 TPM、Windows Hello 或系统钥匙串加密保存。",
        },
        Feature {
            icon: "globe-hemisphere-west",
            title: "82 种语言，人人能用",
            body: "包括从右到左的语言，默认跟随系统。读屏软件能读出每张卡片，字号最大 200%，视频有口述影像音轨时优先播放。翻译在 Weblate 上开放协作。",
        },
        Feature {
            icon: "shield-check",
            title: "代理与抗量子加密",
            body: "支持系统代理、HTTP 和 SOCKS5（可接 Tor）、加密 DNS；连接优先使用 X25519MLKEM768 抗量子密钥交换。",
        },
        Feature {
            icon: "arrows-clockwise",
            title: "签名自动更新",
            body: "程序本身、yt-dlp 和 libmpv 都会带签名自动更新，新组件出问题会自动回滚。",
        },
    ],
    platforms_title: "每块屏幕上都能用",
    platforms_body: "桌面有 Windows、macOS 和 Linux；Android 手机、平板和电视用同一个 APK，iPhone 和 iPad 用 IPA（都是预览版）。",
    table_head: ["安装包", "适用于"],
    packages: [
        package(
            0,
            "Windows x64 v3",
            "2015 年以后的大多数电脑。不确定就选这个。",
        ),
        package(1, "Windows x64", "较老的 x64 处理器"),
        package(2, "Windows ARM64", "ARM 处理器的 Windows 笔记本"),
        package(3, "macOS Apple 芯片", "M1 及更新的 Mac"),
        package(4, "macOS Intel", "Intel 芯片的 Mac"),
        package(
            5,
            "Linux x64 v3 AppImage",
            "2015 年以后的大多数电脑，glibc 2.35 及以上。不确定就选这个。",
        ),
        package(
            6,
            "Linux x64 AppImage",
            "较老的 x64 处理器：Ubuntu 22.04、Debian 12、Fedora 36 及更新版本",
        ),
        package(7, "Linux ARM64 AppImage", "ARM64 Linux，例如树莓派 5"),
        package(
            8,
            "Android arm64 v8a",
            "大多数手机、平板和电视，Android 7.0 及以上。不确定就选这个。",
        ),
        package(
            9,
            "Android armeabi v7a",
            "较老的 32 位设备和很多低价电视盒子",
        ),
        package(10, "Android x86_64", "模拟器和 x86 Chromebook"),
        package(
            11,
            "iPhone 和 iPad IPA",
            "iOS 15 及以上，自签安装（预览版，尚未在真机上测试）",
        ),
        package(12, "TrollStore TIPA", "用 TrollStore 安装，不需要 Apple ID"),
        package(
            13,
            "AltStore 源",
            "添加到 SideStore 或 AltStore 里即可收到新版本",
        ),
    ],
    install_notes: [
        (
            "Windows",
            "运行安装程序即可，或者在发布页下载便携版解压。不需要管理员权限。也可以用包管理器（正在审核）：winget install Lumtub.Lumtub。",
        ),
        (
            "macOS",
            "Lumtub 还没有经过 Apple 公证。拖进「应用程序」后，在终端运行一次 xattr -dr com.apple.quarantine /Applications/Lumtub.app，或在「系统设置 › 隐私与安全性」里点「仍要打开」。",
        ),
        (
            "Linux",
            "给 AppImage 加上执行权限（chmod +x）后运行，之后会自动原地更新。提示缺少 FUSE 时安装 fuse3。也可以在发布页下载 .flatpak：flatpak install --user Lumtub_*.flatpak（不会自动更新）。",
        ),
        (
            "Android",
            "打开 APK，按提示允许浏览器或文件管理器安装应用。之后的新版本在 Lumtub 里直接安装。\n如果你平时用 Obtainium 管理应用，也可以在里面添加 GitHub 仓库地址来跟随更新。",
        ),
        (
            "iPhone 和 iPad",
            "Lumtub 不在 App Store 上。推荐用 SideStore：用电脑设置一次之后，就能在手机上自己续签。\n1. 按 sidestore.io 上的教程安装 SideStore，登录你的 Apple ID。\n2. 在 SideStore 里添加本页的 Lumtub 源，从源里安装 Lumtub。\n3. 保持 SideStore 的自动续签开启。免费 Apple ID 签的应用每 7 天要续签一次。\n如果你的 iOS 版本支持 TrollStore，就改用它安装 TIPA：装好后永久有效，不用续签。AltStore 和 Sideloadly 也能用，但续签要连电脑。",
        ),
    ],
    altstore_label: "AltStore 和 SideStore 源",
    copy: "复制",
    copied: "已复制",
    all_releases: "全部版本和更新说明",
    privacy_title: "默认就注重隐私",
    privacy_body: "没有自己的账号系统，没有遥测，也从不读取浏览器的 Cookie 和配置文件。",
    stays_title: "留在你设备上的",
    stays: [
        "观看记录、统计和「不感兴趣」的选择",
        "推荐模型本身，在本机计算",
        "未登录时的订阅、播放列表和收藏",
        "登录凭据，加密保存",
        "你的备份，存在你选的位置",
    ],
    leaves_title: "只在功能需要时才发出去的",
    leaves: [
        "YouTube：搜索、加载和播放视频",
        "Piped 或 Invidious 服务器：只有 YouTube 拒绝、且你没关掉这个备用方案时才会用",
        "你自己配置的翻译和 AI 服务",
        "开启后的 SponsorBlock、DeArrow 和 RYD，只发送哈希前缀",
        "GitHub：下载更新",
    ],
    privacy_more: "完整说明见 README",
    faq_title: "常见问题",
    faq: [
        (
            "免费吗？",
            "免费。看视频、下载、订阅、推荐和播放器的其他功能都免费，没有广告，也不卖数据，以后也一样。唯一收费的是给学外语的人准备的可选学习包。部分可选的 AI 功能要用第三方服务或你自己的 API key，这些服务可能收费。",
        ),
        (
            "学习包是什么？",
            "一个可选的学外语功能包：点字幕里的词看释义、字幕上方注音、带原声的生词本、复习，还能导出到 Anki。前 30 次查词所有功能全部开放，不用注册；之后不买也每天能免费查 3 个词。",
        ),
        (
            "学习包多少钱？能退款吗？",
            "早鸟价 ¥69，到 2027 年 1 月 3 日；之后 ¥89。在爱发电一次付款，不订阅，一份授权最多 5 台设备。这是数字商品，激活后因为改变主意不退款；如果是软件问题导致用不了、又修不好，会退款。",
        ),
        (
            "有人在卖 Lumtub，是真的吗？",
            "不是。Lumtub 本身免费，只通过 GitHub Releases、本网站和应用内更新发布。本项目唯一出售的是学习包授权，购买链接只在本网站和应用里。AGPL 允许别人转发副本，但必须以同样的许可证提供完整源代码。收费又闭源的副本违反许可证，请到 GitHub 提交 issue 举报。",
        ),
        (
            "需要 Google 账号吗？",
            "不需要。搜索、播放、订阅和推荐都不用登录。只有点赞、评论、播放列表和会员视频需要登录。",
        ),
        (
            "能把别的应用里的订阅搬过来吗？",
            "能。在订阅页或设置里导入 NewPipe、FreeTube、Google Takeout 或 OPML 文件即可，不用登录。导出也一样方便。",
        ),
        (
            "YouTube 一改版会不会就用不了？",
            "偶尔会短暂失效。Lumtub 会自己更新 yt-dlp，大多数时候不用等新版本就能恢复。",
        ),
        (
            "为什么安装时 Windows 或 macOS 会警告？",
            "Lumtub 还没有微软的代码签名证书，也没有经过 Apple 公证。每个安装包都有项目自己的签名，捐助的钱会用来买这些证书。",
        ),
        (
            "有 iPhone 版吗？",
            "有预览版 IPA，还没在真机上测试过。它不在 App Store 上，需要用 SideStore、AltStore、Sideloadly 或 TrollStore 安装。",
        ),
        (
            "能在电视上用吗？",
            "Android 版 APK 可以装在 Android TV 和 Google TV 上，有专为遥控器设计的电视界面：侧边菜单、大卡片横排、可用电视语音输入的屏幕键盘，以及大按钮的播放器。OK 键播放，长按 OK 打开视频菜单，左右键快进快退。所有皮肤都能用，学习模式默认关闭，需要时再打开。",
        ),
        (
            "支持哪些 Linux 发行版？",
            "glibc 2.35 及以上的发行版都可以：Ubuntu 22.04、Debian 12、Fedora 36 及更新版本。NixOS 上用 appimage-run 启动。",
        ),
        (
            "我的数据存在哪里？",
            "Windows：%LOCALAPPDATA%\\Lumtub；Linux：~/.local/share/lumtub；macOS：~/Library/Application Support/Lumtub。设置和媒体库都可以导出和导入。",
        ),
        (
            "它以前叫 YTPlus 吗？",
            "是的，2026 年 10 月改名。直接更新会保留设置、媒体库和登录状态。",
        ),
    ],
    final_title: "现在就试试",
    final_body: "免费、开源，一分钟装好。",
    support_title: "让 Lumtub 一直免费下去",
    support_body: "没有广告，没有追踪，没有订阅。Lumtub 由一个人开发，完全开源。赞助支付开发它的时间，也决定下一步做什么。",
    sponsor: "GitHub Sponsors",
    afdian: "爱发电",
    kofi: "Ko-fi",
    support_eyebrow: "支持 Lumtub",
    sponsor_note: "按月或一次性",
    afdian_note: "支付宝 · 微信 · 不自动续费",
    kofi_note: "PayPal 或银行卡",
    goals_label: "下一步",
    goals: ["iOS 安装一年有效", "测试设备", "赞助者需求优先"],
    other_ways: "其他方式（含加密货币）",
    star: "在 GitHub 点 Star",
    footer: "Lumtub 是自由软件，采用 AGPL 3.0 或更高版本许可。与 YouTube 和 Google 无关。",
    footer_links: ["源代码", "反馈问题", "参与翻译", "隐私说明"],
};
