//! The language of an app's texts: German or English, the system's unless the owner picks one.
//!
//! An app keeps its texts in typed catalogs — one struct, a German and an English value of it — so a text missing in
//! either language does not compile. This module only says which of the two to show.

use serde::{Deserialize, Serialize};

/// A language the texts exist in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

/// The owner's choice of language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LangChoice {
    /// The system's language: German if it is German, English otherwise.
    #[default]
    System,
    De,
    En,
}

impl LangChoice {
    /// Every choice in the order a picker shows them.
    pub const ALL: [LangChoice; 3] = [LangChoice::System, LangChoice::De, LangChoice::En];

    /// The language this choice shows on this machine.
    pub fn resolve(self) -> Lang {
        match self {
            LangChoice::System => system(),
            LangChoice::De => Lang::De,
            LangChoice::En => Lang::En,
        }
    }
}

/// The system's language. Asked of the system itself, not of `LANG`: an app started from the Finder has none.
pub fn system() -> Lang {
    from_locale(sys_locale::get_locale().as_deref())
}

/// German for any German locale (`de`, `de-DE`, `de_AT.UTF-8`), English for everything else and for none.
fn from_locale(locale: Option<&str>) -> Lang {
    let primary = locale
        .unwrap_or_default()
        .split(['-', '_', '.'])
        .next()
        .unwrap_or_default();
    if primary.eq_ignore_ascii_case("de") {
        Lang::De
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_german_locale_is_german_and_the_rest_english() {
        for german in ["de", "de-DE", "de_AT.UTF-8", "DE-ch"] {
            assert_eq!(from_locale(Some(german)), Lang::De, "{german}");
        }
        for other in ["en-US", "fr-FR", "dev", "", "C"] {
            assert_eq!(from_locale(Some(other)), Lang::En, "{other}");
        }
        assert_eq!(from_locale(None), Lang::En);
    }

    #[test]
    fn a_fixed_choice_ignores_the_system() {
        assert_eq!(LangChoice::De.resolve(), Lang::De);
        assert_eq!(LangChoice::En.resolve(), Lang::En);
    }
}
