//! Schimmer: a GUI library for desktop apps on GPUI, through gpui-kit. The window is a set of slabs floating over the
//! desktop, and every part on them — a key, a form, a data grid, an editor's surface — is drawn by Schimmer itself. It
//! knows no app: every part takes plain values and closures and draws in the theme's colours.
//!
//! - [`theme`] — Graphit (dark) and Papier (light), the appearance and the glass the user picks.
//! - [`shell`] — the window as slabs floating over the desktop: a rail or a dock, slabs, floats, drawers, the glass
//!   masked to them.
//! - [`parts`] — the parts of the floating look, and what a page is built of.
//! - [`grid`] — twelve columns inside a slab, measured by the slab's width.
//! - [`font`] — the library's typefaces, Inter and JetBrains Mono, shipped with it; an app may choose its own.
//! - [`lang`] — which of an app's two catalogs of texts to show, and the library's own words in German and English.
//! - [`formats`] — how numbers, days and times are written: by the system's region and the user's own settings.
//! - [`motion`] — how long a part takes to come and to go, and the springs it moves by; at once under less motion.
//! - [`window`] — an app's windows in the floating look, and one that comes to the front when asked again.
//! - [`menus`] — the app's menus described once: keys, the system's menu bar on macOS, a menu bar drawn elsewhere.
//! - [`undo`] — the app's one history of steps back and forward.
//! - [`files`] — the system's dialogs to open files, choose a folder and save as.
//! - [`audio`] — a waveform and a level meter.
//! - [`look`] — a window looked at without a screen: a painted desktop behind the glass, the window as a picture.
//!
//! Features: `terminal` (a terminal's screen, `parts::terminal`), `editor` (an editor's surface, `parts::editor`) and
//! `shots` (a window drawn into a picture without a screen, `look::shoot`).

pub mod audio;
pub mod files;
pub mod font;
pub mod formats;
pub mod grid;
pub mod lang;
pub mod look;
pub mod menus;
pub mod motion;
pub mod parts;
mod ring;
pub mod shell;
#[cfg(test)]
mod testing;
pub mod theme;
pub mod undo;
pub mod window;
