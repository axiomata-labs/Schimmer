//! The tree the panes sample keeps: what an app keeps for Schimmer's `Panes` and changes as it is told — a tab chosen,
//! closed, moved into a group or to an edge, where it splits the group. An app of its own keeps this in its model; the
//! catalog needs just enough of it to drag in.

use gpui_kit::SharedString;
use schimmer::parts::{PaneDrop, PaneMove, PaneSide, PaneTarget, SplitWay};

/// A node of the sample's tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Pane {
    /// Panes beside or above each other, with their shares.
    Split {
        id: String,
        way: SplitWay,
        children: Vec<Pane>,
        shares: Vec<f32>,
    },
    /// A group of tabs, by their titles, and the chosen one.
    Group {
        id: String,
        tabs: Vec<SharedString>,
        active: usize,
    },
}

impl Pane {
    /// A group of `tabs`, the first chosen.
    pub fn group(id: &str, tabs: &[&str]) -> Self {
        Self::Group {
            id: id.into(),
            tabs: tabs
                .iter()
                .map(|tab| SharedString::from(tab.to_string()))
                .collect(),
            active: 0,
        }
    }

    /// `children` laid `way`, sharing evenly.
    pub fn split(id: &str, way: SplitWay, children: Vec<Pane>) -> Self {
        let shares = vec![1. / children.len().max(1) as f32; children.len()];
        Self::Split {
            id: id.into(),
            way,
            children,
            shares,
        }
    }

    /// The group `id`'s tabs and chosen one, wherever it stands.
    fn find_group(&mut self, wanted: &str) -> Option<(&mut Vec<SharedString>, &mut usize)> {
        match self {
            Self::Group { id, tabs, active } if id == wanted => Some((tabs, active)),
            Self::Group { .. } => None,
            Self::Split { children, .. } => children
                .iter_mut()
                .find_map(|child| child.find_group(wanted)),
        }
    }

    /// The tab `title` in the group `group` chosen.
    pub fn pick(&mut self, group: &str, title: &str) {
        if let Some((tabs, active)) = self.find_group(group)
            && let Some(at) = tabs.iter().position(|tab| *tab == title)
        {
            *active = at;
        }
    }

    /// The tab `title` out of the group `group`, which then chooses the tab beside it; `None` where it was not.
    fn take(&mut self, group: &str, title: &str) -> Option<SharedString> {
        let (tabs, active) = self.find_group(group)?;
        let at = tabs.iter().position(|tab| *tab == title)?;
        let tab = tabs.remove(at);
        if at < *active || *active >= tabs.len() {
            *active = active.saturating_sub(1);
        }
        Some(tab)
    }

    /// The tab `title` closed; an emptied group goes, unless it is the last.
    pub fn close(&mut self, group: &str, title: &str) {
        self.take(group, title);
        self.tidy();
    }

    /// A new tab `title` put where `to` says, in a group: the app opened it there.
    pub fn open(&mut self, title: SharedString, to: &PaneDrop) {
        if let PaneTarget::Group(group) = &to.target
            && let Some((tabs, active)) = self.find_group(group)
        {
            let at = to.index.unwrap_or(tabs.len()).min(tabs.len());
            tabs.insert(at, title);
            *active = at;
        }
    }

    /// Every tab of the group `group` but `title` closed.
    pub fn close_others(&mut self, group: &str, title: &str) {
        if let Some((tabs, active)) = self.find_group(group) {
            tabs.retain(|tab| *tab == title);
            *active = 0;
        }
    }

    /// The split `split`'s new shares.
    pub fn resize(&mut self, split: &str, given: &[f32]) {
        match self {
            Self::Split {
                id,
                shares,
                children,
                ..
            } => {
                if id == split && given.len() == shares.len() {
                    shares.copy_from_slice(given);
                } else {
                    for child in children {
                        child.resize(split, given);
                    }
                }
            }
            Self::Group { .. } => {}
        }
    }

    /// A tab dropped as `change` says; `next` names a group made by splitting. The group it landed in, which takes
    /// the focus.
    pub fn moved(&mut self, change: &PaneMove, next: &mut usize) -> Option<String> {
        let PaneMove { tab, from, to } = change;
        let title = self.take(from, tab)?;
        let PaneDrop {
            target,
            side,
            index,
        } = to;
        match (target, side) {
            (PaneTarget::Group(group), PaneSide::Center) => {
                let (tabs, active) = self.find_group(group)?;
                let at = index.unwrap_or(tabs.len()).min(tabs.len());
                tabs.insert(at, title);
                *active = at;
                self.tidy();
                Some(group.to_string())
            }
            (target, side) => {
                *next += 1;
                let made = Pane::Group {
                    id: format!("made-{next}"),
                    tabs: vec![title],
                    active: 0,
                };
                let split_id = format!("split-{next}");
                match target {
                    PaneTarget::Root => {
                        let whole = std::mem::replace(self, Pane::group("", &[]));
                        *self = beside(split_id, whole, made, *side);
                    }
                    PaneTarget::Group(group) => self.split_at(group, split_id, made, *side),
                }
                self.tidy();
                Some(format!("made-{next}"))
            }
        }
    }

    /// The group `group` split: `made` on its `side`.
    fn split_at(&mut self, group: &str, split_id: String, made: Pane, side: PaneSide) {
        match self {
            Self::Group { id, .. } if id == group => {
                let old = std::mem::replace(self, Pane::group("", &[]));
                *self = beside(split_id, old, made, side);
            }
            Self::Group { .. } => {}
            Self::Split { children, .. } => {
                if let Some(child) = children.iter_mut().find(|child| child.holds(group)) {
                    child.split_at(group, split_id, made, side);
                }
            }
        }
    }

    fn holds(&self, group: &str) -> bool {
        match self {
            Self::Group { id, .. } => id == group,
            Self::Split { children, .. } => children.iter().any(|child| child.holds(group)),
        }
    }

    /// Emptied groups gone — the last one stays —, splits of one child replaced by it, shares adding up to one.
    fn tidy(&mut self) {
        if let Self::Split {
            children, shares, ..
        } = self
        {
            for child in children.iter_mut() {
                child.tidy();
            }
            let kept: Vec<(Pane, f32)> = children
                .drain(..)
                .zip(shares.drain(..))
                .filter(|(child, _)| !matches!(child, Pane::Group { tabs, .. } if tabs.is_empty()))
                .collect();
            let sum: f32 = kept.iter().map(|(_, share)| share).sum();
            for (child, share) in kept {
                children.push(child);
                shares.push(if sum > 0. { share / sum } else { 0. });
            }
            match children.len() {
                0 => *self = Pane::group("empty", &[]),
                1 => *self = children.remove(0),
                _ => {}
            }
        }
    }
}

/// `old` and `made` in a split `id`, `made` on `side` of it.
fn beside(id: String, old: Pane, made: Pane, side: PaneSide) -> Pane {
    let (way, children) = match side {
        PaneSide::Left => (SplitWay::Across, vec![made, old]),
        PaneSide::Right | PaneSide::Center => (SplitWay::Across, vec![old, made]),
        PaneSide::Top => (SplitWay::Down, vec![made, old]),
        PaneSide::Bottom => (SplitWay::Down, vec![old, made]),
    };
    Pane::Split {
        id,
        way,
        children,
        shares: vec![0.5, 0.5],
    }
}

#[cfg(test)]
mod tests {
    use schimmer::parts::{PaneDrop, PaneMove, PaneSide, PaneTarget, SplitWay};

    use super::Pane;

    fn two() -> Pane {
        Pane::split(
            "root",
            SplitWay::Across,
            vec![
                Pane::group("left", &["a", "b"]),
                Pane::group("right", &["c"]),
            ],
        )
    }

    fn drop(target: PaneTarget, side: PaneSide, index: Option<usize>) -> PaneDrop {
        PaneDrop {
            target,
            side,
            index,
        }
    }

    #[test]
    fn a_tab_moved_into_a_group_lands_at_its_place_and_is_chosen() {
        let mut tree = two();
        let change = PaneMove {
            tab: "a".into(),
            from: "left".into(),
            to: drop(PaneTarget::Group("right".into()), PaneSide::Center, Some(0)),
        };
        tree.moved(&change, &mut 0);
        assert_eq!(
            tree,
            Pane::split(
                "root",
                SplitWay::Across,
                vec![
                    Pane::group("left", &["b"]),
                    Pane::Group {
                        id: "right".into(),
                        tabs: vec!["a".into(), "c".into()],
                        active: 0,
                    },
                ],
            )
        );
    }

    #[test]
    fn the_last_tab_moved_away_takes_its_group_and_a_lone_child_its_split() {
        let mut tree = two();
        let change = PaneMove {
            tab: "c".into(),
            from: "right".into(),
            to: drop(PaneTarget::Group("left".into()), PaneSide::Center, None),
        };
        tree.moved(&change, &mut 0);
        assert_eq!(
            tree,
            Pane::Group {
                id: "left".into(),
                tabs: vec!["a".into(), "b".into(), "c".into()],
                active: 2,
            }
        );
    }

    #[test]
    fn a_tab_dropped_on_an_edge_splits_that_group() {
        let mut tree = two();
        let change = PaneMove {
            tab: "b".into(),
            from: "left".into(),
            to: drop(PaneTarget::Group("right".into()), PaneSide::Bottom, None),
        };
        let mut next = 0;
        tree.moved(&change, &mut next);
        let Pane::Split { children, .. } = &tree else {
            panic!("the root stays a split");
        };
        assert_eq!(
            children[1],
            Pane::Split {
                id: "split-1".into(),
                way: SplitWay::Down,
                children: vec![Pane::group("right", &["c"]), Pane::group("made-1", &["b"])],
                shares: vec![0.5, 0.5],
            }
        );
    }

    #[test]
    fn closing_leaves_the_last_group_even_empty() {
        let mut tree = Pane::group("only", &["a"]);
        tree.close("only", "a");
        assert_eq!(tree, Pane::group("only", &[]));
    }
}
