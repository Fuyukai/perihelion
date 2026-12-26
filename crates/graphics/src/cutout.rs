use crate::{Backdrop, Object, SpriteSheet, flat::texel, resource::ROW};

/// Side of a tile.
const TILE: usize = 8;
/// Tiles on each side of a block, of which wide maps have several next to each other.
const BLOCK: usize = 32;

/// A picture by itself, without a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cutout {
    /// Where its upper left corner is, from the point where the picture is put.
    pub corner: [i32; 2],
    /// Its width and height.
    pub size: [usize; 2],
    /// The colour of every pixel as a number in the palette, row by row. It is nothing where the
    /// picture has no part. Multiples of 16 are transparent.
    pub pixels: Vec<Option<u8>>,
}

/// A tile, and where it goes.
#[derive(Debug, Clone, Copy)]
struct Piece {
    place: [i32; 2],
    tile: usize,
    bank: u16,
    mirrored: [bool; 2],
}

impl Piece {
    /// Reads a cell of a map.
    const fn of_cell(place: [i32; 2], entry: u16) -> Self {
        Self {
            place,
            tile: (entry & 0x3ff) as usize,
            bank: entry >> 12,
            mirrored: [entry & 0x400 != 0, entry & 0x800 != 0],
        }
    }
}

impl Cutout {
    /// Lays out tiles next to each other, with four bits for each pixel.
    pub fn of_tiles(tiles: &[u8]) -> Self {
        const COLUMNS: usize = 32;
        const TILE_BYTES: usize = TILE * TILE / 2;

        let count = tiles.len() / TILE_BYTES;
        let pieces: Vec<_> = (0..count)
            .map(|tile| Piece {
                place: [tile % COLUMNS, tile / COLUMNS].map(|at| (at * TILE) as i32),
                tile,
                bank: 0,
                mirrored: [false; 2],
            })
            .collect();
        Self::new(tiles, &pieces, true)
    }

    /// Puts tiles together. Later ones cover earlier ones, also with transparent pixels if they
    /// are `solid`.
    fn new(tiles: &[u8], pieces: &[Piece], solid: bool) -> Self {
        let ends = |axis: usize| {
            let starts = pieces.iter().map(move |piece| piece.place[axis]);
            let first = starts.clone().min().unwrap_or_default();
            let last = starts.max().map_or(first, |last| last + TILE as i32);
            [first, last]
        };
        let [[left, right], [top, bottom]] = [ends(0), ends(1)];
        let size = [right - left, bottom - top].map(|side| side as usize);
        let mut pixels = vec![None; size[0] * size[1]];

        for piece in pieces {
            let [x, y] = [piece.place[0] - left, piece.place[1] - top].map(|at| at as usize);
            for (row, column) in (0..TILE).flat_map(|row| (0..TILE).map(move |at| (row, at))) {
                let [across, down] = piece.mirrored;
                let from = [
                    if across { TILE - 1 - column } else { column },
                    if down { TILE - 1 - row } else { row },
                ];
                let index = texel(tiles, piece.tile, from[0], from[1]);
                if solid || index != 0 {
                    let place = (y + row) * size[0] + x + column;
                    pixels[place] = Some((piece.bank as u8) << 4 | index);
                }
            }
        }

        Self {
            corner: [left, top],
            size,
            pixels,
        }
    }
}

impl Backdrop {
    /// Returns the whole background.
    pub fn whole(&self) -> Cutout {
        let blocks = self.columns.div_ceil(BLOCK).max(1);
        let pieces: Vec<_> = (0..)
            .zip(&self.map)
            .map(|(at, entry): (usize, _)| {
                let block = at / (BLOCK * BLOCK);
                let column = block % blocks * BLOCK + at % BLOCK;
                let row = block / blocks * BLOCK + at / BLOCK % BLOCK;
                Piece::of_cell([column, row].map(|at| (at * TILE) as i32), *entry)
            })
            .collect();

        Cutout::new(&self.tiles, &pieces, true)
    }

    /// Returns the pictures that can be put on it.
    pub fn cutouts(&self) -> impl Iterator<Item = Cutout> {
        self.pictures.iter().map(|cells| {
            let pieces: Vec<_> = cells
                .iter()
                .map(|[cell, entry]| {
                    let cell = i32::from(*cell);
                    let place = [cell % ROW, cell / ROW].map(|at| at * TILE as i32);
                    Piece::of_cell(place, *entry)
                })
                .collect();
            Cutout::new(&self.tiles, &pieces, true)
        })
    }

    /// Returns its tiles, with four bits for each pixel.
    pub fn tiles(&self) -> &[u8] {
        &self.tiles
    }
}

impl SpriteSheet {
    /// Returns the pictures.
    pub fn cutouts(&self) -> impl Iterator<Item = Cutout> {
        self.pictures.iter().map(|objects| {
            let starts = [
                unwound(
                    objects.iter().map(|object| [object.x, extent(object, 0)]),
                    512,
                ),
                unwound(
                    objects.iter().map(|object| [object.y, extent(object, 1)]),
                    256,
                ),
            ];
            // The first sprite is in front of the others.
            let pieces: Vec<_> = objects
                .iter()
                .zip(starts[0].iter().zip(&starts[1]))
                .rev()
                .flat_map(|(object, (x, y))| pieces(object, [*x, *y]))
                .collect();
            Cutout::new(&self.tiles, &pieces, false)
        })
    }
}

fn extent(object: &Object, axis: usize) -> i32 {
    (object.size[axis] * TILE) as i32
}

/// Returns the tiles of a sprite.
fn pieces(object: &Object, [x, y]: [i32; 2]) -> impl Iterator<Item = Piece> {
    let Object {
        size: [columns, rows],
        tile,
        bank,
        mirrored,
        ..
    } = *object;
    let at = |number: usize, count: usize, is_mirrored: bool| {
        let number = if is_mirrored {
            count - 1 - number
        } else {
            number
        };
        (number * TILE) as i32
    };

    (0..rows).flat_map(move |row| {
        (0..columns).map(move |column| Piece {
            place: [
                x + at(column, columns, mirrored[0]),
                y + at(row, rows, mirrored[1]),
            ],
            tile: usize::from(tile) + row * columns + column,
            bank,
            mirrored,
        })
    })
}

/// Returns where sprites start on an axis that wraps around at a span.
///
/// Those in the second half can also be just before the start. They are if that keeps them closer
/// together.
fn unwound(sprites: impl Iterator<Item = [i32; 2]> + Clone, span: i32) -> Vec<i32> {
    let turned = |start: i32| {
        if start >= span / 2 {
            start - span
        } else {
            start
        }
    };
    let width = |place: &dyn Fn(i32) -> i32| {
        let ends = sprites.clone().map(|[start, extent]| place(start) + extent);
        let starts = sprites.clone().map(|[start, _]| place(start));
        ends.max().unwrap_or_default() - starts.min().unwrap_or_default()
    };
    let is_turned = width(&turned) <= width(&|start| start);

    sprites
        .clone()
        .map(|[start, _]| if is_turned { turned(start) } else { start })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::unwound;

    #[test]
    fn sprites_around_the_start_stay_together() {
        let starts = |sprites: &[[i32; 2]]| unwound(sprites.iter().copied(), 256);

        assert_eq!(starts(&[[248, 8], [0, 8]]), [-8, 0]);
        assert_eq!(starts(&[[100, 64], [150, 64]]), [100, 150]);
    }
}
