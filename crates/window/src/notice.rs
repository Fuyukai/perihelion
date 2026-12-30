use eframe::egui::{Align2, Area, Context, Frame, Id, Pos2, Vec2};

/// Seconds for which the player is told that something worked.
const SHORT: f64 = 4.0;
/// Seconds for which the player is told why something did not, which takes longer to read.
const LONG: f64 = 10.0;

/// Tells the player for a while what became of something.
#[derive(Debug, Default)]
pub struct Notice {
    /// What it says, or what went wrong, and until when that is shown.
    text: Option<(Result<String, String>, f64)>,
}

impl Notice {
    /// Starts to tell the player something, in place of what was told before.
    pub fn tell(&mut self, text: Result<String, String>, now: f64) {
        let duration = if text.is_ok() { SHORT } else { LONG };
        self.text = Some((text, now + duration));
    }

    /// Stops once it was shown for long enough.
    pub fn go_on(&mut self, now: f64) {
        self.text.take_if(|(_, end)| *end < now);
    }

    /// Shows the text at the top of an area.
    pub fn show(&self, context: &Context, top: Pos2, width: f32) {
        let Some((text, _)) = &self.text else {
            return;
        };

        Area::new(Id::unique("notice"))
            .fixed_pos(top + Vec2::new(0.0, 8.0))
            .pivot(Align2::CENTER_TOP)
            .interactable(false)
            .show(context, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(width - 40.0);
                    match text {
                        Ok(text) => ui.label(text),
                        Err(problem) => ui.colored_label(ui.visuals().error_fg_color, problem),
                    };
                });
            });
    }
}
