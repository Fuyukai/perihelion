/// Sorts entries by the number that comes with each of them, from the lowest to the highest.
///
/// This leaves those with the same number in the order in which the original does. That depends
/// on the `SIZE` of an entry there, because the original finds the middle of a list with it.
pub(crate) fn sort<const SIZE: usize, Entry>(entries: &mut [(i32, Entry)]) {
    let last = match entries.len() {
        0 | 1 => return,
        count => count - 1,
    };
    if last == 1 {
        if entries[0].0 > entries[1].0 {
            entries.swap(0, 1);
        }
        return;
    }

    entries.swap(0, last * SIZE / (SIZE + 1).next_power_of_two());
    let pivot = entries[0].0;
    let [mut low, mut high] = [1, last];
    loop {
        while low < last && entries[low].0 < pivot {
            low += 1;
        }
        while entries[high].0 > pivot {
            high -= 1;
        }
        if high <= low {
            break;
        }

        entries.swap(low, high);
        low += 1;
        high -= 1;
        if low > high {
            break;
        }
    }

    entries.swap(0, high);
    let (before, after) = entries.split_at_mut(high);
    sort::<SIZE, _>(before);
    sort::<SIZE, _>(&mut after[1..]);
}
