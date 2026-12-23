//! Files given to the field by pasting them or dragging them over it ([`super::ChatInput::on_files`]).

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::*;

/// A file given to the field: one on the disk, or a picture that is only in the clipboard — a screenshot, say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatFile {
    /// A file or a folder at this path.
    Path(PathBuf),
    /// A picture without a file.
    Picture(Image),
}

/// What the app does with files it is given.
pub(super) type Given = Rc<dyn Fn(Vec<ChatFile>, &mut Window, &mut App)>;

/// The files at `paths`.
pub(super) fn at(paths: &ExternalPaths) -> Vec<ChatFile> {
    paths.paths().iter().cloned().map(ChatFile::Path).collect()
}

/// The files in `clipboard`; none where it holds words to paste. A copied file brings its name as words: the file is
/// meant. A picture beside words — a table's cells, copied — is only how those look.
pub(super) fn pasted(clipboard: &ClipboardItem) -> Vec<ChatFile> {
    let files: Vec<ChatFile> = clipboard
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(at(paths)),
            _ => None,
        })
        .flatten()
        .collect();
    let words = clipboard.text().is_some_and(|words| !words.is_empty());
    if !files.is_empty() || words {
        return files;
    }
    clipboard
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::Image(picture) => Some(ChatFile::Picture(picture.clone())),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        ClipboardEntry, ClipboardItem, ClipboardString, ExternalPaths, Image, ImageFormat,
    };

    use super::{ChatFile, pasted};

    fn words(text: &str) -> ClipboardEntry {
        ClipboardEntry::String(ClipboardString::new(text.to_owned()))
    }

    fn pastes(entries: Vec<ClipboardEntry>) -> Vec<ChatFile> {
        pasted(&ClipboardItem { entries })
    }

    #[test]
    fn a_copied_file_is_a_file_and_words_stay_words() {
        let picture = Image::from_bytes(ImageFormat::Png, vec![1, 2]);
        let file = ExternalPaths(["a.png".into()].into_iter().collect());
        assert_eq!(
            pastes(vec![ClipboardEntry::ExternalPaths(file), words("a.png")]),
            [ChatFile::Path("a.png".into())]
        );
        assert_eq!(
            pastes(vec![ClipboardEntry::Image(picture.clone())]),
            [ChatFile::Picture(picture.clone())]
        );
        assert_eq!(
            pastes(vec![words("a\tb"), ClipboardEntry::Image(picture)]),
            []
        );
        assert_eq!(pastes(vec![words("a")]), []);
    }
}
