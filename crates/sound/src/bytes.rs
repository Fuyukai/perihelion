//! Little-endian reads from the parts of the sound archive.

/// Reads a byte, or zero past the end.
pub(crate) fn u8_at(data: &[u8], at: usize) -> u8 {
    data.get(at).copied().unwrap_or_default()
}

/// Reads a 16-bit value, or zero past the end.
pub(crate) fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([u8_at(data, at), u8_at(data, at + 1)])
}

/// Reads a 32-bit value as an offset or a count, or zero past the end.
pub(crate) fn offset_at(data: &[u8], at: usize) -> usize {
    usize::from(u16_at(data, at)) | usize::from(u16_at(data, at + 2)) << 16
}
