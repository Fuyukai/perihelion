//! Finds things that look alike again in the next step.

/// Where something is, in numbers that all change a little when it moves a little.
pub type Place<const SIZE: usize> = [f64; SIZE];

/// One of the things that look alike, before a step.
#[derive(Debug, Clone, Copy)]
pub struct Trace<const SIZE: usize> {
    /// Where it is.
    pub place: Place<SIZE>,
    /// How far it moved in the step before, as far as that is known.
    pub drift: Place<SIZE>,
}

impl<const SIZE: usize> Trace<SIZE> {
    /// Tells how unexpected another place is, for something that stays or goes on as before.
    fn surprise(&self, place: &Place<SIZE>) -> f64 {
        distance(&self.place, place).min(self.turn(place))
    }

    /// Tells how much its movement changes if it goes to another place.
    fn turn(&self, place: &Place<SIZE>) -> f64 {
        distance(&change(&self.place, place), &self.drift)
    }
}

/// Finds the place after a step of each of the things that look alike.
///
/// Their order can change, and some can come or go. Whatever cannot be told apart from the others
/// has no place.
pub fn pair<const SIZE: usize>(before: &[Trace<SIZE>], now: &[Place<SIZE>]) -> Vec<Option<usize>> {
    if let ([_], [_]) = (before, now) {
        return vec![Some(0)];
    }

    let mut partners = if keeps_order(before, now) {
        in_order(before, now)
    } else {
        vec![None; before.len()]
    };
    let mut is_free = vec![true; now.len()];
    for partner in partners.iter().flatten() {
        is_free[*partner] = false;
    }

    let mut offers = Vec::new();
    for (at, trace) in before.iter().enumerate() {
        if partners[at].is_some() {
            continue;
        }

        let others = before.iter().enumerate().filter(|(other, _)| *other != at);
        let room = others.map(|(_, other)| distance(&trace.place, &other.place));
        let room = room.fold(f64::INFINITY, f64::min);

        let places = now.iter().enumerate().filter(|(to, _)| is_free[*to]);
        let places = places.map(|(to, place)| (trace.surprise(place), trace.turn(place), at, to));
        offers.extend(places.filter(|(surprise, ..)| *surprise <= room));
    }
    offers.sort_by(|one, other| {
        let [surprise, turn] = [one.0.total_cmp(&other.0), one.1.total_cmp(&other.1)];
        surprise
            .then(turn)
            .then((one.2, one.3).cmp(&(other.2, other.3)))
    });

    for (_, _, at, to) in offers {
        if partners[at].is_none() && is_free[to] {
            partners[at] = Some(to);
            is_free[to] = false;
        }
    }
    partners
}

/// Tells whether two lists can have the same things in the same order.
///
/// If something is exactly where another one was, that one has probably stayed there.
fn keeps_order<const SIZE: usize>(before: &[Trace<SIZE>], now: &[Place<SIZE>]) -> bool {
    let has_moved_up = |(at, trace): (usize, &Trace<SIZE>)| {
        now.get(at) != Some(&trace.place) && now.contains(&trace.place)
    };
    before.len() == now.len() && !before.iter().enumerate().any(has_moved_up)
}

/// Pairs the things in two lists of the same length that no other place fits better.
fn in_order<const SIZE: usize>(before: &[Trace<SIZE>], now: &[Place<SIZE>]) -> Vec<Option<usize>> {
    // All of them can start to move together.
    let changes: Vec<_> = before
        .iter()
        .zip(now)
        .map(|(trace, place)| change(&trace.place, place))
        .collect();
    let usual: Place<SIZE> = std::array::from_fn(|axis| {
        let mut changes: Vec<_> = changes.iter().map(|change| change[axis]).collect();
        let middle = changes.len() / 2;
        *changes.select_nth_unstable_by(middle, f64::total_cmp).1
    });

    let traces = before.iter().zip(&changes).enumerate();
    let partners = traces.map(|(at, (trace, change))| {
        let surprise = trace.surprise(&now[at]).min(distance(change, &usual));
        let mut others = now.iter().enumerate().filter(|(other, _)| *other != at);
        let fits = others.all(|(_, place)| surprise <= trace.surprise(place));
        fits.then_some(at)
    });
    partners.collect()
}

/// Returns the way from one place to another.
pub fn change<const SIZE: usize>(from: &Place<SIZE>, to: &Place<SIZE>) -> Place<SIZE> {
    std::array::from_fn(|axis| to[axis] - from[axis])
}

fn distance<const SIZE: usize>(from: &Place<SIZE>, to: &Place<SIZE>) -> f64 {
    let squares = change(from, to).map(|part| part * part);
    squares.iter().sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::{Trace, pair};

    fn row(places: &[f64], drift: f64) -> Vec<Trace<1>> {
        let trace = |place: &f64| Trace {
            place: [*place],
            drift: [drift],
        };
        places.iter().map(trace).collect()
    }

    fn places(places: &[f64]) -> Vec<[f64; 1]> {
        places.iter().map(|place| [*place]).collect()
    }

    #[test]
    fn others_stay_when_one_is_gone() {
        let partners = pair(&row(&[0.0, 10.0, 20.0], 0.0), &places(&[10.0, 20.0]));

        assert_eq!(partners, [None, Some(0), Some(1)]);
    }

    #[test]
    fn others_go_on_when_one_is_gone() {
        let partners = pair(&row(&[0.0, 10.0, 20.0], 7.0), &places(&[17.0, 27.0]));

        assert_eq!(partners, [None, Some(0), Some(1)]);
    }

    #[test]
    fn order_does_not_matter() {
        let partners = pair(&row(&[0.0, 10.0, 20.0], 0.0), &places(&[10.0, 20.0, 0.0]));

        assert_eq!(partners, [Some(2), Some(0), Some(1)]);
    }

    #[test]
    fn a_row_starts_to_move_together() {
        let partners = pair(&row(&[0.0, 10.0, 20.0], 0.0), &places(&[8.0, 18.0, 28.0]));

        assert_eq!(partners, [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn nothing_crosses_a_row_when_it_wraps() {
        let partners = pair(&row(&[0.0, 10.0, 20.0], 0.0), &places(&[3.0, 13.0, -7.0]));

        assert_eq!(partners, [Some(0), Some(1), None]);
    }
}
