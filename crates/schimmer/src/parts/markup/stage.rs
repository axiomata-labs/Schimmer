//! What the room keeps while a picture is drawn on, without a window: the tool and the colour, the mark under way, and
//! the steps back and forward. Every place is in the picture's pixels.

use std::cell::RefCell;
use std::f32::consts::FRAC_PI_4;
use std::rc::Rc;

use gpui_kit::{Point, Size, point};

use super::letters;
use super::marks::{Mark, MarkColour, MarkShape, Markup};
use super::outline::Outline;
use super::sight::Seen;

/// What a picture is drawn on with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Line,
    Arrow,
    Rectangle,
    Words,
}

impl Tool {
    /// All of them, as they stand in the room.
    pub(super) const ALL: [Self; 4] = [Self::Line, Self::Arrow, Self::Rectangle, Self::Words];

    /// The letter that chooses it.
    pub(super) fn letter(self) -> &'static str {
        match self {
            Self::Line => "p",
            Self::Arrow => "a",
            Self::Rectangle => "r",
            Self::Words => "t",
        }
    }
}

/// A mark with its outline, worked out once it is painted, and with what the window painted of it last.
pub(super) struct Drawn {
    pub(super) mark: Mark,
    outline: RefCell<Option<Rc<Outline>>>,
    pub(super) seen: RefCell<Option<Seen>>,
}

impl Drawn {
    pub(super) fn new(mark: Mark) -> Self {
        Self {
            mark,
            outline: RefCell::default(),
            seen: RefCell::default(),
        }
    }

    /// Its outline on `picture`, anew once the letters it waited for can be had.
    pub(super) fn outline(&self, picture: Size<f32>) -> Rc<Outline> {
        let mut kept = self.outline.borrow_mut();
        if let Some(outline) = kept
            .as_ref()
            .filter(|outline| !outline.waits || !letters::system_is_read())
        {
            return Rc::clone(outline);
        }
        let outline = Rc::new(Outline::of(&self.mark.shape, picture));
        *kept = Some(Rc::clone(&outline));
        outline
    }

    /// Whether letters of it are missing until the system's typefaces are read.
    pub(super) fn waits(&self, picture: Size<f32>) -> bool {
        matches!(self.mark.shape, MarkShape::Words { .. }) && self.outline(picture).waits
    }
}

/// The marks after every step, and at which step it stands.
struct History {
    steps: Vec<Vec<Rc<Drawn>>>,
    at: usize,
}

impl History {
    fn of(markup: &Markup) -> Self {
        let marks = markup.marks().iter().cloned();
        Self {
            steps: vec![marks.map(|mark| Rc::new(Drawn::new(mark))).collect()],
            at: 0,
        }
    }

    fn now(&self) -> &[Rc<Drawn>] {
        &self.steps[self.at]
    }

    /// Goes on to `marks`; what was taken back is gone.
    fn goes_on(&mut self, marks: Vec<Rc<Drawn>>) {
        self.steps.truncate(self.at + 1);
        self.steps.push(marks);
        self.at += 1;
    }
}

/// A mark being drawn.
pub(super) struct UnderWay {
    pub(super) mark: Mark,
    /// Where it was begun.
    from: Point<f32>,
    /// Whether the keys draw it: the pointer that moves leaves it alone.
    pub(super) by_keys: bool,
}

impl UnderWay {
    /// Whether it is words that say something.
    pub(super) fn says_something(&self) -> bool {
        matches!(&self.mark.shape, MarkShape::Words { words, .. } if !words.trim().is_empty())
    }
}

/// All of it.
pub(super) struct Stage {
    history: History,
    /// The tool in the hand; without one the hand moves the picture.
    pub(super) tool: Option<Tool>,
    pub(super) colour: MarkColour,
    pub(super) under_way: Option<UnderWay>,
    /// Where the keys draw, once they were used.
    pub(super) cross: Option<Point<f32>>,
}

impl Stage {
    /// A picture with `markup` on it, the pen in the hand.
    pub(super) fn of(markup: &Markup) -> Self {
        Self {
            history: History::of(markup),
            tool: Some(Tool::Line),
            colour: MarkColour::default(),
            under_way: None,
            cross: None,
        }
    }

    /// The marks that stand, without the one under way.
    pub(super) fn marks(&self) -> &[Rc<Drawn>] {
        self.history.now()
    }

    /// What is drawn, for the app.
    pub(super) fn markup(&self) -> Markup {
        self.marks()
            .iter()
            .map(|drawn| drawn.mark.clone())
            .collect()
    }

    /// Whether something was drawn or taken away since it began: what would be lost.
    pub(super) fn changed(&self) -> bool {
        let (first, now) = (&self.history.steps[0], self.history.now());
        first.len() != now.len()
            || !first
                .iter()
                .zip(now)
                .all(|(one, other)| Rc::ptr_eq(one, other))
    }

    /// Takes `tool` into the hand, or lays it down where it is the one there.
    pub(super) fn choose(&mut self, tool: Tool) {
        self.tool = (self.tool != Some(tool)).then_some(tool);
    }

    /// Begins a mark of the tool in the hand at `at`; without a tool nothing begins.
    pub(super) fn begin(&mut self, at: Point<f32>, by_keys: bool) {
        self.under_way = self.tool.map(|tool| {
            let shape = match tool {
                Tool::Line => MarkShape::Line(vec![at]),
                Tool::Arrow => MarkShape::Arrow { from: at, to: at },
                Tool::Rectangle => MarkShape::Rectangle { from: at, to: at },
                Tool::Words => MarkShape::Words {
                    at,
                    words: String::new(),
                },
            };
            UnderWay {
                mark: Mark::new(shape, self.colour),
                from: at,
                by_keys,
            }
        });
    }

    /// Draws the mark under way on to `at`: an arrow and a rectangle stay in the `picture`, and `even` turns the one by
    /// eighths of a circle and makes the other a square. A line takes only places further than `least` from its last.
    pub(super) fn goes_to(&mut self, at: Point<f32>, even: bool, least: f32, picture: Size<f32>) {
        let Some(under_way) = &mut self.under_way else {
            return;
        };
        let from = under_way.from;
        let within = point(
            at.x.clamp(0., picture.width),
            at.y.clamp(0., picture.height),
        );
        match &mut under_way.mark.shape {
            MarkShape::Line(places) => {
                if places.last().is_none_or(|last| far(*last, at) > least) {
                    places.push(at);
                }
            }
            MarkShape::Arrow { to, .. } => {
                *to = if even {
                    turned_evenly(from, within)
                } else {
                    within
                };
            }
            MarkShape::Rectangle { to, .. } => {
                *to = if even { squared(from, within) } else { within };
            }
            MarkShape::Words { .. } => {}
        }
    }

    /// The words under way are `words` now.
    pub(super) fn says(&mut self, written: &str) {
        if let Some(MarkShape::Words { words, .. }) = self
            .under_way
            .as_mut()
            .map(|under_way| &mut under_way.mark.shape)
        {
            written.clone_into(words);
        }
    }

    /// Takes `colour` for what comes, and for words that are still being written.
    pub(super) fn colours(&mut self, colour: MarkColour) {
        self.colour = colour;
        if let Some(under_way) = &mut self.under_way {
            under_way.mark.colour = colour;
        }
    }

    /// Ends the mark under way and says whether it stays: an arrow or a rectangle no larger than `least`, a click that
    /// moved nowhere, and words that say nothing go.
    pub(super) fn ends(&mut self, least: f32) -> bool {
        let Some(UnderWay { mark, .. }) = self.under_way.take() else {
            return false;
        };
        let stays = match &mark.shape {
            MarkShape::Line(_) => true,
            MarkShape::Arrow { from, to } | MarkShape::Rectangle { from, to } => {
                far(*from, *to) > least
            }
            MarkShape::Words { words, .. } => !words.trim().is_empty(),
        };
        if stays {
            let mut marks = self.history.now().to_vec();
            marks.push(Rc::new(Drawn::new(mark)));
            self.history.goes_on(marks);
        }
        stays
    }

    pub(super) fn can_undo(&self) -> bool {
        self.history.at > 0
    }

    pub(super) fn can_redo(&self) -> bool {
        self.history.at + 1 < self.history.steps.len()
    }

    /// Takes the last step back, and says whether there was one.
    pub(super) fn undo(&mut self) -> bool {
        let can = self.can_undo();
        self.history.at -= usize::from(can);
        can
    }

    /// Makes the step taken back again, and says whether there was one.
    pub(super) fn redo(&mut self) -> bool {
        let can = self.can_redo();
        self.history.at += usize::from(can);
        can
    }

    /// Takes everything away, a step like any other, and says whether there was something.
    pub(super) fn clear(&mut self) -> bool {
        let any = !self.marks().is_empty();
        if any {
            self.history.goes_on(Vec::new());
        }
        any
    }
}

/// How far two places lie apart.
fn far(one: Point<f32>, other: Point<f32>) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

/// The place nearest to `to` on one of the eight ways from `from`.
fn turned_evenly(from: Point<f32>, to: Point<f32>) -> Point<f32> {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let way = (y.atan2(x) / FRAC_PI_4).round() * FRAC_PI_4;
    let length = x * way.cos() + y * way.sin();
    point(from.x + way.cos() * length, from.y + way.sin() * length)
}

/// The corner across from `from` of the largest square that reaches no further than `to` on either side.
fn squared(from: Point<f32>, to: Point<f32>) -> Point<f32> {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let side = x.abs().min(y.abs());
    point(from.x + side.copysign(x), from.y + side.copysign(y))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Point, Size, point, size};

    use super::{Stage, Tool};
    use crate::parts::markup::marks::{Mark, MarkColour, MarkShape, Markup};

    const PICTURE: Size<f32> = Size {
        width: 400.,
        height: 300.,
    };
    const LEAST: f32 = 3.;

    fn drawn(stage: &mut Stage, tool: Tool, from: Point<f32>, to: Point<f32>, even: bool) -> bool {
        stage.tool = Some(tool);
        stage.begin(from, false);
        stage.goes_to(to, even, 1., PICTURE);
        stage.ends(LEAST)
    }

    fn last(stage: &Stage) -> Mark {
        stage.marks().last().expect("a mark").mark.clone()
    }

    #[test]
    fn a_drag_with_each_tool_leaves_its_mark() {
        let mut stage = Stage::of(&Markup::default());
        let (from, to) = (point(10., 20.), point(110., 60.));
        assert!(drawn(&mut stage, Tool::Line, from, to, false));
        assert_eq!(last(&stage).shape, MarkShape::Line(vec![from, to]));
        stage.colours(MarkColour::Blue);
        assert!(drawn(&mut stage, Tool::Arrow, from, to, false));
        let arrow = Mark::new(MarkShape::Arrow { from, to }, MarkColour::Blue);
        assert_eq!(last(&stage), arrow);
        assert!(drawn(&mut stage, Tool::Rectangle, to, from, false));
        let rectangle = MarkShape::Rectangle { from: to, to: from };
        assert_eq!(last(&stage).shape, rectangle);
        assert_eq!(stage.markup().marks().len(), 3);
        // Nothing in the hand: nothing is drawn.
        stage.tool = None;
        stage.begin(from, false);
        assert!(!stage.ends(LEAST));
    }

    #[test]
    fn a_click_leaves_a_dot_of_the_pen_and_nothing_of_the_others() {
        let mut stage = Stage::of(&Markup::default());
        let at = point(10., 20.);
        assert!(drawn(&mut stage, Tool::Line, at, at, false));
        assert_eq!(last(&stage).shape, MarkShape::Line(vec![at]));
        for tool in [Tool::Arrow, Tool::Rectangle, Tool::Words] {
            assert!(!drawn(&mut stage, tool, at, point(11., 21.), false));
        }
        assert_eq!(stage.marks().len(), 1);
    }

    #[test]
    fn an_arrow_and_a_rectangle_stay_in_the_picture_and_a_line_may_leave_it() {
        let mut stage = Stage::of(&Markup::default());
        let (from, out) = (point(300., 200.), point(900., -50.));
        drawn(&mut stage, Tool::Arrow, from, out, false);
        let to = point(400., 0.);
        assert_eq!(last(&stage).shape, MarkShape::Arrow { from, to });
        drawn(&mut stage, Tool::Line, from, out, false);
        assert_eq!(last(&stage).shape, MarkShape::Line(vec![from, out]));
    }

    #[test]
    fn with_shift_an_arrow_turns_by_eighths_and_a_rectangle_is_a_square() {
        let mut stage = Stage::of(&Markup::default());
        let from = point(100., 100.);
        drawn(&mut stage, Tool::Arrow, from, point(200., 110.), true);
        let MarkShape::Arrow { to, .. } = last(&stage).shape else {
            panic!("an arrow");
        };
        assert!(
            (to.y - 100.).abs() < 0.01 && (to.x - 200.).abs() < 0.01,
            "{to:?}"
        );
        drawn(&mut stage, Tool::Rectangle, from, point(40., 180.), true);
        let square = MarkShape::Rectangle {
            from,
            to: point(40., 160.),
        };
        assert_eq!(last(&stage).shape, square);
    }

    #[test]
    fn steps_go_back_and_forward_and_a_new_one_forgets_those_taken_back() {
        let begun = Markup::from_iter([Mark::new(
            MarkShape::Line(vec![point(1., 1.)]),
            MarkColour::Green,
        )]);
        let mut stage = Stage::of(&begun);
        assert!(!stage.can_undo() && !stage.changed());
        assert!(!stage.undo(), "nothing was drawn yet");
        let line = |stage: &mut Stage, x| {
            drawn(stage, Tool::Line, point(x, 0.), point(x, 50.), false);
        };
        line(&mut stage, 10.);
        line(&mut stage, 20.);
        assert!(stage.changed());
        assert!(stage.undo() && stage.undo());
        assert_eq!(stage.markup(), begun);
        assert!(!stage.changed(), "back where it began, nothing is lost");
        assert!(stage.redo());
        line(&mut stage, 30.);
        assert!(!stage.can_redo());
        assert_eq!(stage.marks().len(), 3);
        assert!(stage.clear());
        assert!(stage.markup().is_empty() && stage.changed());
        assert!(!stage.clear(), "nothing left to take away");
        assert!(stage.undo());
        assert_eq!(stage.marks().len(), 3, "clearing is a step too");
    }

    #[test]
    fn words_are_kept_once_they_say_something_in_the_colour_chosen_last() {
        let mut stage = Stage::of(&Markup::default());
        stage.choose(Tool::Words);
        stage.begin(point(5., 5.), false);
        stage.says("  ");
        assert!(!stage.ends(LEAST));
        stage.begin(point(5., 5.), false);
        stage.says("Hier");
        stage.colours(MarkColour::Yellow);
        assert!(stage.ends(LEAST));
        let shape = MarkShape::Words {
            at: point(5., 5.),
            words: "Hier".into(),
        };
        assert_eq!(last(&stage), Mark::new(shape, MarkColour::Yellow));
    }

    #[test]
    fn a_tool_chosen_again_is_laid_down() {
        let mut stage = Stage::of(&Markup::default());
        stage.choose(Tool::Arrow);
        assert_eq!(stage.tool, Some(Tool::Arrow));
        stage.choose(Tool::Arrow);
        assert_eq!(stage.tool, None);
    }

    #[test]
    fn a_line_takes_no_places_that_lie_on_each_other() {
        let mut stage = Stage::of(&Markup::default());
        stage.begin(point(0., 0.), false);
        for step in 0..100_u8 {
            stage.goes_to(
                point(f32::from(step) / 10., 0.),
                false,
                2.,
                size(400., 300.),
            );
        }
        stage.ends(LEAST);
        let MarkShape::Line(places) = last(&stage).shape else {
            panic!("a line");
        };
        assert!(places.len() < 7, "{places:?}");
    }
}
