use std::{collections::HashMap, ops::Range};

use crate::{
    Fade, List, Object, Picture, Plane, Share, Window,
    pairing::{Trace, pair},
    space::part,
};

/// Distance in pixels from which a change is a leap to another place.
pub(crate) const LEAP: u32 = 48;

/// Returns a number on the way to another one, unless that is far away.
fn glide(from: i32, to: i32, share: Share) -> i32 {
    if from.abs_diff(to) < LEAP {
        part(from, to, share)
    } else {
        from
    }
}

impl Fade {
    fn between(self, next: Self, share: Share) -> Self {
        Self(part(self.0, next.0, share))
    }
}

impl Plane {
    fn glide(&mut self, next: &Self, share: Share) {
        if let (Some(from), Some(to)) = (self.list, next.list) {
            self.glide_list(from, next, to, share);
            return;
        }

        let scroll = [0, 1].map(|axis| glide(self.scroll[axis], next.scroll[axis], share));
        self.scroll = scroll;

        match (&mut self.window, &next.window) {
            (Some(Window::Within(from)), Some(Window::Within(to)))
            | (Some(Window::Outside(from)), Some(Window::Outside(to))) => {
                glide_window(from, to, share);
            }
            _ => {}
        }
    }
}

impl Plane {
    /// Moves a list, and takes the next map once the row that is at the top is on that one only.
    fn glide_list(&mut self, from: List, next: &Self, to: List, share: Share) {
        let start = from.passed + self.scroll[1] - from.start;
        let end = to.passed + next.scroll[1] - to.start;
        let place = glide(start, end, share);

        let turns = if to.passed > from.passed {
            place >= to.passed
        } else {
            place < from.passed
        };
        let list = if turns { to } else { from };
        if turns {
            *self = next.clone();
        }
        self.scroll[1] = place - list.passed + list.start;
    }
}

fn glide_window(from: &mut [Range<usize>; 2], to: &[Range<usize>; 2], share: Share) {
    let glide = |from: usize, to: usize| {
        let [from, to] = [from, to].map(|at| i32::try_from(at).unwrap_or_default());
        usize::try_from(glide(from, to, share)).unwrap_or_default()
    };

    for (from, to) in from.iter_mut().zip(to) {
        *from = glide(from.start, to.start)..glide(from.end, to.end);
    }
}

impl Object {
    /// Returns what stays the same while it moves.
    const fn look(&self) -> Self {
        Self {
            x: 0,
            y: 0,
            ..*self
        }
    }

    fn place(&self) -> [f64; 2] {
        [self.x, self.y].map(f64::from)
    }
}

/// Finds each sprite of a list in the next one, unless many have changed their look.
fn find_sprites(before: &[Object], next: &[Object]) -> Vec<Option<usize>> {
    let mut groups: HashMap<Object, [Vec<usize>; 2]> = HashMap::new();
    for (side, objects) in [before, next].into_iter().enumerate() {
        for (at, object) in objects.iter().enumerate().filter(|(_, it)| !it.is_brief) {
            groups.entry(object.look()).or_default()[side].push(at);
        }
    }

    let mut partners = vec![None; before.len()];
    let count = |side: usize| {
        groups
            .values()
            .map(|group| group[side].len())
            .sum::<usize>()
    };
    let alike = groups.values().map(|[old, new]| old.len().min(new.len()));
    if alike.sum::<usize>() * 4 < count(0).max(count(1)) * 3 {
        return partners;
    }

    for [old, new] in groups.values() {
        let trace = |at: &usize| Trace {
            place: before[*at].place(),
            drift: [0.0; 2],
        };
        let traces: Vec<_> = old.iter().map(trace).collect();
        let places: Vec<_> = new.iter().map(|at| next[*at].place()).collect();
        for (at, partner) in old.iter().zip(pair(&traces, &places)) {
            partners[*at] = partner.map(|partner| new[partner]);
        }
    }
    partners
}

impl Picture {
    /// Returns the picture with everything on its way to the next one.
    #[must_use]
    pub fn between(&self, next: &Self, share: Share) -> Self {
        let mut picture = self.clone();
        picture.whiteness = part(self.whiteness, next.whiteness, share);
        picture.scene_shift = glide(self.scene_shift, next.scene_shift, share);
        picture.scene_fade = self.scene_fade.between(next.scene_fade, share);

        if self.planes.len() == next.planes.len() {
            for ((plane, fade), (to, to_fade)) in picture.planes.iter_mut().zip(&next.planes) {
                plane.glide(to, share);
                *fade = fade.between(*to_fade, share);
            }
        }

        let partners = find_sprites(&self.objects, &next.objects);
        for (object, partner) in picture.objects.iter_mut().zip(partners) {
            if let Some(to) = partner.map(|partner| next.objects[partner]) {
                object.x = glide(object.x, to.x, share);
                object.y = glide(object.y, to.y, share);
            }
        }

        picture
    }

    /// Tells whether nothing moves or fades until the next picture.
    pub fn is_still(&self, next: &Self) -> bool {
        let planes = self.planes.iter().zip(&next.planes);
        let mut planes = planes.map(|((from, fade), (to, to_fade))| {
            from.scroll == to.scroll
                && from.list == to.list
                && from.window == to.window
                && fade == to_fade
        });
        let mut objects = self.objects.iter().zip(&next.objects);

        self.whiteness == next.whiteness
            && self.scene_shift == next.scene_shift
            && self.scene_fade == next.scene_fade
            && self.backdrop == next.backdrop
            && planes.all(|is_still| is_still)
            && objects.all(|(from, to)| [from.x, from.y] == [to.x, to.y])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Share = 2048;

    fn list(passed: i32, scroll: i32) -> Plane {
        let mut plane = Plane::new(Vec::new(), [32, 1024], 0, 0);
        plane.scroll[1] = scroll;
        plane.list = Some(List { passed, start: 0 });
        plane
    }

    /// Returns how far a list has moved halfway between two steps.
    fn halfway([before, next]: [&Plane; 2]) -> i32 {
        let mut plane = before.clone();
        plane.glide(next, HALF);
        plane.list.map_or(0, |list| list.passed + plane.scroll[1])
    }

    #[test]
    fn lists_go_on_past_a_row() {
        let steps = [list(24, 20), list(48, 4)];
        let [before, next] = &steps;

        assert_eq!(halfway([before, next]), 48);
        assert_eq!(halfway([next, before]), 48);
    }
}
