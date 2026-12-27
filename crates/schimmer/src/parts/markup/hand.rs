//! The hand that draws: what the room keeps while it stands, and what its keys, its tools and the pointer do to it.

use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use super::MarkupNames;
use super::letters;
use super::marks::{MarkColour, Markup};
use super::sight::Sight;
use super::stage::{Drawn, Stage, Tool, UnderWay};
use crate::parts::light_box::{self, Asked, BoxState, Fitting};

/// How far the arrows move the crosshair, and with ⇧, px on the screen.
const CROSS_STEP: f32 = 8.;
const CROSS_FAR: f32 = 64.;
/// A drag shorter than this is a click, and two places of a line lie at least so far apart, px on the screen.
const DRAG_LEAST: f32 = 4.;
const PLACE_LEAST: f32 = 1.5;

pub(super) type Done = Rc<dyn Fn(Markup, &mut Window, &mut App)>;
pub(super) type Cancelled = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The field words are written in.
pub(super) struct Writing {
    pub(super) input: Entity<InputState>,
    _told: Subscription,
}

/// What the room keeps while it stands.
pub(super) struct Kept {
    pub(super) stage: Stage,
    pub(super) writing: Option<Writing>,
    /// What a screen reader hears of the last thing that happened.
    pub(super) said: SharedString,
    /// Whether the system's typefaces are being read.
    reads: bool,
}

impl Kept {
    pub(super) fn of(markup: &Markup) -> Self {
        Self {
            stage: Stage::of(markup),
            writing: None,
            said: SharedString::default(),
            reads: false,
        }
    }

    /// Ends the mark under way, as [`Stage::ends`], and says its `name` where it stays.
    fn ends(&mut self, least: f32, name: &SharedString) {
        if self.stage.ends(least) {
            self.says(name);
        }
    }

    /// Says what was done, and how many marks there are now: the same words twice would be heard only once.
    fn says(&mut self, name: &SharedString) {
        self.said = format!("{name} · {}", self.stage.marks().len()).into();
    }
}

/// What the room's keys, its tools and the pointer act on.
#[derive(Clone)]
pub(super) struct Hand {
    pub(super) id: ElementId,
    pub(super) open: bool,
    pub(super) kept: Entity<Kept>,
    pub(super) looks: Entity<BoxState>,
    /// The focus of the picture itself.
    pub(super) stage: FocusHandle,
    pub(super) fitting: Option<Fitting>,
    pub(super) scale: f32,
    pub(super) origin: Point<Pixels>,
    pub(super) names: Rc<MarkupNames>,
    pub(super) on_done: Done,
    pub(super) on_cancel: Cancelled,
}

impl Hand {
    /// How the picture is seen now; none while it is still coming.
    pub(super) fn sight(&self, cx: &App) -> Option<Sight> {
        self.fitting.map(|fitting| Sight {
            fitting,
            view: fitting.seen(self.looks.read(cx).look),
            scale: self.scale,
            origin: self.origin,
        })
    }

    fn update(&self, cx: &mut App, change: impl FnOnce(&mut Kept)) {
        self.kept.update(cx, |kept, cx| {
            change(kept);
            cx.notify();
        });
    }

    /// Ends what is under way: words stay as far as they were written, a mark the keys had begun goes.
    fn settles(&self, cx: &mut App) {
        self.update(cx, |kept| {
            if kept.writing.take().is_some() {
                kept.ends(0., &self.names.text);
            } else {
                kept.stage.under_way = None;
            }
        });
    }

    pub(super) fn choose(&self, tool: Tool, window: &mut Window, cx: &mut App) {
        self.settles(cx);
        self.update(cx, |kept| kept.stage.choose(tool));
        window.focus(&self.stage, cx);
    }

    /// Takes `colour`, also for words that are being written: those keep the focus.
    pub(super) fn colours(&self, colour: MarkColour, window: &mut Window, cx: &mut App) {
        self.update(cx, |kept| kept.stage.colours(colour));
        let field = self.kept.read(cx).writing.as_ref();
        let focus = field.map_or(self.stage.clone(), |field| field.input.focus_handle(cx));
        window.focus(&focus, cx);
    }

    /// Goes a `step` in what was drawn, and says `name` where there was one.
    pub(super) fn steps(&self, step: fn(&mut Stage) -> bool, name: &SharedString, cx: &mut App) {
        self.settles(cx);
        self.update(cx, |kept| {
            if step(&mut kept.stage) {
                kept.says(name);
            }
        });
    }

    /// Hands what is drawn to the app.
    pub(super) fn done(&self, window: &mut Window, cx: &mut App) {
        self.settles(cx);
        let markup = self.kept.read(cx).stage.markup();
        (self.on_done)(markup, window, cx);
    }

    /// Asks the app to close, and says whether something would be lost: a mark, or words that are being written.
    pub(super) fn closes(&self, window: &mut Window, cx: &mut App) {
        let stage = &self.kept.read(cx).stage;
        let writes = stage
            .under_way
            .as_ref()
            .is_some_and(UnderWay::says_something);
        (self.on_cancel)(writes || stage.changed(), window, cx);
    }

    /// Lets go what is under way; without it, asks the app to close.
    pub(super) fn gives_up(&self, window: &mut Window, cx: &mut App) {
        if self.kept.read(cx).stage.under_way.is_some() {
            self.update(cx, |kept| {
                (kept.stage.under_way, kept.writing) = (None, None);
            });
            window.focus(&self.stage, cx);
        } else {
            self.closes(window, cx);
        }
    }

    /// Begins to write at `at`, in a field of its own beside the words.
    fn writes(&self, at: Point<f32>, window: &mut Window, cx: &mut App) {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(self.names.write_text.clone()));
        // It is kept by what it tells: held weakly, both go together.
        let (kept, stage) = (self.kept.downgrade(), self.stage.clone());
        let name = self.names.text.clone();
        let told = window.subscribe(&input, cx, move |input, event: &InputEvent, window, cx| {
            let written = input.read(cx).value();
            let ends = matches!(event, InputEvent::PressEnter { .. });
            kept.update(cx, |kept, cx| {
                if kept
                    .writing
                    .as_ref()
                    .is_none_or(|writing| writing.input != input)
                {
                    return;
                }
                kept.stage.says(&written);
                if ends {
                    kept.writing = None;
                    kept.ends(0., &name);
                }
                cx.notify();
            })
            .ok();
            if ends {
                window.focus(&stage, cx);
            }
        });
        let focus = input.focus_handle(cx);
        self.update(cx, |kept| {
            kept.stage.begin(at, false);
            kept.writing = Some(Writing { input, _told: told });
        });
        // Its field is drawn in the next frame, and can take the focus then.
        window.defer(cx, move |window, cx| window.focus(&focus, cx));
    }

    /// The pointer went down on the picture.
    pub(super) fn pressed(&self, event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
        let Some(sight) = self.sight(cx).filter(|_| self.open) else {
            return;
        };
        let was_writing = self.kept.read(cx).writing.is_some();
        let marks = self.kept.read(cx).stage.marks().len();
        self.settles(cx);
        self.update(cx, |kept| kept.stage.cross = None);
        window.focus(&self.stage, cx);
        let at = sight.to_picture(event.position);
        match self.kept.read(cx).stage.tool {
            // Without a tool it is a light box: the hand moves the picture, twice turns its zoom.
            None if event.click_count == 2 => {
                let around = event.position - self.origin;
                let view = sight.fitting.turned(sight.view, around);
                light_box::look(&self.looks, sight.fitting, view, cx);
            }
            None => {
                let (wider, higher) = sight.fitting.larger(sight.view);
                if wider || higher {
                    self.looks.update(cx, |looks, cx| {
                        looks.held = Some(event.position);
                        cx.notify();
                    });
                }
            }
            // A press beside words that were just written ends them, and begins no others.
            Some(Tool::Words) if was_writing && self.kept.read(cx).stage.marks().len() > marks => {}
            Some(Tool::Words) => self.writes(at, window, cx),
            Some(_) => self.update(cx, |kept| kept.stage.begin(at, false)),
        }
    }

    /// The pointer draws the mark under way on, anywhere in the window.
    pub(super) fn follows(&self, event: &MouseMoveEvent, cx: &mut App) {
        let Some(sight) = self.sight(cx) else { return };
        let at = sight.to_picture(event.position);
        self.update(cx, |kept| {
            let (even, least) = (event.modifiers.shift, sight.pixels(PLACE_LEAST));
            kept.stage.goes_to(at, even, least, sight.picture());
        });
        // A button let go over something that kept its release to itself: the drag ended unseen.
        if event.pressed_button != Some(MouseButton::Left) {
            self.lets_go(cx);
        }
    }

    /// Whether the pointer draws a mark now.
    pub(super) fn drags(&self, cx: &App) -> bool {
        let kept = self.kept.read(cx);
        kept.writing.is_none()
            && kept
                .stage
                .under_way
                .as_ref()
                .is_some_and(|under_way| !under_way.by_keys)
    }

    /// Ends the mark under way where it stands.
    pub(super) fn lets_go(&self, cx: &mut App) {
        let Some(sight) = self.sight(cx) else { return };
        let name = self.tool_name(cx);
        self.update(cx, |kept| kept.ends(sight.pixels(DRAG_LEAST), &name));
    }

    fn tool_name(&self, cx: &App) -> SharedString {
        let tool = self.kept.read(cx).stage.tool;
        tool.map(|tool| self.names.tool(tool)).unwrap_or_default()
    }

    /// Space or Enter on the picture: the tool begins at the crosshair, or ends there.
    fn sets(&self, window: &mut Window, cx: &mut App) {
        let Some(sight) = self.sight(cx) else { return };
        let at = self.crosses(sight, point(0., 0.), cx);
        let stage = &self.kept.read(cx).stage;
        if stage.under_way.is_some() {
            self.lets_go(cx);
        } else if stage.tool == Some(Tool::Words) {
            self.writes(at, window, cx);
        } else {
            self.update(cx, |kept| kept.stage.begin(at, true));
        }
    }

    /// Moves the crosshair by `by` on the screen, the mark the keys draw with it, and the picture where it would leave
    /// what is seen; first used, it stands in the middle of that. Says where it is.
    fn crosses(&self, sight: Sight, by: Point<f32>, cx: &mut App) -> Point<f32> {
        let picture = sight.picture();
        let from = self.kept.read(cx).stage.cross.unwrap_or_else(|| {
            let middle = sight.fitting.frame.center();
            sight.to_picture(self.origin + point(px(middle.x), px(middle.y)))
        });
        let at = point(
            (from.x + sight.pixels(by.x)).clamp(0., picture.width),
            (from.y + sight.pixels(by.y)).clamp(0., picture.height),
        );
        self.update(cx, |kept| {
            kept.stage.cross = Some(at);
            if kept
                .stage
                .under_way
                .as_ref()
                .is_some_and(|under_way| under_way.by_keys)
            {
                kept.stage.goes_to(at, false, 0., picture);
            }
        });
        light_box::look(&self.looks, sight.fitting, sight.reaching(at), cx);
        at
    }

    /// Whether words are being written and the focus is in their field.
    pub(super) fn is_in_field(&self, window: &Window, cx: &App) -> bool {
        let field = self.kept.read(cx).writing.as_ref();
        field.is_some_and(|field| field.input.focus_handle(cx).is_focused(window))
    }

    /// Answers a key; says whether it was the room's.
    pub(super) fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if key == "enter" && modifiers.secondary(cx) {
            self.done(window, cx);
            return true;
        }
        if self.is_in_field(window, cx) || modifiers.platform || modifiers.control || modifiers.alt
        {
            return false;
        }
        let shift = modifiers.shift;
        if key == "escape" {
            self.gives_up(window, cx);
            return true;
        }
        if let Some(tool) = Tool::ALL
            .into_iter()
            .find(|tool| tool.letter() == key && !shift)
        {
            self.choose(tool, window, cx);
            return true;
        }
        let Some(sight) = self.sight(cx) else {
            return false;
        };
        // On a key of the room Space presses it, and the arrows move the picture as in the light box.
        let draws = self.stage.is_focused(window) && self.kept.read(cx).stage.tool.is_some();
        if draws {
            let step = if shift { CROSS_FAR } else { CROSS_STEP };
            let by = match key {
                "left" => Some(point(-step, 0.)),
                "right" => Some(point(step, 0.)),
                "up" => Some(point(0., -step)),
                "down" => Some(point(0., step)),
                _ => None,
            };
            if let Some(by) = by {
                self.crosses(sight, by, cx);
                return true;
            }
            if matches!(key, "space" | "enter") {
                // Held down it would begin and end again and again.
                if !event.is_held {
                    self.sets(window, cx);
                }
                return true;
            }
        }
        let seen = Some((sight.fitting, sight.view));
        match light_box::asked(key, shift, (0, 1), seen) {
            Some(Asked::See(view)) => {
                light_box::look(&self.looks, sight.fitting, view, cx);
                true
            }
            // The arrows and Page Up and Down lead to no other picture here.
            Some(_) => true,
            None => false,
        }
    }

    /// Reads the system's typefaces off the thread that draws, once words wait for them.
    pub(super) fn reads_letters(&self, cx: &mut App) {
        let Some(picture) = self.sight(cx).map(|sight| sight.picture()) else {
            return;
        };
        let kept = self.kept.read(cx);
        let under_way = kept.stage.under_way.as_ref();
        let waits = kept.stage.marks().iter().any(|drawn| drawn.waits(picture))
            || under_way.is_some_and(|under_way| Drawn::new(under_way.mark.clone()).waits(picture));
        if kept.reads || !waits {
            return;
        }
        let reading = cx
            .background_executor()
            .spawn(async { letters::read_system() });
        self.kept.update(cx, |kept, cx| {
            kept.reads = true;
            cx.spawn(async move |kept, cx| {
                reading.await;
                kept.update(cx, |kept, cx| {
                    kept.reads = false;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        });
    }
}
