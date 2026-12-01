//! The system's own file dialogs — open files, choose a folder, save as — on macOS, Windows and Linux through GPUI.
//! They are the system's, not drawn by Schimmer: the user knows them, and they reach places (the sandbox's grants,
//! a network share, a portal on Linux) no drawn dialog could. The answer comes later, once the user has chosen: the
//! app is called back with it, on the main thread, where it may change its state.

use std::fmt;
use std::path::{Path, PathBuf};

use gpui_kit::{App, SharedString};

/// What the open dialog lets the user choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    files: bool,
    folders: bool,
    many: bool,
    prompt: Option<SharedString>,
}

impl Pick {
    /// One file.
    pub fn file() -> Self {
        Self {
            files: true,
            folders: false,
            many: false,
            prompt: None,
        }
    }

    /// One folder.
    pub fn folder() -> Self {
        Self {
            files: false,
            folders: true,
            many: false,
            prompt: None,
        }
    }

    /// Several at once, not only one.
    pub fn many(mut self) -> Self {
        self.many = true;
        self
    }

    /// The words on the dialog's key that takes the choice — the app's own ("Öffnen", "Importieren"); without them,
    /// the system's.
    pub fn prompt(mut self, prompt: impl Into<SharedString>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    fn options(&self) -> gpui_kit::PathPromptOptions {
        gpui_kit::PathPromptOptions {
            files: self.files,
            directories: self.folders,
            multiple: self.many,
            prompt: self.prompt.clone(),
        }
    }
}

/// Why a dialog gave no answer.
#[derive(Debug)]
pub enum DialogError {
    /// The system could not show it — on Linux, no portal and no picker to fall back on.
    Failed(Box<dyn std::error::Error + Send + Sync>),
    /// It went away without an answer: the app quit, or the platform dropped it.
    Gone,
}

impl fmt::Display for DialogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(err) => write!(f, "the file dialog could not be shown: {err}"),
            Self::Gone => f.write_str("the file dialog went away without an answer"),
        }
    }
}

impl std::error::Error for DialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Failed(err) => Some(err.as_ref() as &(dyn std::error::Error + 'static)),
            Self::Gone => None,
        }
    }
}

/// What a dialog answers: the chosen, `None` when the user cancelled, or why there is no answer.
pub type Answer<T> = Result<Option<T>, DialogError>;

/// Shows the system's open dialog for `pick`; `chosen` is called with the paths once the user has chosen.
pub fn open(
    pick: &Pick,
    cx: &mut App,
    chosen: impl FnOnce(Answer<Vec<PathBuf>>, &mut App) + 'static,
) {
    let answer = cx.prompt_for_paths(pick.options());
    cx.spawn(async move |cx| {
        let answer = flattened(answer.await);
        cx.update(|cx| chosen(answer, cx));
    })
    .detach();
}

/// Shows the system's save dialog, opening in `folder` with `name` suggested; `chosen` is called with the path once
/// the user has chosen. The system has asked whether to replace a file that stands there already.
pub fn save(
    folder: &Path,
    name: Option<&str>,
    cx: &mut App,
    chosen: impl FnOnce(Answer<PathBuf>, &mut App) + 'static,
) {
    let answer = cx.prompt_for_new_path(folder, name);
    cx.spawn(async move |cx| {
        let answer = flattened(answer.await);
        cx.update(|cx| chosen(answer, cx));
    })
    .detach();
}

/// The platform's answer, its two ways of failing made one.
fn flattened<T, E>(answer: Result<gpui_kit::Result<Option<T>>, E>) -> Answer<T> {
    match answer {
        Ok(Ok(chosen)) => Ok(chosen),
        Ok(Err(err)) => Err(DialogError::Failed(err.into())),
        Err(_) => Err(DialogError::Gone),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use gpui_kit::TestAppContext;

    use super::{Answer, DialogError, Pick, flattened, open, save};

    #[test]
    fn a_pick_asks_the_system_for_what_it_names() {
        let options = Pick::folder().many().prompt("Wählen").options();
        assert!(!options.files);
        assert!(options.directories);
        assert!(options.multiple);
        assert_eq!(options.prompt.as_deref(), Some("Wählen"));
        let file = Pick::file().options();
        assert!(file.files && !file.directories && !file.multiple && file.prompt.is_none());
    }

    #[test]
    fn a_failed_or_dropped_dialog_is_an_error_and_a_cancel_is_none() {
        let cancelled: Answer<PathBuf> = flattened::<_, ()>(Ok(Ok(None)));
        assert!(matches!(cancelled, Ok(None)));
        let failed: Answer<PathBuf> =
            flattened::<_, ()>(Ok(Err(std::io::Error::other("no portal").into())));
        assert!(matches!(failed, Err(DialogError::Failed(_))));
        let gone: Answer<PathBuf> = flattened(Err(()));
        assert!(matches!(gone, Err(DialogError::Gone)));
    }

    #[gpui_kit::test]
    fn the_chosen_paths_reach_the_app_on_the_main_thread(cx: &mut TestAppContext) {
        let got = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&got);
        cx.update(|cx| {
            open(&Pick::file().many(), cx, move |answer, _| {
                *kept.borrow_mut() = Some(answer.ok().flatten());
            });
        });
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.multiple);
            Some(vec![PathBuf::from("/a.txt"), PathBuf::from("/b.txt")])
        });
        cx.run_until_parked();
        assert_eq!(
            got.borrow().clone(),
            Some(Some(vec![PathBuf::from("/a.txt"), PathBuf::from("/b.txt")]))
        );
    }

    #[gpui_kit::test]
    fn the_save_dialog_opens_in_the_folder_and_answers_the_new_path(cx: &mut TestAppContext) {
        let got = Rc::new(RefCell::new(None));
        let kept = Rc::clone(&got);
        cx.update(|cx| {
            save(
                PathBuf::from("/Noten").as_path(),
                Some("Satz.txt"),
                cx,
                move |answer, _| {
                    *kept.borrow_mut() = Some(answer.ok().flatten());
                },
            );
        });
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|folder| Some(folder.join("Satz.txt")));
        cx.run_until_parked();
        assert_eq!(
            got.borrow().clone(),
            Some(Some(PathBuf::from("/Noten/Satz.txt")))
        );
    }
}
