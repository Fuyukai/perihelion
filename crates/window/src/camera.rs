use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};

use eframe::egui::ColorImage;
use perihelion_gpu::Exposure;
use perihelion_graphics::WIDTH;

use crate::Keeper;

/// A picture that is to be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    /// Name of the scene that it shows.
    pub scene: String,
    /// The picture as a PNG file.
    pub file: Vec<u8>,
}

/// What the screens showed at some moment.
pub enum Shot {
    /// Screens in the size of the original, from top to bottom.
    Plain([Arc<ColorImage>; 2]),
    /// Screens that the graphics card has drawn.
    Sharp(Exposure),
}

/// Says what became of a picture, or why it could not be kept.
type Outcome = Result<String, String>;

/// Takes pictures of the screens.
pub struct Camera {
    /// What has been taken but not kept yet, and its scene.
    taken: Option<(String, Shot)>,
    sender: Sender<Outcome>,
    receiver: Receiver<Outcome>,
}

impl Camera {
    /// Creates a camera that has not taken anything.
    pub fn new() -> Self {
        let (sender, receiver) = channel();

        Self {
            taken: None,
            sender,
            receiver,
        }
    }

    /// Takes a picture of a scene, unless the last one is not finished.
    pub fn take(&mut self, scene: String, shoot: impl FnOnce() -> Shot) {
        if self.taken.is_none() {
            self.taken = Some((scene, shoot()));
        }
    }

    /// Goes on with the picture that was taken last, and has it kept once it is finished.
    ///
    /// Tells what became of a picture when that is known.
    pub fn go_on(&mut self, keeper: &mut dyn Keeper) -> Option<Outcome> {
        let mut news = None;
        if let Some((scene, shot)) = self.taken.take() {
            match shot.develop() {
                None => self.taken = Some((scene, shot)),
                Some(Ok(file)) => keeper.keep_photo(Photo { scene, file }, self.sender.clone()),
                Some(Err(problem)) => news = Some(Err(problem)),
            }
        }

        news.or_else(|| self.receiver.try_recv().ok())
            .map(|outcome| {
                outcome
                    .map(|place| format!("Saved {place}"))
                    .map_err(|problem| format!("The screenshot could not be saved: {problem}"))
            })
    }
}

impl Shot {
    /// Returns the picture as a PNG file, once it has arrived.
    fn develop(&self) -> Option<Result<Vec<u8>, String>> {
        let (pixels, width) = match self {
            Self::Plain(screens) => {
                let pixels = screens.iter().flat_map(|screen| screen.pixels());
                let bytes = pixels.flat_map(|colour| [colour.r(), colour.g(), colour.b()]);
                (Ok(bytes.collect::<Vec<_>>()), WIDTH as u32)
            }
            Self::Sharp(exposure) => (exposure.develop()?, exposure.width()),
        };

        Some(pixels.and_then(|pixels| pack(&pixels, width).map_err(|problem| problem.to_string())))
    }
}

/// Writes a PNG file with the red, green, and blue of every pixel.
fn pack(pixels: &[u8], width: u32) -> Result<Vec<u8>, png::EncodingError> {
    let height = pixels.len() as u32 / (width * 3);
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    // The game must not wait for the picture.
    encoder.set_compression(png::Compression::Fast);

    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels)?;
    writer.finish()?;
    Ok(file)
}
