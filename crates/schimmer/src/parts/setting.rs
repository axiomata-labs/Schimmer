//! A setting's row: what it sets and a sentence on it at the start, the control that sets it at the end — a switch,
//! a choice, a picker. Rows of settings stand one under the other in a card, a divider between them. A long
//! explanation shows its first sentence; the rest waits behind a round key "i" beside the control and opens under the
//! row ([`SettingRow::more`]). The explanation is as large as the title — on a wide page a smaller one is hard to
//! read —, quieter only in its ink. Where the row grows so narrow that the control would leave its words no readable
//! width, the control stands under them.

use std::panic::Location;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Key, draw_again, grown, grown_px};
use crate::shell::Palette;

/// A setting row's least height, and the room between its words and its control, px.
const ROW_HEIGHT: f32 = 52.;
const CONTROL_GAP: f32 = 16.;
/// The room above and below its words, px: a two-line sentence still breathes.
const ROW_PAD: f32 = 10.;
/// The room between the row and the rest of its explanation, opened under it, px.
const REST_GAP: f32 = 6.;
/// The least width words are read in, px: with less left beside it, the control stands under them. Words shorter than
/// that need only their own.
const WORDS_LEAST: f32 = 168.;
/// The room between the words and the control under them, px.
const UNDER_GAP: f32 = 8.;

/// How wide `words` stand on one line, as small as a row's are and in `weight`; the longest of their lines.
fn width_of(words: &str, weight: FontWeight, window: &Window) -> Pixels {
    let font = Font {
        weight,
        ..window.text_style().font()
    };
    // `text_sm`, as the row draws them.
    let size = rems(0.875).to_pixels(window.rem_size());
    words
        .lines()
        .map(|line| {
            let run = TextRun {
                len: line.len(),
                font: font.clone(),
                color: black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(line.to_owned().into(), size, &[run], None)
                .width
        })
        .fold(px(0.), Pixels::max)
}

/// A setting's row.
#[derive(IntoElement)]
pub struct SettingRow {
    title: SharedString,
    detail: Option<SharedString>,
    control: Option<AnyElement>,
    /// The rest of the explanation, folded: the id that keeps it open, the key's name, and the rest.
    more: Option<(ElementId, SharedString, SharedString)>,
    /// Where the app made it: the id of its words.
    at: &'static Location<'static>,
}

impl SettingRow {
    /// The row of the setting `title` ("Mitschnitt").
    #[track_caller]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            control: None,
            more: None,
            at: Location::caller(),
        }
    }

    /// A sentence under the title, in the quiet ink: what the setting does. It wraps.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The rest of a long explanation after [`Self::detail`], behind a round key "i" beside the control, named `label`
    /// for a screen reader ("Mehr"): a press opens it under the row, another closes it. The row stays one line or two,
    /// and what is open stays open while the page is shown. `id` keeps that, unique in the window.
    pub fn more(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        rest: impl Into<SharedString>,
    ) -> Self {
        self.more = Some((id.into(), label.into(), rest.into()));
        self
    }

    /// The control at its end.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The rest of the explanation, behind a round key beside the control: open, it stands under the whole row.
        let (more_key, rest) = match self.more {
            Some((id, label, rest)) => {
                let open = window.use_keyed_state((id.clone(), "more"), cx, |_, _| false);
                let shown = *open.read(cx);
                let key = Key::icon_only(id, IconName::Info, label)
                    .quiet()
                    .chosen(shown)
                    .expanded(shown)
                    .on_click(move |_, _, cx| {
                        open.update(cx, |open, cx| {
                            *open = !*open;
                            cx.notify();
                        });
                    });
                (Some(key), shown.then_some(rest))
            }
            None => (None, None),
        };
        // What the words ask for before the control goes under them. A pixel more than they measure: rounded down,
        // the last word would wrap.
        let title = width_of(&self.title, FontWeight::MEDIUM, window);
        let asked = self.detail.as_ref().map_or(title, |detail| {
            title.max(width_of(detail, FontWeight::NORMAL, window))
        });
        let readable = grown_px(WORDS_LEAST, window);
        // Never more than the row has, as it was measured last: a row narrower than that keeps its words inside.
        let has = window.use_keyed_state(
            (super::made_at(self.at, &self.title), "room"),
            cx,
            |_, _| Pixels::MAX,
        );
        let least = (asked.ceil() + px(1.)).min(readable).min(*has.read(cx));
        let has_end = more_key.is_some() || self.control.is_some();
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_h(grown(ROW_HEIGHT))
            .py(grown(ROW_PAD))
            .gap(grown(REST_GAP))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(grown(CONTROL_GAP))
                    .gap_y(grown(UNDER_GAP))
                    .relative()
                    .w_full()
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                // Only a row too narrow is drawn again for it.
                                let now = if bounds.size.width < readable {
                                    bounds.size.width
                                } else {
                                    Pixels::MAX
                                };
                                if *has.read(cx) != now {
                                    has.update(cx, |has, _| *has = now);
                                    draw_again(&has, window, cx);
                                }
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .debug_selector(|| "setting-words".into())
                            .flex()
                            .flex_col()
                            .flex_1()
                            // The line breaks where this does not fit beside the control. Not a basis: a row whose
                            // width is its words' own would take that for their width.
                            .min_w(least)
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(
                                super::words(
                                    super::made_at(self.at, &self.title),
                                    self.title.clone(),
                                ),
                            ))
                            .children(self.detail.map(|detail| {
                                div()
                                    .text_sm()
                                    .text_color(palette.quiet)
                                    .child(super::words(
                                        (super::made_at(self.at, &self.title), "detail"),
                                        detail,
                                    ))
                            })),
                    )
                    .when(has_end, |row| {
                        row.child(
                            div()
                                .debug_selector(|| "setting-end".into())
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(grown(CONTROL_GAP))
                                .children(more_key)
                                .children(self.control),
                        )
                    }),
            )
            .children(rest.map(|rest| div().text_sm().text_color(palette.quiet).child(rest)))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div, px,
    };

    use gpui_kit::prelude::FluentBuilder as _;

    use super::SettingRow;
    use crate::testing::Opened as _;

    const LONG: &str = "Speichert jede Unterhaltung auf diesem Gerät, bis sie gelöscht wird.";

    struct Page {
        /// As wide as its row asks where it is `None`.
        width: Option<f32>,
        title: &'static str,
        detail: Option<&'static str>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = SettingRow::new(self.title).control(div().w(px(200.)).h(px(32.)));
            let row = match self.detail {
                Some(detail) => row.detail(detail),
                None => row,
            };
            div().flex().flex_col().items_start().child(
                div()
                    .when_some(self.width, |page, width| page.w(px(width)))
                    .child(row),
            )
        }
    }

    /// Where the words and the control of a row stand.
    fn stood(page: Page, cx: &mut TestAppContext) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| page))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        (
            visual
                .debug_bounds("setting-words")
                .expect("they are drawn"),
            visual.debug_bounds("setting-end").expect("it is drawn"),
        )
    }

    fn page(
        width: impl Into<Option<f32>>,
        title: &'static str,
        detail: Option<&'static str>,
    ) -> Page {
        Page {
            width: width.into(),
            title,
            detail,
        }
    }

    #[gpui_kit::test]
    fn a_row_as_wide_as_it_asks_holds_its_words_on_one_line(cx: &mut TestAppContext) {
        let (words, end) = stood(page(None, "Mitschnitt", Some(LONG)), cx);
        assert!(words.size.width > px(400.), "{words:?}");
        assert!(end.left() > words.right());
    }

    #[gpui_kit::test]
    fn with_room_for_its_words_the_control_stands_at_the_end(cx: &mut TestAppContext) {
        let (words, end) = stood(page(600., "Mitschnitt", Some(LONG)), cx);
        assert_eq!(end.right(), px(600.));
        assert!((words.center().y - end.center().y).abs() <= px(1.));
        assert_eq!(words.size.width, px(600. - 200. - 16.));
    }

    #[gpui_kit::test]
    fn without_it_the_control_stands_under_them(cx: &mut TestAppContext) {
        let (words, end) = stood(page(360., "Mitschnitt", Some(LONG)), cx);
        assert!(end.top() >= words.bottom(), "under them");
        assert_eq!(end.left(), words.left());
        assert_eq!(words.size.width, px(360.), "the whole row is theirs");
    }

    #[gpui_kit::test]
    fn a_short_title_keeps_its_control_beside_it(cx: &mut TestAppContext) {
        let (words, end) = stood(page(320., "Ton", None), cx);
        assert_eq!(end.right(), px(320.));
        assert!(end.left() > words.left() && end.top() < words.bottom());
    }

    #[gpui_kit::test]
    fn in_less_than_a_readable_width_the_words_keep_to_the_row(cx: &mut TestAppContext) {
        let (words, _) = stood(page(120., "Mitschnitt", Some(LONG)), cx);
        assert_eq!(words.size.width, px(120.));
    }

    #[gpui_kit::test]
    fn a_row_that_grows_too_narrow_later_keeps_its_words_inside(cx: &mut TestAppContext) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|_| page(400., "Mitschnitt", Some(LONG)));
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let page = made.take().expect("the page is made");
        visual.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.width = Some(120.);
                cx.notify();
            })
        });
        visual.run_until_parked();
        let words = visual
            .debug_bounds("setting-words")
            .expect("they are drawn");
        assert_eq!(words.size.width, px(120.));
    }
}
