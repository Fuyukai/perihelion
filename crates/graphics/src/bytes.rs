/// Reads a half-word of a file.
pub fn half(file: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*file.get(at..)?.first_chunk()?))
}

/// Reads a word of a file, which holds an offset or a count.
pub fn word(file: &[u8], at: usize) -> Option<usize> {
    let bytes = file.get(at..)?.first_chunk()?;
    usize::try_from(u32::from_le_bytes(*bytes)).ok()
}

/// Reads consecutive half-words of a file.
pub fn halves(file: &[u8], at: usize, count: usize) -> Option<Vec<u16>> {
    let bytes = file.get(at..at + count * 2)?;
    Some(
        bytes
            .as_chunks()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect(),
    )
}
