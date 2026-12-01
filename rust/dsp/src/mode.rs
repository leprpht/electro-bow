//! Fixed, input-excited bandpass shared with the archived modal body.
pub(crate) struct Mode {
    numerator: f64,
    feedback: [f64; 2],
    pub(crate) history: [[f64; 2]; 2],
}

impl Mode {
    pub(crate) fn new(normalized_hz: f64, q: f64) -> Self {
        let (sin, cos) = (std::f64::consts::TAU * normalized_hz).sin_cos();
        let alpha = sin / (2.0 * q);
        let norm = 1.0 / (1.0 + alpha);
        Self {
            numerator: alpha * norm,
            feedback: [2.0 * cos * norm, (alpha - 1.0) * norm],
            history: [[0.0; 2]; 2],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.history = [[0.; 2]; 2];
    }

    // Transposed direct form II, zeros at DC and Nyquist, unity gain at center.
    pub(crate) fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let s = &mut self.history[ch];
        let drive = self.numerator * x;
        let y = drive + s[0];
        s[0] = s[1] + self.feedback[0] * y;
        s[1] = self.feedback[1] * y - drive;
        y
    }
}
