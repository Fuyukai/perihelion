use std::sync::Arc;

use perihelion_film::Film;
use perihelion_game::{GameData, Movie, Reel};
use perihelion_graphics::Picture;

use crate::{Shot, ViewError, sky::UPPER};

const WHITE: u16 = 0x7fff;

/// A film with its picture that shows.
#[derive(Debug)]
struct Projector {
    reel: Reel,
    film: Film,
    /// The number of the picture, and its colours.
    shown: Option<(u32, Arc<[u16]>)>,
}

/// Draws films.
#[derive(Debug, Default)]
pub struct MovieView {
    projector: Option<Projector>,
}

impl MovieView {
    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        movie: &Movie,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let mut picture = Picture::default();
        if layer == UPPER {
            picture.backdrop = Some(self.colours(data, movie)?);
        } else if movie.reel.is_bright() {
            picture.plane_palette.load(0, &[WHITE]);
        }

        Ok(Shot::new(None, picture))
    }

    /// Returns the colours of the picture that shows.
    fn colours(&mut self, data: &GameData, movie: &Movie) -> Result<Arc<[u16]>, ViewError> {
        let path = movie.reel.path();
        let projector = match self.projector.take() {
            Some(projector) if projector.reel == movie.reel => projector,
            _ => Projector {
                reel: movie.reel,
                film: Film::parse(data.file(&path)?).ok_or(ViewError::Format(path.clone()))?,
                shown: None,
            },
        };
        let Projector { film, shown, .. } = self.projector.insert(projector);

        let number = movie.picture();
        if let Some((_, colours)) = shown.as_ref().filter(|(shown, _)| *shown == number) {
            return Ok(Arc::clone(colours));
        }

        let colours = film
            .picture(number as usize)
            .ok_or(ViewError::Format(path))?;
        let colours: Arc<[u16]> = colours.into();
        *shown = Some((number, Arc::clone(&colours)));
        Ok(colours)
    }
}
