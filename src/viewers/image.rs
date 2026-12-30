use crate::registry::{Rank, Viewer};
use image::{DynamicImage, ImageDecoder};
use mime::Mime;
use std::path::Path;

pub struct ImageViewer;

impl Viewer for ImageViewer {
    fn id(&self) -> &'static str {
        "image"
    }
    fn supports(&self, mime: &Mime, path: &Path) -> Rank {
        // HEIC/HEIF decode needs system libheif (`heic` feature); claim
        // those essences explicitly only when it is available.
        #[cfg(feature = "heic")]
        if is_heif_family(mime) {
            return Rank::Preferred;
        }
        if mime.type_() == mime::IMAGE || super::jxl::is_jxl(mime.essence_str(), path) {
            Rank::Preferred
        } else {
            Rank::None
        }
    }
}

/// HEIC, HEIF and AVIF share libheif's container; AVIF needs an AV1 decoder
/// plugin next to it (`libheif-plugin-aomdec` or `-dav1d`).
pub fn is_heif_family(mime: &Mime) -> bool {
    matches!(
        mime.essence_str(),
        "image/heic" | "image/heif" | "image/avif"
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

pub const DECODE_ASYNC_ABOVE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub enum Zoom {
    /// The whole picture, never larger than it is.
    Fit,
    /// `scale` logical units a pixel, with the point `center` of the picture
    /// (0 to 1 each way) in the middle of the view.
    At { scale: f32, center: (f32, f32) },
}

/// Layout decision for a zoomed image: content smaller than the viewport in
/// both axes must be centered (no scrollable — iced anchors undersized
/// scrollable content at the top-left otherwise); larger content scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomLayout {
    Centered,
    Scrollable,
}

pub fn zoom_layout(dims: Dimensions, factor: f32, viewport: (f32, f32)) -> ZoomLayout {
    let w = dims.width as f32 * factor;
    let h = dims.height as f32 * factor;
    if w <= viewport.0 && h <= viewport.1 {
        ZoomLayout::Centered
    } else {
        ZoomLayout::Scrollable
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub handle: cosmic::widget::image::Handle,
    pub dims: Dimensions,
    pub zoom: Zoom,
}

/// The picture, upright as its orientation tag says.
pub fn decode(path: &Path) -> Result<(DynamicImage, Dimensions), String> {
    let mut decoder = decoder(path).map_err(|e| e.to_string())?;
    image::Limits::default()
        .reserve(decoder.total_bytes())
        .map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(orientation) = orientation {
        img.apply_orientation(orientation);
    }
    let dims = Dimensions {
        width: img.width(),
        height: img.height(),
    };
    Ok((img, dims))
}

/// Sniffs the format from content: the extension may lie.
fn decoder(path: &Path) -> image::ImageResult<impl ImageDecoder> {
    image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
}

/// A raster file's upright size from its header, without decoding it; `None`
/// for formats the `image` crate cannot read.
pub fn header_dimensions(path: &Path) -> Option<Dimensions> {
    use image::metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
    let mut decoder = decoder(path).ok()?;
    let (width, height) = decoder.dimensions();
    let on_its_side = matches!(
        decoder.orientation(),
        Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
    );
    Some(if on_its_side {
        Dimensions {
            width: height,
            height: width,
        }
    } else {
        Dimensions { width, height }
    })
}

/// Whether a file's header gives the size of the picture the `viewer`
/// shows. An image's does. A camera RAW's describes a thumbnail or an
/// unrotated preview, not the upright preview shown, and a drawing has no
/// raster header.
pub fn header_promises_shown_size(viewer: &str) -> bool {
    viewer == "image"
}

/// The most pixels [`backing`] looks at, so that it can run with every draw.
const BACKING_SAMPLES: usize = 20_000;

/// The gray to lay behind a picture with transparent parts, so that it shows
/// in either theme: light behind dark ink, dark behind light.
pub fn backing(handle: &cosmic::widget::image::Handle) -> Option<cosmic::iced::Color> {
    let cosmic::widget::image::Handle::Rgba { pixels, .. } = handle else {
        return None;
    };
    let step = (pixels.len() / 4 / BACKING_SAMPLES).max(1) | 1;
    let (mut light, mut ink, mut clear) = (0.0f32, 0.0f32, false);
    for p in pixels.chunks_exact(4).step_by(step) {
        let alpha = f32::from(p[3]) / 255.0;
        clear |= p[3] < 250;
        light += alpha
            * (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]));
        ink += alpha;
    }
    let gray = if light < 128.0 * ink { 0xD0 } else { 0x30 };
    clear.then(|| cosmic::iced::Color::from_rgb8(gray, gray, gray))
}

pub fn to_handle(img: &DynamicImage) -> cosmic::widget::image::Handle {
    let rgba = img.to_rgba8();
    cosmic::widget::image::Handle::from_rgba(rgba.width(), rgba.height(), rgba.into_raw())
}

/// Decode a HEIC/HEIF/AVIF file via system libheif into RGBA.
///
/// libheif-rs 2.x API: `LibHeif` is the init guard, `HeifContext` reads the
/// file, and decoding lives on the guard (`lib_heif.decode`), which also
/// applies the file's rotation/crop/mirror transforms.
#[cfg(feature = "heic")]
pub fn decode_heic(path: &Path) -> Result<(DynamicImage, Dimensions), String> {
    use libheif_rs::{ColorSpace, LibHeif, RgbChroma};

    let lib_heif = LibHeif::new();
    // libheif-rs 2.x takes the file name as UTF-8 `&str`, not a path.
    let name = path
        .to_str()
        .ok_or_else(|| "heic: non-UTF-8 path".to_string())?;
    let ctx = libheif_rs::HeifContext::read_from_file(name).map_err(|e| e.to_string())?;
    let handle = ctx.primary_image_handle().map_err(|e| e.to_string())?;
    let decoded = lib_heif
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(|e| e.to_string())?;

    let planes = decoded.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| "heic: missing interleaved plane".to_string())?;
    let (w, h) = (plane.width, plane.height);
    let (row, stride) = (w as usize * 4, plane.stride);
    if w == 0 || h == 0 || stride < row || plane.data.len() < stride * h as usize {
        return Err(format!("heic: bad plane {w}x{h} (stride {stride})"));
    }
    let mut rgba = Vec::with_capacity(row * h as usize);
    for y in 0..h as usize {
        rgba.extend_from_slice(&plane.data[y * stride..y * stride + row]);
    }
    let buf = image::RgbaImage::from_raw(w, h, rgba)
        .ok_or_else(|| "heic: buffer size mismatch".to_string())?;
    let dims = Dimensions {
        width: w,
        height: h,
    };
    Ok((DynamicImage::ImageRgba8(buf), dims))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_images_header_gives_the_size_shown() {
        assert!(header_promises_shown_size("image"));
        assert!(!header_promises_shown_size("raw"));
        assert!(!header_promises_shown_size("svg"));
    }

    #[test]
    fn a_photo_taken_upright_is_shown_upright() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("t.jpg");
        let on_its_side = crate::viewers::raw::tests::jpeg_with_orientation(64, 32, 6);
        std::fs::write(&p, on_its_side).unwrap();
        let (decoded, dims) = decode(&p).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (32, 64));
        assert_eq!((dims.width, dims.height), (32, 64));
        // The window takes its size from this one.
        let promised = header_dimensions(&p).unwrap();
        assert_eq!((promised.width, promised.height), (32, 64));
    }

    #[test]
    fn zoom_layout_scrolls_when_larger_than_viewport() {
        let img = Dimensions {
            width: 100,
            height: 50,
        };
        assert_eq!(
            zoom_layout(img, 5.0, (480.0, 600.0)),
            ZoomLayout::Scrollable // 500 wide > 480
        );
        assert_eq!(
            zoom_layout(img, 12.1, (480.0, 600.0)),
            ZoomLayout::Scrollable // 605 tall > 600
        );
    }
}

#[cfg(all(test, feature = "heic"))]
mod heic_tests {
    use super::*;

    #[test]
    fn decode_heic_fixture() {
        // Committed fixture (see assets/README.md for provenance). Fail
        // loudly if someone deletes it — HEIC decode needs a real file.
        let bytes = std::fs::read("assets/test.heic")
            .unwrap_or_else(|e| panic!("assets/test.heic missing ({e}); see assets/README.md"));
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let p = dir.join("test.heic");
        std::fs::write(&p, bytes).unwrap();
        let (img, dims) = decode_heic(&p).unwrap();
        assert!(dims.width > 0 && dims.height > 0);
        assert_eq!(img.width(), dims.width);
        assert_eq!(img.height(), dims.height);
    }
}
