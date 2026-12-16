//! The AI interface: any OpenAI-compatible Chat Completions endpoint
//! (`AiTranslator` in lib/translation_services.dart), with its ready-made
//! endpoints, prompts and tones.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use lumtub_core::http;
use reqwest::Url;
use serde_json::{Value, json};

use crate::translate_lang as lang;
use crate::translate_services::{Done, Failure, dart_string, decode, model_ids, post, send, utf8};
use crate::youtube::message;

/// A ready-made AI endpoint.
pub(crate) struct AiPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub base_url: &'static str,
    pub model: &'static str,
}

const fn preset(
    id: &'static str,
    label: &'static str,
    base_url: &'static str,
    model: &'static str,
) -> AiPreset {
    AiPreset {
        id,
        label,
        base_url,
        model,
    }
}

pub(crate) const AI_PRESETS: &[AiPreset] = &[
    preset(
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        "gpt-4o-mini",
    ),
    preset(
        "deepseek",
        "DeepSeek",
        "https://api.deepseek.com/v1",
        "deepseek-chat",
    ),
    preset(
        "anthropic",
        "Anthropic Claude",
        "https://api.anthropic.com/v1",
        "claude-haiku-5-5",
    ),
    preset(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "gemini-2.5-flash",
    ),
    preset(
        "qwen",
        "Qwen",
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
        "qwen-plus",
    ),
    preset(
        "zhipu",
        "Zhipu GLM",
        "https://open.bigmodel.cn/api/paas/v4",
        "glm-4-flash",
    ),
    preset(
        "siliconflow",
        "SiliconFlow",
        "https://api.siliconflow.cn/v1",
        "Qwen/Qwen2.5-7B-Instruct",
    ),
    preset(
        "kimi",
        "Kimi (Moonshot)",
        "https://api.moonshot.cn/v1",
        "kimi-latest",
    ),
    preset(
        "doubao",
        "Doubao (Volcano Ark)",
        "https://ark.cn-beijing.volces.com/api/v3",
        "doubao-seed-1-6-flash-250615",
    ),
    preset(
        "hunyuan",
        "Tencent Hunyuan",
        "https://api.hunyuan.cloud.tencent.com/v1",
        "hunyuan-turbos-latest",
    ),
    preset(
        "qianfan",
        "Baidu Qianfan (ERNIE)",
        "https://qianfan.baidubce.com/v2",
        "ernie-4.5-turbo-32k",
    ),
    preset(
        "minimax",
        "MiniMax",
        "https://api.minimaxi.com/v1",
        "MiniMax-M2",
    ),
    preset(
        "stepfun",
        "StepFun",
        "https://api.stepfun.com/v1",
        "step-2-mini",
    ),
    preset(
        "spark",
        "iFlytek Spark",
        "https://spark-api-open.xf-yun.com/v1",
        "4.0Ultra",
    ),
    preset(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "openai/gpt-4o-mini",
    ),
    preset(
        "ollama",
        "Ollama (this computer)",
        "http://localhost:11434/v1",
        "qwen2.5",
    ),
    preset("custom", "Custom", "", ""),
];

/// A ready-made system prompt.
pub(crate) struct PromptPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub text: String,
}

/// Every prompt keeps the line-count rule, since subtitles are matched back
/// by line.
pub(crate) const LINE_RULE: &str = "The input has {lines} lines. Output exactly {lines} lines, in the same order, one translation per line. Do not number the lines, do not add explanations, notes or quotation marks, and do not merge or split lines. ";

pub(crate) fn prompt_presets() -> Vec<PromptPreset> {
    vec![
        PromptPreset {
            id: "subtitle",
            label: "Subtitles (line for line)",
            text: format!(
                "You are a professional subtitle translator. Translate the user's text into {{target}}. {LINE_RULE}Keep names and terms consistent throughout, and keep each line short and natural, like a subtitle."
            ),
        },
        PromptPreset {
            id: "natural",
            label: "Natural",
            text: format!(
                "You are a translator who writes natural, conversational language. Translate the user's text into {{target}} the way a native speaker would say it, using idiomatic expressions instead of word-for-word renderings. {LINE_RULE}Keep names and terms consistent throughout, and keep each line short."
            ),
        },
        PromptPreset {
            id: "faithful",
            label: "Faithful",
            text: format!(
                "You are a precise translator. Translate the user's text into {{target}} as literally and faithfully as possible without adding or omitting anything. {LINE_RULE}Keep proper nouns and technical terms in the original language in parentheses after their translation on first use, and keep them consistent afterwards."
            ),
        },
    ]
}

/// A translation style the AI is asked to write in.
pub(crate) struct Tone {
    pub id: &'static str,
    pub label: &'static str,
    pub instruction: &'static str,
}

pub(crate) const TONES: &[Tone] = &[
    Tone {
        id: "default",
        label: "As the prompt says",
        instruction: "",
    },
    Tone {
        id: "neutral",
        label: "Neutral tone",
        instruction: "Use a neutral, plain tone.",
    },
    Tone {
        id: "casual",
        label: "Casual",
        instruction: "Use a casual, spoken tone, as people talk.",
    },
    Tone {
        id: "formal",
        label: "Formal",
        instruction: "Use a formal, polite tone.",
    },
    Tone {
        id: "literal",
        label: "Literal",
        instruction: "Stay as close to the original wording as the target language allows.",
    },
    Tone {
        id: "idiomatic",
        label: "Idiomatic",
        instruction: "Convey the meaning freely with idiomatic expressions rather than the original wording.",
    },
    Tone {
        id: "technical",
        label: "Technical",
        instruction: "Use precise technical terminology.",
    },
    Tone {
        id: "academic",
        label: "Academic",
        instruction: "Use an academic, precise register.",
    },
    Tone {
        id: "literary",
        label: "Literary",
        instruction: "Use a literary, expressive style.",
    },
    Tone {
        id: "humorous",
        label: "Humorous",
        instruction: "Keep jokes, puns and humour working in the target language.",
    },
];

pub(crate) fn tone_by_id(id: &str) -> &'static Tone {
    TONES.iter().find(|t| t.id == id).unwrap_or(&TONES[0])
}

/// How Chinese reads well, added to the built-in prompts when the
/// translation is into Chinese.
const CHINESE_STYLE: &str = "In the Chinese, put a space between Chinese characters and Latin letters or digits; address the listener as 你, not 您, unless the original is formal; leave out filler words such as um, uh and you know; and keep well-known English terms, product names and brand names in English. Read the whole sentence a line belongs to before choosing its words, and write natural Chinese, not English word order.";

/// Replaces the line rule of a prompt when lines go as JSON segments.
const SEGMENT_RULE: &str = "The user sends a JSON object {\"segments\": [{\"id\": \"1\", \"text\": \"...\"}]}: each text is one subtitle line. Translate each with the lines around it in mind, as part of the sentence it belongs to, but keep the segments apart: do not merge, split, leave out or reorder them. Reply with only a JSON object {\"segments\": [{\"id\": \"1\", \"text\": \"...\"}]}, every id copied exactly and only the texts translated, with no code fence or remark.";

/// Text beyond this is sent in several requests, cut at line ends.
const REQUEST_LENGTH: usize = 3000;

/// The last lines sent, the context for the next request.
static RECENT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Any OpenAI-compatible Chat Completions endpoint.
#[derive(Clone, Debug)]
pub(crate) struct Ai {
    pub base_url: String,
    pub key: String,
    pub model: String,
    pub prompt: String,
    /// The tone's instruction, added to the system prompt.
    pub tone: String,
    /// Terms and their translations, one `原文=译文` per line.
    pub glossary: String,
    pub temperature: f64,
    /// How many lines before each request are sent along as context (for
    /// subtitles, the earlier cues), to be read but not translated.
    pub context_lines: usize,
}

fn tail(list: &[String], count: usize) -> Vec<String> {
    list[list.len().saturating_sub(count)..].to_vec()
}

pub(crate) fn is_local_url(url: &str) -> bool {
    let host = Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default();
    matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

/// Whether an endpoint can be asked with no key: Ollama, a custom one, or
/// one on this computer.
pub(crate) fn key_optional(preset: &str, base_url: &str) -> bool {
    preset == "ollama" || preset == "custom" || is_local_url(base_url)
}

/// `path` under `base_url`, or none when it is no web address. Plain http is
/// kept only for servers on this computer or the local network; the key goes
/// to any other over https.
pub(crate) fn endpoint(base_url: &str, path: &str) -> Option<Url> {
    let base = base_url.trim().trim_end_matches('/');
    let mut uri = Url::parse(&format!("{base}/{path}")).ok()?;
    if !matches!(uri.scheme(), "http" | "https") {
        return None;
    }
    let host = uri.host_str()?.to_owned();
    if uri.scheme() == "http" && !lang::is_local_host(&host) {
        let port = uri.port().filter(|p| *p != 80);
        uri.set_scheme("https").ok()?;
        uri.set_port(port).ok()?;
    }
    Some(uri)
}

fn wrong_address() -> Failure {
    Failure::new("The AI endpoint address or model name is wrong", &[])
}

/// `reply` without a surrounding ``` fence and trailing line breaks.
pub(crate) fn clean_reply(reply: &str) -> String {
    let mut text = reply.replace("\r\n", "\n").trim().to_owned();
    if text.starts_with("```") && text.ends_with("```") && text.len() >= 6 {
        let inner = match text.find('\n') {
            Some(first) if first < text.len() - 3 => text[first + 1..text.len() - 3].to_owned(),
            _ => text[3..text.len() - 3].to_owned(),
        };
        text = inner;
    }
    text.trim_end_matches('\n').to_owned()
}

/// The `count` translations in `reply`, by their ids 1 to `count`; none when
/// it is no such JSON or one is missing.
pub(crate) fn segments(reply: &str, count: usize) -> Option<Vec<String>> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    if end <= start {
        return None;
    }
    let json: Value = serde_json::from_str(&reply[start..=end]).ok()?;
    let list = json.get("segments")?.as_array()?;
    let mut by_id = std::collections::HashMap::new();
    for segment in list {
        if let Some(text) = segment.get("text").and_then(Value::as_str) {
            by_id.insert(
                dart_string(segment.get("id")),
                text.replace('\n', " ").trim().to_owned(),
            );
        }
    }
    (1..=count)
        .map(|i| by_id.get(&i.to_string()).cloned())
        .collect()
}

impl Ai {
    /// The `原文=译文` lines of the glossary.
    pub fn glossary_lines(&self) -> Vec<String> {
        self.glossary
            .split(['\n', ';', '；'])
            .filter(|line| line.contains(['=', '＝']) && line.trim().chars().count() > 2)
            .map(|line| line.trim().to_owned())
            .collect()
    }

    /// The glossary lines whose original appears in `text`, ignoring case, so
    /// a long glossary costs nothing on lines that use none of it.
    pub fn glossary_for(&self, text: &str) -> Vec<String> {
        let lower = text.to_lowercase();
        self.glossary_lines()
            .into_iter()
            .filter(|line| {
                let original = line.split(['=', '＝']).next().unwrap_or_default();
                lower.contains(&original.trim().to_lowercase())
            })
            .collect()
    }

    /// The system prompt with the target, line count, style and the terms
    /// `text` uses filled in.
    pub fn system_prompt(
        &self,
        target: &str,
        count: usize,
        context: &[String],
        text: &str,
        from: Option<&str>,
    ) -> String {
        let terms = self.glossary_for(text);
        let mut parts = vec![
            self.prompt
                .replace("{target}", lang::by_code(target).english)
                .replace("{lines}", &count.to_string()),
        ];
        if target.to_lowercase().starts_with("zh")
            && prompt_presets().iter().any(|p| p.text == self.prompt)
        {
            parts.push(CHINESE_STYLE.to_owned());
        }
        if !self.tone.is_empty() {
            parts.push(self.tone.clone());
        }
        if let Some(from) = from {
            let name = lang::of_tag(from).map_or(from, |l| l.english);
            parts.push(format!(
                "The text is in {name}, even where a word looks like another language."
            ));
        }
        if !terms.is_empty() {
            parts.push(format!(
                "Always translate these terms as given (original = translation):\n{}",
                terms.join("\n")
            ));
        }
        if !context.is_empty() {
            parts.push(format!(
                "For context only, these lines came just before; do not translate or repeat them:\n{}",
                context.join("\n")
            ));
        }
        parts.join("\n\n")
    }

    /// `text` in `target`, a request at a time cut at line ends.
    pub async fn translate_uncached(
        &self,
        text: &str,
        target: &str,
        from: Option<&str>,
    ) -> Done<String> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
        let indexes: Vec<usize> = (0..lines.len())
            .filter(|&i| !lines[i].trim().is_empty())
            .collect();
        let mut start = 0;
        while start < indexes.len() {
            let mut end = start;
            let mut length = 0;
            while end < indexes.len()
                && (end == start || length + lines[indexes[end]].chars().count() < REQUEST_LENGTH)
            {
                length += lines[indexes[end]].chars().count() + 1;
                end += 1;
            }
            let part = &indexes[start..end];
            let asked: Vec<String> = part.iter().map(|&i| lines[i].to_owned()).collect();
            let result = self.translate_piece(&asked, target, None, from).await?;
            for (&i, line) in part.iter().zip(result) {
                out[i] = line;
            }
            start = end;
        }
        Ok(out.join("\n"))
    }

    /// `text` in `target`, with `before` (the lines that came just before it,
    /// as subtitle sentences do) sent along to read but not translate. Not
    /// cached: the same line can read differently after other lines.
    pub async fn translate_in_context(
        &self,
        text: &str,
        target: &str,
        before: &[String],
        from: Option<&str>,
    ) -> Done<String> {
        if text.trim().is_empty() {
            return Ok(text.to_owned());
        }
        let lines: Vec<&str> = text.split('\n').collect();
        let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
        let indexes: Vec<usize> = (0..lines.len())
            .filter(|&i| !lines[i].trim().is_empty())
            .collect();
        let asked: Vec<String> = indexes.iter().map(|&i| lines[i].to_owned()).collect();
        let given = tail(before, self.context_lines);
        let result = self
            .translate_piece(&asked, target, Some(given), from)
            .await?;
        for (&i, line) in indexes.iter().zip(result) {
            out[i] = line;
        }
        Ok(out.join("\n"))
    }

    async fn translate_piece(
        &self,
        lines: &[String],
        target: &str,
        given: Option<Vec<String>>,
        from: Option<&str>,
    ) -> Done<Vec<String>> {
        let input = lines.join("\n");
        let context = match &given {
            Some(given) => given.clone(),
            None if self.context_lines == 0 => Vec::new(),
            None => tail(
                &RECENT.lock().unwrap_or_else(PoisonError::into_inner),
                self.context_lines,
            ),
        };
        if given.is_none() && self.context_lines > 0 {
            let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
            recent.extend_from_slice(lines);
            let kept = tail(&recent, self.context_lines);
            *recent = kept;
        }
        // Several lines go as numbered segments in JSON, matched back by
        // number, so a model that joins two lines cannot shift the rest; one
        // that does not answer in JSON gets them as lines.
        if lines.len() > 1 {
            let reply = self.ask_segments(lines, target, &context, from).await?;
            if let Some(numbered) = segments(&reply, lines.len()) {
                return Ok(numbered);
            }
        }
        let split =
            |reply: String| -> Vec<String> { reply.split('\n').map(str::to_owned).collect() };
        let first = split(
            self.ask(&input, lines.len(), target, None, &context, from)
                .await?,
        );
        if first.len() == lines.len() {
            return Ok(first);
        }
        let note = format!("Return exactly {} lines.", lines.len());
        let second = split(
            self.ask(&input, lines.len(), target, Some(&note), &context, from)
                .await?,
        );
        if second.len() == lines.len() {
            return Ok(second);
        }
        Err(Failure::new(
            "The AI returned a different number of lines, so the subtitles cannot be aligned",
            &[],
        ))
    }

    async fn ask_segments(
        &self,
        lines: &[String],
        target: &str,
        context: &[String],
        from: Option<&str>,
    ) -> Done<String> {
        let input = lines.join("\n");
        let rule = LINE_RULE.replace("{lines}", &lines.len().to_string());
        let system = self
            .system_prompt(target, lines.len(), context, &input, from)
            .replace(&rule, "");
        let user = json!({
            "segments": lines
                .iter()
                .enumerate()
                .map(|(i, line)| json!({"id": (i + 1).to_string(), "text": line}))
                .collect::<Vec<_>>(),
        });
        self.chat(
            vec![
                ("system", format!("{system}\n\n{SEGMENT_RULE}")),
                ("user", user.to_string()),
            ],
            self.temperature,
            Duration::from_secs(60),
        )
        .await
    }

    async fn ask(
        &self,
        input: &str,
        count: usize,
        target: &str,
        note: Option<&str>,
        context: &[String],
        from: Option<&str>,
    ) -> Done<String> {
        let mut messages = vec![
            (
                "system",
                self.system_prompt(target, count, context, input, from),
            ),
            ("user", input.to_owned()),
        ];
        if let Some(note) = note {
            messages.push(("user", note.to_owned()));
        }
        self.chat(messages, self.temperature, Duration::from_secs(60))
            .await
    }

    /// One answer to `user` under `system`, such as a summary; not cached.
    pub async fn complete(&self, system: &str, user: &str, temperature: f64) -> Done<String> {
        self.chat(
            vec![("system", system.to_owned()), ("user", user.to_owned())],
            temperature,
            Duration::from_secs(120),
        )
        .await
    }

    async fn chat(
        &self,
        messages: Vec<(&str, String)>,
        temperature: f64,
        timeout: Duration,
    ) -> Done<String> {
        let uri = endpoint(&self.base_url, "chat/completions").ok_or_else(wrong_address)?;
        let body = json!({
            "model": self.model,
            "temperature": temperature,
            "messages": messages
                .iter()
                .map(|(role, content)| json!({"role": role, "content": content}))
                .collect::<Vec<_>>(),
        });
        // A model on this computer shares its processor or graphics card with
        // the video and answers requests one after another: it gets longer.
        let timeout = if is_local_url(&self.base_url) {
            timeout * 3
        } else {
            timeout
        };
        let mut headers = vec![("Content-Type", "application/json".to_owned())];
        if !self.key.trim().is_empty() {
            headers.push(("Authorization", format!("Bearer {}", self.key.trim())));
        }
        let reply = post(
            uri,
            &headers,
            body.to_string(),
            &[
                (401, message("The AI API key is not valid", &[])),
                (
                    404,
                    message("The AI endpoint address or model name is wrong", &[]),
                ),
            ],
            timeout,
        )
        .await?;
        let data = decode(&reply)?;
        let content = data
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str);
        match content {
            Some(content) => Ok(clean_reply(content)),
            None => Err(Failure::unrecognized()),
        }
    }
}

/// The models `base_url` lists at `/models`, for picking one.
pub(crate) async fn list_models(base_url: &str, key: &str) -> Done<Vec<String>> {
    let uri = endpoint(base_url, "models").ok_or_else(wrong_address)?;
    let mut request = http::client().get(uri);
    if !key.trim().is_empty() {
        request = request.header("Authorization", format!("Bearer {}", key.trim()));
    }
    let (status, body) = send(request, Duration::from_secs(20)).await?;
    if status == 401 {
        return Err(Failure::new("The AI API key is not valid", &[]));
    }
    if status != 200 {
        return Err(Failure::unavailable(status));
    }
    model_ids(&decode(&utf8(&body))?).ok_or_else(Failure::unrecognized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ai(prompt: &str) -> Ai {
        Ai {
            base_url: "https://x.test/v1".into(),
            key: String::new(),
            model: "m".into(),
            prompt: prompt.into(),
            tone: String::new(),
            glossary: String::new(),
            temperature: 0.2,
            context_lines: 0,
        }
    }

    #[test]
    fn replies_lose_their_fence() {
        assert_eq!(clean_reply("```\nhello\n```"), "hello");
        assert_eq!(clean_reply("```json\n{\"a\":1}\n```\n"), "{\"a\":1}");
        assert_eq!(clean_reply("``````"), "");
        assert_eq!(clean_reply("```x```"), "x");
        assert_eq!(clean_reply("  plain\r\ntext \n\n"), "plain\ntext");
        assert_eq!(clean_reply("```\nopen"), "```\nopen");
    }

    #[test]
    fn segments_are_matched_by_id() {
        let reply = "Sure: {\"segments\": [{\"id\": \"2\", \"text\": \"b\\nb\"}, {\"id\": 1, \"text\": \" a \"}]} done";
        assert_eq!(
            segments(reply, 2),
            Some(vec!["a".to_owned(), "b b".to_owned()])
        );
        assert_eq!(segments(reply, 3), None);
        assert_eq!(segments("no json", 1), None);
        assert_eq!(segments("{\"segments\": 1}", 1), None);
        assert_eq!(segments("} {", 1), None);
    }

    #[test]
    fn the_glossary_keeps_only_terms_the_text_uses() {
        let mut a = ai("p");
        a.glossary = "Rust=锈\nGo＝围棋; x=;\nnothing;no=ok".into();
        assert_eq!(a.glossary_lines(), ["Rust=锈", "Go＝围棋", "no=ok"]);
        assert_eq!(a.glossary_for("I like rust"), ["Rust=锈"]);
        assert!(a.glossary_for("zzz").is_empty());
    }

    #[test]
    fn the_system_prompt_is_assembled() {
        let presets = prompt_presets();
        let mut a = ai(&presets[0].text);
        a.tone = tone_by_id("formal").instruction.into();
        a.glossary = "NSH=NSH".into();
        let prompt = a.system_prompt("zh-CN", 3, &["before".into()], "about nsh", Some("en-orig"));
        assert!(prompt.contains("into Simplified Chinese."));
        assert!(prompt.contains("The input has 3 lines. Output exactly 3 lines"));
        assert!(prompt.contains("put a space between Chinese characters"));
        assert!(prompt.contains("Use a formal, polite tone."));
        assert!(prompt.contains("The text is in English, even where"));
        assert!(prompt.contains("(original = translation):\nNSH=NSH"));
        assert!(prompt.ends_with("do not translate or repeat them:\nbefore"));
        let plain = ai("custom {target}").system_prompt("fr", 1, &[], "", None);
        assert_eq!(plain, "custom French");
        let custom_zh = ai("custom {target}").system_prompt("zh-TW", 1, &[], "", None);
        assert_eq!(custom_zh, "custom Traditional Chinese");
    }

    #[test]
    fn endpoints_keep_the_key_off_plain_http() {
        let e = |base: &str| endpoint(base, "chat/completions").map(|u| u.to_string());
        assert_eq!(
            e("https://api.openai.com/v1/").as_deref(),
            Some("https://api.openai.com/v1/chat/completions")
        );
        assert_eq!(
            e("http://localhost:11434/v1").as_deref(),
            Some("http://localhost:11434/v1/chat/completions")
        );
        assert_eq!(
            e("http://example.com/v1").as_deref(),
            Some("https://example.com/v1/chat/completions")
        );
        assert_eq!(
            e("http://example.com:8080/v1").as_deref(),
            Some("https://example.com:8080/v1/chat/completions")
        );
        assert_eq!(
            e("http://192.168.1.2/v1").as_deref(),
            Some("http://192.168.1.2/v1/chat/completions")
        );
        assert_eq!(e("ftp://x/v1"), None);
        assert_eq!(e(""), None);
        assert_eq!(e("not a url"), None);
    }

    #[test]
    fn a_key_is_optional_on_this_computer() {
        assert!(key_optional("ollama", ""));
        assert!(key_optional("custom", "https://x"));
        assert!(key_optional("openai", "http://127.0.0.1:1234/v1"));
        assert!(!key_optional("openai", "https://api.openai.com/v1"));
    }

    #[test]
    fn presets_are_complete() {
        assert_eq!(AI_PRESETS.len(), 17);
        assert_eq!(AI_PRESETS[0].id, "openai");
        assert_eq!(prompt_presets().len(), 3);
        assert_eq!(TONES.len(), 10);
        assert_eq!(tone_by_id("nope").id, "default");
        assert!(
            prompt_presets()
                .iter()
                .all(|p| p.text.contains("{target}") && p.text.contains("{lines}"))
        );
    }
}
