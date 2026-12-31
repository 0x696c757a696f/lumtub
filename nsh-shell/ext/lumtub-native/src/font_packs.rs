//! Fonts the system has not got, fetched as data packs when a text needs
//! one (lib/app/cjk_font_actions.dart): Japanese, Korean and traditional
//! Chinese faces for a Linux without Noto Sans CJK and for libass on iOS,
//! and the other scripts' for Linux (`lumtub_subtitle::font_packs`). Every
//! other system has them all. And, on every system, the pixel face a pixel
//! skin draws the interface's language in.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};

use lumtub_net::http;
use lumtub_subtitle::font_packs::{CJK, CjkPack, PixelPack, SCRIPTS, cjk_for, pixel_for};
use lumtub_subtitle::libass_layout;
use nsh_core::prelude::*;

use crate::skin_theme::is_pixel_face;
use crate::{fonts, packs, skins};

const OS: &str = std::env::consts::OS;

/// What was found missing in this run: each asked about once.
#[derive(Default)]
struct Asked {
    /// Packs looked for.
    cjk: BTreeSet<&'static str>,
    /// Scripts, each with whether the system has no font for it.
    scripts: HashMap<&'static str, bool>,
    /// Pixel packs looked for.
    pixel: BTreeSet<&'static str>,
    /// Families the interface can draw in.
    registered: BTreeSet<String>,
}

static ASKED: LazyLock<Mutex<Asked>> = LazyLock::new(Mutex::default);

fn asked() -> MutexGuard<'static, Asked> {
    ASKED.lock().expect("lock poisoned by a panic")
}

/// The font [name] in the pack [id], when it is downloaded.
fn font_in(id: &str, name: &str) -> Option<PathBuf> {
    packs::installed_files(id)
        .into_iter()
        .find(|file| name_of(file) == name)
}

/// The font in [pack], when it is downloaded.
fn cjk_file(pack: &CjkPack) -> Option<PathBuf> {
    font_in(pack.id, pack.file)
}

/// The family downloaded for text in [language].
pub(crate) fn cjk_family(language: &str) -> Option<&'static str> {
    let pack = cjk_for(OS, language)?;
    cjk_file(pack).map(|_| pack.family)
}

/// The downloaded fonts of the scripts the system has none for: family and
/// file by script.
fn script_fonts() -> HashMap<String, (String, PathBuf)> {
    let missing: Vec<&'static str> = asked()
        .scripts
        .iter()
        .filter_map(|(script, missing)| missing.then_some(*script))
        .collect();
    if missing.is_empty() {
        return HashMap::new();
    }
    let files = packs::installed_files(SCRIPTS);
    let names: Vec<String> = files.iter().map(|f| name_of(f)).collect();
    missing
        .into_iter()
        .filter_map(|script| {
            let (name, family) = libass_layout::script_font(&names, script)?;
            let at = names.iter().position(|n| n == name)?;
            Some((script.to_owned(), (family, files[at].clone())))
        })
        .collect()
}

fn name_of(file: &Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The families of [script_fonts], for a line's stretches in them.
pub(crate) fn script_families() -> HashMap<String, String> {
    script_fonts()
        .into_iter()
        .map(|(script, (family, _))| (script, family))
        .collect()
}

/// The fonts downloaded, for the interface's font stacks in [language];
/// those it was not given yet ([FontPacks::ready]) are left out.
pub(crate) fn downloaded(language: &str) -> fonts::Downloaded {
    let registered = asked().registered.clone();
    let mut scripts: Vec<String> = script_families().into_values().collect();
    scripts.retain(|family| registered.contains(family));
    scripts.sort();
    fonts::Downloaded {
        cjk: CJK
            .iter()
            .filter(|pack| registered.contains(pack.family))
            .map(|pack| (pack.form.to_owned(), pack.family.to_owned()))
            .collect(),
        scripts,
        pixel: pixel_for(language)
            .filter(|pack| registered.contains(pack.family))
            .map(|pack| pack.family.to_owned()),
    }
}

/// Every downloaded font in use, the family of each beside it.
fn in_use() -> Vec<(String, PathBuf)> {
    let mut used: Vec<(String, PathBuf)> = CJK
        .iter()
        .filter(|pack| cjk_for(OS, pack.form).is_some())
        .filter_map(|pack| Some((pack.family.to_owned(), cjk_file(pack)?)))
        .collect();
    used.extend(script_fonts().into_values());
    used
}

/// The folder libass reads fonts from beside the system's: links to those
/// the app carries (iOS) and those downloaded. None where there are none.
#[cfg(any(target_os = "linux", target_os = "ios"))]
pub(crate) fn subtitle_folder() -> Option<PathBuf> {
    #[cfg(target_os = "ios")]
    let own = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("SubtitleFonts")))
        .filter(|fonts| fonts.is_dir());
    #[cfg(target_os = "linux")]
    let own: Option<PathBuf> = None;
    let used = in_use();
    if used.is_empty() {
        return own;
    }
    let mut files: Vec<PathBuf> = used.into_iter().map(|(_, file)| file).collect();
    if let Some(own) = &own {
        files.extend(std::fs::read_dir(own).ok()?.flatten().map(|e| e.path()));
    }
    let folder = crate::ytdlp::app_root()?
        .join("cache")
        .join("downloaded-fonts");
    linked(&folder, &files).map_or_else(
        |e| {
            crate::app_warn!("Could not gather the downloaded fonts: {}", e.kind());
            own
        },
        |()| Some(folder.clone()),
    )
}

/// Makes [folder] hold links to [files] and nothing else. One that does is
/// left as it is: libass may be reading it.
#[cfg(any(target_os = "linux", target_os = "ios"))]
fn linked(folder: &Path, files: &[PathBuf]) -> std::io::Result<()> {
    static LINKING: Mutex<()> = Mutex::new(());
    let _one = LINKING.lock().expect("lock poisoned by a panic");
    let wanted: BTreeSet<PathBuf> = files.iter().cloned().collect();
    let held: BTreeSet<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|link| std::fs::read_link(link.path()).unwrap_or_default())
        .collect();
    if held == wanted {
        return Ok(());
    }
    if folder.exists() {
        std::fs::remove_dir_all(folder)?;
    }
    std::fs::create_dir_all(folder)?;
    for file in files {
        std::os::unix::fs::symlink(file, folder.join(name_of(file)))?;
    }
    Ok(())
}

/// Whether fontconfig knows no font for [pattern]; false when it cannot be
/// asked, so nothing is downloaded on a guess.
#[cfg(target_os = "linux")]
async fn lacks(pattern: String) -> bool {
    http::runtime()
        .spawn_blocking(move || {
            crate::proxy::program_output("fc-list", &[&pattern, "family"])
                .is_some_and(|out| out.trim().is_empty())
        })
        .await
        .unwrap_or(false)
}

/// iOS: libass is given only the app's own fonts.
#[cfg(not(target_os = "linux"))]
async fn lacks(_: String) -> bool {
    cfg!(target_os = "ios")
}

/// Installs pack [id] unless what is wanted of it is [here]; whether it is
/// now. [file] is the one wanted of it, none for any.
async fn install(id: &'static str, file: Option<&str>, why: &str, here: impl Fn() -> bool) -> bool {
    if here() {
        return true;
    }
    // An older version without it, installed or only listed by the catalog
    // kept, is replaced by the newest catalog's.
    if !packs::offers(id, file) || !packs::installed_files(id).is_empty() {
        packs::refresh_now().await;
    }
    if !packs::offers(id, file) {
        crate::app_info!("No data pack {id} to download");
        return false;
    }
    crate::app_info!("Downloading {id}: a font for {why}");
    packs::install_now(id.to_owned()).await.is_ok() && here()
}

/// Gets the face for text in [language] when this system has none for it;
/// whether one came. Asked about once in a run.
async fn ensure_cjk(language: &str) -> bool {
    let Some(pack) = cjk_for(OS, language) else {
        return false;
    };
    if cjk_file(pack).is_some() || !asked().cjk.insert(pack.id) {
        return false;
    }
    lacks(format!(":lang={}", pack.fontconfig)).await
        && install(pack.id, Some(pack.file), pack.form, || {
            cjk_file(pack).is_some()
        })
        .await
}

/// Gets fonts for the scripts in [text] this Linux has none for; whether
/// the ones in use changed. Each script is asked about once in a run, again
/// after a download that failed.
#[cfg(any(target_os = "linux", target_os = "ios"))]
async fn ensure_scripts(text: &str) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let mut wanted = Vec::new();
    for (script, sample) in lumtub_subtitle::subtitle_fonts::scripts_in(text) {
        if asked().scripts.contains_key(script) {
            continue;
        }
        let missing = lacks(format!(":charset={sample:x}")).await;
        asked().scripts.insert(script, missing);
        if missing {
            wanted.push(script);
        }
    }
    if wanted.is_empty() {
        return false;
    }
    let came = install(SCRIPTS, None, &wanted.join(", "), || {
        !packs::installed_files(SCRIPTS).is_empty()
    })
    .await;
    if !came {
        asked().scripts.retain(|script, _| !wanted.contains(script));
    }
    came
}

/// Gets the fonts a subtitle in [language] holding [text] needs and this
/// system lacks; whether the ones in use changed.
#[cfg(any(target_os = "linux", target_os = "ios"))]
pub(crate) async fn for_subtitle(language: &str, text: &str) -> bool {
    let cjk = ensure_cjk(language).await;
    ensure_scripts(text).await || cjk
}

/// Fonts downloaded where the system has none for a language.
#[module]
pub struct FontPacks;

#[module]
impl FontPacks {
    /// Gives the interface the downloaded fonts, after getting the one text
    /// in `language` needs where this system has none ("" asks for none);
    /// whether `Skins.theme` names more fonts now.
    pub async fn ready(language: String) -> bool {
        if !cfg!(target_os = "linux") {
            return false;
        }
        let fonts = http::runtime().spawn(async move {
            ensure_cjk(&language).await;
            let known = asked().registered.clone();
            let mut read = Vec::new();
            for (family, file) in in_use() {
                if !known.contains(&family)
                    && let Ok(data) = tokio::fs::read(file).await
                {
                    read.push((family, data));
                }
            }
            read
        });
        let mut more = false;
        for (family, data) in fonts.await.unwrap_or_default() {
            more |= register(family, data).await;
        }
        more
    }

    /// Gives the interface the pixel face for `language` where the skin `id`
    /// has a pixel face of its own; whether `Skins.theme` names it now.
    pub async fn for_skin(id: String, language: String) -> bool {
        let Some(pack) = pixel_for(&language) else {
            return false;
        };
        let fonts = skins::fonts_of(&id);
        let pixel = |face: &Option<String>| face.as_deref().is_some_and(is_pixel_face);
        if !(pixel(&fonts.display) || pixel(&fonts.mono))
            || asked().registered.contains(pack.family)
        {
            return false;
        }
        match http::runtime().spawn(pixel_face(pack)).await {
            Ok(Some(data)) => register(pack.family.to_owned(), data).await,
            _ => false,
        }
    }
}

/// Gives the interface a font; whether it is a new one.
async fn register(family: String, data: Vec<u8>) -> bool {
    match register_font(data).await {
        Ok(_) => asked().registered.insert(family),
        Err(reason) => {
            crate::app_warn!("Could not load the font {family}: {reason}");
            false
        }
    }
}

/// The pixel face in [pack], downloaded first when it is not here. Asked
/// about once in a run.
async fn pixel_face(pack: &'static PixelPack) -> Option<Vec<u8>> {
    let file = || font_in(pack.id, pack.file);
    if file().is_none() {
        if !asked().pixel.insert(pack.id) {
            return None;
        }
        install(pack.id, Some(pack.file), "a pixel skin", || {
            file().is_some()
        })
        .await;
    }
    tokio::fs::read(file()?).await.ok()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_folder_holds_links_to_the_fonts_in_use_only() {
        use std::os::unix::fs::MetadataExt;
        let root = std::env::temp_dir().join(format!("lumtub-fonts-test-{}", std::process::id()));
        let folder = root.join("links");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.ttf"), "old").unwrap();
        let font = root.join("NotoSansJP.ttf");
        std::fs::write(&font, "font").unwrap();
        linked(&folder, std::slice::from_ref(&font)).unwrap();
        let names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| name_of(&e.path()))
            .collect();
        assert_eq!(names, ["NotoSansJP.ttf"]);
        assert_eq!(
            std::fs::read(folder.join("NotoSansJP.ttf")).unwrap(),
            b"font"
        );
        assert!(font.is_file());
        // The same fonts again: the folder libass may be reading stays.
        let made = std::fs::metadata(&folder).unwrap().ino();
        linked(&folder, std::slice::from_ref(&font)).unwrap();
        assert_eq!(std::fs::metadata(&folder).unwrap().ino(), made);
        let _ = std::fs::remove_dir_all(root);
    }
}
