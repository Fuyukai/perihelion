//! Music, sound effects, recordings, and the sound of films, played as the sound chip of the
//! original plays them.
//!
//! A [`Speaker`] takes [`Request`]s and fills buffers with samples at [`RATE`].

mod adx;
mod archive;
mod bank;
mod bytes;
mod chip;
mod driver;
mod film;
mod note;
mod resample;
mod scale;
mod speaker;
mod track;
mod wave;

pub use archive::ArchiveError;
pub use bank::Source;
pub use chip::{CHANNELS, Change, RATE};
pub use resample::Resampler;
pub use scale::Volume;
pub use speaker::{Event, PIECE_VOLUME, Request, Speaker};
pub use wave::Wave;
