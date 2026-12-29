// SPDX-License-Identifier: GPL-3.0-only

//! What every converter shares (LibreOffice, and the programs of
//! [`super::addon`]): results cached by path, modification time and size, a
//! process group of its own for each run, killed as a group on cancel or
//! timeout, and eviction of old results.

use crate::viewers::addon::format::Output;
use crate::viewers::load::CancelToken;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Longest a conversion may run.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);
/// Converted files kept in the cache, in bytes; the oldest go first.
pub const CACHE_CAP_BYTES: u64 = 256 << 20;
/// Largest file a conversion may produce.
pub const MAX_OUTPUT_BYTES: u64 = 200 << 20;
/// Unfinished work directories older than this belong to a crashed run.
const STALE_WORK: Duration = Duration::from_secs(600);
const POLL: Duration = Duration::from_millis(20);

/// Kills a running conversion's process group from any thread. The view
/// that started a conversion holds a [`KillOnDrop`], so dropping the view
/// (navigation, closing the window) kills the program at once instead of at
/// the converting thread's next poll.
#[derive(Clone, Debug, Default)]
pub struct Killer(Arc<Mutex<KillState>>);

#[derive(Debug, Default)]
struct KillState {
    pgid: Option<i32>,
    killed: bool,
}

fn kill_group(pgid: i32) {
    if pgid > 1 {
        // SAFETY: kill(2) with a negative pid signals the process group the
        // conversion created for itself and nothing else.
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
}

impl Killer {
    pub fn kill(&self) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.killed = true;
        if let Some(pgid) = state.pgid.take() {
            kill_group(pgid);
        }
    }

    /// Records the running group; false when the kill already came.
    pub(crate) fn register(&self, pgid: i32) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.killed {
            return false;
        }
        state.pgid = Some(pgid);
        true
    }

    fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).pgid = None;
    }

    pub(crate) fn killed(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).killed
    }

    /// The process group of the program running now, if any.
    pub fn running_group(&self) -> Option<i32> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).pgid
    }
}

#[derive(Debug, Default)]
pub struct KillOnDrop(pub Killer);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        self.0.kill();
    }
}

/// Conversions between starting and having cleaned up after themselves.
static RUNNING: AtomicUsize = AtomicUsize::new(0);

struct Running;

impl Running {
    fn start() -> Self {
        RUNNING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Waits until no conversion is running, for `limit` at most. Called after
/// the conversions were killed and before the process ends, so what a killed
/// converter was in the middle of writing is deleted.
pub fn wait_idle(limit: Duration) {
    let start = Instant::now();
    while RUNNING.load(Ordering::SeqCst) > 0 && start.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// FNV-1a 64 of the parts, for cache file names.
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for &b in *part {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Whether `name` is a file in one of the folders on `PATH`: the first of
/// `names` found, each looked for in every folder before the next.
pub fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    names.iter().find_map(|name| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

/// Where the PDF for `path` as it is now lives in `cache`.
pub fn cached_pdf(cache: &Path, path: &Path) -> Result<PathBuf, String> {
    cached(cache, path, &[], "pdf")
}

/// Where the result with `ending` for `path` as it is now lives in `cache`;
/// `salt` names what made it, where that can change.
fn cached(cache: &Path, path: &Path, salt: &[u8], ending: &str) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let meta = fs::metadata(&canonical).map_err(|e| e.to_string())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let key = fnv(&[
        canonical.as_os_str().as_bytes(),
        &mtime.to_le_bytes(),
        &meta.len().to_le_bytes(),
        salt,
    ]);
    Ok(cache.join(format!("{key:016x}.{ending}")))
}

/// The result for `path`, from `cache` or a fresh conversion: `make` leaves
/// one file with `ending` in the empty work folder it is given, before the
/// deadline.
pub fn converted(
    cache: &Path,
    path: &Path,
    salt: &[u8],
    ending: &str,
    limit: Duration,
    make: impl FnOnce(&Path, Instant) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let deadline = Instant::now() + limit;
    let out = cached(cache, path, salt, ending)?;
    if out.is_file() {
        if let Ok(f) = File::options().append(true).open(&out) {
            let _ = f.set_modified(SystemTime::now());
        }
        return Ok(out);
    }
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let _running = Running::start();
    let work = cache.join(format!(
        "work-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = make(&work, deadline).and_then(|()| {
        let made = produced(&work, ending).ok_or("it produced no output")?;
        let len = fs::symlink_metadata(&made)
            .map_err(|e| e.to_string())?
            .len();
        if len > MAX_OUTPUT_BYTES {
            return Err("the converted document is too large".to_string());
        }
        fs::rename(&made, &out).map_err(|e| e.to_string())?;
        Ok(out)
    });
    let _ = fs::remove_dir_all(&work);
    evict(cache, CACHE_CAP_BYTES);
    result
}

/// Runs `cmd` to its end, silent and in a process group of its own, and
/// gives up (killing the group) when `cancel` is set, `killer` fires or
/// `deadline` passes. No process of the group is left behind.
pub fn run(
    mut cmd: Command,
    cancel: &CancelToken,
    killer: &Killer,
    deadline: Instant,
) -> Result<ExitStatus, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let parent = std::process::id() as libc::pid_t;
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        cmd.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start the converter: {e}"))?;
    let pgid = child.id() as i32;
    if !killer.register(pgid) {
        kill_group(pgid);
    }
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if let Err(reason) = stop_reason(cancel, killer, deadline) {
            kill_group(pgid);
            let _ = child.wait();
            killer.clear();
            return Err(reason);
        }
        std::thread::sleep(POLL);
    };
    // Anything it left running in its group goes with it.
    kill_group(pgid);
    killer.clear();
    stop_reason(cancel, killer, deadline)?;
    Ok(status)
}

pub(crate) fn stop_reason(
    cancel: &CancelToken,
    killer: &Killer,
    deadline: Instant,
) -> Result<(), String> {
    if cancel.is_canceled() || killer.killed() {
        Err("canceled".to_string())
    } else if Instant::now() >= deadline {
        Err(format!("it took longer than {} s", TIME_LIMIT.as_secs()))
    } else {
        Ok(())
    }
}

/// The regular file with `ending` in `work`. A link is not one: a program
/// could point it at a file of the user's.
fn produced(work: &Path, ending: &str) -> Option<PathBuf> {
    fs::read_dir(work)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == ending))
}

/// Deletes the oldest cached results until the rest fit in `cap` bytes, and
/// work directories a crashed run left behind.
pub fn evict(cache: &Path, cap: u64) {
    let Ok(entries) = fs::read_dir(cache) else {
        return;
    };
    let now = SystemTime::now();
    let mut pdfs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let name = entry.file_name();
        if name.as_bytes().starts_with(b"work-") && meta.is_dir() {
            if now.duration_since(mtime).unwrap_or_default() > STALE_WORK {
                let _ = fs::remove_dir_all(&path);
            }
        } else if path
            .extension()
            .is_some_and(|e| Output::ENDINGS.iter().any(|known| e == *known))
            && meta.is_file()
        {
            pdfs.push((mtime, meta.len(), path));
        }
    }
    let mut total: u64 = pdfs.iter().map(|(_, len, _)| len).sum();
    pdfs.sort();
    for (_, len, path) in pdfs {
        if total <= cap {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}
