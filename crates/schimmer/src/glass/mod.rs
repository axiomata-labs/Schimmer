//! The glass look: surfaces drawn by one recipe each, and parts that move like something alive. Built on gpui-kit
//! and on this crate's themes; `docs/glass.md` says what the look is and how an app takes it on.
//!
//! - [`surface`] — the surfaces: ground, pane, card, well, nub, key, sheet.
//! - [`dress`] — gpui-kit's own parts dressed for glass.
//! - [`marker`] — the nub that glides to a chosen option like a drop.
//! - [`button`], [`field`], [`toggle`], [`slider`], [`choice`], [`menu`], [`rail`] — the key, the field, the switch,
//!   the slider, the choice of a few options, the menu of many, the navigation.
//! - [`sheet`] — what a page is made of: head, cards, rows, a row that is picked, a bar of keys.

pub mod button;
pub mod choice;
pub mod dress;
pub mod field;
pub mod marker;
pub mod menu;
pub mod rail;
pub mod sheet;
pub mod slider;
pub mod surface;
pub mod toggle;

pub use button::Button;
pub use choice::{Choice, segmented};
pub use dress::dress;
pub use field::{TextArea, TextField};
pub use menu::{Picker, picker};
pub use rail::{RAIL_WIDTH, Rail, RailItem};
pub use sheet::{
    PickRow, Split, Stack, card, entry, group, head, heading, held_page, key_bar, nest, page,
    setting_row, split, stack,
};
pub use slider::Slider;
pub use surface::{
    CARD_RADIUS, CONTROL_HEIGHT, PANE_RADIUS, Pane, ROW_RADIUS, Surface, Tone, fade_line, ground,
    mix,
};
pub use toggle::Switch;
