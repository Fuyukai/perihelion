use std::ops::Range;

use crate::{Fade, Object, Picture, Plane, Share, space::part};

/// Distance in pixels from which a change is a leap to another place.
const LEAP: u32 = 48;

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
        let scroll = [0, 1].map(|axis| glide(self.scroll[axis], next.scroll[axis], share));
        self.scroll = scroll;

        if let (Some(from), Some(to)) = (&mut self.window, &next.window) {
            glide_window(from, to, share);
        }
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
    /// Tells whether another sprite looks the same.
    fn is_like(&self, other: &Self) -> bool {
        let look = |object: &Self| Self {
            x: 0,
            y: 0,
            ..*object
        };
        look(self) == look(other)
    }
}

/// Tells whether two lists have the same sprites, apart from a few that changed their look.
fn has_same_sprites(before: &[Object], next: &[Object]) -> bool {
    let alike = before
        .iter()
        .zip(next)
        .filter(|(one, other)| one.is_like(other));

    before.len() == next.len() && alike.count() * 4 >= before.len() * 3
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

        if has_same_sprites(&self.objects, &next.objects) {
            for (object, to) in picture.objects.iter_mut().zip(&next.objects) {
                if object.is_like(to) {
                    object.x = glide(object.x, to.x, share);
                    object.y = glide(object.y, to.y, share);
                }
            }
        }

        picture
    }

    /// Tells whether nothing moves or fades until the next picture.
    pub fn is_still(&self, next: &Self) -> bool {
        let planes = self.planes.iter().zip(&next.planes);
        let mut planes = planes.map(|((from, fade), (to, to_fade))| {
            from.scroll == to.scroll && from.window == to.window && fade == to_fade
        });
        let mut objects = self.objects.iter().zip(&next.objects);

        self.whiteness == next.whiteness
            && self.scene_shift == next.scene_shift
            && self.scene_fade == next.scene_fade
            && planes.all(|is_still| is_still)
            && objects.all(|(from, to)| [from.x, from.y] == [to.x, to.y])
    }
}
