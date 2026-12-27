use icu_collator::options::CollatorOptions;
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Names as COSMIC Files sorts them: by the language's rules, numbers by
/// value.
static SORTER: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let language = ["LC_ALL", "LC_COLLATE", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()));
    let collator = |prefs: CollatorPreferences| {
        let mut prefs = prefs;
        prefs.numeric_ordering = Some(CollationNumericOrdering::True);
        Collator::try_new(prefs, CollatorOptions::default())
    };
    // `de_DE.UTF-8` is the locale `de-DE`; `C` names no language.
    language
        .as_deref()
        .and_then(|v| v.split(['.', '@']).next())
        .and_then(|v| v.replace('_', "-").parse::<icu_locale_core::Locale>().ok())
        .and_then(|locale| collator(locale.into()).ok())
        .unwrap_or_else(|| {
            collator(CollatorPreferences::default()).expect("the root collation is built in")
        })
});

/// Where `a` comes relative to `b` in a list of files.
pub fn order(a: &Path, b: &Path) -> Ordering {
    let name = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    SORTER.compare(&name(a), &name(b)).then_with(|| a.cmp(b))
}

fn hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))
}

/// The files the arrows step through from `path`, in order: its folder's,
/// without the hidden ones unless `path` is one.
pub fn siblings(path: &Path) -> Vec<PathBuf> {
    let Some(parent) = path.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut list: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && (hidden(path) || !hidden(p)))
        .collect();
    list.sort_by(|a, b| order(a, b));
    list
}

/// The file `offset` places from `current` in the sorted `siblings`. A file
/// that is gone from the folder still has its place in the order.
pub fn neighbor(current: &Path, siblings: &[PathBuf], offset: isize) -> Option<PathBuf> {
    let next = match siblings.binary_search_by(|p| order(p, current)) {
        Ok(at) => at as isize + offset,
        Err(at) if offset > 0 => at as isize + offset - 1,
        Err(at) => at as isize + offset,
    };
    if next < 0 || next as usize >= siblings.len() {
        return None;
    }
    Some(siblings[next as usize].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of three files and a subfolder; returns it (deleted on
    /// drop) and the middle file.
    fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        std::fs::create_dir_all(dir.join("subdir")).unwrap(); // must be excluded
        std::fs::write(dir.join("c.txt"), "c").unwrap();
        let b = dir.join("b.txt");
        (tmp, b)
    }

    #[test]
    fn siblings_sorted_files_only() {
        let (_dir, b) = setup();
        let s = siblings(&b);
        let names: Vec<_> = s
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, vec!["a.txt", "b.txt", "c.txt"]);
    }

    fn names(of: &[PathBuf]) -> Vec<&str> {
        of.iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap())
            .collect()
    }

    #[test]
    fn numbers_count_by_value_and_case_does_not_split_the_list() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["img10.png", "img2.png", "Zebra.txt", "apple.txt", ".secret"] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        let shown = siblings(&dir.path().join("img2.png"));
        assert_eq!(
            names(&shown),
            ["apple.txt", "img2.png", "img10.png", "Zebra.txt"]
        );
        assert_eq!(
            neighbor(&shown[1], &shown, 1),
            Some(dir.path().join("img10.png"))
        );
        // A hidden file that is shown keeps its place among the others.
        assert_eq!(siblings(&dir.path().join(".secret")).len(), 5);
    }

    #[test]
    fn neighbor_clamps() {
        let (_dir, b) = setup();
        let s = siblings(&b);
        assert!(neighbor(&s[0], &s, -1).is_none());
        assert_eq!(neighbor(&s[0], &s, 1), Some(s[1].clone()));
        assert!(neighbor(&s[2], &s, 1).is_none());
    }

    #[test]
    fn a_deleted_file_still_has_neighbors() {
        let (dir, b) = setup();
        std::fs::remove_file(&b).unwrap();
        let s = siblings(&b);
        assert_eq!(neighbor(&b, &s, 1), Some(dir.path().join("c.txt")));
        assert_eq!(neighbor(&b, &s, -1), Some(dir.path().join("a.txt")));
        assert_eq!(neighbor(&b, &s, 2), None);
        assert_eq!(neighbor(&b, &s, -2), None);
    }
}
