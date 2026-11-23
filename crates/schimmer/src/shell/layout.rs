//! Who gets how much room (`docs/plans/library.md` Q9): the order every app shares when the window gets narrow — the
//! rail folds to its icons, then the slabs that may yield become drawers (the last first), and only then a slab is
//! narrower than its minimum, which the shell lets scroll sideways. Plain numbers, no window: the tests run here.

/// What a slab asks of the room along the window's width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    /// The least it can be laid out in, px.
    pub min: f32,
    /// Its share of what is left over.
    pub grow: f32,
    /// Whether it may leave the row and become a drawer.
    pub yields: bool,
    /// The width the owner gave it by a seam, px.
    pub width: Option<f32>,
}

/// Which slab takes what the window gains or loses where every slab has the owner's width: the one at the edge the
/// window was last drawn by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Edge {
    /// The first slab in the row: the window was drawn by its left edge.
    First,
    /// The last slab in the row: by its right edge. It stays the edge the window was last drawn by, also where the
    /// system makes the window larger or smaller later.
    #[default]
    Last,
}

/// How the room is shared.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrangement {
    /// Whether the rail stands folded to its icons.
    pub folded: bool,
    /// For each slab in order: its width in the row, or `None` where it became a drawer.
    pub widths: Vec<Option<f32>>,
    /// The room the row has beyond the least of the slabs in it, px: the most a slab can be given over its least.
    pub spare: f32,
}

/// The fold the rail starts from in `room`: the owner's own (`folded_by_hand`), or else folded below `fold_below` —
/// the room an app gives so the rail folds at one width of the window on every page, not wherever a page's slabs
/// stop fitting. Above it, and where the owner opened it by hand, the room decides as ever (see [`arrange`]).
pub fn fold_wanted(
    folded_by_hand: Option<bool>,
    room: f32,
    fold_below: Option<f32>,
) -> Option<bool> {
    folded_by_hand.or_else(|| fold_below.filter(|below| room < *below).map(|_| true))
}

/// Shares `room` (the window's width less its margins) among the rail and `slabs`, `gap` apart. The rail takes
/// `rail.0` open and `rail.1` folded, or nothing where it lies at the top or bottom (`None`). `folded_by_hand` is the
/// owner's own choice, which the room never overrides in the other direction: a rail folded by hand stays folded.
/// Where every slab in the row has the owner's width, the slab at `edge` takes what the room has more or less than
/// they add up to — down to its least, then its neighbours inward.
pub fn arrange(
    room: f32,
    gap: f32,
    rail: Option<(f32, f32)>,
    folded_by_hand: Option<bool>,
    slabs: &[Want],
    edge: Edge,
) -> Arrangement {
    let mut in_row: Vec<bool> = vec![true; slabs.len()];
    let needed = |in_row: &[bool], rail_width: f32| {
        let shown: Vec<&Want> = slabs
            .iter()
            .zip(in_row)
            .filter(|(_, shown)| **shown)
            .map(|(want, _)| want)
            .collect();
        let gaps = shown.len().saturating_sub(1) as f32 + if rail_width > 0. { 1. } else { 0. };
        rail_width + shown.iter().map(|want| want.min).sum::<f32>() + gaps * gap
    };
    let (open, closed) = rail.unwrap_or((0., 0.));
    // 1. The rail folds when the slabs do not fit beside it open — or when the owner folded it.
    let folded = match folded_by_hand {
        Some(true) => true,
        _ if rail.is_none() => false,
        // Opened by hand, it still folds where it does not fit open: folding never costs room.
        Some(false) | None => needed(&in_row, open) > room,
    };
    let rail_width = if rail.is_none() {
        0.
    } else if folded {
        closed
    } else {
        open
    };
    // 2. Slabs that may yield become drawers, the last first, until the others fit; one slab always stays.
    for index in (0..slabs.len()).rev() {
        if needed(&in_row, rail_width) <= room {
            break;
        }
        let staying = in_row.iter().filter(|shown| **shown).count();
        if slabs[index].yields && in_row[index] && staying > 1 {
            in_row[index] = false;
        }
    }
    // 3. Where every slab has the owner's width, the room's difference goes to the slab at the edge, and where it is
    // too little, to its neighbours inward too. Otherwise a slab with the owner's width takes it first, as far as the
    // spare room goes, and what is left over goes by the other slabs' shares. Below the minima the row is wider than
    // the room and scrolls.
    let shown: Vec<usize> = (0..slabs.len()).filter(|index| in_row[*index]).collect();
    let spare = (room - needed(&in_row, rail_width)).max(0.);
    let mut widths: Vec<Option<f32>> = vec![None; slabs.len()];
    let owned = !shown.is_empty() && shown.iter().all(|index| slabs[*index].width.is_some());
    if owned {
        let at = |index: usize| {
            slabs[index]
                .width
                .unwrap_or(slabs[index].min)
                .max(slabs[index].min)
        };
        let least: f32 = shown.iter().map(|index| slabs[*index].min).sum();
        let mut difference = least + spare - shown.iter().map(|index| at(*index)).sum::<f32>();
        let inward: Vec<usize> = match edge {
            Edge::First => shown.clone(),
            Edge::Last => shown.iter().rev().copied().collect(),
        };
        for &index in &shown {
            widths[index] = Some(at(index));
        }
        for (step, &index) in inward.iter().enumerate() {
            let Some(width) = &mut widths[index] else {
                continue;
            };
            let change = if step == 0 && difference > 0. {
                difference
            } else {
                difference.max(slabs[index].min - *width)
            };
            *width += change;
            difference -= change;
        }
    } else {
        let mut left = spare;
        for &index in &shown {
            let want = slabs[index];
            let extra = want
                .width
                .map_or(0., |width| (width - want.min).clamp(0., left));
            left -= extra;
            widths[index] = Some(want.min + extra);
        }
        let free: Vec<usize> = shown
            .iter()
            .copied()
            .filter(|index| slabs[*index].width.is_none())
            .collect();
        let shares: f32 = free.iter().map(|index| slabs[*index].grow.max(0.)).sum();
        for &index in &free {
            let share = if shares > 0. {
                slabs[index].grow.max(0.) / shares
            } else {
                1. / free.len() as f32
            };
            if let Some(width) = &mut widths[index] {
                *width += left * share;
            }
        }
    }
    Arrangement {
        folded,
        widths,
        spare,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAIL: Option<(f32, f32)> = Some((220., 80.));

    fn want(min: f32, grow: f32, yields: bool) -> Want {
        Want {
            min,
            grow,
            yields,
            width: None,
        }
    }

    fn sized(min: f32, width: f32) -> Want {
        Want {
            width: Some(width),
            ..want(min, 1., false)
        }
    }

    #[test]
    fn with_room_enough_the_rail_stays_open_and_the_rest_is_shared_by_the_slabs_shares() {
        let slabs = [want(280., 1., false), want(420., 3., false)];
        let laid = arrange(1232., 12., RAIL, None, &slabs, Edge::Last);
        assert!(!laid.folded);
        // 1232 − 220 − 2 gaps − 700 = 288 spare: a quarter and three quarters.
        assert_eq!(laid.widths, vec![Some(280. + 72.), Some(420. + 216.)]);
    }

    #[test]
    fn narrower_the_rail_folds_first_then_the_last_slab_that_yields_becomes_a_drawer() {
        let slabs = [
            want(280., 1., false),
            want(420., 3., false),
            want(300., 1., true),
        ];
        let wide = arrange(1300., 12., RAIL, None, &slabs, Edge::Last);
        assert!(!wide.folded && wide.widths.iter().all(Option::is_some));
        let folded = arrange(1150., 12., RAIL, None, &slabs, Edge::Last);
        assert!(folded.folded, "the rail folds before a slab leaves");
        assert!(folded.widths.iter().all(Option::is_some));
        let drawer = arrange(900., 12., RAIL, None, &slabs, Edge::Last);
        assert!(drawer.folded);
        assert_eq!(drawer.widths[2], None, "the inspector became a drawer");
        assert!(drawer.widths[0].is_some() && drawer.widths[1].is_some());
    }

    #[test]
    fn a_slab_that_does_not_yield_stays_and_the_row_scrolls_below_the_minima() {
        let slabs = [want(400., 1., false), want(400., 1., false)];
        let laid = arrange(600., 12., RAIL, None, &slabs, Edge::Last);
        assert!(laid.folded);
        assert_eq!(
            laid.widths,
            vec![Some(400.), Some(400.)],
            "never narrower than asked"
        );
    }

    #[test]
    fn one_slab_always_stays_even_where_every_one_may_yield() {
        let slabs = [want(500., 1., true), want(500., 1., true)];
        let laid = arrange(300., 12., RAIL, None, &slabs, Edge::Last);
        assert_eq!(laid.widths, vec![Some(500.), None]);
    }

    #[test]
    fn the_owner_s_fold_is_kept_and_an_open_by_hand_yields_only_to_what_does_not_fit() {
        let slabs = [want(280., 1., false)];
        assert!(arrange(2000., 12., RAIL, Some(true), &slabs, Edge::Last).folded);
        assert!(!arrange(2000., 12., RAIL, Some(false), &slabs, Edge::Last).folded);
        assert!(
            arrange(450., 12., RAIL, Some(false), &slabs, Edge::Last).folded,
            "too narrow for the rail open"
        );
        // Not even folded does it fit: it folds all the same, before a slab leaves.
        let two = [want(280., 1., false), want(420., 1., true)];
        let laid = arrange(700., 12., RAIL, Some(false), &two, Edge::Last);
        assert!(laid.folded);
        assert_eq!(laid.widths[1], None);
    }

    #[test]
    fn below_the_app_s_width_the_rail_folds_on_every_page_unless_the_owner_chose() {
        assert_eq!(fold_wanted(None, 700., Some(944.)), Some(true));
        assert_eq!(
            fold_wanted(None, 1000., Some(944.)),
            None,
            "above it the room decides"
        );
        assert_eq!(fold_wanted(None, 700., None), None);
        assert_eq!(
            fold_wanted(Some(false), 700., Some(944.)),
            Some(false),
            "opened by hand stays the owner's"
        );
        // A wide page fits beside the open rail at 700, yet folds as the list page beside it does.
        let wide = [want(420., 1., false)];
        assert!(!arrange(700., 12., RAIL, None, &wide, Edge::Last).folded);
        assert!(
            arrange(
                700.,
                12.,
                RAIL,
                fold_wanted(None, 700., Some(944.)),
                &wide,
                Edge::Last
            )
            .folded
        );
    }

    #[test]
    fn a_rail_lying_at_the_top_or_bottom_takes_no_width() {
        let slabs = [want(300., 1., false), want(300., 1., false)];
        let laid = arrange(612., 12., None, None, &slabs, Edge::Last);
        assert!(!laid.folded);
        assert_eq!(laid.widths, vec![Some(300.), Some(300.)]);
    }

    #[test]
    fn a_slab_keeps_the_width_its_owner_gave_and_the_others_share_the_rest() {
        let slabs = [sized(280., 500.), want(420., 3., false)];
        // 1232 − 220 − 2 gaps − 700 = 288 spare: the list takes 220 of it, the detail the rest.
        let laid = arrange(1232., 12., RAIL, None, &slabs, Edge::Last);
        assert_eq!(laid.spare, 288.);
        assert_eq!(laid.widths, vec![Some(500.), Some(420. + 68.)]);
    }

    #[test]
    fn an_owner_s_width_yields_to_the_others_least_and_never_goes_below_its_own() {
        let wide = [sized(280., 2000.), want(420., 1., false)];
        let laid = arrange(1232., 12., RAIL, None, &wide, Edge::Last);
        assert_eq!(laid.widths, vec![Some(280. + 288.), Some(420.)]);
        let narrow = [sized(280., 100.), want(420., 1., false)];
        let laid = arrange(1232., 12., RAIL, None, &narrow, Edge::Last);
        assert_eq!(laid.widths, vec![Some(280.), Some(420. + 288.)]);
    }

    #[test]
    fn where_every_slab_has_the_owner_s_width_the_slab_at_the_edge_takes_the_window_s_change() {
        let slabs = [sized(300., 350.), sized(300., 400.), sized(300., 450.)];
        // 1300 room, two gaps: 1276 for the slabs, 76 more than they add up to.
        let last = arrange(1300., 12., None, None, &slabs, Edge::Last);
        assert_eq!(last.widths, vec![Some(350.), Some(400.), Some(526.)]);
        let first = arrange(1300., 12., None, None, &slabs, Edge::First);
        assert_eq!(first.widths, vec![Some(426.), Some(400.), Some(450.)]);
    }

    #[test]
    fn narrower_the_slab_at_the_edge_yields_to_its_least_then_its_neighbours_inward() {
        let slabs = [sized(300., 350.), sized(300., 400.), sized(300., 450.)];
        // 1024 for the slabs: 176 less than they add up to. The last gives 150, the middle the other 26.
        let laid = arrange(1048., 12., None, None, &slabs, Edge::Last);
        assert_eq!(laid.widths, vec![Some(350.), Some(374.), Some(300.)]);
    }

    #[test]
    fn narrower_by_the_left_edge_the_first_slab_yields_then_its_neighbours() {
        let slabs = [sized(300., 450.), sized(300., 400.), sized(300., 350.)];
        let laid = arrange(1048., 12., None, None, &slabs, Edge::First);
        assert_eq!(laid.widths, vec![Some(300.), Some(374.), Some(350.)]);
    }

    #[test]
    fn a_slab_back_without_the_owner_s_width_gets_what_the_others_leave() {
        // A drawer back in the row: the others keep their widths, it takes the rest.
        let slabs = [sized(300., 400.), want(300., 1., true)];
        let laid = arrange(1012., 12., None, None, &slabs, Edge::Last);
        assert_eq!(laid.widths, vec![Some(400.), Some(600.)]);
    }
}
