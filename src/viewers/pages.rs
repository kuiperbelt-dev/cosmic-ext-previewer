// SPDX-License-Identifier: GPL-3.0-only

//! PostScript, EPS, XPS and DVI: a converter program makes a PDF of the file
//! in the cache, and the PDF viewer shows it.
//!
//! PostScript is a program, and these files are untrusted. Each converter
//! runs in bubblewrap when it works here: no network, no home folder, only
//! the file (read-only) and an empty work folder, a cleared environment.
//! Without it they run as ordinary processes on a copy in a private
//! temporary folder, Ghostscript with `-dSAFER`. Memory, processor time and
//! file size are limited either way.
//!
//! Inside and outside the sandbox the work happens under the temporary
//! folder: some systems confine `gs` with an AppArmor profile that lets it
//! write there and hardly anywhere else.

use crate::registry::{Rank, Viewer};
use crate::viewers::convert::{self, Killer};
use crate::viewers::load::CancelToken;
use mime::Mime;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Address space one converter may take.
const MEMORY_LIMIT: u64 = 2 << 30;
/// First bytes of an EPS file with a preview picture in a binary header.
const DOS_EPS: &[u8] = &[0xc5, 0xd0, 0xd3, 0xc6];
/// First bytes of a DVI file.
pub const DVI_MAGIC: &[u8] = &[0xf7, 0x02];
/// The work folder and the file as the sandbox sees them.
const BOXED_WORK: &str = "/tmp/work";
const BOXED_IN: &str = "/tmp/in";
/// System folders a converter needs beside `/usr`: fonts and its settings.
const SYSTEM_FOLDERS: &[&str] = &[
    "/etc/alternatives",
    "/etc/fonts",
    "/etc/ghostscript",
    "/etc/papersize",
    "/etc/paperspecs",
    "/etc/texmf",
    "/var/cache/fontconfig",
    "/var/lib/ghostscript",
    "/var/lib/texmf",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    PostScript,
    /// PostScript of one picture, cut to its bounding box.
    Eps,
    Xps,
    Dvi,
}

impl Kind {
    pub fn from_mime(mime: &str) -> Option<Self> {
        match mime {
            "application/postscript" => Some(Self::PostScript),
            "image/x-eps" => Some(Self::Eps),
            "application/vnd.ms-xpsdocument" | "application/oxps" => Some(Self::Xps),
            "application/x-dvi" => Some(Self::Dvi),
            _ => None,
        }
    }

    /// The kind of `path`, which [`crate::filetype`] calls `mime`: PostScript
    /// that says it is encapsulated is EPS under any name.
    pub fn of(mime: &str, path: &Path) -> Option<Self> {
        match Self::from_mime(mime)? {
            Self::PostScript => {
                let mut head = Vec::new();
                let _ = fs::File::open(path).and_then(|f| f.take(128).read_to_end(&mut head));
                let first = head.split(|&b| b == b'\n' || b == b'\r').next();
                let encapsulated = head.starts_with(DOS_EPS)
                    || first.is_some_and(|l| l.windows(5).any(|w| w == b"EPSF-"));
                Some(if encapsulated {
                    Self::Eps
                } else {
                    Self::PostScript
                })
            }
            kind => Some(kind),
        }
    }

    /// The name the converters are given: they go by the ending, and the
    /// file's own name stays out of their reach.
    fn inner_name(self) -> &'static str {
        match self {
            Self::PostScript => "document.ps",
            Self::Eps => "document.eps",
            Self::Xps => "document.xps",
            Self::Dvi => "document.dvi",
        }
    }

    /// The card's line when no program here can convert this kind.
    pub fn install_note(self, in_flatpak: bool) -> &'static str {
        match (self, in_flatpak) {
            (_, true) => FLATPAK_NOTE,
            (Self::PostScript | Self::Eps, _) => INSTALL_GHOSTSCRIPT,
            (Self::Xps, _) => INSTALL_XPS,
            (Self::Dvi, _) => INSTALL_DVI,
        }
    }
}

const INSTALL_GHOSTSCRIPT: &str = "Install ghostscript to preview PostScript files";
const INSTALL_XPS: &str = "Install libgxps-utils to preview XPS files";
const INSTALL_DVI: &str = "Install texlive-binaries to preview DVI files";
const FLATPAK_NOTE: &str = "This version of Previewer can’t show this kind of file";
pub const NOTES: [&str; 4] = [INSTALL_GHOSTSCRIPT, INSTALL_XPS, INSTALL_DVI, FLATPAK_NOTE];

/// The programs that make the PDF, run one after the other.
#[derive(Clone, Debug, PartialEq)]
enum Programs {
    Ghostscript(PathBuf),
    Xpstopdf(PathBuf),
    Mutool(PathBuf),
    Dvipdfmx(PathBuf),
    Dvips { dvips: PathBuf, gs: PathBuf },
}

impl Programs {
    fn find(kind: Kind) -> Option<Self> {
        let on_path = |name| convert::find_on_path(&[name]);
        match kind {
            Kind::PostScript | Kind::Eps => on_path("gs").map(Self::Ghostscript),
            Kind::Xps => on_path("xpstopdf")
                .map(Self::Xpstopdf)
                .or_else(|| on_path("mutool").map(Self::Mutool)),
            Kind::Dvi => on_path("dvipdfmx").map(Self::Dvipdfmx).or_else(|| {
                Some(Self::Dvips {
                    dvips: on_path("dvips")?,
                    gs: on_path("gs")?,
                })
            }),
        }
    }
}

/// Ghostscript writing `input` as a PDF to `output`.
fn ghostscript(gs: &Path, kind: Kind, input: &Path, output: &Path) -> Vec<OsString> {
    let mut to = OsString::from("-sOutputFile=");
    // Ghostscript reads `%d` in the name as the page number.
    to.push(output.to_string_lossy().replace('%', "%%"));
    let mut args: Vec<OsString> = vec![gs.into()];
    args.extend(["-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=pdfwrite"].map(Into::into));
    if kind == Kind::Eps {
        args.push("-dEPSCrop".into());
    }
    args.extend([to, "-f".into(), input.into()]);
    args
}

/// The command lines that convert `input`, with `work` to write into.
fn steps(programs: &Programs, kind: Kind, input: &Path, work: &Path) -> Vec<Vec<OsString>> {
    let out = work.join("out.pdf");
    let line = |words: &[&OsStr]| words.iter().map(|w| OsString::from(*w)).collect();
    match programs {
        Programs::Ghostscript(gs) => vec![ghostscript(gs, kind, input, &out)],
        Programs::Xpstopdf(p) => vec![line(&[p.as_ref(), input.as_ref(), out.as_ref()])],
        Programs::Mutool(p) => vec![line(&[
            p.as_ref(),
            "convert".as_ref(),
            "-o".as_ref(),
            out.as_ref(),
            input.as_ref(),
        ])],
        Programs::Dvipdfmx(p) => vec![line(&[
            p.as_ref(),
            "-o".as_ref(),
            out.as_ref(),
            input.as_ref(),
        ])],
        Programs::Dvips { dvips, gs } => {
            let ps = work.join("pages.ps");
            vec![
                // -R2: no shell commands and no files by absolute path.
                line(&[
                    dvips.as_ref(),
                    "-R2".as_ref(),
                    "-q".as_ref(),
                    "-o".as_ref(),
                    ps.as_ref(),
                    input.as_ref(),
                ]),
                ghostscript(gs, Kind::PostScript, &ps, &out),
            ]
        }
    }
}

/// `argv` in bubblewrap: it sees the system's programs and fonts, `input`
/// as [`BOXED_IN`]`/name` and the work folder as [`BOXED_WORK`], and nothing
/// else.
fn sandboxed(bwrap: &Path, input: &Path, name: &str, work: &Path, argv: &[OsString]) -> Command {
    let mut cmd = Command::new(bwrap);
    cmd.args([
        "--unshare-all",
        "--die-with-parent",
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
    cmd.arg("--ro-bind")
        .arg(input)
        .arg(Path::new(BOXED_IN).join(name));
    cmd.arg("--bind").arg(work).arg(BOXED_WORK);
    cmd.args(["--chdir", BOXED_WORK, "--"]).args(argv);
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
            set_limit(libc::RLIMIT_FSIZE, convert::MAX_PDF_BYTES)?;
            set_limit(libc::RLIMIT_CORE, 0)
        });
    }
}

/// bubblewrap, when it is installed and may make its sandbox here (some
/// systems and every Flatpak forbid it).
fn bubblewrap() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let bwrap = convert::find_on_path(&["bwrap"])?;
            let (null, tmp) = (Path::new("/dev/null"), std::env::temp_dir());
            let mut probe = sandboxed(&bwrap, null, "probe", &tmp, &["/usr/bin/true".into()]);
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
    pub kind: Kind,
    programs: Programs,
    pub bwrap: Option<PathBuf>,
    pub cache: PathBuf,
    pub limit: Duration,
}

impl Converter {
    /// The converter for `kind` on this system, or the line that says what
    /// is missing.
    pub fn detect(kind: Kind) -> Result<Self, &'static str> {
        let note = kind.install_note(crate::viewers::office::in_flatpak());
        Ok(Self {
            kind,
            programs: Programs::find(kind).ok_or(note)?,
            bwrap: bubblewrap(),
            cache: crate::cache_dir().ok_or(note)?.join("pages"),
            limit: convert::TIME_LIMIT,
        })
    }

    /// The PDF of `path`, from the cache or a fresh conversion.
    pub fn convert(
        &self,
        path: &Path,
        cancel: &CancelToken,
        killer: &Killer,
    ) -> Result<PathBuf, String> {
        convert::converted(&self.cache, path, self.limit, |work, deadline| {
            let input = fs::canonicalize(path).map_err(|e| e.to_string())?;
            let name = self.kind.inner_name();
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
                    let from = Path::new(BOXED_IN).join(name);
                    for argv in steps(&self.programs, self.kind, &from, BOXED_WORK.as_ref()) {
                        run(sandboxed(bwrap, &input, name, work, &argv))?;
                    }
                    Ok(())
                }
                None => {
                    let private = Private::new()?;
                    let from = private.0.join(name);
                    fs::copy(&input, &from).map_err(|e| e.to_string())?;
                    for argv in steps(&self.programs, self.kind, &from, &private.0) {
                        let mut cmd = Command::new(&argv[0]);
                        cmd.args(&argv[1..]).current_dir(&private.0);
                        environment(&mut cmd, &private.0);
                        run(cmd)?;
                    }
                    let made = private.0.join("out.pdf");
                    fs::copy(made, work.join("out.pdf"))
                        .map(drop)
                        .map_err(|e| e.to_string())
                }
            }
        })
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

pub struct PagesViewer;

impl Viewer for PagesViewer {
    fn id(&self) -> &'static str {
        "pages"
    }
    fn supports(&self, mime: &Mime, _path: &Path) -> Rank {
        match Kind::from_mime(mime.essence_str()) {
            Some(_) => Rank::Preferred,
            None => Rank::None,
        }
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
        let mut converter = Converter::detect(Kind::PostScript).expect("ghostscript is needed");
        converter.cache = dir.path().join("cache");
        let bwrap = converter
            .bwrap
            .clone()
            .expect("a working bubblewrap is needed");
        let pages = |pdf: &Path| crate::viewers::pdf::page_count(pdf).unwrap();
        let reaches_nothing = |pdf: &Path, layer: &str| {
            assert_eq!(pages(pdf), 1, "{layer}: the file was read");
            assert!(!planted.exists(), "{layer}: a file was written");
        };
        let convert = |c: &Converter| {
            c.convert(&file, &CancelToken::default(), &Killer::default())
                .unwrap()
        };

        reaches_nothing(&convert(&converter), "both");
        converter.bwrap = None;
        converter.cache = dir.path().join("safer");
        reaches_nothing(&convert(&converter), "-dSAFER alone");

        let work = dir.path().join("work");
        fs::create_dir(&work).unwrap();
        let name = Kind::PostScript.inner_name();
        let gs = convert::find_on_path(&["gs"]).unwrap();
        let (from, to) = (
            Path::new(BOXED_IN).join(name),
            Path::new(BOXED_WORK).join("out.pdf"),
        );
        let mut argv = ghostscript(&gs, Kind::PostScript, &from, &to);
        for arg in &mut argv {
            if arg == "-dSAFER" {
                *arg = "-dNOSAFER".into();
            }
        }
        let status = sandboxed(&bwrap, &file, name, &work, &argv)
            .status()
            .unwrap();
        assert!(status.success());
        reaches_nothing(&work.join("out.pdf"), "bubblewrap alone");
    }
}
