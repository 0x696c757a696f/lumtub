//! The libmpv builds the Windows app downloads beside the one it came with
//! (lib/libmpv_updates.dart, windows/runner/libmpv_loader.cpp): which copy
//! a start loads, when a copy counts as good, and when it is set aside for
//! good. The state is four small text files in `components/mpv`, written as
//! the Flutter app writes them:
//!
//! - `use.txt`: the path of the copy to use
//! - `confirmed.txt`: that path, once a video has played with it
//! - `pending.txt`: the path and, on a second line, how many starts in a row
//!   ended within a minute, or `playing` while its first video starts
//! - `failed.txt`: the paths never to load again, one a line

use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::atomic::write_atomic;

/// The library's file name.
pub const FILE: &str = "libmpv-2.dll";
/// Starts in a row that may end within a minute with a copy no video has
/// played with.
const MOST_SHORT_STARTS: u32 = 3;
/// Paths kept in `failed.txt`, the newest ones.
const MOST_FAILED: usize = 50;
/// More of a state file than this is not read.
const MOST_BYTES: u64 = 64 << 10;

const V3: &str = "x86_64-v3";
const ARM64: &str = "aarch64";
const VARIANTS: [&str; 3] = [V3, "x86_64", ARM64];

/// The variant this process loads: the ARM64 build its own, any other the
/// one for x86-64-v3 where the processor has AVX2, which comes with all the
/// rest of that level.
pub fn variant_here() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        return V3;
    }
    if cfg!(target_arch = "aarch64") {
        ARM64
    } else {
        "x86_64"
    }
}

/// A libmpv build of lumtub-media-builds: its release (such as
/// `libmpv-20261215-412645e6e`, the build's day and mpv's commit) and the
/// processors it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    pub tag: String,
    pub variant: &'static str,
}

impl Build {
    pub fn new(tag: &str, variant: &str) -> Option<Self> {
        let variant = VARIANTS.into_iter().find(|v| *v == variant)?;
        let named = (1..=60).contains(&tag.len())
            && tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        named.then(|| Self {
            tag: tag.to_owned(),
            variant,
        })
    }

    pub fn folder_name(&self) -> String {
        format!("{}-{}", self.tag, self.variant)
    }

    /// The build a folder of [Build::folder_name] holds.
    pub fn of_folder(name: &str) -> Option<Self> {
        VARIANTS
            .into_iter()
            .find_map(|v| Self::new(name.strip_suffix(v)?.strip_suffix('-')?, v))
    }

    /// The build `libmpv-version.txt` beside the app names: the release on
    /// its first line, the variant on its second.
    pub fn of_version_file(text: &str) -> Option<Self> {
        let mut lines = text.lines().map(str::trim);
        Self::new(lines.next()?, lines.next()?)
    }

    /// What it is called in Settings.
    pub fn label(&self) -> String {
        let processor = match self.variant {
            ARM64 => "ARM64",
            V3 => "x86-64-v3",
            _ => "x86-64",
        };
        format!(
            "{} ({processor})",
            self.tag.strip_prefix("libmpv-").unwrap_or(&self.tag)
        )
    }

    /// The release's archive with it.
    pub fn asset(&self) -> String {
        format!("libmpv-windows-{}-{}.7z", self.variant, self.tag)
    }

    /// Whether [other] is to be used instead: a newer release for the same
    /// kind of processor, or the same release built for AVX2.
    pub fn replaced_by(&self, other: &Self) -> bool {
        (self.variant == ARM64) == (other.variant == ARM64)
            && (other.tag > self.tag
                || (other.tag == self.tag && other.variant == V3 && self.variant != V3))
    }
}

/// Whether [tag] names a libmpv release: the repository has releases of
/// other things too.
fn is_release(tag: &str) -> bool {
    tag.strip_prefix("libmpv-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(day, commit)| {
            day.len() == 8
                && day.bytes().all(|b| b.is_ascii_digit())
                && (7..=40).contains(&commit.len())
                && commit
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// The newest of [releases] (GitHub's list, the newest first) with an
/// archive for [variant], and the build in it.
pub fn newest_release<'a>(releases: &'a Value, variant: &str) -> Option<(&'a Value, Build)> {
    releases.as_array()?.iter().find_map(|release| {
        let tag = release["tag_name"].as_str()?;
        if release["draft"] == true || release["prerelease"] == true || !is_release(tag) {
            return None;
        }
        let build = Build::new(tag, variant)?;
        let asset = build.asset();
        release["assets"]
            .as_array()?
            .iter()
            .any(|a| a["name"] == asset.as_str())
            .then_some((release, build))
    })
}

/// What a start loads.
#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    /// The build that came with the app.
    BuiltIn,
    Copy(PathBuf),
    /// The build that came with the app: this copy was just set aside, and
    /// why.
    SetAside(PathBuf, &'static str),
}

/// The downloaded copies, in the folder `components/mpv`.
pub struct Copies {
    folder: PathBuf,
}

/// Whether [a] and [b] are one path: Windows' paths know no letter case.
fn same(a: &str, b: &Path) -> bool {
    a.trim().to_lowercase() == b.to_string_lossy().to_lowercase()
}

impl Copies {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Where [build] is unpacked to.
    pub fn path_of(&self, build: &Build) -> PathBuf {
        self.folder.join(build.folder_name()).join(FILE)
    }

    fn read(&self, name: &str) -> String {
        use io::Read;
        let mut text = Vec::new();
        let _ = std::fs::File::open(self.folder.join(name))
            .and_then(|file| file.take(MOST_BYTES).read_to_end(&mut text));
        String::from_utf8_lossy(&text).into_owned()
    }

    fn write(&self, name: &str, text: &str) -> io::Result<()> {
        write_atomic(&self.folder.join(name), text.as_bytes(), None)
    }

    /// Removes [name]; one that is not there is as good.
    fn remove(&self, name: &str) -> io::Result<()> {
        match std::fs::remove_file(self.folder.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Whether [path] is a library Lumtub unpacked itself: right in one
    /// folder of [Copies::folder], with no link on the way, so `use.txt`
    /// cannot point the app at anything else.
    fn own(&self, path: &Path) -> bool {
        let Ok(rest) = path.strip_prefix(&self.folder) else {
            return false;
        };
        let parts: Vec<_> = rest.components().collect();
        let [Component::Normal(_), Component::Normal(file)] = parts[..] else {
            return false;
        };
        let plain = |path: &Path| {
            std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink())
        };
        file.eq_ignore_ascii_case(FILE) && plain(path) && path.parent().is_some_and(plain)
    }

    pub fn has_failed(&self, path: &Path) -> bool {
        self.read("failed.txt").lines().any(|line| same(line, path))
    }

    fn confirmed(&self, path: &Path) -> bool {
        same(&self.read("confirmed.txt"), path)
    }

    /// The copy to use from `use.txt`, unless it failed.
    fn chosen(&self) -> Option<PathBuf> {
        let text = self.read("use.txt");
        let path = PathBuf::from(text.lines().next()?.trim());
        (self.own(&path) && !self.has_failed(&path)).then_some(path)
    }

    /// The build the next start loads, when it is not the built-in one.
    pub fn next(&self) -> Option<Build> {
        Self::build_at(&self.chosen()?)
    }

    /// The build unpacked at [path].
    pub fn build_at(path: &Path) -> Option<Build> {
        Build::of_folder(path.parent()?.file_name()?.to_str()?)
    }

    /// What this start loads, counted against a copy no video has played
    /// with yet. [built_in] is the build that came with the app: a copy an
    /// update of the app has overtaken is no longer used.
    pub fn choose(&self, built_in: Option<&Build>) -> io::Result<Choice> {
        let Some(path) = self.chosen() else {
            return Ok(Choice::BuiltIn);
        };
        let overtaken = built_in
            .is_some_and(|ours| Self::build_at(&path).is_none_or(|copy| !ours.replaced_by(&copy)));
        if overtaken {
            self.remove("use.txt")?;
            return Ok(Choice::BuiltIn);
        }
        if self.confirmed(&path) {
            return Ok(Choice::Copy(path));
        }
        let pending = self.read("pending.txt");
        let mut lines = pending.lines();
        let mut starts = 0;
        if lines.next().is_some_and(|line| same(line, &path)) {
            let state = lines.next().unwrap_or_default().trim();
            if state == "playing" {
                let why = "the last start ended while a video started";
                self.set_aside(&path)?;
                return Ok(Choice::SetAside(path, why));
            }
            starts = state.parse().unwrap_or(0);
        }
        if starts >= MOST_SHORT_STARTS {
            self.set_aside(&path)?;
            let why = "starts in a row ended within a minute";
            return Ok(Choice::SetAside(path, why));
        }
        self.pend(&path, &(starts + 1).to_string())?;
        Ok(Choice::Copy(path))
    }

    fn pend(&self, path: &Path, state: &str) -> io::Result<()> {
        self.write("pending.txt", &format!("{}\n{state}\n", path.display()))
    }

    /// Never loads the copy [path] again, and the built-in one from the next
    /// start.
    pub fn set_aside(&self, path: &Path) -> io::Result<()> {
        let list = self.read("failed.txt");
        let mut failed: Vec<&str> = list.lines().map(str::trim).collect();
        let name = path.to_string_lossy();
        failed.retain(|line| !line.is_empty() && !same(line, path));
        failed.push(&name);
        let from = failed.len().saturating_sub(MOST_FAILED);
        self.write("failed.txt", &(failed[from..].join("\n") + "\n"))?;
        self.remove("use.txt")?;
        self.remove("pending.txt")
    }

    /// Goes back to the built-in build from the next start on; the copy in
    /// use, [loaded] or the one chosen, is not loaded again.
    pub fn roll_back(&self, loaded: Option<&Path>) -> io::Result<()> {
        match loaded.map(Path::to_owned).or_else(|| self.chosen()) {
            Some(path) => self.set_aside(&path),
            None => Ok(()),
        }
    }

    /// A video starts with the copy [loaded]: an app that ends before
    /// [Copies::confirm] sets it aside at the next start.
    pub fn playing(&self, loaded: &Path) -> io::Result<()> {
        if self.confirmed(loaded) {
            return Ok(());
        }
        self.pend(loaded, "playing")
    }

    /// The app has run a minute with the copy [loaded]: this start does not
    /// count against it. While a video starts, that state stays.
    pub fn ran_fine(&self, loaded: &Path) -> io::Result<()> {
        let pending = self.read("pending.txt");
        let mut lines = pending.lines();
        let its = lines.next().is_some_and(|line| same(line, loaded));
        let counted = lines.next().and_then(|n| n.trim().parse::<u32>().ok());
        if its && counted.is_some_and(|n| n > 0) {
            self.pend(loaded, "0")?;
        }
        Ok(())
    }

    /// A video has played with the copy [loaded].
    pub fn confirm(&self, loaded: &Path) -> io::Result<()> {
        if !self.confirmed(loaded) {
            self.write("confirmed.txt", &loaded.to_string_lossy())?;
        }
        self.remove("pending.txt")
    }

    /// Uses [build], unpacked, from the next start on, and removes the other
    /// copies but the one [loaded]; one still in use goes another time.
    pub fn select(&self, build: &Build, loaded: Option<&Path>) -> io::Result<()> {
        let path = self.path_of(build);
        self.write("use.txt", &path.to_string_lossy())?;
        for entry in std::fs::read_dir(&self.folder)?.flatten() {
            let folder = entry.path();
            let kept = path.starts_with(&folder) || loaded.is_some_and(|l| l.starts_with(&folder));
            if !kept && entry.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(&folder);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const OLD: &str = "libmpv-20261201-aaaaaaa";
    const NEW: &str = "libmpv-20261215-412645e6e";

    /// A folder of copies with [NEW] unpacked and chosen.
    fn copies(name: &str) -> (Copies, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("lumtub-copies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let copies = Copies::new(folder);
        let build = Build::new(NEW, V3).unwrap();
        let path = copies.path_of(&build);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "library").unwrap();
        copies.select(&build, None).unwrap();
        (copies, path)
    }

    #[test]
    fn a_build_is_read_from_its_folder_and_its_version_file() {
        let build = Build::new(NEW, V3).unwrap();
        assert_eq!(Build::of_folder(&build.folder_name()), Some(build.clone()));
        assert_eq!(
            Build::of_folder(&format!("{NEW}-x86_64")).unwrap().variant,
            "x86_64"
        );
        assert_eq!(
            Build::of_version_file(&format!("{NEW}\r\nx86_64-v3\r\n")),
            Some(build.clone())
        );
        assert_eq!(Build::of_version_file(NEW), None);
        assert_eq!(Build::of_folder("../x-x86_64"), None);
        assert_eq!(build.label(), "20261215-412645e6e (x86-64-v3)");
    }

    #[test]
    fn a_newer_release_or_the_faster_build_of_it_replaces_one() {
        let build = |tag, variant| Build::new(tag, variant).unwrap();
        assert!(build(OLD, "x86_64").replaced_by(&build(NEW, "x86_64")));
        assert!(build(NEW, "x86_64").replaced_by(&build(NEW, V3)));
        assert!(!build(NEW, V3).replaced_by(&build(NEW, "x86_64")));
        assert!(!build(NEW, V3).replaced_by(&build(OLD, V3)));
        assert!(!build(OLD, "x86_64").replaced_by(&build(NEW, ARM64)));
    }

    #[test]
    fn the_newest_libmpv_release_with_the_archive_is_taken() {
        let asset = |tag: &str| json!([{"name": format!("libmpv-windows-x86_64-{tag}.7z")}]);
        let list = json!([
            {"tag_name": "angle-20261220", "assets": asset("angle-20261220")},
            {"tag_name": "libmpv-20261220-bbbbbbb", "assets": []},
            {"tag_name": "libmpv-20261219-ccccccc", "prerelease": true,
             "assets": asset("libmpv-20261219-ccccccc")},
            {"tag_name": NEW, "assets": asset(NEW)},
            {"tag_name": OLD, "assets": asset(OLD)},
        ]);
        let (release, build) = newest_release(&list, "x86_64").unwrap();
        assert_eq!(release["tag_name"], NEW);
        assert_eq!(build.tag, NEW);
        assert!(newest_release(&list, ARM64).is_none());
    }

    #[test]
    fn a_copy_that_ends_three_starts_early_is_set_aside() {
        let (copies, path) = copies("starts");
        for _ in 0..MOST_SHORT_STARTS {
            assert_eq!(copies.choose(None).unwrap(), Choice::Copy(path.clone()));
        }
        assert!(matches!(
            copies.choose(None).unwrap(),
            Choice::SetAside(p, _) if p == path
        ));
        assert_eq!(copies.choose(None).unwrap(), Choice::BuiltIn);
        assert!(copies.has_failed(&path));
        std::fs::remove_dir_all(copies.folder).unwrap();
    }

    #[test]
    fn a_minute_of_running_clears_the_count_and_a_played_video_ends_it() {
        let (copies, path) = copies("fine");
        for _ in 0..5 {
            assert_eq!(copies.choose(None).unwrap(), Choice::Copy(path.clone()));
            copies.ran_fine(&path).unwrap();
        }
        copies.playing(&path).unwrap();
        copies.ran_fine(&path).unwrap();
        copies.confirm(&path).unwrap();
        copies.playing(&path).unwrap();
        for _ in 0..5 {
            assert_eq!(copies.choose(None).unwrap(), Choice::Copy(path.clone()));
        }
        std::fs::remove_dir_all(copies.folder).unwrap();
    }

    #[test]
    fn a_crash_while_the_first_video_starts_sets_the_copy_aside() {
        let (copies, path) = copies("crash");
        copies.choose(None).unwrap();
        copies.playing(&path).unwrap();
        assert!(matches!(copies.choose(None).unwrap(), Choice::SetAside(..)));
        std::fs::remove_dir_all(copies.folder).unwrap();
    }

    #[test]
    fn an_app_update_overtakes_a_copy_and_a_rollback_never_loads_it_again() {
        let (copies, path) = copies("overtaken");
        let ours = Build::new(NEW, V3);
        assert_eq!(copies.choose(ours.as_ref()).unwrap(), Choice::BuiltIn);
        assert_eq!(copies.next(), None);
        assert!(!copies.has_failed(&path));
        copies.select(&ours.unwrap(), None).unwrap();
        assert_eq!(copies.next().unwrap().tag, NEW);
        copies.roll_back(Some(&path)).unwrap();
        assert_eq!(copies.next(), None);
        assert!(copies.has_failed(&path));
        std::fs::remove_dir_all(copies.folder).unwrap();
    }

    #[test]
    fn only_a_library_in_a_folder_of_its_own_is_loaded() {
        let (copies, _) = copies("own");
        let outside = std::env::temp_dir().join(FILE);
        for path in [
            outside,
            copies.folder.join(FILE),
            copies.folder.join("a/../../b").join(FILE),
            copies.folder.join("a/other.dll"),
        ] {
            copies.write("use.txt", &path.to_string_lossy()).unwrap();
            assert_eq!(copies.choose(None).unwrap(), Choice::BuiltIn);
        }
        std::fs::remove_dir_all(copies.folder).unwrap();
    }

    #[test]
    fn choosing_a_build_removes_the_ones_no_longer_used() {
        let (copies, path) = copies("select");
        let old = Build::new(OLD, V3).unwrap();
        for tag in [OLD, "libmpv-20261110-ddddddd"] {
            let build = Build::new(tag, V3).unwrap();
            std::fs::create_dir_all(copies.path_of(&build).parent().unwrap()).unwrap();
        }
        let running = copies.path_of(&old);
        let new = Build::new(NEW, V3).unwrap();
        copies.select(&new, Some(&running)).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(&copies.folder)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.path())
            .collect();
        left.sort();
        assert_eq!(left, [running.parent().unwrap(), path.parent().unwrap()]);
        std::fs::remove_dir_all(copies.folder).unwrap();
    }
}
