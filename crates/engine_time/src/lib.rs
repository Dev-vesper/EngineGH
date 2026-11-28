//! Fixed-timestep accumulator ("Fix Your Timestep"): simulation advances in constant steps,
//! rendering runs at whatever rate the display allows and interpolates with `alpha`.

/// What to do for one rendered frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepPlan {
    /// Number of fixed simulation steps to run before rendering.
    pub steps: u32,
    /// Position of the render time between the last two simulation states, in [0, 1].
    pub alpha: f32,
    /// Simulation time that had to be discarded this frame because `max_steps` was reached.
    pub dropped_seconds: f64,
}

pub struct FixedTimestep {
    step: f64,
    max_steps: u32,
    accumulator: f64,
}

impl FixedTimestep {
    /// `hz` steps per second; at most `max_steps` steps per frame (spiral-of-death guard).
    pub fn new(hz: f64, max_steps: u32) -> Self {
        assert!(hz > 0.0 && hz.is_finite(), "fixed step rate must be positive");
        assert!(max_steps > 0, "max_steps must be > 0");
        Self { step: 1.0 / hz, max_steps, accumulator: 0.0 }
    }

    /// Fixed step length in seconds.
    #[inline]
    pub fn step_seconds(&self) -> f32 {
        self.step as f32
    }

    /// Adds `frame_dt` seconds of real time and returns how many steps to simulate.
    /// The accumulator is `f64` so long sessions do not drift.
    pub fn advance(&mut self, frame_dt: f64) -> StepPlan {
        self.accumulator += frame_dt.max(0.0);
        let wanted = (self.accumulator / self.step).floor() as u64;
        let steps = wanted.min(self.max_steps as u64) as u32;
        self.accumulator -= steps as f64 * self.step;

        let mut dropped_seconds = 0.0;
        if wanted > steps as u64 {
            // Simulation cannot keep up: drop the whole-step backlog instead of falling ever
            // further behind. Counting steps (not using `%`) keeps this exact at float boundaries.
            let backlog = (wanted - steps as u64) as f64 * self.step;
            self.accumulator = (self.accumulator - backlog).max(0.0);
            dropped_seconds = backlog;
        }
        StepPlan { steps, alpha: ((self.accumulator / self.step) as f32).min(1.0), dropped_seconds }
    }
}

/// Runtime control of the simulation (editor / debug tools): pause, single-step, slow motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimControl {
    pub paused: bool,
    /// Multiplies the `dt` handed to simulation systems (1.0 = real time).
    pub time_scale: f32,
    step_requested: bool,
}

impl Default for SimControl {
    fn default() -> Self {
        Self { paused: false, time_scale: 1.0, step_requested: false }
    }
}

impl SimControl {
    /// While paused, runs exactly one fixed step at the next opportunity.
    pub fn request_step(&mut self) {
        if self.paused {
            self.step_requested = true;
        }
    }

    /// Call once per fixed step: whether the simulation should advance. Consumes a step request.
    pub fn should_step(&mut self) -> bool {
        if !self.paused {
            return true;
        }
        std::mem::take(&mut self.step_requested)
    }
}
