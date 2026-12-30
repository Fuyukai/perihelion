/// Seconds over which pictures are counted.
const SPAN: f64 = 0.5;

/// Measures how many pictures the window shows, and how long they take to make.
#[derive(Debug, Default)]
pub struct Meter {
    /// Time at which it started to count.
    start: f64,
    pictures: u32,
    /// Seconds that the processor needed for them.
    work: f64,
    /// Pictures in a second and milliseconds for each, as they were measured last.
    measured: Option<[f64; 2]>,
}

impl Meter {
    /// Counts a picture, with the seconds that the processor needed for the one before it.
    pub fn count(&mut self, now: f64, work: f32) {
        self.pictures += 1;
        self.work += f64::from(work);

        let passed = now - self.start;
        if passed < SPAN {
            return;
        }

        let pictures = f64::from(self.pictures);
        *self = Self {
            start: now,
            measured: Some([pictures / passed, self.work / pictures * 1000.0]),
            ..Self::default()
        };
    }

    /// Returns what it has measured last, for the player.
    pub fn text(&self) -> String {
        self.measured.map_or_else(String::new, |[rate, work]| {
            format!("{rate:.0} fps, {work:.1} ms")
        })
    }
}
