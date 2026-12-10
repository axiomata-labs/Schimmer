//! Schimmer: the look and the parts the family's apps are made of, on GPUI through gpui-kit — Hauch, Lirvel, later
//! Glut's window and the Studio. It knows no app: every part takes plain values and draws in the theme's colours.
//!
//! - [`theme`] — Graphit (dark) and Papier (light), the appearance and the glass the owner picks.
//! - [`font`] — the library's typeface, Inter, shipped with it; an app may choose its own.
//! - [`grid`] — twelve columns inside a slab, measured by the slab's width.
//! - [`parts`] — the parts of the floating look, drawn by Schimmer itself, and what a page is built of.
//! - [`lang`] — which of an app's two catalogs of texts to show, and the library's own words in it.
//! - [`formats`] — how numbers, days and times are written: by the system's region and the owner's own settings.
//! - [`audio`] — a waveform and a level meter.
//! - [`motion`] — how long a part takes to come and to go, and the springs it moves by; at once under less motion.
//! - [`look`] — a window looked at without a screen: a painted desktop behind the glass, the window as a picture.
//! - [`shell`] — the window as slabs floating over the desktop: a rail, slabs, floats, drawers, the glass masked to
//!   them (`docs/plans/library.md`).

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
