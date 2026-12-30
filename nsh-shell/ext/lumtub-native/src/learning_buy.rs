//! Buying the learning pack (lib/learning/learning.dart `claimLicense`,
//! `loadDevices`, `removeDevice`, `cardCheckoutLink`): asking the license
//! server for the code of an order, the devices a code is on, and where the
//! card checkout is. The server's address is published on the `learning`
//! release; payment and sync servers are only ever asked from here.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lumtub_net::http;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::learning::{
    Activation, RELEASE, TRIAL_PER_DAY, activate, check_in, server, state, take_devices,
};
use crate::learning_license::License;

/// What the buyer agreed to when claiming (`learningConsentVersion`).
const CONSENT: &str = "digital-content-v1";

/// The card checkout files on the `learning` release and the host each
/// must be on: Ko-fi's shop, else Creem's, else Polar's.
const CHECKOUTS: [(&str, &str); 3] = [
    ("kofi-checkout.txt", "ko-fi.com"),
    ("creem-checkout.txt", "creem.io"),
    ("polar-checkout.txt", "polar.sh"),
];

/// The alphabet of referral codes: letters and digits that cannot be
/// mistaken for each other.
const REFERRAL_LETTERS: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// A referral code as written: capitals, no spaces or dashes; empty when
/// it is not shaped like one (`normalReferral`, `isReferralCode`).
fn referral_of(text: &str) -> String {
    let code: String = text
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if code.chars().count() == 6 && code.chars().all(|c| REFERRAL_LETTERS.contains(c)) {
        code
    } else {
        String::new()
    }
}

/// What the server answered to a claim.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Claimed {
    /// `ok`, `notFound`, `busy`, `offline`, `revoked` or `devices`.
    pub result: String,
    /// When the server recorded the buyer's consent, as it wrote it.
    pub consent: String,
    /// The code, when the order has one the device list is too full to take.
    pub code: String,
}

fn claimed(result: &str, consent: &str) -> Claimed {
    Claimed {
        result: result.into(),
        consent: consent.into(),
        code: String::new(),
    }
}

/// Who the contact for orders, refunds and questions is.
const CONTACT: &str = "7poad30n5@mozmail.com";
/// The pack as a one-off item on Afdian (Alipay, WeChat).
const AFDIAN_ITEM: &str = "https://afdian.com/item/1257acd0e5cc11f1a9d05254001e7c00";
/// The two-person pack: one order, two codes of their own.
const AFDIAN_DUO: &str = "https://afdian.com/item/d54d9db8eb7511f1a75152540025c377";
/// The same on Ko-fi (card, PayPal); while the pre-sale runs, the shop's
/// discount link, which takes the early bird code to it too.
const KOFI_DUO: &str = "https://ko-fi.com/0x696c757a696f/link/ACTUAL25";
/// The price, and the pre-sale price while it runs (`learningPresale`), in
/// euros and yuan.
const PRICE: (&str, &str) = ("€16", "¥89");
const PRESALE: (&str, &str) = ("€12", "¥69");
const DUO_YUAN: &str = "¥118";
const DUO_EURO: &str = "€19.50";
/// The last day of the pre-sale price, 2027-01-03, through the Christmas
/// and New Year holidays; as days since 1970.
const PRESALE_ENDS: i64 = 20_821;
const PRESALE_DAY: (u8, &str) = (3, "January");

/// The card checkout, asked until it answers.
static CHECKOUT: OnceCell<String> = OnceCell::const_new();

/// What the pack costs, as shown in the interface's language.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Offer {
    pub price: String,
    pub presale: String,
    pub duo_yuan: String,
    pub duo_euro: String,
    pub contact: String,
    /// The free lookups a day after the trial.
    pub trial_per_day: f64,
}

fn chinese(language: &str) -> bool {
    language.starts_with("zh")
}

/// A price: in yuan too for a Chinese interface.
fn shown((euro, yuan): (&str, &str), language: &str) -> String {
    if chinese(language) {
        format!("{yuan} / {euro}")
    } else {
        euro.to_owned()
    }
}

/// The pre-sale's last day until it has passed ("3 January", in Chinese
/// "1 月 3 日"), `now` being local time in milliseconds since 1970.
fn deadline(now: i64, language: &str) -> Option<String> {
    if now > (PRESALE_ENDS + 1) * 86_400_000 {
        return None;
    }
    let (day, month) = PRESALE_DAY;
    Some(if chinese(language) {
        format!("1 月 {day} 日")
    } else {
        format!("{day} {month}")
    })
}

/// The first card checkout file published with an address on its host.
async fn published_checkout() -> String {
    for (file, host) in CHECKOUTS {
        let answer = http::client()
            .get(format!("{RELEASE}/{file}"))
            .timeout(Duration::from_secs(15))
            .send()
            .await;
        let Ok(answer) = answer else {
            return String::new();
        };
        if !answer.status().is_success() {
            continue;
        }
        let text = http::read_text(answer).await.unwrap_or_default();
        if let Ok(url) = reqwest::Url::parse(text.trim())
            && url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|h| h == host || h.ends_with(&format!(".{host}")))
        {
            return url.to_string();
        }
    }
    String::new()
}

/// The license server's side of buying.
#[module]
pub struct LearningBuy;

#[module]
impl LearningBuy {
    /// Asks for the code of a purchase from `source` (`afdian`, `polar`,
    /// `kofi`): the order number, and for the card shops the email paid
    /// with too; keeps the code when the server has one.
    pub async fn claim(source: String, order: String, email: String) -> Claimed {
        if !["afdian", "creem", "polar", "kofi"].contains(&source.as_str()) {
            return claimed("notFound", "");
        }
        let (referral, device) = {
            let s = state();
            (referral_of(&s.friend_referral), s.device.clone())
        };
        let Some(server) = server().await else {
            return claimed("offline", "");
        };
        let mut ask = json!({"source": source, "order": order.trim(), "consent": CONSENT});
        if source != "afdian" {
            ask["email"] = json!(email.trim());
        }
        if !referral.is_empty() {
            ask["ref"] = json!(referral);
            ask["device"] = json!(device);
        }
        let response = http::client()
            .post(format!("{}/claim", server.trim_end_matches('/')))
            .header("content-type", "application/json")
            .body(ask.to_string())
            .timeout(Duration::from_secs(30))
            .send()
            .await;
        let Ok(response) = response else {
            return claimed("offline", "");
        };
        let status = response.status().as_u16();
        if status == 429 {
            return claimed("busy", "");
        }
        let text = http::read_text(response).await.unwrap_or_default();
        if status == 403 {
            state().last_refunded = text.contains("refunded");
            return claimed("revoked", "");
        }
        let answer: Value = if status == 200 {
            serde_json::from_str(&text).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let consent = answer["consented"].as_str().unwrap_or_default();
        if let Some(extra) = answer["extra"].as_array() {
            let mut s = state();
            for code in extra.iter().filter_map(Value::as_str) {
                if !s.share_codes.iter().any(|c| c == code) {
                    s.share_codes.push(code.to_owned());
                }
            }
        }
        let Some(code) = answer["code"].as_str() else {
            return claimed(if status >= 500 { "offline" } else { "notFound" }, consent);
        };
        let result = match crate::learning::Learning::enter_license(code.to_owned())
            .await
            .as_str()
        {
            "ok" | "offline" => "ok",
            "revoked" => "revoked",
            "devices" => "devices",
            _ => "notFound",
        };
        Claimed {
            code: if result == "devices" {
                code.to_owned()
            } else {
                String::new()
            },
            ..claimed(result, consent)
        }
    }

    /// The prices and whom to ask.
    pub fn offer(language: String) -> Offer {
        Offer {
            price: shown(PRICE, &language),
            presale: shown(PRESALE, &language),
            duo_yuan: DUO_YUAN.into(),
            duo_euro: DUO_EURO.into(),
            contact: CONTACT.into(),
            trial_per_day: TRIAL_PER_DAY as f64,
        }
    }

    /// The pre-sale's last day while it runs; `offset` is the minutes the
    /// local clock is east of UTC.
    pub fn presale_deadline(language: String, offset: f64) -> Option<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        deadline(now + offset as i64 * 60_000, &language)
    }

    /// Where to buy: `card` (the card checkout, or Afdian while there is
    /// none), `afdian`, `duoAfdian`, `duoKofi`, or `suggested`, which by
    /// the interface's `language` is Afdian for Chinese and the card shops
    /// otherwise.
    pub async fn shop(kind: String, language: String) -> String {
        match kind.as_str() {
            "duoAfdian" => AFDIAN_DUO.into(),
            "duoKofi" => KOFI_DUO.into(),
            "afdian" => AFDIAN_ITEM.into(),
            "suggested" if chinese(&language) => AFDIAN_ITEM.into(),
            _ => {
                let card = Self::card_checkout().await;
                if card.is_empty() {
                    AFDIAN_ITEM.into()
                } else {
                    card
                }
            }
        }
    }

    /// The card checkout, published on the `learning` release so it can
    /// change without an app update; empty while card payments are closed.
    pub async fn card_checkout() -> String {
        // Only an address is kept: out of reach once is asked again.
        let asked = CHECKOUT.get_or_try_init(|| async {
            let url = published_checkout().await;
            (!url.is_empty()).then_some(url).ok_or(())
        });
        asked.await.cloned().unwrap_or_default()
    }

    /// Reads the devices `code` (or the kept code, when empty) is active
    /// on from the server into the state; false when it is out of reach.
    pub async fn load_devices(code: String) -> bool {
        if code.trim().is_empty() {
            if state().license.is_none() {
                return false;
            }
            check_in().await;
            return true;
        }
        let Some(license) = License::parse(&code) else {
            return false;
        };
        match activate(&license).await {
            Activation::Offline => false,
            Activation::Ok(_) => {
                crate::learning::Learning::enter_license(code).await;
                true
            }
            _ => true,
        }
    }

    /// Takes `device` off the list of `code` (or the kept code, when
    /// empty), freeing its slot.
    pub async fn remove_device(device: String, code: String) -> bool {
        let code = if code.trim().is_empty() {
            state().license.as_ref().map(|l| l.code.clone())
        } else {
            License::parse(&code).map(|l| l.code)
        };
        let (Some(code), Some(server)) = (code, server().await) else {
            return false;
        };
        let response = http::client()
            .post(format!("{}/deactivate", server.trim_end_matches('/')))
            .header("content-type", "application/json")
            .body(json!({"code": code, "device": device}).to_string())
            .timeout(Duration::from_secs(20))
            .send()
            .await;
        let Ok(response) = response else {
            return false;
        };
        if response.status().as_u16() != 200 {
            return false;
        }
        let answer: Value = response
            .text()
            .await
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        take_devices(&answer);
        true
    }

    /// The kept code, for the record of a purchase.
    pub fn code() -> String {
        state()
            .license
            .as_ref()
            .map_or_else(String::new, |l| l.code.clone())
    }

    /// Writes the record of a purchase into the download folder so the
    /// buyer has it on a durable medium; its path, or none.
    pub fn keep_record(order: String, text: String) -> Option<String> {
        let safe: String = order
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let folder = std::path::PathBuf::from(crate::downloads::directory());
        std::fs::create_dir_all(&folder).ok()?;
        let path = folder.join(format!("Lumtub-purchase-{safe}.txt"));
        std::fs::write(&path, format!("{text}\n")).ok()?;
        Some(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presale_ends_after_the_third_of_january_2027() {
        let after = 1_799_020_800_000;
        assert_eq!(deadline(after, "en").as_deref(), Some("3 January"));
        assert_eq!(deadline(after, "zh-CN").as_deref(), Some("1 月 3 日"));
        assert_eq!(deadline(after + 1, "en"), None);
        assert_eq!(shown(PRICE, "zh"), "¥89 / €16");
        assert_eq!(shown(PRESALE, "en"), "€12");
    }

    #[test]
    fn referral_codes_are_normalised_and_checked() {
        assert_eq!(referral_of(" ab-c d2 3"), "ABCD23");
        assert_eq!(referral_of("ABCD2"), "");
        assert_eq!(referral_of("ABCD0O"), "");
    }
}
