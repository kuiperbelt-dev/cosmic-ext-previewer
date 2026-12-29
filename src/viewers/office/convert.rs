// SPDX-License-Identifier: GPL-3.0-only

//! Faithful previews through LibreOffice, when it is installed: the file is
//! converted to PDF by a headless LibreOffice with its own profile, with the
//! cache, limits and process group of [`crate::viewers::convert`]. The
//! system's LibreOffice runs in the box add-ons run in
//! ([`crate::viewers::addon::run`]) where that works; one installed outside
//! `/usr` runs as it is.

use crate::viewers::addon::run::{BOXED_IN, BOXED_WORK, bubblewrap, sandboxed};
use crate::viewers::convert::{self, Killer, TIME_LIMIT, stop_reason};
use crate::viewers::load::CancelToken;
use std::ffi::OsString;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Names the LibreOffice launcher to use, overriding the `PATH` search; an
/// empty value means LibreOffice is not installed. Meant for tests.
pub const SOFFICE_ENV: &str = "COSMIC_EXT_PREVIEWER_SOFFICE";
/// LibreOffice profiles kept, one per conversion running at once.
const PROFILE_SLOTS: usize = 4;
/// Exit status LibreOffice uses to ask its launcher for a restart, which it
/// does once after creating a fresh profile.
const RESTART_STATUS: i32 = 81;
/// Profile settings written before a profile's first use: no macros, no
/// active content, no link updates or untrusted remote links on load.
const PROFILE_SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="DisableMacrosExecution" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="BlockUntrustedRefererLinks" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="DisableActiveContent" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Writer/Content/Update"><prop oor:name="Link" oor:op="fuse"><value>0</value></prop></item>
<item oor:path="/org.openoffice.Office.Calc/Content/Update"><prop oor:name="Link" oor:op="fuse"><value>1</value></prop></item>
</oor:items>
"#;

/// The LibreOffice launcher: `$COSMIC_EXT_PREVIEWER_SOFFICE`, else `soffice` or
/// `libreoffice` on `PATH`.
pub fn find_soffice() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os(SOFFICE_ENV) {
        let p = PathBuf::from(v);
        return (!p.as_os_str().is_empty() && p.is_file()).then_some(p);
    }
    convert::find_on_path(&["soffice", "libreoffice"])
}

/// Where the profile is inside the box.
const BOXED_PROFILE: &str = "/tmp/profile";

/// The person's own fonts, which their documents may be written in.
fn own_fonts() -> Vec<OsString> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    [".local/share/fonts", ".fonts", ".config/fontconfig"]
        .iter()
        .flat_map(|dir| {
            let from = home.join(dir).into_os_string();
            // The box's home is its work folder.
            let to = Path::new(BOXED_WORK).join(dir).into_os_string();
            ["--ro-bind-try".into(), from, to]
        })
        .collect()
}

/// The program to run for `soffice`: the `soffice.bin` beside the launcher
/// script when there is one, so the process this app starts is the one that
/// does the work and dies with it; otherwise the launcher.
fn worker_for(soffice: &Path) -> PathBuf {
    let real = fs::canonicalize(soffice).unwrap_or_else(|_| soffice.to_path_buf());
    match real.parent().map(|d| d.join("soffice.bin")) {
        Some(bin) if bin.is_file() => bin,
        _ => real,
    }
}

/// `~/.cache/cosmic-ext-previewer/office` (or under `$XDG_CACHE_HOME`).
pub fn default_cache_dir() -> Option<PathBuf> {
    Some(crate::cache_dir()?.join("office"))
}

/// `path` as a `file://` URL, every byte outside the unreserved set escaped.
fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// One profile slot, held under an exclusive lock for one conversion.
struct ProfileSlot {
    dir: PathBuf,
    _lock: File,
}

#[derive(Clone, Debug)]
pub struct Converter {
    pub soffice: PathBuf,
    pub cache: PathBuf,
    pub limit: Duration,
}

impl Converter {
    /// A converter for this system, or `None` without LibreOffice.
    pub fn detect() -> Option<Self> {
        Some(Self {
            soffice: find_soffice()?,
            cache: default_cache_dir()?,
            limit: TIME_LIMIT,
        })
    }

    /// Where the PDF for `path` as it is now lives in the cache.
    pub fn cached_pdf(&self, path: &Path) -> Result<PathBuf, String> {
        convert::cached_pdf(&self.cache, path)
    }

    /// The PDF of `path`, from the cache or a fresh conversion. Gives up
    /// when `cancel` is set, `killer` fires or the time limit passes, and
    /// leaves no LibreOffice process behind in any case.
    pub fn convert(
        &self,
        path: &Path,
        cancel: &CancelToken,
        killer: &Killer,
    ) -> Result<PathBuf, String> {
        convert::converted(
            &self.cache,
            path,
            &[],
            "pdf",
            self.limit,
            |work, deadline| {
                let slot = self.claim_profile(cancel, killer, deadline)?;
                let result = self.run(path, &slot, work, cancel, killer, deadline);
                if result.is_err() && (cancel.is_canceled() || killer.killed()) {
                    // A profile LibreOffice was killed in the middle of writing is
                    // not trusted again.
                    let _ = fs::remove_dir_all(&slot.dir);
                }
                result
            },
        )
    }

    fn claim_profile(
        &self,
        cancel: &CancelToken,
        killer: &Killer,
        deadline: Instant,
    ) -> Result<ProfileSlot, String> {
        let dir = self.cache.join("profiles");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        loop {
            for i in 0..PROFILE_SLOTS {
                let lock = File::options()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(dir.join(format!("slot{i}.lock")))
                    .map_err(|e| e.to_string())?;
                // SAFETY: flock on a descriptor this function owns.
                let got = unsafe {
                    libc::flock(
                        std::os::fd::AsRawFd::as_raw_fd(&lock),
                        libc::LOCK_EX | libc::LOCK_NB,
                    )
                } == 0;
                if got {
                    let slot = ProfileSlot {
                        dir: dir.join(format!("slot{i}")),
                        _lock: lock,
                    };
                    seed_profile(&slot.dir)?;
                    return Ok(slot);
                }
            }
            stop_reason(cancel, killer, deadline)?;
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Runs LibreOffice until it exits, restarting it once when it asks to
    /// after creating the profile.
    fn run(
        &self,
        path: &Path,
        slot: &ProfileSlot,
        work: &Path,
        cancel: &CancelToken,
        killer: &Killer,
        deadline: Instant,
    ) -> Result<(), String> {
        let worker = worker_for(&self.soffice);
        let bwrap = worker.starts_with("/usr").then(bubblewrap).flatten();
        let input = fs::canonicalize(path).map_err(|e| e.to_string())?;
        // LibreOffice goes by the ending; the file's own name stays out.
        let name = match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => format!("document.{ext}"),
            None => "document".to_string(),
        };
        for _ in 0..3 {
            let profile = match bwrap {
                Some(_) => Path::new(BOXED_PROFILE),
                None => &slot.dir,
            };
            let mut args = vec![format!("-env:UserInstallation={}", file_url(profile))];
            args.extend(
                [
                    "--headless",
                    "--invisible",
                    "--norestore",
                    "--nologo",
                    "--nodefault",
                    "--nolockcheck",
                    "--convert-to",
                    "pdf",
                    "--outdir",
                ]
                .map(String::from),
            );
            let cmd = match &bwrap {
                Some(bwrap) => {
                    let mut argv = vec![worker.to_string_lossy().into_owned()];
                    argv.extend(args);
                    argv.extend([BOXED_WORK.to_string(), format!("{BOXED_IN}/{name}")]);
                    let mut more = own_fonts();
                    more.extend(["--bind".into(), slot.dir.clone().into_os_string()]);
                    more.push(BOXED_PROFILE.into());
                    sandboxed(bwrap, &input, &name, work, &more, &argv)
                }
                None => {
                    let mut cmd = Command::new(&worker);
                    cmd.args(args)
                        .arg(work)
                        .arg(path)
                        .env_remove("DISPLAY")
                        .env_remove("WAYLAND_DISPLAY");
                    cmd
                }
            };
            let status = convert::run(cmd, cancel, killer, deadline)?;
            if status.code() != Some(RESTART_STATUS) {
                return Ok(());
            }
        }
        Err("it kept asking to restart".to_string())
    }
}

/// Writes the hardened settings into a profile that has none yet.
fn seed_profile(dir: &Path) -> Result<(), String> {
    let user = dir.join("user");
    let settings = user.join("registrymodifications.xcu");
    if settings.is_file() {
        return Ok(());
    }
    fs::create_dir_all(&user).map_err(|e| e.to_string())?;
    fs::write(settings, PROFILE_SETTINGS).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewers::convert::{KillOnDrop, evict};
    use crate::viewers::office::package::testing::write;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    use std::time::SystemTime;

    /// Processes whose group is `pgid`, or whose command line names `marker`.
    fn survivors(pgid: i32, marker: &str) -> Vec<String> {
        let mut out = Vec::new();
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else {
                continue;
            };
            let stat = fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            // Fields after the parenthesised command: state ppid pgrp ...
            let after = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
            let fields: Vec<&str> = after.split_whitespace().collect();
            let zombie = fields.first() == Some(&"Z");
            let pgrp = fields.get(2).and_then(|f| f.parse::<i32>().ok());
            let cmdline = fs::read(entry.path().join("cmdline")).unwrap_or_default();
            let named = !marker.is_empty() && String::from_utf8_lossy(&cmdline).contains(marker);
            if !zombie && (pgrp == Some(pgid) || named) {
                out.push(format!(
                    "{pid}: {}",
                    String::from_utf8_lossy(&cmdline).replace('\0', " ")
                ));
            }
        }
        out
    }

    /// Waits up to two seconds for every survivor to go.
    fn assert_all_gone(pgid: i32, marker: &str) {
        let start = Instant::now();
        loop {
            let left = survivors(pgid, marker);
            if left.is_empty() {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "still running: {left:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A stand-in launcher: `body` runs with `$out` set to the PDF it
    /// should write and `$dir` to its own directory.
    fn fake_soffice(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("soffice");
        let script = format!(
            "#!/bin/sh\ndir='{}'\nprev=''\nfor a; do [ \"$prev\" = --outdir ] && outdir=$a; prev=$a; last=$a; done\nname=$(basename \"$last\")\nout=\"$outdir/${{name%.*}}.pdf\"\necho run >> \"$dir/runs\"\n{body}\n",
            dir.display()
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    const WRITES_PDF: &str = "printf '%%PDF-1.4 fake' > \"$out\"";
    /// Leaves a child of its own running, then waits forever.
    const HANGS: &str = "sleep 300 &\nsleep 300";

    fn converter(dir: &Path, soffice: PathBuf, limit: Duration) -> Converter {
        Converter {
            soffice,
            cache: dir.join("cache"),
            limit,
        }
    }

    fn runs(dir: &Path) -> usize {
        fs::read_to_string(dir.join("runs")).map_or(0, |s| s.lines().count())
    }

    #[test]
    fn a_conversion_is_cached_by_path_time_and_size() {
        let tools = tempfile::tempdir().unwrap();
        let c = converter(
            tools.path(),
            fake_soffice(tools.path(), WRITES_PDF),
            TIME_LIMIT,
        );
        let (_d, doc) = write("a.docx", b"first");
        let none = CancelToken::default();
        let pdf = c.convert(&doc, &none, &Killer::default()).unwrap();
        assert_eq!(fs::read(&pdf).unwrap(), b"%PDF-1.4 fake");
        assert_eq!(pdf.parent(), Some(c.cache.as_path()));
        assert_eq!(c.convert(&doc, &none, &Killer::default()).unwrap(), pdf);
        assert_eq!(runs(tools.path()), 1, "the second request is a cache hit");
        fs::write(&doc, b"changed, longer").unwrap();
        let again = c.convert(&doc, &none, &Killer::default()).unwrap();
        assert_ne!(again, pdf);
        assert_eq!(runs(tools.path()), 2);
        let leftovers: Vec<_> = fs::read_dir(&c.cache)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("work-"))
            .collect();
        assert!(leftovers.is_empty(), "work directories are removed");
    }

    #[test]
    fn no_output_is_an_error() {
        let tools = tempfile::tempdir().unwrap();
        let c = converter(
            tools.path(),
            fake_soffice(tools.path(), "exit 0"),
            TIME_LIMIT,
        );
        let (_d, doc) = write("a.rtf", b"x");
        let err = c
            .convert(&doc, &CancelToken::default(), &Killer::default())
            .unwrap_err();
        assert_eq!(err, "it produced no output");
    }

    /// Starts a conversion of a hanging launcher on a thread and returns it
    /// with the process group once it is running.
    fn start_hanging(
        c: Converter,
        cancel: CancelToken,
        killer: Killer,
    ) -> (
        std::thread::JoinHandle<Result<PathBuf, String>>,
        i32,
        tempfile::TempDir,
    ) {
        let (d, doc) = write("slow.docx", b"x");
        let k = killer.clone();
        let job = std::thread::spawn(move || c.convert(&doc, &cancel, &k));
        let start = Instant::now();
        let pgid = loop {
            if let Some(g) = killer.running_group() {
                break g;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "never started");
            std::thread::sleep(Duration::from_millis(5));
        };
        // Wait for the launcher to start its own child.
        while survivors(pgid, "").len() < 2 {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{:?}",
                survivors(pgid, "")
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        (job, pgid, d)
    }

    #[test]
    fn dropping_the_view_kills_the_group_at_once() {
        // No converting thread: only the drop can kill this group.
        let mut child = Command::new("sh")
            .args(["-c", "sleep 300 & sleep 300"])
            .process_group(0)
            .spawn()
            .unwrap();
        let pgid = child.id() as i32;
        let view = KillOnDrop::default();
        assert!(view.0.register(pgid));
        std::thread::sleep(Duration::from_millis(100));
        assert!(survivors(pgid, "").len() >= 2);
        drop(view);
        // The drop alone must end it: nothing here waits out the sleeps.
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "the group outlived the view"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_all_gone(pgid, "");
    }

    #[test]
    fn a_conversion_past_the_limit_is_killed() {
        let tools = tempfile::tempdir().unwrap();
        let c = converter(
            tools.path(),
            fake_soffice(tools.path(), HANGS),
            Duration::from_secs(2),
        );
        let (job, pgid, _d) = start_hanging(c, CancelToken::default(), Killer::default());
        let err = job.join().unwrap().unwrap_err();
        assert!(err.contains("longer than"), "{err}");
        assert_all_gone(pgid, "");
    }

    #[test]
    fn eviction_drops_the_oldest_pdfs_first() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        for (name, age) in [("old.pdf", 300), ("mid.pdf", 200), ("new.pdf", 100)] {
            let p = dir.path().join(name);
            fs::write(&p, vec![0u8; 1000]).unwrap();
            File::options()
                .append(true)
                .open(&p)
                .unwrap()
                .set_modified(now - Duration::from_secs(age))
                .unwrap();
        }
        fs::write(dir.path().join("keep.log"), vec![0u8; 5000]).unwrap();
        evict(dir.path(), 2000);
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["keep.log", "mid.pdf", "new.pdf"]);
    }
}
