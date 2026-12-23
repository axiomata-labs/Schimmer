//! An app's own words. They hold for the whole process, so they have a test program of their own.

use schimmer::lang::{self, EN, Lang, Words};

/// What a French app would bring; here only what the test reads is French.
static FR: Words = Words {
    more: "Plus",
    hidden_many: "{n} lignes masquées",
    ..EN
};

#[test]
fn an_apps_own_words_stand_until_it_says_one_of_the_librarys_languages() {
    lang::set(Lang::De);
    assert_eq!(lang::words().more, "Mehr");
    lang::set_words(&FR, "fr");
    assert_eq!(lang::words().more, "Plus");
    assert_eq!(
        Words::counted(lang::words().hidden_one, lang::words().hidden_many, 38),
        "38 lignes masquées"
    );
    assert_eq!(
        lang::current(),
        Lang::De,
        "the app's two catalogs are not asked"
    );
    lang::set(Lang::En);
    assert_eq!(lang::words().more, "More");
}
