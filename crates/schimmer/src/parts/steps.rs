//! Steps of work: what an assistant, a build or an import did one after the other, in a frame ([`WorkSteps`]). A step
//! ([`WorkStep`]) is a row — a sign, what is done, what it is done to in the typeface for code, what there is to say
//! of it at the right, and how it stands — that unfolds what came of it. A step that runs turns a spinner; one that is
//! done says nothing more, so that the eye finds the one that failed or waits.
//!
//! A row that unfolds is a stop for the Tab key, answering Enter and Space, and a screen reader hears whether it is
//! open; to it the steps are a list. The app keeps what is unfolded and hands in what lies under a step only then.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Button as BaseButton, spring};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::sought::with_marks;
use super::{Sought, Spinner, focus_of, grown, line, words};
use crate::motion::{TURN, comes};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The frame's corner, and the room between it and the rows: their focus ring stands in it, px.
const FRAME_CORNER: f32 = 14.;
const FRAME_INSET: f32 = 4.;
/// A row's height, its corner, the room at its ends and between its pieces, px.
const ROW_HEIGHT: f32 = 32.;
const ROW_CORNER: f32 = 10.;
const ROW_PAD: f32 = 8.;
const ROW_GAP: f32 = 8.;
/// The side of the chevron, and of the room a row without one leaves for it: the signs stand under each other, px.
const CHEVRON: f32 = 12.;
/// How much of a row its title takes at most, so that what it is about is still seen.
const TITLE_MOST: f32 = 0.5;
/// How high the line is of what a step is about, of its size: cut at the row's end it is cut below, too, and the
/// letters for code reach far down.
const CODE_LINE: f32 = 1.6;
/// The room under a line or a result that belongs to a step, px.
const BELOW: f32 = 8.;
/// A quarter turn: the chevron points down once open.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;
/// What stands between two things said of a step.
const BETWEEN: &str = " · ";

type Toggled = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// How a step stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState {
    /// It is under way.
    Running,
    /// It waits for the reader: a question of the app's is open.
    Waiting,
    /// It is done.
    #[default]
    Done,
    /// It did not succeed.
    Failed,
    /// It was not allowed.
    Refused,
}

impl StepState {
    /// Its name in the library's words.
    pub(super) fn name(self) -> &'static str {
        let words = crate::lang::words();
        match self {
            Self::Running => words.step_running,
            Self::Waiting => words.step_waiting,
            Self::Done => words.step_done,
            Self::Failed => words.step_failed,
            Self::Refused => words.step_refused,
        }
    }
}

/// A step of work.
pub struct WorkStep {
    id: ElementId,
    title: SharedString,
    icon: Option<IconName>,
    about: SharedString,
    facts: Vec<SharedString>,
    state: StepState,
    state_name: Option<SharedString>,
    notes: Vec<SharedString>,
    sought: Option<Sought>,
    on_toggle: Option<Toggled>,
    unfolded: Option<AnyElement>,
}

impl FluentBuilder for WorkStep {}

impl WorkStep {
    /// A step that is done, saying what was done ("Gelesen"). `id` is its own among the steps of its frame.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            about: SharedString::default(),
            facts: Vec::new(),
            state: StepState::default(),
            state_name: None,
            notes: Vec::new(),
            sought: None,
            on_toggle: None,
            unfolded: None,
        }
    }

    /// The sign before its title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What it is done to — a file, a command, an address —, in the typeface for code, cut at the row's end.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = about.into();
        self
    }

    /// Something to say of it at the right of its row: how long it took ("1,2 s"), how much came back.
    pub fn fact(mut self, fact: impl Into<SharedString>) -> Self {
        self.facts.push(fact.into());
        self
    }

    /// How it stands; done, unless told.
    pub fn state(mut self, state: StepState) -> Self {
        self.state = state;
        self
    }

    /// The app's own word for how it stands ("fragt"), in place of the library's.
    pub fn state_name(mut self, name: impl Into<SharedString>) -> Self {
        self.state_name = Some(name.into());
        self
    }

    /// A quiet line under its row, there whether it is unfolded or not: why it was refused.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Marks what is looked for in what it [is about](Self::about).
    pub fn found(mut self, sought: Sought) -> Self {
        self.sought = Some(sought);
        self
    }

    /// Called with whether a click, Enter or Space asks it to unfold what came of it; the app keeps that and draws
    /// again, open with [`Self::unfolded`]. Without this there is nothing to unfold, and the row is no key.
    pub fn on_toggle(mut self, toggle: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(toggle));
        self
    }

    /// It is open, and `content` lies under it: its result — a long one in a [`super::ScrollArea`] with a
    /// [greatest height](super::ScrollArea::max_height) —, or the steps of the work it handed on.
    pub fn unfolded(mut self, content: impl IntoElement) -> Self {
        self.unfolded = Some(content.into_any_element());
        self
    }

    /// Its row as a screen reader says it.
    fn spoken(&self, state: &str) -> SharedString {
        let about = Some(&self.about).filter(|about| !about.is_empty());
        let named: Vec<&str> = [Some(&self.title), about]
            .into_iter()
            .flatten()
            .map(AsRef::as_ref)
            .collect();
        let mut said = vec![named.join(" ")];
        said.extend(self.facts.iter().map(ToString::to_string));
        said.push(state.to_owned());
        said.join(", ").into()
    }

    /// Its row, with the words for how it `state`s: a key where there is something to unfold, else words.
    fn row(
        &mut self,
        id: ElementId,
        state: &SharedString,
        palette: &Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let spoken = self.spoken(state);
        let Some(toggle) = self.on_toggle.take() else {
            let pieces = self.pieces(&id, None, state, palette, cx);
            return in_line(div().id(id), palette)
                .role(Role::Label)
                .aria_value(spoken)
                .children(pieces)
                .into_any_element();
        };
        let open = self.unfolded.is_some();
        let focus = focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let to = if open { 1. } else { 0. };
        let turned = spring((id.clone(), "turn"), to, TURN, window, cx);
        let pieces = self.pieces(&id, Some(turned), state, palette, cx);
        let hovered = palette.well;
        in_line(BaseButton::new(id), palette)
            .accessibility_label(spoken)
            .justify_start()
            .track_focus(&focus)
            .aria_expanded(open)
            .cursor_pointer()
            .hover(move |row| row.bg(hovered))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                toggle(&!open, window, cx);
            })
            .keyed_ring(focused, window, cx)
            .children(pieces)
            .into_any_element()
    }

    /// What stands in its row `id`: the chevron, `turned` so far open or none, the sign, the title, what it is about,
    /// and at the right what there is to say of it.
    fn pieces(
        &mut self,
        id: &ElementId,
        turned: Option<f32>,
        state: &SharedString,
        palette: &Palette,
        cx: &App,
    ) -> Vec<AnyElement> {
        let quiet = |words: SharedString| {
            div()
                .flex_none()
                .text_xs()
                .text_color(palette.quiet)
                .child(words)
        };
        let chevron = turned.map(|turned| {
            Icon::new(IconName::ChevronRight)
                .size(grown(CHEVRON))
                .text_color(palette.quiet)
                .rotate(radians(QUARTER_TURN * turned))
        });
        let sign = self
            .icon
            .take()
            .map(|icon| Icon::new(icon).small().text_color(palette.quiet));
        let title = div()
            .flex_none()
            .max_w(relative(TITLE_MOST))
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .child(self.title.clone());
        let facts = (!self.facts.is_empty()).then(|| quiet(self.facts.join(BETWEEN).into()));
        let stands = match self.state {
            StepState::Done => None,
            StepState::Running => {
                Some(Spinner::new((id.clone(), "runs"), state.clone()).into_any_element())
            }
            // Only what asks for the reader stands out.
            StepState::Waiting => Some(
                quiet(state.clone())
                    .text_color(palette.ink)
                    .into_any_element(),
            ),
            StepState::Failed => Some(
                quiet(state.clone())
                    .text_color(palette.danger)
                    .into_any_element(),
            ),
            StepState::Refused => Some(quiet(state.clone()).into_any_element()),
        };
        [
            Some(
                div()
                    .flex_none()
                    .size(grown(CHEVRON))
                    .children(chevron)
                    .into_any_element(),
            ),
            sign.map(IntoElement::into_any_element),
            Some(title.into_any_element()),
            Some(self.what_about(palette, cx).into_any_element()),
            facts.map(IntoElement::into_any_element),
            stands,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What it is about, with what is looked for in it marked; it takes the room the others leave.
    fn what_about(&mut self, palette: &Palette, cx: &App) -> Div {
        let hits = self
            .sought
            .take()
            .map(|sought| sought.hits(&self.about, 0))
            .unwrap_or_default();
        let title = self.title.clone();
        div()
            .debug_selector(move || format!("step:{title}"))
            .flex_1()
            .min_w_0()
            .truncate()
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .line_height(relative(CODE_LINE))
            .text_color(palette.quiet)
            .child(with_marks(&self.about, hits, palette))
    }
}

/// A step's row: its pieces beside each other.
fn in_line<R: Styled>(row: R, palette: &Palette) -> R {
    row.flex()
        .items_center()
        .gap(grown(ROW_GAP))
        .w_full()
        .h(grown(ROW_HEIGHT))
        .px(grown(ROW_PAD))
        .rounded(grown(ROW_CORNER))
        .text_sm()
        .text_color(palette.ink)
}

/// Steps of work, one under the other in a frame.
#[derive(IntoElement)]
pub struct WorkSteps {
    id: ElementId,
    name: SharedString,
    steps: Vec<WorkStep>,
}

impl WorkSteps {
    /// The `steps`, the first one first, named `name` for a screen reader ("Arbeitsschritte").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        steps: impl IntoIterator<Item = WorkStep>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            steps: steps.into_iter().collect(),
        }
    }
}

impl RenderOnce for WorkSteps {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.steps.len();
        let steps: Vec<_> = self
            .steps
            .into_iter()
            .enumerate()
            .map(|(place, mut step)| {
                let id = ElementId::NamedChild(
                    self.id.clone().into(),
                    SharedString::from(format!("step-{:?}", step.id)),
                );
                let state = step
                    .state_name
                    .take()
                    .unwrap_or_else(|| step.state.name().into());
                let row = step.row((id.clone(), "row").into(), &state, &palette, window, cx);
                // What belongs to a step begins under its sign.
                let under = || {
                    div()
                        .w_full()
                        .pl(grown(ROW_PAD + CHEVRON + ROW_GAP))
                        .pr(grown(ROW_PAD))
                };
                let notes = step.notes.into_iter().enumerate().map(|(at, note)| {
                    let id = (id.clone(), SharedString::from(format!("note-{at}")));
                    under()
                        .pb(grown(BELOW))
                        .text_xs()
                        .text_color(palette.quiet)
                        .child(words(id, note))
                });
                // As a disclosure's: it fades in, and its height is there at once.
                let unfolded = step.unfolded.map(|content| {
                    let content = under()
                        .pt(grown(FRAME_INSET))
                        .pb(grown(BELOW))
                        .child(content);
                    comes((id.clone(), "unfolded"), content, cx)
                });
                div()
                    .id(id.clone())
                    .role(Role::ListItem)
                    .aria_position_in_set(place + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(row)
                    .children(notes)
                    .children(unfolded)
            })
            .collect();
        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.name)
            .flex()
            .flex_col()
            .w_full()
            .p(grown(FRAME_INSET))
            .rounded(grown(FRAME_CORNER))
            .border_1()
            .border_color(line(&palette))
            .children(steps)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, KeyDownEvent,
        KeyUpEvent, Keystroke, Modifiers, ParentElement as _, Pixels, Render,
        StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, px,
    };

    use super::{StepState, WorkStep, WorkSteps};
    use crate::parts::Sought;
    use crate::testing::Opened as _;

    /// How wide the steps are, px.
    const WIDTH: f32 = 400.;

    /// Three steps: one that unfolds, one that does not, one that is looked through.
    #[derive(Default)]
    struct Work {
        open: bool,
        place: Rc<RefCell<Option<Bounds<Pixels>>>>,
        clicked: Rc<Cell<usize>>,
    }

    impl Render for Work {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let work = cx.entity();
            let mut read = WorkStep::new("read", "Gelesen")
                .about("src/main.rs")
                .on_toggle(move |open, _, cx| {
                    let open = *open;
                    work.update(cx, |work, cx| {
                        work.open = open;
                        cx.notify();
                    });
                });
            if self.open {
                read = read.unfolded(
                    div()
                        .debug_selector(|| "result".into())
                        .child("fn main() {}"),
                );
            }
            let place = Rc::clone(&self.place);
            let sought = Sought::new("test")
                .current(1)
                .on_place(move |at, _, _| *place.borrow_mut() = Some(at));
            let steps = [
                read,
                WorkStep::new("write", "Geschrieben").state(StepState::Refused),
                WorkStep::new("run", "Ausgeführt")
                    .about("cargo test --test chat")
                    .found(sought)
                    .state(StepState::Running),
            ];
            let clicked = Rc::clone(&self.clicked);
            div()
                .w(px(WIDTH))
                .id("under")
                .on_click(move |_, _, _| clicked.set(clicked.get() + 1))
                .child(WorkSteps::new("work", "Arbeitsschritte", steps))
        }
    }

    fn opened(work: Work, cx: &mut TestAppContext) -> VisualTestContext {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| work))
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        visual
    }

    /// Presses `key` and lets it go: a key's click comes with that.
    fn presses(visual: &mut VisualTestContext, key: &'static str) {
        let keystroke = Keystroke::parse(key).expect("a key");
        visual.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        visual.simulate_event(KeyUpEvent { keystroke });
        visual.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_step_unfolds_by_a_click_and_by_the_keys(cx: &mut TestAppContext) {
        let mut visual = opened(Work::default(), cx);
        assert_eq!(visual.debug_bounds("result"), None);
        let row = visual.debug_bounds("step:Gelesen").expect("it is drawn");
        visual.simulate_click(row.center(), Modifiers::none());
        visual.run_until_parked();
        let result = visual.debug_bounds("result").expect("it is unfolded");
        assert!(result.top() >= row.bottom(), "under its row");
        // The click left the focus there; Enter and Space do what it does.
        presses(&mut visual, "enter");
        assert_eq!(visual.debug_bounds("result"), None);
        presses(&mut visual, "space");
        assert!(visual.debug_bounds("result").is_some());
    }

    #[gpui_kit::test]
    fn a_step_with_nothing_to_unfold_is_no_key(cx: &mut TestAppContext) {
        let work = Work::default();
        let (clicked, place) = (Rc::clone(&work.clicked), Rc::clone(&work.place));
        let mut visual = opened(work, cx);
        let ran = visual.debug_bounds("step:Ausgeführt").expect("it is drawn");
        visual.simulate_click(ran.center(), Modifiers::none());
        assert_eq!(clicked.get(), 1, "what lies under it has the click");
        let read = visual.debug_bounds("step:Gelesen").expect("it is drawn");
        visual.simulate_click(read.center(), Modifiers::none());
        assert_eq!(clicked.get(), 1, "a key keeps its own");
        // The second "test" of its command is the one gone to.
        let ran = visual.debug_bounds("step:Ausgeführt").expect("it is drawn");
        let place = place.take().expect("the place is told");
        assert!(ran.contains(&place.center()), "{place:?} in {ran:?}");
        assert!(place.left() > ran.left());
    }

    #[test]
    fn a_step_is_said_with_what_it_is_about_and_how_it_stands() {
        let step = WorkStep::new("run", "Ausgeführt")
            .about("cargo test")
            .fact("1,2 s");
        assert_eq!(
            step.spoken("fertig"),
            "Ausgeführt cargo test, 1,2 s, fertig"
        );
        assert_eq!(
            WorkStep::new("a", "Gesucht").spoken("läuft"),
            "Gesucht, läuft"
        );
    }
}
