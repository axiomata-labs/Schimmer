//! A media player's controls: play and pause, where it stands on a timeline that can be a waveform, how loud and
//! whether muted, how fast; above them, for a video, the surface the app draws its frames on.
//!
//! Schimmer plays nothing: the app owns the playback — a decoder, a sound device — and tells the player where it
//! stands each frame (`time`, `playing`, `volume`); the player tells the app what the hand asks for (`on_play`,
//! `on_seek`, …). So the player takes plain values and closures and keeps no state of its own.
//!
//! The timeline and the volume are sliders of their own (not [`super::Slider`], whose state is an entity the app would
//! have to keep in step with a playback that moves on by itself): each a stop for the Tab key, ← ↓ and → ↑ step it,
//! Page ↑ ↓ ten steps, Home and End go to the ends; a press goes there at once and a drag goes on from there. A screen
//! reader hears each as a slider with its name and value ("1:05 / 3:20").
//!
//! The mute key shows `Volume2` and `VolumeX`, which gpui-kit does not embed by default: an app that wears the player
//! embeds them (`gpui_kit::assets::icon_assets!(ExtraIcons, [Volume2, VolumeX])`, see `docs/pitfalls.md`).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::slider::{THUMB, WELL, keyed, thumb_colour};
use super::{
    CONTROL_HEIGHT, DISABLED, DropdownKey, Key, MenuItem, focus_of, grown, grown_px, track,
};
use crate::audio::{meter, waveform_played};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still, ink_on};

/// How far ← and → move along the timeline, seconds; Page ↑ ↓ go ten times as far.
const SEEK_STEP: f32 = 5.;
/// How far ← and → turn the volume, of its whole.
const VOLUME_STEP: f32 = 0.05;
/// The height of a timeline drawn as a waveform, px.
const WAVE_HEIGHT: f32 = 44.;
/// The width of the line that shows where a waveform's playback stands, px.
const PLAYHEAD: f32 = 2.;
/// How strongly the part of a waveform not yet played shows: the quiet ink, fainter.
const UNPLAYED: f32 = 0.55;
/// The width of the volume slider, px.
const VOLUME_WIDTH: f32 = 112.;
/// The size of the level meter beside the volume, px.
const METER_WIDTH: f32 = 40.;
const METER_HEIGHT: f32 = 20.;
/// The width each time beside the timeline keeps, so the timeline does not twitch as the digits change — with hours
/// where the whole runs an hour or longer —, px.
const TIME_WIDTH: f32 = 44.;
const LONG_TIME_WIDTH: f32 = 64.;
/// Gaps between the player's rows and between the things in a row, px.
const ROW_GAP: f32 = 8.;
const ITEM_GAP: f32 = 8.;
/// Seconds in a minute and in an hour.
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
/// A volume as a whole number of per cent.
const PER_CENT: f32 = 100.;

type Changed = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type Toggled = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// Asks the app for a value; whether it asked, which it does not where the value stands already.
type Asked = Rc<dyn Fn(f32, &mut Window, &mut App) -> bool>;

/// The names a player's controls have for a screen reader and in their tooltips: the app's.
#[derive(Clone)]
pub struct MediaNames {
    play: SharedString,
    pause: SharedString,
    position: SharedString,
    volume: SharedString,
    mute: SharedString,
    unmute: SharedString,
    speed: SharedString,
}

impl Default for MediaNames {
    /// The names in the app's language (`lang::set`).
    fn default() -> Self {
        let words = crate::lang::words();
        Self::new(
            words.play,
            words.pause,
            words.position,
            words.volume,
            words.mute,
            words.unmute,
            words.speed,
        )
    }
}

impl MediaNames {
    /// The names of the keys that `play` and `pause` ("Abspielen", "Pause"), of the timeline (`position`,
    /// "Position") and the `volume` slider ("Lautstärke"), of the keys that `mute` and `unmute` ("Stumm",
    /// "Ton an"), and of the menu of the playback's `speed` ("Geschwindigkeit").
    pub fn new(
        play: impl Into<SharedString>,
        pause: impl Into<SharedString>,
        position: impl Into<SharedString>,
        volume: impl Into<SharedString>,
        mute: impl Into<SharedString>,
        unmute: impl Into<SharedString>,
        speed: impl Into<SharedString>,
    ) -> Self {
        Self {
            play: play.into(),
            pause: pause.into(),
            position: position.into(),
            volume: volume.into(),
            mute: mute.into(),
            unmute: unmute.into(),
            speed: speed.into(),
        }
    }
}

/// The controls of something that plays — a recording, a video — and, for a video, the surface its frames show on.
#[derive(IntoElement)]
pub struct MediaPlayer {
    id: ElementId,
    name: SharedString,
    names: MediaNames,
    playing: bool,
    at: f32,
    length: f32,
    volume: f32,
    muted: bool,
    speed: f32,
    speeds: Vec<(f32, SharedString)>,
    peaks: Option<Rc<[f32]>>,
    levels: Option<Rc<[f32]>>,
    surface: Option<(f32, AnyElement)>,
    on_play: Option<Toggled>,
    on_seek: Option<Changed>,
    on_volume: Option<Changed>,
    on_mute: Option<Toggled>,
    on_speed: Option<Changed>,
}

impl MediaPlayer {
    /// A player named `name` for a screen reader ("Aufnahme vom 3. Dezember"), its controls named by `names`. It stands
    /// paused at the start of nothing, at full volume and normal speed, until told otherwise.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        names: &MediaNames,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            names: names.clone(),
            playing: false,
            at: 0.,
            length: 0.,
            volume: 1.,
            muted: false,
            speed: 1.,
            speeds: Vec::new(),
            peaks: None,
            levels: None,
            surface: None,
            on_play: None,
            on_seek: None,
            on_volume: None,
            on_mute: None,
            on_speed: None,
        }
    }

    /// Whether it plays now: the key shows pause while it does.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// Where it stands and how long it is, seconds. While its length is not known (0), the timeline cannot be moved.
    pub fn time(mut self, at: f32, length: f32) -> Self {
        self.length = if length.is_finite() {
            length.max(0.)
        } else {
            0.
        };
        self.at = if at.is_finite() {
            at.clamp(0., self.length)
        } else {
            0.
        };
        self
    }

    /// How loud it plays, 0 to 1, and whether it is muted: a muted player shows its volume at nothing.
    pub fn volume(mut self, volume: f32, muted: bool) -> Self {
        self.volume = if volume.is_finite() {
            volume.clamp(0., 1.)
        } else {
            1.
        };
        self.muted = muted;
        self
    }

    /// How fast it plays now (1 is as recorded), and the speeds a menu offers with their words ("0,5×", "1×") — in
    /// the app's language, which writes its own decimals. Without speeds there is no menu.
    pub fn speed(
        mut self,
        speed: f32,
        speeds: impl IntoIterator<Item = (f32, impl Into<SharedString>)>,
    ) -> Self {
        self.speed = speed;
        self.speeds = speeds
            .into_iter()
            .map(|(speed, word)| (speed, word.into()))
            .collect();
        self
    }

    /// The timeline drawn as the recording's waveform: its `peaks`, 0 to 1 ([`crate::audio::peaks`]), the part
    /// played in the ink.
    pub fn waveform(mut self, peaks: Rc<[f32]>) -> Self {
        self.peaks = Some(peaks);
        self
    }

    /// A level meter beside the volume: the recent levels in dBFS, oldest first ([`crate::audio::meter`]).
    pub fn levels(mut self, levels: Rc<[f32]>) -> Self {
        self.levels = Some(levels);
        self
    }

    /// The surface a video shows on, above the controls: `frame`, drawn by the app, in a frame `ratio` times as wide
    /// as it is high (16 / 9). A click on it plays or pauses — a shortcut for the pointer only: the play key is the
    /// way there for the keyboard and a screen reader, so the surface is no second stop for the Tab key.
    pub fn surface(mut self, ratio: f32, frame: impl IntoElement) -> Self {
        self.surface = Some((ratio, frame.into_any_element()));
        self
    }

    /// Called with whether to play (`true`) or pause — from the key, or a click on the surface.
    pub fn on_play(mut self, play: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_play = Some(Rc::new(play));
        self
    }

    /// Called with the second the timeline was moved to — at a press, and on and on while it is dragged.
    pub fn on_seek(mut self, seek: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_seek = Some(Rc::new(seek));
        self
    }

    /// Called with the volume, 0 to 1, the slider was moved to.
    pub fn on_volume(mut self, volume: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_volume = Some(Rc::new(volume));
        self
    }

    /// Called with whether to mute (`true`) or sound again.
    pub fn on_mute(mut self, mute: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_mute = Some(Rc::new(mute));
        self
    }

    /// Called with the speed taken from the menu.
    pub fn on_speed(mut self, speed: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_speed = Some(Rc::new(speed));
        self
    }
}

/// `seconds` as a clock shows them: "3:05", or "1:03:05" where the whole runs an hour or longer (`long`), so a
/// position and a length line up.
fn clock(seconds: f32, long: bool) -> String {
    let whole = if seconds.is_finite() {
        // Whole seconds passed: a clock shows 0:59 until the minute is full.
        seconds.max(0.).floor() as u64
    } else {
        0
    };
    let (hours, minutes, rest) = (whole / HOUR, whole % HOUR / MINUTE, whole % MINUTE);
    if long || hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

/// The word of the offered speed nearest to `speed`, and where it stands among them: none while none is offered.
fn nearest(speed: f32, speeds: &[(f32, SharedString)]) -> Option<usize> {
    speeds
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (a.0 - speed).abs().total_cmp(&(b.0 - speed).abs()))
        .map(|(index, _)| index)
}

/// The share of a slider's room a pointer at `x` stands over, where the room begins at `left`, is `width` wide and
/// keeps `inset` free at both ends (half a thumb, so the thumb stays inside): 0 to 1.
fn share_at(x: f32, left: f32, width: f32, inset: f32) -> f32 {
    let usable = width - inset * 2.;
    if usable <= 0. {
        return 0.;
    }
    ((x - left - inset) / usable).clamp(0., 1.)
}

/// What a player's slider keeps from frame to frame: where it was laid out, the value it was last given, and the
/// value it last asked for since — so keys pressed faster than the app answers step on from what was asked.
#[derive(Default)]
struct Steps {
    at: Cell<Bounds<Pixels>>,
    seen: Cell<f32>,
    asked: Cell<Option<f32>>,
}

impl Steps {
    /// The value the slider stands at for its keys: the one it asked for, until the app gives it another.
    fn current(&self) -> f32 {
        self.asked.get().unwrap_or(self.seen.get())
    }
}

/// What a drag on a player's slider carries: the slider's own steps, so only that slider answers its moves — also
/// where two players in two places have the same id.
#[derive(Clone)]
struct Scrubbed(Rc<Steps>);

impl Render for Scrubbed {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A slider of the player over a plain value from `least` to `most`: a well with a thumb, or a waveform with a line
/// where it stands.
#[derive(IntoElement)]
struct Bar {
    id: ElementId,
    name: SharedString,
    /// The value shown, and the one its keys step from: a muted volume shows nothing but steps from what it keeps.
    value: f32,
    from: f32,
    least: f32,
    most: f32,
    step: f32,
    spoken: SharedString,
    peaks: Option<Rc<[f32]>>,
    on_change: Option<Changed>,
}

impl RenderOnce for Bar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let room = self.most - self.least;
        let usable = self.on_change.is_some() && room > 0.;
        let share = if room > 0. {
            ((self.value - self.least) / room).clamp(0., 1.)
        } else {
            0.
        };
        let focus = focus_of(&self.id, window, cx).tab_stop(usable);
        let focused = usable && focus.is_focused(window);
        // A waveform runs edge to edge; a well keeps half a thumb free at both ends, so the thumb stays inside.
        let inset = if self.peaks.is_some() { 0. } else { THUMB / 2. };
        let steps: Rc<Steps> = window
            .use_keyed_state((self.id.clone(), "steps"), cx, |_, _| {
                Rc::new(Steps::default())
            })
            .read(cx)
            .clone();
        // A value given anew is where the keys go on from; one asked for and not yet given back stays theirs.
        if steps.seen.get() != self.from {
            steps.seen.set(self.from);
            steps.asked.set(None);
        }
        let face = match &self.peaks {
            Some(peaks) => wave(peaks.clone(), share, &palette).into_any_element(),
            None => well(share, &palette).into_any_element(),
        };
        let measured = steps.clone();
        let (least, most, step) = (self.least, self.most, self.step);
        div()
            .id(self.id.clone())
            .relative()
            .w_full()
            .h(grown(if self.peaks.is_some() {
                WAVE_HEIGHT
            } else {
                CONTROL_HEIGHT
            }))
            .flex()
            .items_center()
            .px(grown(inset))
            .role(Role::Slider)
            .aria_label(self.name.clone())
            .aria_value(self.spoken.clone())
            .aria_numeric_value(f64::from(self.value))
            .aria_min_numeric_value(f64::from(least))
            .aria_max_numeric_value(f64::from(most))
            .when(!usable, |bar| bar.opacity(DISABLED))
            .child(
                canvas(
                    move |bounds, _, _| measured.at.set(bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(face)
            .when_some(self.on_change.filter(|_| usable), |bar, change| {
                // Asks the app for `to`, unless it is where the slider stands already: a seek to where it is would
                // only make a player stutter.
                let ask: Asked = {
                    let steps = steps.clone();
                    Rc::new(move |to, window, cx| {
                        if to == steps.current() {
                            return false;
                        }
                        steps.asked.set(Some(to));
                        change(to, window, cx);
                        true
                    })
                };
                let (pressed, dragged, keys, more, less) =
                    (ask.clone(), ask.clone(), ask.clone(), ask.clone(), ask);
                let (press_steps, drag_steps, key_steps, more_steps, less_steps) = (
                    steps.clone(),
                    steps.clone(),
                    steps.clone(),
                    steps.clone(),
                    steps.clone(),
                );
                let value_at = move |share: f32| least + share * room;
                // The inset is drawn grown, and the pointer is in the window's pixels. Measured here: a handler runs
                // when nothing is drawn, and knows only the window's own size of the words.
                let inset_here = f32::from(grown_px(inset, window));
                let press_focus = focus.clone();
                bar.track_focus(&focus)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        // The press is the slider's: it moves no window and starts nothing under it, and the slider
                        // takes the focus itself.
                        hold_still(cx);
                        cx.stop_propagation();
                        window.focus(&press_focus, cx);
                        let bounds = press_steps.at.get();
                        let share = share_at(
                            f32::from(event.position.x),
                            f32::from(bounds.origin.x),
                            f32::from(bounds.size.width),
                            inset_here,
                        );
                        pressed(value_at(share), window, cx);
                    })
                    .on_drag(Scrubbed(steps), |dragged, _, _, cx| {
                        cx.new(|_| dragged.clone())
                    })
                    .on_drag_move::<Scrubbed>(move |event, window, cx| {
                        if !Rc::ptr_eq(&event.drag(cx).0, &drag_steps) {
                            return;
                        }
                        let share = share_at(
                            f32::from(event.event.position.x),
                            f32::from(event.bounds.origin.x),
                            f32::from(event.bounds.size.width),
                            inset_here,
                        );
                        dragged(value_at(share), window, cx);
                    })
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let key = event.keystroke.key.as_str();
                        if let Some(to) = keyed(key_steps.current(), key, step, least, most) {
                            cx.stop_propagation();
                            keys(to, window, cx);
                        }
                    })
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        more((more_steps.current() + step).min(most), window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        less((less_steps.current() - step).max(least), window, cx);
                    })
            })
            .keyed_ring(focused, window, cx)
    }
}

/// A slider's well, filled with the ink up to `share`, and its thumb there.
fn well(share: f32, palette: &Palette) -> Div {
    let thumb = thumb_colour(palette);
    div()
        .relative()
        .w_full()
        .h(grown(WELL))
        .rounded_full()
        .bg(track(palette))
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(relative(share))
                .rounded_full()
                .bg(palette.chosen),
        )
        .child(
            div()
                .absolute()
                .top(grown(-(THUMB - WELL) / 2.))
                .left(relative(share))
                .ml(grown(-THUMB / 2.))
                .size(grown(THUMB))
                .rounded_full()
                .bg(thumb)
                .border_1()
                .border_color(ink_on(thumb).opacity(palette.edge))
                .shadow(palette.float_shadow()),
        )
}

/// A waveform of `peaks`, the share `played` of it in the ink, and a line where it stands.
fn wave(peaks: Rc<[f32]>, played: f32, palette: &Palette) -> Div {
    div()
        .relative()
        .size_full()
        .child(
            waveform_played(
                peaks,
                played,
                palette.chosen,
                palette.quiet.opacity(UNPLAYED),
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(played))
                .ml(grown(-PLAYHEAD / 2.))
                .w(grown(PLAYHEAD))
                .rounded_full()
                .bg(palette.ink),
        )
}

/// A time beside the timeline, in the quiet ink, in figures of one width.
fn time(text: String, palette: &Palette, end: bool, long: bool) -> Div {
    div()
        .flex_none()
        .w(grown(if long { LONG_TIME_WIDTH } else { TIME_WIDTH }))
        .whitespace_nowrap()
        .when(end, |time| time.text_right())
        .text_sm()
        .text_color(palette.quiet)
        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
        .child(text)
}

impl RenderOnce for MediaPlayer {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let names = self.names;
        let long = self.length >= HOUR as f32;
        let (at, length) = (clock(self.at, long), clock(self.length, long));

        let timeline = Bar {
            id: (self.id.clone(), "position").into(),
            name: names.position.clone(),
            value: self.at,
            from: self.at,
            least: 0.,
            most: self.length,
            step: SEEK_STEP,
            spoken: format!("{at} / {length}").into(),
            peaks: self.peaks,
            on_change: self.on_seek,
        };
        let shown_volume = if self.muted { 0. } else { self.volume };
        let volume = Bar {
            id: (self.id.clone(), "volume").into(),
            name: names.volume.clone(),
            value: shown_volume,
            from: self.volume,
            least: 0.,
            most: 1.,
            step: VOLUME_STEP,
            spoken: crate::formats::current()
                .percent(f64::from((shown_volume * PER_CENT).round()), 0)
                .into(),
            peaks: None,
            on_change: self.on_volume,
        };

        let playing = self.playing;
        let (play, surface_play) = (self.on_play.clone(), self.on_play);
        let play_key = Key::icon_only(
            (self.id.clone(), "play"),
            if playing {
                IconName::Pause
            } else {
                IconName::Play
            },
            if playing {
                names.pause.clone()
            } else {
                names.play.clone()
            },
        )
        .disabled(play.is_none())
        .when_some(play, |key, play| {
            key.on_click(move |_, window, cx| play(!playing, window, cx))
        });

        let muted = self.muted;
        let mute_key = Key::icon_only(
            (self.id.clone(), "mute"),
            if muted {
                IconName::VolumeX
            } else {
                IconName::Volume2
            },
            if muted {
                names.unmute.clone()
            } else {
                names.mute.clone()
            },
        )
        .disabled(self.on_mute.is_none())
        .when_some(self.on_mute, |key, mute| {
            key.on_click(move |_, window, cx| mute(!muted, window, cx))
        });

        let speed_key = nearest(self.speed, &self.speeds).map(|chosen| {
            let word = self.speeds[chosen].1.clone();
            let speeds: Vec<f32> = self.speeds.iter().map(|(speed, _)| *speed).collect();
            let items = self
                .speeds
                .iter()
                .enumerate()
                .map(|(index, (_, word))| MenuItem::new(word.clone()).checked(index == chosen));
            DropdownKey::new((self.id.clone(), "speed"), word.clone(), items)
                .quiet()
                .spoken(format!("{}: {word}", names.speed))
                .disabled(self.on_speed.is_none())
                .when_some(self.on_speed, |key, set| {
                    key.on_take(move |index, window, cx| {
                        if let Some(speed) = speeds.get(index) {
                            set(*speed, window, cx);
                        }
                    })
                })
        });

        let surface = self.surface.map(|(ratio, frame)| {
            div()
                .id((self.id.clone(), "surface"))
                .w_full()
                // Square: GPUI clips what a part holds only to a rectangle, so a corner would not round the frame.
                // An app that wants one rounds its frame itself.
                .bg(palette.well)
                .role(Role::Video)
                .aria_label(self.name.clone())
                .child(super::AspectRatio::new(ratio, frame))
                .when_some(surface_play, |surface, play| {
                    surface.cursor_pointer().on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        play(!playing, window, cx);
                    })
                })
        });

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(grown(ROW_GAP))
            .w_full()
            .role(Role::Group)
            .aria_label(self.name)
            .children(surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(grown(ITEM_GAP))
                    .child(time(at, &palette, false, long))
                    .child(div().flex_1().min_w_0().child(timeline))
                    .child(time(length, &palette, true, long)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(grown(ITEM_GAP))
                    .child(play_key)
                    .child(mute_key)
                    .child(div().flex_none().w(grown(VOLUME_WIDTH)).child(volume))
                    .when_some(self.levels, |row, levels| {
                        row.child(
                            div()
                                .flex_none()
                                .w(grown(METER_WIDTH))
                                .h(grown(METER_HEIGHT))
                                .child(meter(levels, palette.accent).size_full()),
                        )
                    })
                    .child(div().flex_1())
                    .children(speed_key),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::SharedString;

    use super::{clock, nearest, share_at};

    #[test]
    fn a_clock_shows_whole_seconds_and_hours_only_where_the_whole_has_them() {
        assert_eq!(clock(0., false), "0:00");
        assert_eq!(clock(59.9, false), "0:59");
        assert_eq!(clock(65., false), "1:05");
        assert_eq!(clock(3_725., false), "1:02:05");
        assert_eq!(
            clock(65., true),
            "0:01:05",
            "a position lines up with a length of an hour"
        );
        assert_eq!(clock(-3., false), "0:00");
        assert_eq!(clock(f32::NAN, false), "0:00");
    }

    #[test]
    fn the_speed_shown_is_the_offered_one_nearest() {
        let speeds: Vec<(f32, SharedString)> = [(0.5, "0,5×"), (1., "1×"), (2., "2×")]
            .map(|(speed, word)| (speed, word.into()))
            .into();
        assert_eq!(nearest(1., &speeds), Some(1));
        assert_eq!(nearest(1.6, &speeds), Some(2));
        assert_eq!(nearest(0.1, &speeds), Some(0));
        assert_eq!(nearest(1., &[]), None);
    }

    #[test]
    fn a_pointer_stands_over_a_share_of_the_room_between_its_insets() {
        assert_eq!(share_at(10., 0., 120., 10.), 0.);
        assert_eq!(share_at(60., 0., 120., 10.), 0.5);
        assert_eq!(share_at(200., 0., 120., 10.), 1.);
        assert_eq!(share_at(-5., 0., 120., 10.), 0.);
        assert_eq!(share_at(150., 100., 100., 0.), 0.5);
        assert_eq!(
            share_at(50., 0., 10., 10.),
            0.,
            "a room smaller than its insets"
        );
    }
}
