//! Add-ons: separate programs rustyfiles can install on the user's click and talk to (the first: HyperDownload, the download
//! manager, `gelenmedya/hyperdownload`). An add-on is never code loaded into rustyfiles: it is a program of its own in its own
//! folder, so its licence and its crashes stay apart.
//!
//! WHERE THEY COME FROM. The list is `addons.json` in rustyfiles' own repository: each add-on's version and, for each processor,
//! the URL of its zip (a GitHub release of the add-on's repository) and that zip's SHA-256. A zip whose SHA-256 is not the listed one
//! is not installed. Nothing is downloaded until the user clicks Install or Update.
//!
//! WHERE THEY GO. `<local data>\addons\<id>\<version>\` (local data: `%LOCALAPPDATA%\rustyfiles`, or the portable copy's own
//! `data` folder), with `<local data>\addons\<id>\installed.json` naming the version that is in use. An update unpacks the new
//! version beside the old one and then switches `installed.json`, so a failed update leaves the old one working.
//!
//! `RUSTYFILES_ADDONS_MANIFEST` names another list (a URL, or a file path) for testing.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// OFFLINE BUILD: the answer to everything that would have been fetched from the internet.
pub const OFFLINE: &str = "Downloads are removed from this offline build.";

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub addons: Vec<AddonInfo>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    /// The source code (shown as a link).
    pub source: String,
    /// One per processor: "x64", "arm64".
    #[serde(default)]
    pub files: std::collections::HashMap<String, FileRef>,
    /// The add-on's browser extension for this version: a zip with the extension's files at its top (HyperDownload). It is loaded
    /// by hand in the browser until it is in the stores; Settings puts the folder ready ([`install_extension`]).
    #[serde(default)]
    pub extension: Option<FileRef>,
    /// New and still settling (inalterm): the Add-ons page puts the "Experimental" pill next to its name.
    #[serde(default)]
    pub experimental: bool,
    /// Who makes it: "rustyfiles" or "community". A list without the field means rustyfiles (the first three add-ons are ours).
    #[serde(default)]
    pub by: Option<String>,
    /// The maker's name, shown beside the "Community" badge.
    #[serde(default)]
    pub author: Option<String>,
    /// The add-on's logo (a PNG, ICO or SVG on the web): the card shows it, read once and kept on disk for when there is no
    /// connection; without it (or before it has come) the card shows a symbol of the app's own.
    #[serde(default)]
    pub icon: Option<String>,
    /// What it is, in one line (English): the store's row shows it for an add-on rustyfiles has no words of its own for.
    #[serde(default)]
    pub summary: Option<String>,
    /// What it does, at length (English): shown when the add-on's row is opened.
    #[serde(default)]
    pub description: Option<String>,
    /// How it is used once installed (English): shown under the description.
    #[serde(default)]
    pub usage: Option<String>,
    /// Pictures of it (PNG, JPEG or WebP on the web, `https` only): shown in the opened row, read when it is first opened and kept
    /// on disk for when there is no connection.
    #[serde(default)]
    pub screenshots: Vec<String>,
}

/// Who made an add-on or a theme, for the badge on its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Rustyfiles,
    Community,
}

impl Maker {
    /// The list's `by` field. Anything but "community" (a missing field, a word from a later list) is rustyfiles', so that a list
    /// that does not say is never shown as someone else's work.
    pub fn parse(by: Option<&str>) -> Maker {
        match by {
            Some(b) if b.trim().eq_ignore_ascii_case("community") => Maker::Community,
            _ => Maker::Rustyfiles,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct FileRef {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// What `installed.json` says.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Installed {
    pub version: String,
    /// The program to start, relative to the version's folder.
    pub exe: String,
}

/// This machine's processor as the list names it.
pub fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }
}

impl AddonInfo {
    pub fn maker(&self) -> Maker {
        Maker::parse(self.by.as_deref())
    }

    /// The zip for this machine, if the add-on has one.
    pub fn file(&self) -> Option<&FileRef> {
        self.files.get(arch())
    }

    /// The systems the add-on has a build for, read from the names of its files (`x64` and `arm64` are Windows', the list's first
    /// names; `macos-...` and `linux-...` the others'), in that order, each once. The store shows them on the add-on's row.
    pub fn systems(&self) -> Vec<System> {
        let mut out: Vec<System> = Vec::new();
        for key in self.files.keys() {
            let sys = if key.starts_with("macos") {
                System::MacOs
            } else if key.starts_with("linux") {
                System::Linux
            } else {
                System::Windows
            };
            if !out.contains(&sys) {
                out.push(sys);
            }
        }
        out.sort();
        out
    }
}

/// A system an add-on runs on (`AddonInfo::systems`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum System {
    Windows,
    MacOs,
    Linux,
}

impl System {
    /// Its name as the store shows it (a name, the same in every language).
    pub fn name(self) -> &'static str {
        match self {
            System::Windows => "Windows",
            System::MacOs => "macOS",
            System::Linux => "Linux",
        }
    }
}

/// Where add-ons are installed: `rustyfiles-addons` BESIDE rustyfiles' own folder (`%LOCALAPPDATA%\rustyfiles-addons`).
///
/// WHY NOT INSIDE IT (2026-12-16): an update of rustyfiles ends every process whose program is under its folder, `%LOCALAPPDATA%\
/// rustyfiles` (Velopack 1.2.161's apply: "Checking for running processes in ..." then "Killing process" for each). With the
/// add-ons in `rustyfiles\addons`, an update also ended inalterm with every shell in it (and would end HyperDownload in the middle
/// of a download, and HyperTask). The updater's log showed inalterm.exe and its two OpenConsole.exe among the killed processes.
///
/// A copy with settings of its own (`RUSTYFILES_CONFIG_DIR`) and the portable copy keep them in their own folder, as before: no
/// updater runs there.
pub fn root() -> Option<PathBuf> {
    let base = crate::settings::local_data_dir()?;
    Some(root_for(&base, keeps_own_folder()))
}

/// The add-ons' folder for a data folder `base`. Pure.
fn root_for(base: &Path, own_folder: bool) -> PathBuf {
    if own_folder {
        return base.join("addons");
    }
    match (base.parent(), base.file_name()) {
        (Some(parent), Some(name)) => parent.join(format!("{}-addons", name.to_string_lossy())),
        _ => base.join("addons"),
    }
}

/// Whether this copy keeps everything in its own data folder (a test copy, the portable copy).
fn keeps_own_folder() -> bool {
    std::env::var_os("RUSTYFILES_CONFIG_DIR").is_some_and(|d| !d.is_empty()) || rf_win::portable::data_dir().is_some()
}

/// Where add-ons were installed up to 1.3.0-beta.1: inside rustyfiles' own folder. What is still there is moved out by
/// [`move_out_of_the_app_folder`]; until then it is used where it is.
fn old_root() -> Option<PathBuf> {
    crate::settings::local_data_dir().map(|d| d.join("addons"))
}

/// The file in an add-on's folder that names its installed version.
const INSTALLED: &str = "installed.json";

/// The add-ons that are programs of their own, with a window, and the name of their Start menu entry. Without one they were not
/// found by a search in Start (Windows' or the Dock's), which reads the Start menu's shortcuts (2026-12-16). HyperDownload is not
/// here: started on its own it has no window, its downloads show in rustyfiles.
const IN_START: [(&str, &str); 2] = [("inalterm", "inalterm"), ("hypertask", "HyperTask")];

/// The user's Start menu programs folder.
fn start_menu_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs")).filter(|d| d.is_dir())
}

/// Whether `target` is the program of an add-on of ours, in either add-ons folder.
fn in_our_folders(target: &Path) -> bool {
    [root(), old_root()].into_iter().flatten().any(|r| target.starts_with(r))
}

/// What an entry needs: written when missing (only where `create` says so: the Start menu, not the desktop) or pointing at another
/// version of the add-on, removed when the add-on is gone. A shortcut of that name that points elsewhere (the user's own, a copy
/// built by hand) is never touched. Pure.
fn start_entry_action(existing: Option<&Path>, program: Option<&Path>, create: bool, ours: impl Fn(&Path) -> bool) -> Option<bool> {
    match (existing, program) {
        (Some(e), _) if !ours(e) => None,
        (Some(e), Some(p)) if e == p => None,
        (Some(_), Some(_)) => Some(true),
        (None, Some(_)) => create.then_some(true),
        (Some(_), None) => Some(false),
        (None, None) => None,
    }
}

/// The desktop shortcut of a windowed add-on ([`IN_START`]), made only when the user asks for it on the add-ons page.
fn desktop_link(id: &str) -> Option<PathBuf> {
    let (_, name) = IN_START.iter().find(|(i, _)| *i == id)?;
    Some(dirs::desktop_dir()?.join(format!("{name}.lnk")))
}

/// Whether `id` can have a desktop shortcut (a windowed add-on that is installed) and has none yet. A file check.
pub fn can_add_desktop_link(id: &str) -> bool {
    !keeps_own_folder() && installed(id).is_some() && desktop_link(id).is_some_and(|l| !l.exists())
}

/// Puts a shortcut of `id` on the desktop. Blocking (COM): off the interface thread. Later updates keep it pointing at the
/// installed version ([`sync_start_entries`]), and removing the add-on removes it.
pub fn add_desktop_link(id: &str) -> Result<(), String> {
    let link = desktop_link(id).ok_or("no desktop shortcut for this add-on")?;
    let exe = program(id).ok_or("the add-on is not installed")?;
    rf_win::shortcut::create(&link, &exe).map_err(|e| e.to_string())
}

/// Brings the Start menu entries of the windowed add-ons ([`IN_START`]) in line with what is installed, and their desktop
/// shortcuts where the user made one. Blocking (COM, a few small files): off the interface thread. A test copy and the portable
/// copy leave the Start menu and the desktop alone.
pub fn sync_start_entries() {
    if keeps_own_folder() {
        return;
    }
    let start = start_menu_dir();
    for (id, name) in IN_START {
        let program = program(id);
        let places = [start.as_ref().map(|d| (d.join(format!("{name}.lnk")), true)), desktop_link(id).map(|l| (l, false))];
        for (link, create) in places.into_iter().flatten() {
            let existing = link.is_file().then(|| rf_win::shortcut::resolve(&link).map(|i| i.target).unwrap_or_default());
            match start_entry_action(existing.as_deref(), program.as_deref(), create, in_our_folders) {
                Some(true) => {
                    if let Some(p) = &program
                        && let Err(e) = rf_win::shortcut::create(&link, p)
                    {
                        log::warn!("add-on {id}: {} was not written: {e}", link.display());
                    }
                }
                Some(false) => {
                    let _ = std::fs::remove_file(&link);
                }
                None => {}
            }
        }
    }
}

pub(crate) fn dir_of(id: &str) -> Option<PathBuf> {
    // (an id from the list becomes a folder name: only plain names)
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    let new = root()?.join(id);
    // an add-on not moved yet (it was running at every start since the update) stays in use where it is
    if !new.join(INSTALLED).is_file()
        && let Some(old) = old_root().map(|r| r.join(id)).filter(|o| *o != new && o.join(INSTALLED).is_file())
    {
        return Some(old);
    }
    Some(new)
}

/// Moves the add-ons still in rustyfiles' own folder out of it, to [`root`] (see there why). Blocking, a few renames: call it off
/// the interface thread. Gives the ids that were moved.
///
/// An add-on that is running cannot be moved (Windows does not rename a folder whose program is open): it is left where it is,
/// whole, and used there ([`dir_of`]), and the next start tries again. Its `installed.json` goes last, so a move that stops half way
/// leaves the add-on working from its old place. The browser extension's folder is NOT moved: a browser remembers an extension
/// loaded by hand by its folder ([`extension_dir`]).
pub fn move_out_of_the_app_folder() -> Vec<String> {
    let (Some(old), Some(new)) = (old_root(), root()) else { return Vec::new() };
    if old == new || !old.is_dir() {
        return Vec::new();
    }
    let moved = move_addons(&old, &new);
    // (the cached logos come along when nothing is there yet; they are fetched again otherwise)
    if !new.join("logos").exists() {
        let _ = std::fs::rename(old.join("logos"), new.join("logos"));
    }
    if !moved.is_empty() {
        log::info!("add-ons: moved out of rustyfiles' own folder to {}: {}", new.display(), moved.join(", "));
        CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    moved
}

/// [`move_out_of_the_app_folder`] between two folders. Pure but for the disk.
fn move_addons(old: &Path, new: &Path) -> Vec<String> {
    let mut moved = Vec::new();
    let Ok(rd) = std::fs::read_dir(old) else { return moved };
    for e in rd.flatten() {
        let from = e.path();
        let id = e.file_name().to_string_lossy().into_owned();
        // (only an installed add-on, and never over one that is already in the new place)
        if !from.join(INSTALLED).is_file() || new.join(&id).join(INSTALLED).is_file() {
            continue;
        }
        let to = new.join(&id);
        if std::fs::create_dir_all(&to).is_err() {
            continue;
        }
        let parts: Vec<_> = std::fs::read_dir(&from)
            .map(|r| r.flatten().map(|p| p.file_name()).filter(|n| n != INSTALLED && n != EXTENSION_DIR).collect())
            .unwrap_or_default();
        let mut done = Vec::new();
        let mut whole = true;
        for name in parts {
            if std::fs::rename(from.join(&name), to.join(&name)).is_ok() {
                done.push(name);
            } else {
                whole = false;
                break;
            }
        }
        if !whole || std::fs::rename(from.join(INSTALLED), to.join(INSTALLED)).is_err() {
            // (put back what went, so the add-on stays whole in its old place until the next try)
            for name in done {
                let _ = std::fs::rename(to.join(&name), from.join(&name));
            }
            let _ = std::fs::remove_dir(&to);
            log::info!("add-ons: {id} is in use, it stays in rustyfiles' own folder until a later start");
            continue;
        }
        // (the folder goes when nothing of it is left; the extension's folder keeps it otherwise)
        let _ = std::fs::remove_dir(&from);
        moved.push(id);
    }
    let _ = std::fs::remove_dir(old);
    moved
}

/// Whether a version from the list may become a folder name: dotted numbers and letters (`1.2.0`, `0.3.0-beta.1`), nothing that
/// climbs out of the add-on's folder. The id was checked from the start (`dir_of`), the version was joined as it came, so a list
/// with `..\..` in it could have made the installer empty or replace another folder (reported privately).
pub(crate) fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        && v.split('.').all(|part| !part.is_empty())
}

/// The version of `id` that is installed, if one is.
pub fn installed(id: &str) -> Option<Installed> {
    let d = dir_of(id)?;
    let i: Installed = serde_json::from_slice(&std::fs::read(d.join(INSTALLED)).ok()?).ok()?;
    (valid_version(&i.version) && !i.exe.contains(['/', '\\', ':']) && d.join(&i.version).join(&i.exe).is_file()).then_some(i)
}

/// Whether any add-on at all is installed (a folder with its `installed.json` in the add-ons' folder, or in the one they were kept
/// in before): the background check asks the web for the list only then. Reads a folder: call it off the interface thread.
pub fn any_installed() -> bool {
    [root(), old_root()].into_iter().flatten().any(|r| holds_an_addon(&r))
}

fn holds_an_addon(root: &Path) -> bool {
    std::fs::read_dir(root).is_ok_and(|d| d.flatten().any(|e| e.path().join(INSTALLED).is_file()))
}

/// The folder name of an add-on's browser extension, beside its version folders.
const EXTENSION_DIR: &str = "extension";

/// Where the browser extension of `id` is unpacked. ONE place for every version: a browser remembers an extension loaded by hand
/// by its folder, so the folder must not move when the add-on is updated.
pub fn extension_dir(id: &str) -> Option<PathBuf> {
    // (an extension unpacked before the add-ons moved out of rustyfiles' folder stays there, where the browser knows it)
    if let Some(old) = old_root().map(|r| r.join(id).join(EXTENSION_DIR)).filter(|d| d.join("manifest.json").is_file())
        && dir_of(id).is_some()
    {
        return Some(old);
    }
    dir_of(id).map(|d| d.join(EXTENSION_DIR))
}

/// The version of the extension unpacked in `dir` (its manifest's "version"), when there is one.
fn extension_version_in(dir: &Path) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(EXTENSION_DIR).join("manifest.json")).ok()?).ok()?;
    manifest.get("version")?.as_str().map(str::to_string)
}

/// The version of `id`'s extension that is unpacked, when one is.
pub fn extension_version(id: &str) -> Option<String> {
    extension_version_in(extension_dir(id)?.parent()?)
}

fn replace_extension(
    staging: &Path,
    target: &Path,
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let backup = target.with_file_name(".extension.old");
    if backup.exists() {
        if target.exists() {
            return Err(format!("{} already exists; refusing to replace the current extension", backup.display()));
        }
        rename(&backup, target).map_err(|e| format!("could not restore {}: {e}", backup.display()))?;
    }
    let had_target = target.exists();
    if had_target {
        rename(target, &backup).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    if let Err(e) = rename(staging, target) {
        if had_target {
            return match rename(&backup, target) {
                Ok(()) => Err(e.to_string()),
                Err(restore) => Err(format!("install failed ({e}); restoring {} also failed ({restore})", backup.display())),
            };
        }
        return Err(e.to_string());
    }
    if had_target {
        let _ = std::fs::remove_dir_all(backup);
    }
    Ok(())
}

/// Brings `file` (the extension's zip), checks its SHA-256 and unpacks it into `dir`'s extension folder, in place of what was
/// there. Gives the folder. A zip that is not the listed one, or that has no manifest.json at its top, changes nothing.
fn unpack_extension(dir: &Path, file: &FileRef, cancelled: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = dir.join(".extension.zip");
    let sha = match download(&file.url, &zip, file.size, &|_| {}, cancelled) {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_file(&zip);
            return Err(e);
        }
    };
    if !sha.eq_ignore_ascii_case(file.sha256.trim()) {
        let _ = std::fs::remove_file(&zip);
        return Err("the download is not the file the list names (its SHA-256 differs): it was not unpacked".into());
    }
    let staging = dir.join(".extension.tmp");
    let _ = std::fs::remove_dir_all(&staging);
    let unpacked = rf_archive::extract(&zip, &staging, &mut |_| {}, cancelled);
    let _ = std::fs::remove_file(&zip);
    if let Err(e) = unpacked {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e.to_string());
    }
    if !staging.join("manifest.json").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("manifest.json is not at the top of the extension's zip".into());
    }
    let target = dir.join(EXTENSION_DIR);
    if let Err(e) = replace_extension(&staging, &target, |from, to| std::fs::rename(from, to)) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(target)
}

/// Puts the browser extension of `info` ready in its folder ([`extension_dir`]): downloaded, checked, unpacked. Blocking.
pub fn install_extension(info: &AddonInfo, cancelled: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    let file = info.extension.as_ref().ok_or_else(|| format!("{} has no browser extension in the list", info.name))?;
    let ext = extension_dir(&info.id).ok_or("no folder for add-ons")?;
    let dir = ext.parent().ok_or("no folder for add-ons")?;
    unpack_extension(dir, file, cancelled)
}

/// The installed program of `id`.
pub fn program(id: &str) -> Option<PathBuf> {
    let i = installed(id)?;
    Some(dir_of(id)?.join(&i.version).join(&i.exe))
}

/// Whether `a` is a newer version than `b` (dotted numbers; a part that is not a number counts as 0).
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> { v.trim_start_matches('v').split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect() };
    parts(a) > parts(b)
}

/// Reads the list (blocking: call it off the UI thread).
pub fn fetch_manifest() -> Result<Manifest, String> {
    let from = std::env::var("RUSTYFILES_ADDONS_MANIFEST").ok().filter(|s| !s.is_empty()).ok_or(OFFLINE)?;
    serde_json::from_slice(&read_source(&from)?).map_err(|e| e.to_string())
}

/// The bytes of a list (a URL, or for testing a file path), at most 1 MB. Blocking. Shared with the themes list.
pub(crate) fn read_source(from: &str) -> Result<Vec<u8>, String> {
    read_source_max(from, 1 << 20)
}

/// [`read_source`] with its own size limit. A list longer than the limit is an error that says so: it was cut at the limit before,
/// and the store's theme list (1.17 MB) came out as "EOF while parsing a string".
pub(crate) fn read_source_max(from: &str, _max: u64) -> Result<Vec<u8>, String> {
    if from.starts_with("http://") || from.starts_with("https://") {
        Err(OFFLINE.into())
    } else {
        std::fs::read(from).map_err(|e| format!("{from}: {e}"))
    }
}

/// How many stars an add-on's repository has and how often its release files were downloaded: the Add-ons page shows the two
/// beside the add-on and sorts by them.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stats {
    pub stars: u64,
    pub downloads: u64,
}

/// OFFLINE BUILD: GitHub is not asked for stars and downloads.
pub fn fetch_stats(_source: &str) -> Result<Stats, String> {
    Err(OFFLINE.into())
}

/// The numbers read last, by add-on id, and how old that reading is: kept beside the add-ons, so the page shows them at once and
/// with no connection.
pub fn kept_stats() -> (std::collections::HashMap<String, Stats>, Option<std::time::Duration>) {
    let Some(path) = root().map(|r| r.join(STATS)) else { return Default::default() };
    let kept = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let age = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).map(|t| t.elapsed().unwrap_or_default());
    (kept, age)
}

/// Keeps the numbers for [`kept_stats`].
pub fn keep_stats(stats: &std::collections::HashMap<String, Stats>) {
    let Some(dir) = root() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(STATS), serde_json::to_vec(stats).unwrap_or_default());
}

/// The file of [`kept_stats`] in the add-ons' folder.
const STATS: &str = "stats.json";

/// Where a download is written: the file, the hash of what is in it and how much that is.
struct Sink<'a> {
    out: std::fs::File,
    hash: Sha256,
    done: u64,
    progress: &'a dyn Fn(u64),
}

impl Sink<'_> {
    fn take(&mut self, bytes: &[u8]) -> Result<(), String> {
        std::io::Write::write_all(&mut self.out, bytes).map_err(|e| e.to_string())?;
        self.hash.update(bytes);
        self.done += bytes.len() as u64;
        (self.progress)(self.done);
        Ok(())
    }

}

/// The bytes of `url` (a URL, or for testing a file path) into `to`, with the bytes so far told to `progress`; the SHA-256 of what
/// was written. `total` is the size the list names (0: not known).
///
/// OFFLINE BUILD: a file path only; a web address is refused before any connection is made.
pub(crate) fn download(url: &str, to: &Path, _total: u64, progress: &dyn Fn(u64), cancelled: &dyn Fn() -> bool) -> Result<String, String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        return Err(OFFLINE.into());
    }
    let out = std::fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut sink = Sink { out, hash: Sha256::new(), done: 0, progress };
    let mut reader = std::fs::File::open(url).map_err(|e| format!("{url}: {e}"))?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancelled() {
            return Err("cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        sink.take(&buf[..n])?;
    }
    Ok(sink.hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Installs (or updates to) `info`'s version for this machine: download, SHA-256 check, unpack beside any older version, switch
/// `installed.json`, remove the older versions. Blocking.
pub fn install(info: &AddonInfo, progress: &dyn Fn(u64, u64), cancelled: &dyn Fn() -> bool) -> Result<Installed, String> {
    let file = info.file().ok_or_else(|| format!("no {} build of {}", arch(), info.name))?;
    if !valid_version(&info.version) {
        return Err(format!("the list names a version that is no plain version: {:?}", info.version));
    }
    let dir = dir_of(&info.id).ok_or("no folder for add-ons")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let zip = dir.join(".download.zip");
    let total = file.size;
    let got = download(&file.url, &zip, total, &|n| progress(n, total), cancelled);
    let sha = match got {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_file(&zip);
            // (nothing of an add-on that never arrived stays behind: an empty folder looked like a half install, issue 1042.
            // `remove_dir` takes an empty folder only, so an installed version is safe)
            let _ = std::fs::remove_dir(&dir);
            return Err(e);
        }
    };
    if !sha.eq_ignore_ascii_case(file.sha256.trim()) {
        let _ = std::fs::remove_file(&zip);
        return Err("the download is not the file the list names (its SHA-256 differs): it was not installed".into());
    }
    let staging = dir.join(format!(".{}.tmp", info.version));
    let _ = std::fs::remove_dir_all(&staging);
    let unpacked = rf_archive::extract(&zip, &staging, &mut |_| {}, cancelled);
    let _ = std::fs::remove_file(&zip);
    if let Err(e) = unpacked {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e.to_string());
    }
    let exe = format!("{}.exe", info.id);
    if !staging.join(&exe).is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{exe} is not in the zip"));
    }
    let target = dir.join(&info.version);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&staging, &target).map_err(|e| e.to_string())?;
    let now = Installed { version: info.version.clone(), exe };
    std::fs::write(dir.join(INSTALLED), serde_json::to_vec_pretty(&now).unwrap_or_default()).map_err(|e| e.to_string())?;
    // the older versions (one still running keeps its files until it ends: what cannot be removed now is left)
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            // (the browser extension's folder is no version: it stays where the browser knows it)
            if e.path().is_dir() && n != info.version && n != EXTENSION_DIR && !n.starts_with('.') {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    // an extension put ready before goes with the program's version (in the same folder, so the browser keeps it)
    if extension_version(&info.id).is_some()
        && info.extension.is_some()
        && let Err(e) = install_extension(info, cancelled)
    {
        log::warn!("add-on {}: its browser extension was not brought up to {}: {e}", info.id, info.version);
    }
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // (the Start menu entry names the version's folder: it follows the new one)
    sync_start_entries();
    Ok(now)
}

/// Removes `id` (its folder; its own data elsewhere stays).
pub fn remove(id: &str) -> Result<(), String> {
    let dir = dir_of(id).ok_or("no folder for add-ons")?;
    // (with its browser extension, which may still be in rustyfiles' own folder: see [`extension_dir`])
    if let Some(old) = old_root().map(|r| r.join(id)).filter(|o| *o != dir && o.is_dir()) {
        let _ = std::fs::remove_dir_all(old);
    }
    let r = std::fs::remove_dir_all(&dir).map_err(|e| e.to_string());
    sync_start_entries();
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    r
}

/// Bumped when an add-on was installed, updated or removed: what shows an add-on's place (the sidebar's HyperDownload row) looks again.
pub static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// ---------------------------------------------------------------- hypersnip's own settings

/// hypersnip's settings file: `HYPERSNIP_CONFIG_DIR` (its test copies) or `%APPDATA%\hypersnip`, as hypersnip itself reads it.
fn hypersnip_settings_file() -> Option<PathBuf> {
    let dir = match std::env::var_os("HYPERSNIP_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("APPDATA")?).join("hypersnip"),
    };
    Some(dir.join("settings.toml"))
}

/// Whether hypersnip shows its drawing tools after a region is chosen: its setting `instant` turned around (copied as soon as it is
/// drawn when true). A missing file or key is hypersnip's default: the tools. Pure.
pub fn hypersnip_tools_of(text: &str) -> bool {
    !text.parse::<toml::Table>().ok().and_then(|t| t.get("instant").and_then(|v| v.as_bool())).unwrap_or(false)
}

/// `text` (hypersnip's settings file) with the drawing tools on or off; every other key stays as it was. A file that does not read
/// as TOML is not written over. Pure.
pub fn with_hypersnip_tools(text: &str, on: bool) -> Result<String, String> {
    let mut t: toml::Table = if text.trim().is_empty() { toml::Table::new() } else { text.parse().map_err(|e: toml::de::Error| e.to_string())? };
    t.insert("instant".into(), (!on).into());
    Ok(t.to_string())
}

/// Reads hypersnip's setting (blocking: off the interface thread).
pub fn hypersnip_tools() -> bool {
    hypersnip_settings_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| hypersnip_tools_of(&t)).unwrap_or(true)
}

/// Writes hypersnip's setting (blocking). hypersnip reads its file again when a snip starts and when its settings window opens.
pub fn set_hypersnip_tools(on: bool) -> Result<(), String> {
    let file = hypersnip_settings_file().ok_or("no settings folder for hypersnip")?;
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let text = with_hypersnip_tools(&old, on)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = file.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod hypersnip_tests {
    use super::*;

    #[test]
    fn hypersnip_s_tools_are_its_instant_setting_turned_around() {
        assert!(hypersnip_tools_of(""), "no file: the tools, hypersnip's default");
        assert!(!hypersnip_tools_of("instant = true"));
        assert!(hypersnip_tools_of("instant = false\nformat = \"png\""));
        assert!(hypersnip_tools_of("not toml ["), "a broken file is the default");
    }

    #[test]
    fn writing_the_tools_keeps_the_other_settings() {
        let t = with_hypersnip_tools("format = \"jpeg\"\nquality = 72\ninstant = false\n", false).unwrap();
        assert!(!hypersnip_tools_of(&t));
        let table: toml::Table = t.parse().unwrap();
        assert_eq!(table["format"].as_str(), Some("jpeg"));
        assert_eq!(table["quality"].as_integer(), Some(72));
        assert!(hypersnip_tools_of(&with_hypersnip_tools("", true).unwrap()));
        assert!(with_hypersnip_tools("not toml [", true).is_err(), "a file that does not read is not written over");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_addons_systems_come_from_the_names_of_its_files() {
        let parse = |files: &str| -> super::AddonInfo {
            serde_json::from_str(&format!(r#"{{"id":"a","name":"A","version":"1","license":"MIT","source":"","files":{{{files}}}}}"#)).unwrap()
        };
        let f = r#"{"url":"u","sha256":"s"}"#;
        use super::System::*;
        assert_eq!(parse(&format!(r#""x64":{f},"arm64":{f}"#)).systems(), [Windows]);
        assert_eq!(parse(&format!(r#""macos-x64":{f},"x64":{f},"macos-arm64":{f},"arm64":{f}"#)).systems(), [Windows, MacOs]);
        assert_eq!(parse(&format!(r#""linux-x64":{f},"macos-arm64":{f}"#)).systems(), [MacOs, Linux]);
        assert!(parse("").systems().is_empty());
    }

    #[test]
    fn a_start_entry_follows_the_add_on_and_leaves_other_shortcuts_alone() {
        use std::path::Path;
        let ours = |p: &Path| p.starts_with(r"C:\a\rustyfiles-addons");
        let v1 = Path::new(r"C:\a\rustyfiles-addons\inalterm\0.1.3\inalterm.exe");
        let v2 = Path::new(r"C:\a\rustyfiles-addons\inalterm\0.1.4\inalterm.exe");
        let own = Path::new(r"D:\dev\inalterm\target\release\inalterm.exe");
        assert_eq!(super::start_entry_action(None, Some(v1), true, ours), Some(true), "installed, no entry: written");
        assert_eq!(super::start_entry_action(None, Some(v1), false, ours), None, "no desktop shortcut unless asked for");
        assert_eq!(super::start_entry_action(Some(v1), Some(v1), true, ours), None, "already right");
        assert_eq!(super::start_entry_action(Some(v1), Some(v2), false, ours), Some(true), "an update moves it, the desktop's too");
        assert_eq!(super::start_entry_action(Some(v1), None, false, ours), Some(false), "removed with the add-on");
        assert_eq!(super::start_entry_action(Some(own), Some(v1), true, ours), None, "the user's own shortcut stays");
        assert_eq!(super::start_entry_action(Some(own), None, true, ours), None);
        assert_eq!(super::start_entry_action(None, None, true, ours), None);
    }

    /// The background check for updates asks the web only when an add-on is installed, whichever it is.
    #[test]
    fn any_folder_with_its_installed_file_counts_as_an_installed_add_on() {
        let root = std::env::temp_dir().join(format!("rf-addons-any-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(!super::holds_an_addon(&root), "no folder at all");
        std::fs::create_dir_all(root.join("hypertask")).unwrap();
        assert!(!super::holds_an_addon(&root), "a folder without its installed file is no add-on");
        std::fs::write(root.join("hypertask").join(super::INSTALLED), b"{}").unwrap();
        assert!(super::holds_an_addon(&root), "HyperTask alone is enough: not only HyperDownload");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn add_ons_live_beside_the_app_folder_and_a_test_copy_keeps_its_own() {
        use std::path::Path;
        let base = Path::new(r"C:\Users\u\AppData\Local\rustyfiles");
        assert_eq!(super::root_for(base, false), Path::new(r"C:\Users\u\AppData\Local\rustyfiles-addons"));
        assert_eq!(super::root_for(base, true), base.join("addons"));
    }

    #[test]
    fn add_ons_move_out_whole_and_the_extension_stays() {
        let t = std::env::temp_dir().join(format!("rf-addons-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (old, new) = (t.join("rustyfiles").join("addons"), t.join("rustyfiles-addons"));
        let term = old.join("inalterm");
        std::fs::create_dir_all(term.join("0.1.3")).unwrap();
        std::fs::write(term.join("0.1.3").join("inalterm.exe"), b"x").unwrap();
        std::fs::write(term.join("installed.json"), br#"{"version":"0.1.3","exe":"inalterm.exe"}"#).unwrap();
        let hd = old.join("hyperdownload");
        std::fs::create_dir_all(hd.join("1.0.0")).unwrap();
        std::fs::create_dir_all(hd.join("extension")).unwrap();
        std::fs::write(hd.join("extension").join("manifest.json"), b"{}").unwrap();
        std::fs::write(hd.join("installed.json"), b"{}").unwrap();
        // (a folder that is no installed add-on is left alone)
        std::fs::create_dir_all(old.join("half")).unwrap();

        let mut moved = super::move_addons(&old, &new);
        moved.sort();
        assert_eq!(moved, ["hyperdownload", "inalterm"]);
        assert!(new.join("inalterm").join("0.1.3").join("inalterm.exe").is_file());
        assert!(new.join("inalterm").join("installed.json").is_file());
        assert!(!term.exists(), "an emptied folder goes");
        assert!(new.join("hyperdownload").join("1.0.0").is_dir());
        assert!(hd.join("extension").join("manifest.json").is_file(), "the browser knows the extension by its folder");
        assert!(!new.join("hyperdownload").join("extension").exists());
        assert!(old.join("half").is_dir());
        // a second run finds nothing more to move
        assert!(super::move_addons(&old, &new).is_empty());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[cfg(windows)]
    #[test]
    fn an_add_on_in_use_stays_whole_where_it_is() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = std::env::temp_dir().join(format!("rf-addons-busy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (old, new) = (t.join("rustyfiles").join("addons"), t.join("rustyfiles-addons"));
        let a = old.join("hypertask");
        std::fs::create_dir_all(a.join("2.0.0")).unwrap();
        std::fs::write(a.join("2.0.0").join("hypertask.exe"), b"x").unwrap();
        std::fs::write(a.join("installed.json"), b"{}").unwrap();
        // (held open without delete sharing, as a running program's image is)
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(a.join("2.0.0").join("hypertask.exe")).unwrap();
        assert!(super::move_addons(&old, &new).is_empty());
        assert!(a.join("installed.json").is_file() && a.join("2.0.0").join("hypertask.exe").is_file());
        assert!(!new.join("hypertask").exists());
        drop(held);
        assert_eq!(super::move_addons(&old, &new), ["hypertask"]);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn only_plain_versions_become_folder_names() {
        for ok in ["1.2.0", "0.3.0-beta.1", "2026_12"] {
            assert!(super::valid_version(ok), "{ok}");
        }
        for bad in ["", "..", "../x", r"..\..\x", "1..2", ".hidden", "1.2.", r"C:\x", "a/b", "1.2.0 "] {
            assert!(!super::valid_version(bad), "{bad:?}");
        }
        assert!(!super::valid_version(&"9".repeat(65)), "a name of any length");
    }

    use super::*;

    #[test]
    fn experimental_is_read_and_off_by_default() {
        let m: Manifest = serde_json::from_str(
            r#"{"addons":[{"id":"a","name":"A","version":"1.0.0","license":"MIT","source":"s"},
                          {"id":"b","name":"B","version":"0.1.0","license":"MIT","source":"s","experimental":true}]}"#,
        )
        .unwrap();
        assert!(!m.addons[0].experimental, "an add-on that does not say so is not experimental");
        assert!(m.addons[1].experimental);
    }

    /// The badge: a list that does not say who made an add-on means rustyfiles; "community" is read in any case; the author is kept.
    #[test]
    fn who_made_an_addon_defaults_to_rustyfiles() {
        let m: Manifest = serde_json::from_str(
            r#"{"addons":[{"id":"a","name":"A","version":"1.0.0","license":"MIT","source":"s"},
                          {"id":"b","name":"B","version":"1.0.0","license":"MIT","source":"s","by":"rustyfiles"},
                          {"id":"c","name":"C","version":"1.0.0","license":"MIT","source":"s","by":"Community","author":"chip"},
                          {"id":"d","name":"D","version":"1.0.0","license":"MIT","source":"s","by":"somebody new"}]}"#,
        )
        .unwrap();
        let made: Vec<Maker> = m.addons.iter().map(AddonInfo::maker).collect();
        assert_eq!(made, [Maker::Rustyfiles, Maker::Rustyfiles, Maker::Community, Maker::Rustyfiles]);
        assert_eq!(m.addons[2].author.as_deref(), Some("chip"));
        assert!(m.addons[0].author.is_none());
        // the real list says so for each of ours
        let real: Manifest = serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../addons.json")).unwrap()).unwrap();
        // (a community add-on says "community" and names its author)
        assert!(real.addons.iter().all(|a| a.by.as_deref() == Some("rustyfiles") || a.by.as_deref().is_some_and(|b| b.eq_ignore_ascii_case("community") && a.author.is_some())));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.99.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"));
        assert!(newer("v0.2.0", "0.1.9"));
    }

    /// The browser extension's zip is checked, unpacked into ONE folder that stays, and a second one replaces the first in place.
    #[test]
    fn the_extension_is_unpacked_into_a_folder_that_stays() {
        let base = scratch_file("extension");
        let _ = std::fs::remove_dir_all(&base);
        let make = |version: &str| -> FileRef {
            let src = base.join(format!("src-{version}"));
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("manifest.json"), format!("{{\"manifest_version\": 3, \"version\": \"{version}\"}}")).unwrap();
            std::fs::write(src.join("background.js"), b"// nothing").unwrap();
            let zip = base.join(format!("ext-{version}.zip"));
            rf_archive::compress(&[src.join("manifest.json"), src.join("background.js")], &zip, rf_archive::Format::Zip, 5, &mut |_| {}, &|| false).unwrap();
            let bytes = std::fs::read(&zip).unwrap();
            FileRef { url: zip.to_string_lossy().into_owned(), sha256: sha_of(&bytes), size: bytes.len() as u64 }
        };
        let dir = base.join("addon");
        let first = unpack_extension(&dir, &make("0.1.0"), &|| false).unwrap();
        assert_eq!(first, dir.join("extension"));
        assert!(first.join("background.js").is_file());
        assert_eq!(extension_version_in(&dir).as_deref(), Some("0.1.0"));
        // the next version lands in the same folder
        let second = unpack_extension(&dir, &make("0.2.0"), &|| false).unwrap();
        assert_eq!(second, first);
        assert_eq!(extension_version_in(&dir).as_deref(), Some("0.2.0"));
        // a zip that is not the listed one changes nothing
        let mut wrong = make("0.3.0");
        wrong.sha256 = "00".repeat(32);
        assert!(unpack_extension(&dir, &wrong, &|| false).is_err());
        assert_eq!(extension_version_in(&dir).as_deref(), Some("0.2.0"));
        assert!(!dir.join(".extension.zip").exists() && !dir.join(".extension.tmp").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_failed_extension_replacement_restores_the_previous_folder() {
        let base = scratch_file("extension-rollback");
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("extension");
        let staging = base.join(".extension.tmp");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("manifest.json"), b"old version").unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("manifest.json"), b"new version").unwrap();

        let mut renames = 0;
        let result = replace_extension(&staging, &target, |from, to| {
            renames += 1;
            if renames == 2 {
                Err(std::io::Error::other("simulated install rename failure"))
            } else {
                std::fs::rename(from, to)
            }
        });

        assert!(result.is_err());
        assert_eq!(std::fs::read(target.join("manifest.json")).unwrap(), b"old version");
        assert!(!base.join(".extension.old").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_previous_interrupted_extension_replacement_is_recovered_before_updating() {
        let base = scratch_file("extension-recover");
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("extension");
        let backup = base.join(".extension.old");
        let staging = base.join(".extension.tmp");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(backup.join("manifest.json"), b"old version").unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("manifest.json"), b"new version").unwrap();

        replace_extension(&staging, &target, |from, to| std::fs::rename(from, to)).unwrap();

        assert_eq!(std::fs::read(target.join("manifest.json")).unwrap(), b"new version");
        assert!(!backup.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_list_may_name_an_extension_and_an_older_list_has_none() {
        let with: Manifest = serde_json::from_str(r#"{"addons":[{"id":"x","name":"X","version":"1.0.0","license":"MIT","source":"","files":{},"extension":{"url":"https://example.com/e.zip","sha256":"ab"}}]}"#).unwrap();
        assert_eq!(with.addons[0].extension.as_ref().map(|e| e.url.as_str()), Some("https://example.com/e.zip"));
        let without: Manifest = serde_json::from_str(r#"{"addons":[{"id":"x","name":"X","version":"1.0.0","license":"MIT","source":"","files":{}}]}"#).unwrap();
        assert!(without.addons[0].extension.is_none());
    }

    fn sha_of(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn scratch_file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("rf-addon-{}-{name}", std::process::id()))
    }

    #[test]
    fn a_web_address_is_refused_without_a_connection() {
        let to = scratch_file("offline.zip");
        assert_eq!(download("https://example.com/a.zip", &to, 0, &|_| {}, &|| false).unwrap_err(), OFFLINE);
        assert!(!to.exists());
        assert_eq!(read_source_max("https://example.com/list.json", 1 << 20).unwrap_err(), OFFLINE);
        assert_eq!(fetch_stats("https://github.com/a/b").unwrap_err(), OFFLINE);
    }

    #[test]
    fn a_list_is_read_and_the_machines_file_is_picked() {
        let m: Manifest = serde_json::from_str(
            r#"{"addons":[{"id":"hyperdownload","name":"HyperDownload","version":"0.1.0","license":"MIT","source":"https://github.com/gelenmedya/hyperdownload",
               "files":{"x64":{"url":"https://x/a-x64.zip","sha256":"ab","size":10},"arm64":{"url":"https://x/a-arm64.zip","sha256":"cd"}}}]}"#,
        )
        .unwrap();
        let a = &m.addons[0];
        assert_eq!(a.file().map(|f| f.url.ends_with(&format!("-{}.zip", arch()))), Some(true));
        // a list from a later version with fields this one does not know is still read
        let later: Manifest = serde_json::from_str(r#"{"addons":[{"id":"x","name":"X","version":"1","license":"MIT","source":"s","new":1}],"more":true}"#).unwrap();
        assert!(later.addons[0].file().is_none());
    }

    #[test]
    fn an_install_checks_the_sha256_and_switches_only_when_it_is_right() {
        let tmp = std::env::temp_dir().join(format!("rf-addons-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        // SAFETY of the env change: this test is the only one that reads RUSTYFILES_CONFIG_DIR in this module's tests
        unsafe { std::env::set_var("RUSTYFILES_CONFIG_DIR", tmp.join("cfg")) };
        // a zip with the program in it
        let src = tmp.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("demo.exe"), b"MZ demo").unwrap();
        let zip = tmp.join("demo.zip");
        rf_archive::compress(&[src.join("demo.exe")], &zip, rf_archive::Format::Zip, 5, &mut |_| {}, &|| false).unwrap();
        let sha: String = Sha256::digest(std::fs::read(&zip).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
        let mut info = AddonInfo { id: "demo".into(), name: "Demo".into(), version: "0.1.0".into(), license: "MIT".into(), source: String::new(), extension: None, files: Default::default(), experimental: false, by: None, author: None, icon: None, summary: None, description: None, usage: None, screenshots: Vec::new() };
        info.files.insert(arch().into(), FileRef { url: zip.display().to_string(), sha256: "00".into(), size: 0 });
        let err = install(&info, &|_, _| {}, &|| false).unwrap_err();
        assert!(err.contains("SHA-256"), "{err}");
        assert!(installed("demo").is_none(), "nothing installed from a wrong file");
        info.files.get_mut(arch()).unwrap().sha256 = sha.to_uppercase();
        let got = install(&info, &|_, _| {}, &|| false).unwrap();
        assert_eq!(installed("demo"), Some(got));
        assert!(program("demo").unwrap().ends_with("0.1.0/demo.exe") || program("demo").unwrap().ends_with(r"0.1.0\demo.exe"));
        // an update replaces it and the old version's folder goes
        info.version = "0.2.0".into();
        install(&info, &|_, _| {}, &|| false).unwrap();
        assert_eq!(installed("demo").unwrap().version, "0.2.0");
        assert!(!root().unwrap().join("demo").join("0.1.0").exists());
        remove("demo").unwrap();
        assert!(installed("demo").is_none());
        unsafe { std::env::remove_var("RUSTYFILES_CONFIG_DIR") };
        let _ = std::fs::remove_dir_all(&tmp);
    }
    /// The store's opened row: a list may say what an add-on is, how it is used and show pictures of it; an older list says none.
    #[test]
    fn the_list_can_describe_an_add_on_and_an_older_list_still_reads() {
        let new: Manifest = serde_json::from_str(
            r#"{"addons":[{"id":"x","name":"X","version":"1.0.0","license":"MIT","source":"","summary":"one line","description":"long","usage":"how","screenshots":["https://example.org/a.png","http://example.org/b.png"]}]}"#,
        )
        .unwrap();
        let a = &new.addons[0];
        assert_eq!((a.summary.as_deref(), a.description.as_deref(), a.usage.as_deref()), (Some("one line"), Some("long"), Some("how")));
        assert_eq!(a.screenshots.len(), 2);
        let old: Manifest = serde_json::from_str(r#"{"addons":[{"id":"x","name":"X","version":"1.0.0","license":"MIT","source":""}]}"#).unwrap();
        assert!(old.addons[0].summary.is_none() && old.addons[0].screenshots.is_empty());
    }
}
