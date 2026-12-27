//! A picture to draw on: a line by hand, an arrow, a rectangle, a few words — to show somebody what is meant — before
//! it is sent. It stands in the light box's room ([`super::LightBox`]) and is zoomed and moved there as in it; what is
//! drawn is a value of its own ([`Markup`]) in the picture's pixels, which the app keeps, or paints into them without
//! a window ([`Markup::draw_on`]): the same outlines are painted there and here, so both look the same.
//!
//! P takes the pen, A the arrow, R the rectangle, T the words; the same again, or its key, lays it down, and the hand
//! moves the picture. ⇧ turns an arrow by eighths of a circle and makes a rectangle a square. The widths come from the
//! picture's size. What is drawn is not taken up again: ⌘Z and ⇧⌘Z (Ctrl+Z and Ctrl+Y elsewhere) go back and forward
//! through it. ⌘Enter is done. Escape lets go what is under way, a line or words, and else asks to close.
//!
//! It is drawn on by keys as well: the arrows move a crosshair (with ⇧ further), Space sets where a mark begins and
//! where it ends; the pen draws along with the arrows in between. A screen reader hears where the crosshair stands, in
//! per cent of the picture from its left and its top.

mod hand;
mod letters;
mod marks;
mod outline;
mod room;
mod sight;
mod sign;
mod stage;

use std::rc::Rc;

use gpui_kit::*;

use hand::{Cancelled, Done};
pub use marks::{Mark, MarkColour, MarkShape, Markup};
use stage::Tool;

/// What the room to draw on a picture calls its keys: hints, and what a screen reader says. By default in the app's
/// language (`lang::set`); an app gives its own for some or all.
///
/// ```
/// # use schimmer::parts::MarkupNames;
/// let names = MarkupNames { done: "Attach".into(), ..MarkupNames::default() };
/// ```
#[derive(Clone, Debug)]
pub struct MarkupNames {
    /// The group of tools.
    pub tools: SharedString,
    /// The tool for a line by hand.
    pub pen: SharedString,
    /// The tool for an arrow.
    pub arrow: SharedString,
    /// The tool for a rectangle.
    pub rectangle: SharedString,
    /// The tool for words, and their field.
    pub text: SharedString,
    /// What stands in that field while it is empty.
    pub write_text: SharedString,
    /// The group of colours.
    pub colours: SharedString,
    /// The first colour.
    pub red: SharedString,
    /// The colour for a dark picture.
    pub yellow: SharedString,
    /// The third colour.
    pub green: SharedString,
    /// The last colour.
    pub blue: SharedString,
    /// The step back.
    pub undo: SharedString,
    /// The step forward again.
    pub redo: SharedString,
    /// The key that takes everything away.
    pub clear: SharedString,
    /// The word on the key that hands what is drawn to the app.
    pub done: SharedString,
    /// The key that closes without it.
    pub cancel: SharedString,
}

impl Default for MarkupNames {
    fn default() -> Self {
        let words = crate::lang::words();
        Self {
            tools: words.tools.into(),
            pen: words.pen.into(),
            arrow: words.arrow.into(),
            rectangle: words.rectangle.into(),
            text: words.text.into(),
            write_text: words.write_text.into(),
            colours: words.colours.into(),
            red: words.red.into(),
            yellow: words.yellow.into(),
            green: words.green.into(),
            blue: words.blue.into(),
            undo: words.undo.into(),
            redo: words.redo.into(),
            clear: words.clear_all.into(),
            done: words.finish.into(),
            cancel: words.cancel.into(),
        }
    }
}

impl MarkupNames {
    fn tool(&self, tool: Tool) -> SharedString {
        match tool {
            Tool::Line => &self.pen,
            Tool::Arrow => &self.arrow,
            Tool::Rectangle => &self.rectangle,
            Tool::Words => &self.text,
        }
        .clone()
    }

    fn colour(&self, colour: MarkColour) -> SharedString {
        match colour {
            MarkColour::Red => &self.red,
            MarkColour::Yellow => &self.yellow,
            MarkColour::Green => &self.green,
            MarkColour::Blue => &self.blue,
        }
        .clone()
    }
}

/// A room over the window to draw on a picture in, the app's to open: it is drawn always, wherever the app draws it,
/// and shows itself while it is open.
///
/// ```
/// # use std::path::PathBuf;
/// # use schimmer::parts::{ImageMarkup, Markup};
/// # let (open, file, drawn) = (true, PathBuf::from("shot.png"), Markup::default());
/// ImageMarkup::new("draw", file, "Screenshot")
///     .open(open)
///     .markup(drawn)
///     .on_done(|markup, _, _| println!("{} marks", markup.marks().len()))
///     .on_cancel(|drawn, _, _| println!("closed, something is lost: {drawn}"));
/// ```
///
/// A dialog of the app's that asks before what is drawn is lost ([`Self::on_cancel`]) is drawn after it, so it stands
/// over it.
#[derive(IntoElement)]
pub struct ImageMarkup {
    id: ElementId,
    source: ImageSource,
    name: SharedString,
    open: bool,
    markup: Markup,
    names: MarkupNames,
    on_done: Done,
    on_cancel: Cancelled,
}

impl ImageMarkup {
    /// A room for the picture from `source`, called `name`; closed.
    pub fn new(
        id: impl Into<ElementId>,
        source: impl Into<ImageSource>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            name: name.into(),
            open: false,
            markup: Markup::default(),
            names: MarkupNames::default(),
            on_done: Rc::new(|_, _, _| {}),
            on_cancel: Rc::new(|_, _, _| {}),
        }
    }

    /// Whether it is open. Closed it fades out, so the app goes on drawing it with its picture.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What is drawn on the picture when it opens, to go on with; read then, not while it stands.
    pub fn markup(mut self, markup: Markup) -> Self {
        self.markup = markup;
        self
    }

    /// What its keys are called, in place of the library's own words.
    pub fn names(mut self, names: MarkupNames) -> Self {
        self.names = names;
        self
    }

    /// Called with all that is drawn on the picture; the app closes it ([`Self::open`]).
    pub fn on_done(mut self, done: impl Fn(Markup, &mut Window, &mut App) + 'static) -> Self {
        self.on_done = Rc::new(done);
        self
    }

    /// Called when it asks to close without: Escape or its key. It is told whether something was drawn or taken away
    /// since it opened, which would be lost: the app may ask first, and closes it.
    pub fn on_cancel(mut self, cancel: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Rc::new(cancel);
        self
    }
}
