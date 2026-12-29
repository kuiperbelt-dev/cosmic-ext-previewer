//! What kind of file a path is, for choosing its viewer.

use mime::Mime;
use std::io::Read;
use std::path::Path;

/// Bytes read from the start of a file whose name does not settle its type.
const SNIFF_BYTES: usize = 8192;
const POSTSCRIPT: &str = "application/postscript";
const DVI: &str = "application/x-dvi";
const EPS: &str = "image/x-eps";
/// First bytes of a DVI file.
const DVI_MAGIC: &[u8] = &[0xf7, 0x02];
/// First bytes of an EPS file with a preview picture in a binary header.
const DOS_EPS: &[u8] = &[0xc5, 0xd0, 0xd3, 0xc6];

/// The file's MIME type. The extension decides, except when it is missing or
/// unknown, or names two different formats (`.ts`): then the first bytes do,
/// and readable text becomes `text/plain` (`text/x-typescript` for `.ts`).
pub fn detect(path: &Path) -> Mime {
    identify(path).0
}

/// [`detect`], and whether the file's name says something it is not.
/// PostScript that says it is encapsulated is EPS under any name.
pub fn identify(path: &Path) -> (Mime, bool) {
    let (mime, misnamed) = by_name_and_bytes(path);
    if mime.essence_str() == POSTSCRIPT && read_head(path).is_some_and(|h| encapsulated(&h)) {
        return (EPS.parse().expect("valid MIME type"), misnamed);
    }
    (mime, misnamed)
}

fn encapsulated(head: &[u8]) -> bool {
    let first = head.split(|&b| b == b'\n' || b == b'\r').next();
    head.starts_with(DOS_EPS) || first.is_some_and(|l| l.windows(5).any(|w| w == b"EPSF-"))
}

fn by_name_and_bytes(path: &Path) -> (Mime, bool) {
    let guess = mime_guess::from_path(path).first_or_octet_stream();
    let typescript_or_video = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ts"));
    let head = read_head(path);
    if let Some(named) = head.as_deref().and_then(|h| misnamed(h, &guess)) {
        return (named, guess != mime::APPLICATION_OCTET_STREAM);
    }
    if guess != mime::APPLICATION_OCTET_STREAM && !typescript_or_video {
        return (guess, false);
    }
    let mime = match head {
        Some(head) if looks_like_text(&head) => {
            if typescript_or_video {
                "text/x-typescript".parse().expect("valid MIME type")
            } else {
                mime::TEXT_PLAIN
            }
        }
        _ => guess,
    };
    (mime, false)
}

/// What a picture, PDF, PostScript or DVI file under another kind's ending,
/// or none, really is.
fn misnamed(head: &[u8], guess: &Mime) -> Option<Mime> {
    if guess.type_() == mime::IMAGE {
        return None;
    }
    // `%!PS-AdobeFont` starts a Type 1 font, which is no document.
    if head.starts_with(b"%!PS") && !head.starts_with(b"%!PS-AdobeFont") {
        return (guess.essence_str() != POSTSCRIPT)
            .then(|| POSTSCRIPT.parse().expect("valid MIME type"));
    }
    if head.starts_with(DVI_MAGIC) {
        return (guess.essence_str() != DVI).then(|| DVI.parse().expect("valid MIME type"));
    }
    if head.starts_with(b"%PDF-") {
        // Illustrator's files are PDFs by another name, shown as such.
        return (*guess != mime::APPLICATION_PDF).then_some(mime::APPLICATION_PDF);
    }
    match image::guess_format(head) {
        Ok(image::ImageFormat::Png) => Some(mime::IMAGE_PNG),
        Ok(image::ImageFormat::Jpeg) => Some(mime::IMAGE_JPEG),
        _ => None,
    }
}

fn read_head(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut head = Vec::with_capacity(SNIFF_BYTES);
    file.take(SNIFF_BYTES as u64).read_to_end(&mut head).ok()?;
    Some(head)
}

/// UTF-8 with no NUL bytes; a character cut off at the end of `head` counts.
fn looks_like_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = dir.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn a_picture_or_a_pdf_under_another_ending_is_seen_for_what_it_is() {
        let d = tempfile::tempdir().unwrap();
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        for name in ["photo.txt", "photo.pdf"] {
            assert_eq!(detect(&file(&d, name, png)), mime::IMAGE_PNG, "{name}");
        }
        let pdf = file(&d, "scan.txt", b"%PDF-1.7\n");
        assert_eq!(detect(&pdf), mime::APPLICATION_PDF);
        // A picture's own ending decides between pictures.
        let raw = file(&d, "shot.jpg", png);
        assert_eq!(detect(&raw), mime::IMAGE_JPEG);
    }

    #[test]
    fn extensionless_text_is_plain_text() {
        let d = tempfile::tempdir().unwrap();
        for name in ["deploy", "Dockerfile", "justfile", ".bashrc", "LICENSE"] {
            let p = file(&d, name, b"#!/bin/sh\necho hi\n");
            assert_eq!(detect(&p), mime::TEXT_PLAIN, "{name}");
        }
    }

    #[test]
    fn dot_ts_is_typescript_when_it_reads_as_text() {
        let d = tempfile::tempdir().unwrap();
        let code = file(&d, "app.ts", b"export const x: number = 1;\n");
        assert_eq!(detect(&code).essence_str(), "text/x-typescript");
        let upper = file(&d, "APP.TS", b"let y = 2;\n");
        assert_eq!(detect(&upper).essence_str(), "text/x-typescript");
        // An MPEG transport stream: 0x47 sync bytes and binary payload.
        let mut ts = vec![0x47, 0x40, 0x00, 0x10, 0x00];
        ts.resize(188, 0xff);
        let video = file(&d, "clip.ts", &ts);
        assert_eq!(detect(&video).type_(), mime::VIDEO);
    }
}
