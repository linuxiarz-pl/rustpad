/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/languages.rs"));

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LanguageMeta {
    pub code: String,
    pub name: String,
    pub native_name: String,
    pub locale: String,
}

#[derive(Debug, Deserialize)]
struct LanguageFile {
    meta: LanguageMeta,
    translations: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Debug)]
struct EmbeddedLanguage {
    meta: LanguageMeta,
    source: &'static str,
}

static LANGUAGES: OnceLock<Vec<EmbeddedLanguage>> = OnceLock::new();

fn embedded_languages() -> &'static [EmbeddedLanguage] {
    LANGUAGES.get_or_init(|| {
        let mut seen = std::collections::HashSet::new();
        let mut parsed_files = EMBEDDED_LANGUAGE_FILES
            .iter()
            .map(|(filename, source)| {
                let parsed: LanguageFile = serde_json::from_str(source)
                    .unwrap_or_else(|error| panic!("invalid language file {filename}: {error}"));
                let code = parsed.meta.code.trim();
                assert!(!code.is_empty(), "language file {filename} has an empty meta.code");
                assert!(
                    filename.strip_suffix(".json") == Some(code),
                    "language file {filename} must use the same name as meta.code ({code})"
                );
                assert!(
                    !parsed.meta.name.trim().is_empty()
                        && !parsed.meta.native_name.trim().is_empty()
                        && !parsed.meta.locale.trim().is_empty(),
                    "language file {filename} has incomplete metadata"
                );
                assert!(
                    !parsed.translations.is_empty(),
                    "language file {filename} has no translations"
                );
                assert!(
                    parsed.translations.values().all(serde_json::Value::is_string),
                    "language file {filename} contains a non-string translation value"
                );
                assert!(
                    seen.insert(parsed.meta.code.clone()),
                    "duplicate language code {}",
                    parsed.meta.code
                );
                let keys = parsed.translations.keys().cloned().collect::<std::collections::HashSet<_>>();
                (*filename, parsed.meta, *source, keys)
            })
            .collect::<Vec<_>>();

        let fallback_keys = parsed_files
            .iter()
            .find(|(_, meta, _, _)| meta.code == "en")
            .map(|(_, _, _, keys)| keys.clone())
            .expect("lang/en.json with meta.code=en is required as the fallback language");

        for (filename, _, _, keys) in &parsed_files {
            let missing = fallback_keys.difference(keys).take(8).cloned().collect::<Vec<_>>();
            let extra = keys.difference(&fallback_keys).take(8).cloned().collect::<Vec<_>>();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "language file {filename} does not match lang/en.json keys; missing: {missing:?}; extra: {extra:?}"
            );
        }

        let mut languages = parsed_files
            .drain(..)
            .map(|(_, meta, source, _)| EmbeddedLanguage { meta, source })
            .collect::<Vec<_>>();
        languages.sort_by(|left, right| left.meta.native_name.cmp(&right.meta.native_name));
        languages
    })
}

pub fn metadata() -> Vec<LanguageMeta> {
    embedded_languages()
        .iter()
        .map(|language| language.meta.clone())
        .collect()
}

pub fn source(code: &str) -> Option<&'static str> {
    let code = code.trim().trim_end_matches(".json");
    embedded_languages()
        .iter()
        .find(|language| language.meta.code.eq_ignore_ascii_case(code))
        .map(|language| language.source)
}

pub fn canonical_code(code: &str) -> Option<&'static str> {
    let code = code.trim().trim_end_matches(".json");
    embedded_languages()
        .iter()
        .find(|language| language.meta.code.eq_ignore_ascii_case(code))
        .map(|language| language.meta.code.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_fallback_is_embedded() {
        assert!(source("en").is_some());
        assert!(source("en.json").is_some());
    }

    #[test]
    fn metadata_has_unique_codes() {
        let metadata = metadata();
        let mut codes = metadata
            .iter()
            .map(|item| item.code.as_str())
            .collect::<Vec<_>>();
        let len = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), len);
    }

    #[test]
    fn canonical_language_code_uses_embedded_catalog() {
        assert_eq!(canonical_code("EN"), Some("en"));
        assert_eq!(canonical_code("pl.json"), Some("pl"));
        assert_eq!(canonical_code("missing"), None);
    }
}
