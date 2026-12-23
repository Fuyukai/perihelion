const WIDTHS: u32 = 0x0206_5e60;
const WIDTH_COUNT: usize = 78;
const NAMES: u32 = 0x0206_5744;
const NAME_COUNT: u32 = 157;

/// Widest advance the dialogue uses, whatever the width table says.
const MAX_ADVANCE: i32 = 8;

/// Measurements of the dialogue characters, and names written with them.
#[derive(Debug, Clone)]
pub struct Font {
    widths: Vec<i32>,
    names: Vec<Vec<u8>>,
}

impl Font {
    /// Reads the font from the game's program.
    ///
    /// `read` returns the program's bytes from an address onwards.
    pub fn read<'program>(read: impl Fn(u32) -> Option<&'program [u8]>) -> Option<Self> {
        let widths = read(WIDTHS)?
            .as_chunks()
            .0
            .iter()
            .take(WIDTH_COUNT)
            .map(|bytes| i32::from_le_bytes(*bytes))
            .collect();
        let names = (0..NAME_COUNT)
            .map(|id| {
                let pointer = read(NAMES + id * 4)?.first_chunk()?;
                let name = read(u32::from_le_bytes(*pointer))?;
                Some(name.iter().copied().take_while(|code| *code != 0).collect())
            })
            .collect::<Option<_>>()?;

        Some(Self { widths, names })
    }

    /// Returns the width of a character's picture.
    pub fn width(&self, code: u16) -> i32 {
        self.widths
            .get(usize::from(code / 2))
            .copied()
            .unwrap_or_default()
    }

    /// Returns how far a character moves the next one.
    pub(super) fn advance(&self, code: u16) -> i32 {
        self.width(code).min(MAX_ADVANCE)
    }

    /// Returns the characters of a name.
    pub(super) fn name(&self, id: i32) -> &[u8] {
        usize::try_from(id)
            .ok()
            .and_then(|id| self.names.get(id))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}
