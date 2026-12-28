use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};

use eframe::egui::{Align2, Area, ColorImage, Context, Frame, Id, Pos2, Vec2};
use perihelion_gpu::Exposure;
use perihelion_graphics::WIDTH;

use crate::Keeper;

/// Seconds for which the player is told where a picture is.
const NOTICE: f64 = 4.0;
/// Seconds for which the player is told why there is no picture, which takes longer to read.
const PROBLEM_NOTICE: f64 = 10.0;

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

/// Says where something is, or why it could not be kept.
type Outcome = Result<String, String>;

/// Takes pictures of the screens.
pub struct Camera {
    /// What has been taken but not kept yet, and its scene.
    taken: Option<(String, Shot)>,
    sender: Sender<Outcome>,
    receiver: Receiver<Outcome>,
    /// What became of the last picture, and until when that is shown.
    notice: Option<(Outcome, f64)>,
}

impl Camera {
    /// Creates a camera that has not taken anything.
    pub fn new() -> Self {
        let (sender, receiver) = channel();

        Self {
            taken: None,
            sender,
            receiver,
            notice: None,
        }
    }

    /// Takes a picture of a scene, unless the last one is not finished.
    pub fn take(&mut self, scene: String, shoot: impl FnOnce() -> Shot) {
        if self.taken.is_none() {
            self.taken = Some((scene, shoot()));
        }
    }

    /// Goes on with the picture that was taken last, and has it kept once it is finished.
    pub fn go_on(&mut self, keeper: &mut dyn Keeper, now: f64) {
        if let Some((scene, shot)) = self.taken.take() {
            match shot.develop() {
                None => self.taken = Some((scene, shot)),
                Some(Ok(file)) => keeper.keep_photo(Photo { scene, file }, self.sender.clone()),
                Some(Err(problem)) => self.notify(Err(problem), now),
            }
        }

        if let Ok(outcome) = self.receiver.try_recv() {
            self.notify(outcome, now);
        }
        self.notice.take_if(|(_, end)| *end < now);
    }

    /// Starts to tell the player what became of a picture.
    fn notify(&mut self, outcome: Outcome, now: f64) {
        let duration = if outcome.is_ok() {
            NOTICE
        } else {
            PROBLEM_NOTICE
        };
        self.notice = Some((outcome, now + duration));
    }

    /// Tells the player for a while what became of the last picture, with the text at the top of an area.
    pub fn show(&self, context: &Context, top: Pos2, width: f32) {
        let Some((outcome, _)) = &self.notice else {
            return;
        };
        let text = match outcome {
            Ok(place) => format!("Saved {place}"),
            Err(problem) => format!("The screenshot could not be saved: {problem}"),
        };

        Area::new(Id::unique("screenshot"))
            .fixed_pos(top + Vec2::new(0.0, 8.0))
            .pivot(Align2::CENTER_TOP)
            .interactable(false)
            .show(context, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(width - 40.0);
                    if outcome.is_ok() {
                        ui.label(text);
                    } else {
                        ui.colored_label(ui.visuals().error_fg_color, text);
                    }
                });
            });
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
