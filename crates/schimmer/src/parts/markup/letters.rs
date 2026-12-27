//! Words made into outlines, the same for the window and for the picture's pixels: Inter's semibold, and for a letter
//! it does not have a typeface of the system. A letter none of them has is Inter's empty box. A sign that is itself a
//! picture — most coloured emoji — has no outline and stands for nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};

use resvg::tiny_skia::Path;
use resvg::usvg::{FontResolver, Group, Node, Options, Tree, fontdb::Database};

use crate::font::{INTER, INTER_SEMIBOLD};

/// Inter's semibold alone: enough for most words, and there at once.
static OWN: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut fonts = Database::new();
    fonts.load_font_data(INTER_SEMIBOLD.to_vec());
    Arc::new(fonts)
});

/// Inter's and the system's typefaces, once they were read ([`read_system`]).
static ALL: OnceLock<Arc<Database>> = OnceLock::new();

/// Reads which typefaces the system has, once: it opens each of their files, so not on the thread that draws.
pub(super) fn read_system() {
    ALL.get_or_init(|| {
        let mut fonts = Database::clone(&OWN);
        fonts.load_system_fonts();
        Arc::new(fonts)
    });
}

/// Whether they were read.
pub(super) fn system_is_read() -> bool {
    ALL.get().is_some()
}

/// Words as outlines.
pub(super) struct Letters {
    /// The outlines, in the order they are painted; the words begin at 0 on their baseline and run to the right.
    pub(super) paths: Vec<Path>,
    /// Whether a letter waits for the system's typefaces ([`read_system`]) and is a box until then.
    pub(super) waits: bool,
}

/// `words` in letters of `size`, without the system's typefaces while they are not read.
pub(super) fn letters(words: &str, size: f32) -> Letters {
    let waits = Arc::new(AtomicBool::new(false));
    let missing = Arc::clone(&waits);
    let within = FontResolver::default_fallback_selector();
    let resolver = FontResolver {
        select_font: FontResolver::default_font_selector(),
        select_fallback: Box::new(move |letter, used, fonts| {
            let Some(all) = ALL.get() else {
                missing.store(true, Ordering::Relaxed);
                return None;
            };
            // Made from the one it takes the place of: what was found in that is found in this.
            *fonts = Arc::clone(all);
            within(letter, used, fonts)
        }),
    };
    let options = Options {
        fontdb: Arc::clone(&OWN),
        font_resolver: resolver,
        ..Options::default()
    };
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><text xml:space="preserve"
        font-family="{INTER}" font-weight="600" font-size="{size}">{}</text></svg>"#,
        escaped(words)
    );
    let mut paths = Vec::new();
    if let Ok(tree) = Tree::from_str(&drawing, &options) {
        outlines(tree.root(), &mut paths);
    }
    Letters {
        paths,
        waits: waits.load(Ordering::Relaxed),
    }
}

/// The outlines of what stands in `group`, each where it stands.
fn outlines(group: &Group, into: &mut Vec<Path>) {
    for node in group.children() {
        match node {
            Node::Group(group) => outlines(group, into),
            Node::Text(text) => outlines(text.flattened(), into),
            Node::Path(path) => {
                into.extend(path.data().clone().transform(path.abs_transform()));
            }
            Node::Image(_) => {}
        }
    }
}

/// `words` as they stand in a drawing's text; what no drawing may hold — a sign that is no letter — is left out.
fn escaped(words: &str) -> String {
    words
        .chars()
        .filter(|letter| !letter.is_control())
        .fold(String::new(), |mut said, letter| {
            match letter {
                '&' => said.push_str("&amp;"),
                '<' => said.push_str("&lt;"),
                // Only `]]>` may not stand in a text; every `>` may be written so.
                '>' => said.push_str("&gt;"),
                letter => said.push(letter),
            }
            said
        })
}

#[cfg(test)]
mod tests {
    use super::{letters, read_system};

    #[test]
    fn every_sign_can_be_written() {
        let plain = letters("a", 20.).paths.len();
        assert!(plain > 0);
        for words in ["x[a[0]]>1", "a && b", "<b>&amp;</b>", "\"a\" 'b'"] {
            assert!(!letters(words, 20.).paths.is_empty(), "{words}");
        }
    }

    #[test]
    fn words_run_to_the_right_on_their_baseline() {
        let said = letters("Größe <hier> & da", 40.);
        assert!(!said.waits, "Inter has every one of them");
        let bounds = said.paths[0].bounds();
        assert!(bounds.left() >= 0. && bounds.left() < 5., "{bounds:?}");
        assert!(bounds.right() > 250. && bounds.top() < -25., "{bounds:?}");
        assert!(bounds.bottom() < 12., "{bounds:?}");
        let wider = letters("Größe  <hier> & da", 40.).paths[0].bounds();
        assert!(wider.right() > bounds.right() + 5., "a second space counts");
    }

    #[test]
    fn nothing_to_draw_is_no_outline() {
        for words in ["", "   ", "\u{7}"] {
            assert!(letters(words, 40.).paths.is_empty(), "{words:?}");
        }
    }

    #[test]
    fn a_letter_inter_does_not_have_comes_from_the_system_once_it_is_read() {
        read_system();
        let said = letters("上海", 40.);
        assert!(!said.waits);
        // No typeface has this sign: a box stands for it, and for the letters on a machine without one for them.
        let boxes = letters("\u{10FFFD}\u{10FFFD}", 40.);
        assert!(!boxes.paths.is_empty());
        if said.paths != boxes.paths {
            let bounds = said.paths[0].bounds();
            assert!(
                bounds.width() > 60.,
                "two letters as wide as high: {bounds:?}"
            );
        }
    }
}
