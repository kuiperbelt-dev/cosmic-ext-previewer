// SPDX-License-Identifier: GPL-3.0-only

//! Running an add-on's program on a file, and the box it runs in.
//!
//! The files are untrusted, and some, like PostScript, are programs. So each
//! program runs in bubblewrap: no network, no home folder, only the file
//! (read-only) and an empty work folder, a cleared environment. Where
//! bubblewrap does not work, add-ons do not run, except Previewer's own
//! Ghostscript lines: those run on a copy in a private temporary folder,
//! held by `-dSAFER`. Memory, processor time and file size are limited
//! either way.
//!
//! Inside and outside the sandbox the work happens under the temporary
//! folder: some systems confine `gs` with an AppArmor profile that lets it
//! write there and hardly anywhere else.

use super::format::{Format, Output};
use crate::viewers::convert::{self, Killer};
use crate::viewers::load::CancelToken;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Address space one program may take.
const MEMORY_LIMIT: u64 = 2 << 30;
/// The work folder and the file as the sandbox sees them.
pub(crate) const BOXED_WORK: &str = "/tmp/work";
pub(crate) const BOXED_IN: &str = "/tmp/in";
/// System folders a converter needs beside `/usr`: fonts and its settings.
const SYSTEM_FOLDERS: &[&str] = &[
    "/etc/alternatives",
    "/etc/fonts",
    "/etc/ghostscript",
    "/etc/libreoffice",
    "/etc/papersize",
    "/etc/paperspecs",
    "/etc/texmf",
    "/var/cache/fontconfig",
    "/var/lib/ghostscript",
    "/var/lib/libreoffice",
    "/var/lib/texmf",
];
/// The format files whose command may run without the box, compared word
/// for word.
const SAFE_WITHOUT_BOX: [&str; 2] = [
    include_str!("../../../res/addons/postscript.format"),
    include_str!("../../../res/addons/eps.format"),
];

pub const NO_PROGRAM: &str = "The program this add-on needs is not installed";
pub const NEEDS_BOX: &str = "Add-ons need bubblewrap, which does not work here";

fn safe_without_box(format: &Format) -> bool {
    SAFE_WITHOUT_BOX
        .iter()
        .any(|text| Format::parse(text, false).is_ok_and(|own| own.exec == format.exec))
}

/// `argv` in bubblewrap, with `more` added to its arguments: it sees the
/// system's programs and fonts, `input` as [`BOXED_IN`]`/name` and the work
/// folder as [`BOXED_WORK`], and nothing else but its own program, when that
/// lies outside the system's folders.
pub(crate) fn sandboxed(
    bwrap: &Path,
    input: &Path,
    name: &str,
    work: &Path,
    more: &[OsString],
    argv: &[String],
) -> Command {
    let mut cmd = Command::new(bwrap);
    cmd.args([
        "--unshare-all",
        "--die-with-parent",
        // Away from the terminal Previewer was started from.
        "--new-session",
        "--ro-bind",
        "/usr",
        "/usr",
    ]);
    for dir in ["/bin", "/sbin", "/lib", "/lib64"] {
        match fs::read_link(dir) {
            Ok(target) => cmd.arg("--symlink").arg(target).arg(dir),
            Err(_) => cmd.args(["--ro-bind-try", dir, dir]),
        };
    }
    for dir in SYSTEM_FOLDERS {
        cmd.args(["--ro-bind-try", dir, dir]);
    }
    cmd.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
    if let Some(program) = argv.first().map(Path::new)
        && program.is_absolute()
        && !["/usr", "/bin", "/sbin"]
            .iter()
            .any(|d| program.starts_with(d))
    {
        cmd.arg("--ro-bind").arg(program).arg(program);
    }
    cmd.arg("--ro-bind")
        .arg(input)
        .arg(Path::new(BOXED_IN).join(name));
    cmd.arg("--bind").arg(work).arg(BOXED_WORK);
    cmd.args(more)
        .args(["--chdir", BOXED_WORK, "--"])
        .args(argv);
    environment(&mut cmd, Path::new(BOXED_WORK));
    cmd
}

/// Nothing of this process's environment: no session bus, no display.
fn environment(cmd: &mut Command, home: &Path) {
    cmd.env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .env("HOME", home)
        .env("TMPDIR", home)
        .env("TEXMFVAR", home);
}

fn set_limit(resource: libc::__rlimit_resource_t, most: u64) -> std::io::Result<()> {
    let limit = libc::rlimit {
        rlim_cur: most,
        rlim_max: most,
    };
    // SAFETY: setrlimit reads the struct it is given.
    match unsafe { libc::setrlimit(resource, &limit) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// Caps what `cmd` and its children may use.
fn limit(cmd: &mut Command, time: Duration) {
    let seconds = time.as_secs() + 1;
    // SAFETY: setrlimit is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            set_limit(libc::RLIMIT_AS, MEMORY_LIMIT)?;
            set_limit(libc::RLIMIT_CPU, seconds)?;
            set_limit(libc::RLIMIT_FSIZE, convert::MAX_OUTPUT_BYTES)?;
            set_limit(libc::RLIMIT_CORE, 0)
        });
    }
}

/// bubblewrap, when it is installed and may make its sandbox here (some
/// systems and every Flatpak forbid it).
pub(crate) fn bubblewrap() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let bwrap = convert::find_on_path(&["bwrap"])?;
            let (null, tmp) = (Path::new("/dev/null"), std::env::temp_dir());
            let argv = ["/usr/bin/true".to_string()];
            let mut probe = sandboxed(&bwrap, null, "probe", &tmp, &[], &argv);
            let works = probe
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if !works {
                say!(
                    "cosmic-ext-previewer: {} bubblewrap does not work here",
                    jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S%.3f")
                );
            }
            works.then_some(bwrap)
        })
        .clone()
}

#[derive(Clone, Debug)]
pub struct Converter {
    pub format: Format,
    program: PathBuf,
    pub bwrap: Option<PathBuf>,
    pub cache: PathBuf,
    pub limit: Duration,
}

impl Converter {
    /// Ready to run `format` on this system, or the line that says why not.
    pub fn detect(format: Format) -> Result<Self, &'static str> {
        let name = &format.exec[0];
        let program = if name.contains('/') {
            Some(PathBuf::from(name)).filter(|p| p.is_absolute() && p.is_file())
        } else {
            convert::find_on_path(&[name])
        }
        .ok_or(NO_PROGRAM)?;
        let bwrap = bubblewrap();
        if bwrap.is_none() && !safe_without_box(&format) {
            return Err(NEEDS_BOX);
        }
        Ok(Self {
            program,
            bwrap,
            cache: crate::cache_dir().ok_or(NO_PROGRAM)?.join("addons"),
            limit: Duration::from_secs(format.seconds),
            format,
        })
    }

    /// What the program makes of `path`, from the cache or a fresh run.
    pub fn convert(
        &self,
        path: &Path,
        cancel: &CancelToken,
        killer: &Killer,
    ) -> Result<PathBuf, String> {
        let ending = self.format.output.ending();
        // Another command makes another result.
        let salt = self.format.exec.join("\0");
        let salt = salt.as_bytes();
        convert::converted(
            &self.cache,
            path,
            salt,
            ending,
            self.limit,
            |work, deadline| {
                let input = fs::canonicalize(path).map_err(|e| e.to_string())?;
                let name = self.format.inner_name(path);
                let out = format!("out.{ending}");
                let argv = |input: &str, output: &str| {
                    let mut argv = self.format.command(input, output);
                    argv[0] = self.program.to_string_lossy().into_owned();
                    argv
                };
                let run = |mut cmd: Command| {
                    limit(&mut cmd, self.limit);
                    let status = convert::run(cmd, cancel, killer, deadline)?;
                    if status.success() {
                        Ok(())
                    } else {
                        Err(format!("the converter failed: {status}"))
                    }
                };
                match &self.bwrap {
                    Some(bwrap) => {
                        let argv = argv(
                            &format!("{BOXED_IN}/{name}"),
                            &format!("{BOXED_WORK}/{out}"),
                        );
                        run(sandboxed(bwrap, &input, &name, work, &[], &argv))
                    }
                    None => {
                        let private = Private::new()?;
                        fs::copy(&input, private.0.join(&name)).map_err(|e| e.to_string())?;
                        let argv = argv(&name, &out);
                        let mut cmd = Command::new(&argv[0]);
                        cmd.args(&argv[1..]).current_dir(&private.0);
                        environment(&mut cmd, &private.0);
                        run(cmd)?;
                        fs::copy(private.0.join(&out), work.join(&out))
                            .map(drop)
                            .map_err(|e| e.to_string())
                    }
                }
            },
        )
    }

    pub fn output(&self) -> Output {
        self.format.output
    }
}

/// A folder of this conversion's own in the temporary folder, removed with
/// what is in it.
struct Private(PathBuf);

impl Private {
    fn new() -> Result<Self, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cosmic-ext-previewer-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| e.to_string())?;
        Ok(Self(dir))
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(all(test, feature = "pdf"))]
mod tests {
    use super::*;

    /// A PostScript file is a program: one that reads a file of the user's
    /// and writes beside it must get neither, from bubblewrap alone and from
    /// `-dSAFER` alone. It draws a second page when it could read.
    #[test]
    fn hostile_postscript_reaches_no_file_of_ours() {
        let dir = tempfile::tempdir().unwrap();
        let (secret, planted) = (dir.path().join("secret"), dir.path().join("planted"));
        fs::write(&secret, "private").unwrap();
        let file = dir.path().join("hostile.ps");
        let program = format!(
            "%!PS\n{{ ({}) (r) file closefile }} stopped {{ clear }} {{ showpage }} ifelse\n\
             {{ ({}) (w) file dup (x) writestring closefile }} stopped {{ clear }} if\nshowpage\n",
            secret.display(),
            planted.display()
        );
        fs::write(&file, program).unwrap();
        let format = Format::parse(SAFE_WITHOUT_BOX[0], false).unwrap();
        let mut converter = Converter::detect(format).expect("ghostscript is needed");
        converter.cache = dir.path().join("cache");
        converter
            .bwrap
            .as_ref()
            .expect("a working bubblewrap is needed");
        let pages = |pdf: &Path| crate::viewers::pdf::page_count(pdf).unwrap();
        let reaches_nothing = |c: &Converter, layer: &str| {
            let pdf = c
                .convert(&file, &CancelToken::default(), &Killer::default())
                .unwrap();
            assert_eq!(pages(&pdf), 1, "{layer}: the file was read");
            assert!(!planted.exists(), "{layer}: a file was written");
        };

        reaches_nothing(&converter, "both");
        let boxed = converter.bwrap.take();
        converter.cache = dir.path().join("safer");
        reaches_nothing(&converter, "-dSAFER alone");
        converter.bwrap = boxed;
        converter.cache = dir.path().join("box");
        for word in &mut converter.format.exec {
            if word == "-dSAFER" {
                *word = "-dNOSAFER".into();
            }
        }
        reaches_nothing(&converter, "bubblewrap alone");
    }
}
