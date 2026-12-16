//! The translation settings (`TranslationConfig` in
//! lib/translation_services.dart): the service chosen and its options as the
//! Flutter app saves them, the names API keys are kept under, and the
//! service they make.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::translate_ai::{AI_PRESETS, Ai, key_optional, prompt_presets, tone_by_id};
use crate::translate_services::Engine;
use crate::youtube::message;

/// The engines a person can pick for translating subtitles and comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Service {
    Google,
    Microsoft,
    DeepL,
    DeepLx,
    Hunyuan,
    Baidu,
    Libre,
    Ai,
    MyMemory,
}

impl Service {
    pub const ALL: [Service; 9] = [
        Service::Google,
        Service::Microsoft,
        Service::DeepL,
        Service::DeepLx,
        Service::Hunyuan,
        Service::Baidu,
        Service::Libre,
        Service::Ai,
        Service::MyMemory,
    ];

    /// The name the settings and the keys are kept under.
    pub fn name(self) -> &'static str {
        match self {
            Service::Google => "google",
            Service::Microsoft => "microsoft",
            Service::DeepL => "deepl",
            Service::DeepLx => "deeplx",
            Service::Hunyuan => "hunyuan",
            Service::Baidu => "baidu",
            Service::Libre => "libre",
            Service::Ai => "ai",
            Service::MyMemory => "mymemory",
        }
    }

    /// The label, in English; its key in the translations.
    pub fn label(self) -> &'static str {
        match self {
            Service::Google => "Google Translate (free)",
            Service::Microsoft => "Microsoft Translator (free, key optional)",
            Service::DeepL => "DeepL",
            Service::DeepLx => "DeepLX (no key)",
            Service::Hunyuan => "Tencent Hunyuan (free, no key)",
            Service::Baidu => "Baidu Translate",
            Service::Libre => "LibreTranslate",
            Service::Ai => "AI model",
            Service::MyMemory => "MyMemory (free, short texts)",
        }
    }

    /// Whether an API key must be filled in before it works. LibreTranslate's,
    /// DeepLX's and Microsoft's are optional, and an AI endpoint on this
    /// computer or a custom one may need none.
    pub fn needs_key(self) -> bool {
        matches!(self, Service::DeepL | Service::Baidu | Service::Ai)
    }

    /// Whether subtitles stay with Google's free endpoint (Microsoft's while
    /// it refuses) when this service is chosen: MyMemory's daily allowance is
    /// too small for them.
    pub fn subtitles_on_google(self) -> bool {
        matches!(self, Service::Google | Service::MyMemory)
    }

    /// The service that translates subtitles when this one is chosen, by its
    /// name alone.
    pub fn subtitle_name(self) -> &'static str {
        match self {
            Service::Google | Service::MyMemory => "Google Translate",
            Service::Microsoft => "Microsoft Translator",
            Service::DeepL => "DeepL",
            Service::DeepLx => "DeepLX",
            Service::Hunyuan => "Tencent Hunyuan",
            Service::Baidu => "Baidu Translate",
            Service::Libre => "LibreTranslate",
            Service::Ai => "AI model",
        }
    }

    /// What kind of interface it is: an official API, an unofficial web
    /// endpoint, or a server of one's own. Empty where the page says it.
    pub fn kind(self) -> &'static str {
        match self {
            Service::Google | Service::DeepLx => {
                "Unofficial web interface: free and needs no key, but it may be limited or stop working without notice."
            }
            Service::MyMemory => {
                "Public API with a small free daily allowance (about 5,000 characters, more with your email). Used only for short texts such as comments and titles; subtitles keep Google Translate."
            }
            Service::DeepL | Service::Baidu => {
                "Official API: needs your own key; the provider sets its free allowance and prices."
            }
            Service::Libre => {
                "Open-source service: use your own server, or a public one you trust."
            }
            Service::Hunyuan => {
                "Unofficial web interface of the Tencent Hunyuan browser extension: free and needs no key, but it may be limited or stop working without notice. Text is sent to Tencent, which refuses some topics."
            }
            Service::Microsoft | Service::Ai => "",
        }
    }

    fn named(name: &str) -> Option<Service> {
        Service::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// A 语音识别 service (`SpeechPreset`): how it is asked (`kind`, a
/// [crate::speech_service::Kind] name), where and with what model.
pub(crate) struct SpeechPreset {
    pub id: &'static str,
    /// In English, as its key in the translations.
    pub label: &'static str,
    pub base_url: &'static str,
    pub model: &'static str,
    pub kind: &'static str,
    /// The AI interface preset whose key works here too.
    pub same_key_as: Option<&'static str>,
    /// Where a key is made.
    pub keys_at: &'static str,
}

impl SpeechPreset {
    /// Whether the service picks a model itself when none is named.
    pub fn model_optional(&self) -> bool {
        self.kind == "assemblyai"
    }
}

const fn speech(
    id: &'static str,
    label: &'static str,
    (base_url, model): (&'static str, &'static str),
    kind: &'static str,
    (same_key_as, keys_at): (Option<&'static str>, &'static str),
) -> SpeechPreset {
    SpeechPreset {
        id,
        label,
        base_url,
        model,
        kind,
        same_key_as,
        keys_at,
    }
}

pub(crate) const SPEECH_PRESETS: &[SpeechPreset] = &[
    speech(
        "groq",
        "Groq (Whisper, free tier)",
        ("https://api.groq.com/openai/v1", "whisper-large-v3-turbo"),
        "whisper",
        (None, "console.groq.com"),
    ),
    speech(
        "openai",
        "OpenAI (Whisper)",
        ("https://api.openai.com/v1", "whisper-1"),
        "whisper",
        (Some("openai"), "platform.openai.com"),
    ),
    speech(
        "soniox",
        "Soniox",
        ("https://api.soniox.com/v1", "stt-async-v6"),
        "soniox",
        (None, "console.soniox.com"),
    ),
    speech(
        "deepgram",
        "Deepgram (Nova-3)",
        ("https://api.deepgram.com/v1", "nova-3"),
        "deepgram",
        (None, "console.deepgram.com"),
    ),
    speech(
        "assemblyai",
        "AssemblyAI",
        ("https://api.assemblyai.com/v2", ""),
        "assemblyai",
        (None, "assemblyai.com/dashboard"),
    ),
    speech(
        "elevenlabs",
        "ElevenLabs (Scribe)",
        ("https://api.elevenlabs.io/v1", "scribe_v2"),
        "elevenlabs",
        (None, "elevenlabs.io/app/settings/api-keys"),
    ),
    speech(
        "mistral",
        "Mistral (Voxtral)",
        ("https://api.mistral.ai/v1", "voxtral-mini-latest"),
        "mistral",
        (None, "console.mistral.ai"),
    ),
    speech(
        "gemini",
        "Google Gemini",
        (
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-flash-latest",
        ),
        "gemini",
        (Some("gemini"), "aistudio.google.com/apikey"),
    ),
    speech(
        "custom",
        "Custom (OpenAI-compatible)",
        ("", "whisper-1"),
        "whisper",
        (None, ""),
    ),
];

pub(crate) fn speech_preset(id: &str) -> &'static SpeechPreset {
    SPEECH_PRESETS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&SPEECH_PRESETS[0])
}

/// The settings of the translation service that are not secret
/// (`TranslationConfig`). API keys are kept apart from these.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Config {
    pub service: Service,
    pub libre_server: String,
    pub microsoft_region: String,
    pub deeplx_server: String,
    pub baidu_app_id: String,
    pub ai_preset: String,
    pub ai_base_url: String,
    pub ai_model: String,
    pub prompt_preset: String,
    pub custom_prompt: String,
    pub ai_tone: String,
    pub ai_glossary: String,
    pub ai_temperature: f64,
    /// Earlier subtitle lines sent along as context, 0 for none.
    pub ai_context: i64,
    /// 语音识别: a preset id, and the address and model typed over it.
    pub speech_preset: String,
    pub speech_base_url: String,
    pub speech_model: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            service: Service::Google,
            libre_server: String::new(),
            microsoft_region: String::new(),
            deeplx_server: String::new(),
            baidu_app_id: String::new(),
            ai_preset: "openai".into(),
            ai_base_url: String::new(),
            ai_model: String::new(),
            prompt_preset: "subtitle".into(),
            custom_prompt: String::new(),
            ai_tone: "default".into(),
            ai_glossary: String::new(),
            ai_temperature: 0.2,
            ai_context: 3,
            speech_preset: "groq".into(),
            speech_base_url: String::new(),
            speech_model: String::new(),
        }
    }
}

impl Config {
    /// The settings in `json`, a default for what is missing or wrong.
    pub fn from_json(json: &Value) -> Config {
        let Some(map) = json.as_object() else {
            return Config::default();
        };
        let text = |name: &str, fallback: &str| {
            map.get(name)
                .and_then(Value::as_str)
                .unwrap_or(fallback)
                .to_owned()
        };
        let ai_preset = text("aiPreset", "openai");
        let prompt_preset = text("promptPreset", "subtitle");
        Config {
            service: map
                .get("service")
                .and_then(Value::as_str)
                .and_then(Service::named)
                .unwrap_or(Service::Google),
            libre_server: text("libreServer", ""),
            microsoft_region: text("microsoftRegion", ""),
            deeplx_server: text("deeplxServer", ""),
            baidu_app_id: text("baiduAppId", ""),
            ai_preset: if AI_PRESETS.iter().any(|p| p.id == ai_preset) {
                ai_preset
            } else {
                "openai".into()
            },
            ai_base_url: text("aiBaseUrl", ""),
            ai_model: text("aiModel", ""),
            prompt_preset: if prompt_preset == "custom"
                || prompt_presets().iter().any(|p| p.id == prompt_preset)
            {
                prompt_preset
            } else {
                "subtitle".into()
            },
            custom_prompt: text("customPrompt", ""),
            ai_tone: tone_by_id(&text("aiTone", "default")).id.to_owned(),
            ai_glossary: text("aiGlossary", ""),
            ai_temperature: map
                .get("aiTemperature")
                .and_then(Value::as_f64)
                .map_or(0.2, |t| t.clamp(0.0, 1.5)),
            ai_context: map
                .get("aiContext")
                .and_then(Value::as_i64)
                .map_or(3, |c| c.clamp(0, 10)),
            speech_preset: speech_preset(&text("speechPreset", "groq")).id.to_owned(),
            speech_base_url: text("speechBaseUrl", ""),
            speech_model: text("speechModel", ""),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "service": self.service.name(),
            "libreServer": self.libre_server,
            "microsoftRegion": self.microsoft_region,
            "deeplxServer": self.deeplx_server,
            "baiduAppId": self.baidu_app_id,
            "aiPreset": self.ai_preset,
            "aiBaseUrl": self.ai_base_url,
            "aiModel": self.ai_model,
            "promptPreset": self.prompt_preset,
            "customPrompt": self.custom_prompt,
            "aiTone": self.ai_tone,
            "aiGlossary": self.ai_glossary,
            "aiTemperature": self.ai_temperature,
            "aiContext": self.ai_context,
            "speechPreset": self.speech_preset,
            "speechBaseUrl": self.speech_base_url,
            "speechModel": self.speech_model,
        })
    }

    fn ai_preset(&self) -> &'static crate::translate_ai::AiPreset {
        AI_PRESETS
            .iter()
            .find(|p| p.id == self.ai_preset)
            .unwrap_or(&AI_PRESETS[0])
    }

    pub fn effective_ai_base_url(&self) -> String {
        let typed = self.ai_base_url.trim();
        if typed.is_empty() {
            self.ai_preset().base_url.to_owned()
        } else {
            typed.to_owned()
        }
    }

    pub fn effective_ai_model(&self) -> String {
        let typed = self.ai_model.trim();
        if typed.is_empty() {
            self.ai_preset().model.to_owned()
        } else {
            typed.to_owned()
        }
    }

    pub fn effective_speech_base_url(&self) -> String {
        let typed = self.speech_base_url.trim();
        if typed.is_empty() {
            speech_preset(&self.speech_preset).base_url.to_owned()
        } else {
            typed.to_owned()
        }
    }

    pub fn effective_speech_model(&self) -> String {
        let typed = self.speech_model.trim();
        if typed.is_empty() {
            speech_preset(&self.speech_preset).model.to_owned()
        } else {
            typed.to_owned()
        }
    }

    pub fn effective_prompt(&self) -> String {
        if self.prompt_preset == "custom" && !self.custom_prompt.trim().is_empty() {
            return self.custom_prompt.clone();
        }
        let presets = prompt_presets();
        let found = presets.iter().position(|p| p.id == self.prompt_preset);
        presets
            .into_iter()
            .nth(found.unwrap_or(0))
            .map(|p| p.text)
            .unwrap_or_default()
    }

    /// Names the service and every setting that changes its answers, so
    /// cached translations are kept apart.
    pub fn cache_scope(&self) -> String {
        if self.service == Service::Google {
            return json!(["google"]).to_string();
        }
        json!([
            self.service.name(),
            self.libre_server,
            self.microsoft_region,
            self.deeplx_server,
            self.baidu_app_id,
            self.ai_preset,
            self.ai_base_url,
            self.ai_model,
            self.prompt_preset,
            self.custom_prompt,
            self.ai_tone,
            self.ai_glossary,
            self.ai_temperature,
            self.ai_context,
        ])
        .to_string()
    }
}

/// `host:port` of `url`, lower case, or empty when it has no host: what an
/// API key is kept for, so that it is only ever sent where it was entered.
pub(crate) fn key_host_of(url: &str) -> String {
    let Ok(uri) = reqwest::Url::parse(url.trim()) else {
        return String::new();
    };
    match (uri.host_str(), uri.port()) {
        (Some(host), Some(port)) => format!("{}:{port}", host.to_lowercase()),
        (Some(host), None) => host.to_lowercase(),
        _ => String::new(),
    }
}

/// The name the AI interface's key is kept under: for the host of its
/// current address; empty while it has none.
pub(crate) fn ai_key_name(config: &Config) -> String {
    let host = key_host_of(&config.effective_ai_base_url());
    if host.is_empty() {
        host
    } else {
        format!("ai@{host}")
    }
}

/// The name 语音识别's own key is kept under, for the host of its address.
pub(crate) fn speech_key_name(config: &Config) -> String {
    let host = key_host_of(&config.effective_speech_base_url());
    if host.is_empty() {
        host
    } else {
        format!("speech@{host}")
    }
}

/// The key saved for the AI interface's current host.
pub(crate) fn ai_key_for(config: &Config, keys: &HashMap<String, String>) -> String {
    let name = ai_key_name(config);
    keys.get(&name)
        .map_or_else(String::new, |k| k.trim().to_owned())
}

/// The key 语音识别 uses: its own for its host, else the AI interface's
/// key for that same host.
pub(crate) fn speech_key_for(config: &Config, keys: &HashMap<String, String>) -> String {
    let host = key_host_of(&config.effective_speech_base_url());
    if host.is_empty() {
        return host;
    }
    let trimmed = |name: String| keys.get(&name).map_or("", |k| k.trim()).to_owned();
    let own = trimmed(format!("speech@{host}"));
    if own.is_empty() {
        trimmed(format!("ai@{host}"))
    } else {
        own
    }
}

/// `keys` with the single AI and 语音识别 keys older versions kept moved to
/// the hosts `config` sends them to now: the host they were saved for.
pub(crate) fn migrate_key_hosts(
    config: &Config,
    keys: HashMap<String, String>,
) -> HashMap<String, String> {
    if !keys.contains_key("ai") && !keys.contains_key("speech") {
        return keys;
    }
    let mut next = keys.clone();
    next.remove("ai");
    next.remove("speech");
    for (old, name) in [
        ("ai", ai_key_name(config)),
        ("speech", speech_key_name(config)),
    ] {
        if let Some(key) = keys.get(old)
            && !name.is_empty()
        {
            next.entry(name).or_insert_with(|| key.clone());
        }
    }
    next
}

/// The name a key is kept under: `ai` and `speech` mean the ones for the
/// host the settings point to now, any other name is taken as it is.
pub(crate) fn key_name(config: &Config, name: &str) -> String {
    match name {
        "ai" => ai_key_name(config),
        "speech" => speech_key_name(config),
        other => other.to_owned(),
    }
}

/// `key` as the settings page shows a key that is set.
pub(crate) fn masked(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_owned();
    }
    let head: String = chars[..3].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••{tail}")
}

fn failing(service: Service) -> Engine {
    Engine::Failing(message(
        "Fill in the key for {0} in Settings first",
        &[service.label()],
    ))
}

/// The AI interface set up under 翻译服务, whichever service translates;
/// none when it still needs its key.
pub(crate) fn ai_service_for(config: &Config, keys: &HashMap<String, String>) -> Option<Ai> {
    let key = ai_key_for(config, keys);
    let base_url = config.effective_ai_base_url();
    if (key.is_empty() && !key_optional(&config.ai_preset, &base_url))
        || base_url.is_empty()
        || config.effective_ai_model().is_empty()
    {
        return None;
    }
    Some(Ai {
        base_url,
        key,
        model: config.effective_ai_model(),
        prompt: config.effective_prompt(),
        tone: String::new(),
        glossary: String::new(),
        temperature: 0.2,
        context_lines: 0,
    })
}

/// The service `config` asks for, with its secret from `keys`.
pub(crate) fn engine_for(config: &Config, keys: &HashMap<String, String>) -> Engine {
    let service = config.service;
    let key = if service == Service::Ai {
        ai_key_for(config, keys)
    } else {
        keys.get(service.name())
            .map_or_else(String::new, |k| k.trim().to_owned())
    };
    match service {
        Service::Google => Engine::Google,
        Service::MyMemory => Engine::MyMemory { email: key },
        Service::DeepL if key.is_empty() => failing(service),
        Service::DeepL => Engine::DeepL { key },
        Service::Microsoft => Engine::Microsoft {
            key,
            region: config.microsoft_region.clone(),
        },
        Service::DeepLx => Engine::DeepLx {
            server: config.deeplx_server.clone(),
            key,
        },
        Service::Hunyuan => Engine::Hunyuan,
        Service::Baidu if key.is_empty() => failing(service),
        Service::Baidu => Engine::Baidu {
            app_id: config.baidu_app_id.clone(),
            key,
        },
        Service::Libre => Engine::Libre {
            server: config.libre_server.clone(),
            key,
        },
        Service::Ai => {
            let base_url = config.effective_ai_base_url();
            if key.is_empty() && !key_optional(&config.ai_preset, &base_url) {
                return failing(service);
            }
            Engine::Ai(Ai {
                base_url,
                key,
                model: config.effective_ai_model(),
                prompt: config.effective_prompt(),
                tone: tone_by_id(&config.ai_tone).instruction.to_owned(),
                glossary: config.ai_glossary.clone(),
                temperature: config.ai_temperature,
                context_lines: config.ai_context.max(0) as usize,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_filled_and_round_trip() {
        let config = Config::from_json(&json!({}));
        assert_eq!(config, Config::default());
        let json = config.to_json();
        assert_eq!(json["service"], "google");
        assert_eq!(json["aiPreset"], "openai");
        assert_eq!(json["promptPreset"], "subtitle");
        assert_eq!(json["aiTone"], "default");
        assert_eq!(json["aiTemperature"], 0.2);
        assert_eq!(json["aiContext"], 3);
        assert_eq!(json["speechPreset"], "groq");
        assert_eq!(json.as_object().map(|m| m.len()), Some(17));
        assert_eq!(Config::from_json(&json), config);
        assert_eq!(Config::from_json(&json!("text")), Config::default());
    }
    #[test]
    fn saved_settings_are_read_and_clamped() {
        let config = Config::from_json(&json!({
            "service": "ai",
            "libreServer": "http://x",
            "aiPreset": "ollama",
            "promptPreset": "custom",
            "customPrompt": "Do {target}",
            "aiTone": "formal",
            "aiTemperature": 9,
            "aiContext": 99,
            "speechPreset": "deepgram",
            "speechModel": 5,
        }));
        assert_eq!(config.service, Service::Ai);
        assert_eq!(config.ai_preset, "ollama");
        assert_eq!(config.ai_temperature, 1.5);
        assert_eq!(config.ai_context, 10);
        assert_eq!(config.speech_preset, "deepgram");
        assert_eq!(config.speech_model, "");
        assert_eq!(config.effective_prompt(), "Do {target}");
        assert_eq!(config.effective_ai_base_url(), "http://localhost:11434/v1");
        assert_eq!(config.effective_ai_model(), "qwen2.5");
        assert_eq!(Config::from_json(&config.to_json()), config);
        let low = Config::from_json(&json!({"aiTemperature": -1, "aiContext": -4}));
        assert_eq!(low.ai_temperature, 0.0);
        assert_eq!(low.ai_context, 0);
    }
    #[test]
    fn unknown_choices_fall_back() {
        let config = Config::from_json(&json!({
            "service": "nope",
            "aiPreset": "nope",
            "promptPreset": "nope",
            "aiTone": "nope",
            "speechPreset": "nope",
            "aiContext": 2.5,
        }));
        assert_eq!(config.service, Service::Google);
        assert_eq!(config.ai_preset, "openai");
        assert_eq!(config.prompt_preset, "subtitle");
        assert_eq!(config.ai_tone, "default");
        assert_eq!(config.speech_preset, "groq");
        assert_eq!(config.ai_context, 3);
        let empty_custom = Config::from_json(&json!({"promptPreset": "custom"}));
        assert_eq!(empty_custom.effective_prompt(), prompt_presets()[0].text);
        let typed = Config::from_json(&json!({"aiBaseUrl": " http://h/v1 ", "aiModel": " m "}));
        assert_eq!(typed.effective_ai_base_url(), "http://h/v1");
        assert_eq!(typed.effective_ai_model(), "m");
    }
    #[test]
    fn cached_translations_are_kept_apart_by_setting() {
        let google = Config::default();
        assert_eq!(google.cache_scope(), "[\"google\"]");
        let other = Config {
            service: Service::Ai,
            ..Config::default()
        };
        assert_eq!(
            other.cache_scope(),
            "[\"ai\",\"\",\"\",\"\",\"\",\"openai\",\"\",\"\",\"subtitle\",\"\",\"default\",\"\",0.2,3]"
        );
        let mut tone = other.clone();
        tone.ai_tone = "casual".into();
        assert_ne!(tone.cache_scope(), other.cache_scope());
        let mut speech = other.clone();
        speech.speech_model = "x".into();
        assert_eq!(speech.cache_scope(), other.cache_scope());
    }
    #[test]
    fn keys_are_named_by_host() {
        let mut config = Config::default();
        assert_eq!(ai_key_name(&config), "ai@api.openai.com");
        config.ai_base_url = "http://Localhost:1234/v1".into();
        assert_eq!(ai_key_name(&config), "ai@localhost:1234");
        config.ai_base_url = "nothing".into();
        assert_eq!(ai_key_name(&config), "");
        assert_eq!(speech_key_name(&Config::default()), "speech@api.groq.com");
        assert_eq!(key_name(&Config::default(), "deepl"), "deepl");
        assert_eq!(key_name(&Config::default(), "ai"), "ai@api.openai.com");
    }
    #[test]
    fn old_single_keys_move_to_their_hosts() {
        let config = Config::default();
        let keys = HashMap::from([
            ("ai".to_owned(), "k1".to_owned()),
            ("speech".to_owned(), "k2".to_owned()),
            ("deepl".to_owned(), "k3".to_owned()),
            ("speech@api.groq.com".to_owned(), "own".to_owned()),
        ]);
        let moved = migrate_key_hosts(&config, keys);
        assert_eq!(
            moved.get("ai@api.openai.com").map(String::as_str),
            Some("k1")
        );
        assert_eq!(
            moved.get("speech@api.groq.com").map(String::as_str),
            Some("own")
        );
        assert_eq!(moved.get("deepl").map(String::as_str), Some("k3"));
        assert!(!moved.contains_key("ai") && !moved.contains_key("speech"));
        let same = HashMap::from([("deepl".to_owned(), "k".to_owned())]);
        assert_eq!(migrate_key_hosts(&config, same.clone()), same);
        assert_eq!(ai_key_for(&config, &moved), "k1");
    }
    #[test]
    fn speech_uses_its_own_key_else_the_ai_key_of_its_host() {
        let mut config = Config {
            speech_preset: "openai".into(),
            ..Config::default()
        };
        assert_eq!(config.effective_speech_model(), "whisper-1");
        assert_eq!(speech_key_for(&config, &HashMap::new()), "");
        let ai = HashMap::from([("ai@api.openai.com".to_owned(), " ai ".to_owned())]);
        assert_eq!(speech_key_for(&config, &ai), "ai");
        let both = HashMap::from([
            ("ai@api.openai.com".to_owned(), "ai".to_owned()),
            ("speech@api.openai.com".to_owned(), " own ".to_owned()),
        ]);
        assert_eq!(speech_key_for(&config, &both), "own");
        config.speech_base_url = "nothing".into();
        assert_eq!(speech_key_for(&config, &both), "");
        config.speech_model = " typed ".into();
        assert_eq!(config.effective_speech_model(), "typed");
    }

    #[test]
    fn each_speech_preset_names_a_kind_the_recognizer_knows() {
        use crate::speech_service::Kind;
        for preset in SPEECH_PRESETS {
            let known = preset.kind == "whisper" || Kind::named(preset.kind) != Kind::Whisper;
            assert!(known, "{}", preset.id);
        }
        assert!(speech_preset("assemblyai").model_optional());
        assert!(!speech_preset("groq").model_optional());
        assert_eq!(speech_preset("nope").id, "groq");
    }

    #[test]
    fn keys_show_masked() {
        assert_eq!(masked("sk-abcdefghijkl"), "sk-••••ijkl");
        assert_eq!(masked("12345678"), "••••");
        assert_eq!(masked(""), "••••");
    }
    #[test]
    fn a_service_without_its_key_says_so() {
        let mut config = Config {
            service: Service::DeepL,
            ..Config::default()
        };
        assert!(matches!(
            engine_for(&config, &HashMap::new()),
            Engine::Failing(_)
        ));
        let keys = HashMap::from([("deepl".to_owned(), " k:fx ".to_owned())]);
        assert!(matches!(engine_for(&config, &keys), Engine::DeepL { key } if key == "k:fx"));
        config.service = Service::Ai;
        assert!(matches!(
            engine_for(&config, &HashMap::new()),
            Engine::Failing(_)
        ));
        assert!(ai_service_for(&config, &HashMap::new()).is_none());
        config.ai_preset = "ollama".into();
        assert!(matches!(
            engine_for(&config, &HashMap::new()),
            Engine::Ai(_)
        ));
        assert!(ai_service_for(&config, &HashMap::new()).is_some());
        config.ai_preset = "custom".into();
        assert!(
            ai_service_for(&config, &HashMap::new()).is_none(),
            "no address"
        );
    }
}
