//! Looks up UI strings in the Fluent files under `i18n/`. English only.

use std::sync::LazyLock;

use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::{I18nAssets, LanguageLoader};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> =
    LazyLock::new(|| load(fluent_language_loader!(), &Localizations));

/// `loader` with the desktop's language chosen from `assets`, or English.
pub fn load(loader: FluentLanguageLoader, assets: &dyn I18nAssets) -> FluentLanguageLoader {
    loader
        .load_fallback_language(assets)
        .expect("the fallback language loads");
    let requested = i18n_embed::DesktopLanguageRequester::requested_languages();
    if i18n_embed::select(&loader, assets, &requested).is_err() {
        cosmic_ext_log::warning!(
            "language-fallback",
            "The desktop's language could not be chosen"
        );
    }
    // Without this, every argument is wrapped in invisible direction marks.
    loader.set_use_isolating(false);
    loader
}

/// The text of a message, with optional `name = value` arguments.
#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{ i18n_embed_fl::fl!($crate::fl::LANGUAGE_LOADER, $message_id) }};
    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::fl::LANGUAGE_LOADER, $message_id, $($args), *)
    }};
}
