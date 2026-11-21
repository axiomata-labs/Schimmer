//! Schimmer: the look and the parts the family's apps are made of, on GPUI through gpui-kit — Hauch, Lirvel, later
//! Glut's window and the Studio. It knows no app: every part takes plain values and draws in the theme's colours.
//!
//! - [`theme`] — Graphit (dark) and Papier (light), the appearance and the glass the owner picks.
//! - [`glass`] — the glass look: its surfaces, and the parts made of it (key, field, switch, slider, choice, menu,
//!   navigation, what a page is made of). `docs/glass.md` says what it is and how an app takes it on.
//! - [`font`] — the library's typeface, Inter, shipped with it; an app may choose its own.
//! - [`grid`] — twelve columns inside a slab, measured by the slab's width.
//! - [`parts`] — the parts of the floating look (the plan's step 3); first the page's `Statement`.
//! - [`lang`] — which of an app's two catalogs of texts to show.
//! - [`audio`] — a waveform and a level meter.
//! - [`look`] — a window looked at without a screen: a painted desktop behind the glass, the window as a picture.
//! - [`shell`] — the window as slabs floating over the desktop: a rail, slabs, floats, drawers, the glass masked to
//!   them (`docs/plans/library.md`).

pub mod audio;
pub mod font;
pub mod glass;
pub mod grid;
pub mod lang;
pub mod look;
pub mod parts;
mod ring;
pub mod shell;
pub mod theme;
