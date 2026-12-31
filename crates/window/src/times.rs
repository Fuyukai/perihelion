use std::{fs, io::Write, time::Duration};

use perihelion_script::Scene;

/// Seconds over which pictures are counted.
const SPAN: f64 = 0.5;

/// A part of the work for a picture.
#[derive(Debug, Clone, Copy)]
pub enum Part {
    /// The game goes on, and the view takes in what it shows.
    Step,
    /// The scene becomes triangles.
    Mesh,
    /// Everything that is drawn is handed to the driver.
    Upload,
    /// The driver takes the commands for the screens.
    Submit,
    /// The controls are laid out, and touches are read.
    Controls,
}

/// The names of the parts, in their order.
const PARTS: [&str; 5] = ["step", "mesh", "upload", "submit", "controls"];

/// Writes how long each part of the work for a picture takes, if somebody wants to know.
#[derive(Default)]
pub struct Times {
    output: Option<Box<dyn Write>>,
    scene: Option<Scene>,
    /// When the current span started.
    start: f64,
    pictures: u32,
    /// Seconds for each part.
    parts: [f64; PARTS.len()],
    /// Seconds for all of the work, with that of the window's own drawing.
    work: f64,
    /// Seconds that the processor had spent on this thread when the span started, where the system tells.
    spent: Option<f64>,
}

impl Times {
    /// Writes to an output, as a table with commas. All times are milliseconds for each picture.
    ///
    /// "Rest" is what the window needs beside the parts, and "running" is the time in which the processor was
    /// at work and did not wait for something.
    pub fn new(mut output: Box<dyn Write>) -> Self {
        let parts = PARTS.join(",");
        let heading = writeln!(output, "seconds,scene,fps,work,{parts},rest,running");

        Self {
            output: heading.is_ok().then_some(output),
            ..Self::default()
        }
    }

    /// Adds the time for a part of the current picture.
    pub fn add(&mut self, part: Part, time: Duration) {
        self.parts[part as usize] += time.as_secs_f64();
    }

    /// Ends a picture that took some seconds of work, in the scene that is shown.
    pub fn finish(&mut self, now: f64, work: f32, scene: Scene) {
        if self.output.is_none() {
            return;
        }

        self.pictures += 1;
        self.work += f64::from(work);
        let passed = now - self.start;
        if passed < SPAN && self.scene == Some(scene) {
            return;
        }

        let spent = spent();
        if self.scene == Some(scene) {
            self.write(now, passed, spent);
        }
        *self = Self {
            output: self.output.take(),
            scene: Some(scene),
            start: now,
            spent,
            ..Self::default()
        };
    }

    fn write(&mut self, now: f64, passed: f64, spent: Option<f64>) {
        let (Some(output), Some(scene)) = (&mut self.output, self.scene) else {
            return;
        };

        let pictures = f64::from(self.pictures);
        let mean = |seconds: f64| format!("{:.2}", seconds / pictures * 1000.0);
        let parts = self.parts.map(mean).join(",");
        let rest = mean(self.work - self.parts.iter().sum::<f64>());
        let running = spent.zip(self.spent).map(|(now, before)| now - before);
        let running = running.map(mean).unwrap_or_default();
        let rate = pictures / passed;

        let line = writeln!(
            output,
            "{now:.1},{scene},{rate:.0},{},{parts},{rest},{running}",
            mean(self.work)
        );
        if line.is_err() {
            self.output = None;
        }
    }
}

/// Returns the seconds that the processor has spent on this thread, which only Linux tells.
fn spent() -> Option<f64> {
    let text = fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanoseconds: f64 = text.split_whitespace().next()?.parse().ok()?;

    Some(nanoseconds / 1e9)
}
