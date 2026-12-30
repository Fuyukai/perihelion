/// Seconds over which pictures are counted.
const SPAN: f64 = 1.0;
/// Spans that have to be slow one after another.
const SPANS: u32 = 2;
/// The longest mean time from asking for a picture until it is there, which is 55 of them in a second.
const LONGEST: f64 = 1.0 / 55.0;
/// The largest share of the time that the processor can need while the graphics card is what takes long.
const SHARE: f64 = 0.75;
/// Seconds without a picture after which the window was hidden, or busy with something else.
const PAUSE: f64 = 1.0;

/// Finds out whether the graphics card is too slow for what it has to draw.
#[derive(Debug, Default)]
pub struct Strain {
    /// Whether the graphics card was too slow.
    pub is_high: bool,
    /// Pixels of the window that show one of the original.
    scale: u32,
    slow_spans: u32,

    /// When the current span started.
    start: f64,
    pictures: u32,
    /// Seconds that these pictures took to come.
    delay: f64,
    /// Seconds that the processor needed.
    work: f64,
    /// When the next picture should come.
    wanted: f64,
}

impl Strain {
    /// Counts a picture, with the seconds that the processor needed for the one before it.
    pub fn count(&mut self, now: f64, work: f32) {
        let delay = now - self.wanted;
        if delay > PAUSE {
            self.slow_spans = 0;
            self.begin(now);
            return;
        }

        self.pictures += 1;
        self.delay += delay.max(0.0);
        self.work += f64::from(work);
        let passed = now - self.start;
        if passed < SPAN {
            return;
        }

        let is_late = self.delay > LONGEST * f64::from(self.pictures);
        let is_slow = is_late && self.work < SHARE * passed;
        self.slow_spans = if is_slow { self.slow_spans + 1 } else { 0 };
        self.is_high |= self.slow_spans >= SPANS;
        self.begin(now);
    }

    /// Tells when the next picture should come.
    pub fn expect(&mut self, time: f64) {
        self.wanted = time;
    }

    /// Starts to count again with the next picture.
    pub fn rest(&mut self) {
        self.wanted = f64::NEG_INFINITY;
    }

    /// Forgets everything once pictures have another size.
    pub fn fit(&mut self, scale: u32) {
        if self.scale == scale {
            return;
        }

        *self = Self {
            scale,
            ..Self::default()
        };
        self.rest();
    }

    fn begin(&mut self, now: f64) {
        self.start = now;
        self.pictures = 0;
        self.delay = 0.0;
        self.work = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows pictures at a rate, each of which is asked for some time after the one before it.
    fn is_high(rate: f64, wait: f64, work: f32) -> bool {
        let mut strain = Strain::default();
        strain.fit(4);
        for picture in 0..(rate * 5.0) as u32 {
            let now = 100.0 + f64::from(picture) / rate;
            strain.count(now, work);
            strain.expect(now + wait);
        }
        strain.is_high
    }

    #[test]
    fn only_a_slow_graphics_card_is_strained() {
        assert!(is_high(4.0, 0.0, 0.004));
        assert!(is_high(28.0, 0.0, 0.013));
        assert!(!is_high(59.8, 0.0, 0.013));
        // The processor is what takes long here.
        assert!(!is_high(28.0, 0.0, 0.034));
        // Nothing moves, so fewer pictures are wanted.
        assert!(!is_high(30.0, 0.0167, 0.001));
    }
}
