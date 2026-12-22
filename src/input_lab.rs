use std::collections::VecDeque;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrafeRating {
    /// Clean switch: near-zero overlap and tight gap (<= 25ms)
    Perfect,
    /// Acceptable switch (<= 55ms overlap/gap)
    Good,
    /// Sloppy switch: large overlap or long neutral gap
    Slow,
}

#[derive(Debug, Clone)]
pub struct StrafeSample {
    pub from_key: u8,
    pub to_key: u8,
    /// Positive ms when both opposing keys were held simultaneously
    pub overlap_ms: f32,
    /// Positive ms when neither key was held between switches
    pub gap_ms: f32,
    pub rating: StrafeRating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrafePhase {
    Idle,
    HoldingA,
    HoldingB,
    Overlap {
        prev_was_a: bool,
        started_at: Instant,
    },
    Gap {
        prev_was_a: bool,
        started_at: Instant,
    },
}

/// Real-time Hall-effect Input Lab & Counter-Strafe Trainer.
/// Tracks:
/// 1. High-resolution depth waveform history for the live curve visualizer.
/// 2. Opposing-key counter-strafe overlap/gap timing (e.g. A <-> D).
pub struct InputLabState {
    pub start_time: Instant,
    /// Waveform samples: `(elapsed_secs, depth_mm)` for the primary watched key
    pub watched_key: u8,
    pub waveform: VecDeque<(f64, f32)>,
    pub peak_mm: f32,

    /// Counter-strafe trainer pair (default: A=31, D=33)
    pub strafe_key_a: u8,
    pub strafe_key_b: u8,
    /// Threshold in mm used to consider a key logically pressed in the trainer
    pub trigger_threshold_mm: f32,
    pub a_down: bool,
    pub b_down: bool,
    pub a_depth_mm: f32,
    pub b_depth_mm: f32,
    phase: StrafePhase,
    pub history: VecDeque<StrafeSample>,
}

impl Default for InputLabState {
    fn default() -> Self {
        Self {
            start_time: Instant::now(),
            watched_key: 17, // W
            waveform: VecDeque::with_capacity(400),
            peak_mm: 0.0,
            strafe_key_a: 31, // A
            strafe_key_b: 33, // D
            trigger_threshold_mm: 0.5,
            a_down: false,
            b_down: false,
            a_depth_mm: 0.0,
            b_depth_mm: 0.0,
            phase: StrafePhase::Idle,
            history: VecDeque::with_capacity(32),
        }
    }
}

impl InputLabState {
    pub fn clear_stats(&mut self) {
        self.waveform.clear();
        self.peak_mm = 0.0;
        self.history.clear();
        self.phase = StrafePhase::Idle;
        self.a_down = false;
        self.b_down = false;
    }

    pub fn push_travel(&mut self, key_idx: u8, depth_mm: f32, now: Instant) {
        // 1. Update live waveform for watched key (auto-follow if user presses any key deeply)
        if key_idx == self.watched_key {
            let t = now.saturating_duration_since(self.start_time).as_secs_f64();
            self.waveform.push_back((t, depth_mm));
            if depth_mm > self.peak_mm {
                self.peak_mm = depth_mm;
            }
            while self.waveform.len() > 320 {
                self.waveform.pop_front();
            }
        }

        // 2. Update Counter-Strafe state machine if key belongs to the monitored pair
        if key_idx == self.strafe_key_a {
            self.a_depth_mm = depth_mm;
            let pressed = depth_mm >= self.trigger_threshold_mm;
            if pressed != self.a_down {
                self.a_down = pressed;
                self.step_strafe_fsm(now);
            }
        } else if key_idx == self.strafe_key_b {
            self.b_depth_mm = depth_mm;
            let pressed = depth_mm >= self.trigger_threshold_mm;
            if pressed != self.b_down {
                self.b_down = pressed;
                self.step_strafe_fsm(now);
            }
        }
    }

    /// Appends a heartbeat point to keep the scrolling waveform moving even while idle.
    pub fn tick_waveform(&mut self, current_depth: f32, now: Instant) {
        let t = now.saturating_duration_since(self.start_time).as_secs_f64();
        let should_push = self
            .waveform
            .back()
            .map(|(last_t, _)| t - *last_t >= 0.03)
            .unwrap_or(true);
        if should_push {
            self.waveform.push_back((t, current_depth));
            while self.waveform.len() > 320 {
                self.waveform.pop_front();
            }
        }
    }

    fn step_strafe_fsm(&mut self, now: Instant) {
        match (self.phase, self.a_down, self.b_down) {
            (StrafePhase::Idle, true, false) => self.phase = StrafePhase::HoldingA,
            (StrafePhase::Idle, false, true) => self.phase = StrafePhase::HoldingB,

            // Transition from A
            (StrafePhase::HoldingA, true, true) => {
                self.phase = StrafePhase::Overlap {
                    prev_was_a: true,
                    started_at: now,
                };
            }
            (StrafePhase::HoldingA, false, false) => {
                self.phase = StrafePhase::Gap {
                    prev_was_a: true,
                    started_at: now,
                };
            }
            (StrafePhase::HoldingA, false, true) => {
                // Instant zero-ms switch!
                self.record_strafe(true, 0.0, 0.0);
                self.phase = StrafePhase::HoldingB;
            }

            // Transition from B
            (StrafePhase::HoldingB, true, true) => {
                self.phase = StrafePhase::Overlap {
                    prev_was_a: false,
                    started_at: now,
                };
            }
            (StrafePhase::HoldingB, false, false) => {
                self.phase = StrafePhase::Gap {
                    prev_was_a: false,
                    started_at: now,
                };
            }
            (StrafePhase::HoldingB, true, false) => {
                self.record_strafe(false, 0.0, 0.0);
                self.phase = StrafePhase::HoldingA;
            }

            // Resolving Overlap
            (
                StrafePhase::Overlap {
                    prev_was_a,
                    started_at,
                },
                false,
                true,
            ) => {
                if prev_was_a {
                    let ms = now.saturating_duration_since(started_at).as_secs_f32() * 1000.0;
                    self.record_strafe(true, ms, 0.0);
                }
                self.phase = StrafePhase::HoldingB;
            }
            (
                StrafePhase::Overlap {
                    prev_was_a,
                    started_at,
                },
                true,
                false,
            ) => {
                if !prev_was_a {
                    let ms = now.saturating_duration_since(started_at).as_secs_f32() * 1000.0;
                    self.record_strafe(false, ms, 0.0);
                }
                self.phase = StrafePhase::HoldingA;
            }
            (StrafePhase::Overlap { .. }, false, false) => {
                self.phase = StrafePhase::Idle;
            }

            // Resolving Gap
            (
                StrafePhase::Gap {
                    prev_was_a,
                    started_at,
                },
                false,
                true,
            ) => {
                let ms = now.saturating_duration_since(started_at).as_secs_f32() * 1000.0;
                if prev_was_a && ms <= 600.0 {
                    self.record_strafe(true, 0.0, ms);
                }
                self.phase = StrafePhase::HoldingB;
            }
            (
                StrafePhase::Gap {
                    prev_was_a,
                    started_at,
                },
                true,
                false,
            ) => {
                let ms = now.saturating_duration_since(started_at).as_secs_f32() * 1000.0;
                if !prev_was_a && ms <= 600.0 {
                    self.record_strafe(false, 0.0, ms);
                }
                self.phase = StrafePhase::HoldingA;
            }
            (StrafePhase::Gap { .. }, true, true) => {
                self.phase = StrafePhase::Idle;
            }
            _ => {}
        }
    }

    fn record_strafe(&mut self, from_a: bool, overlap_ms: f32, gap_ms: f32) {
        let total_err = overlap_ms + gap_ms;
        let rating = if total_err <= 25.0 {
            StrafeRating::Perfect
        } else if total_err <= 55.0 {
            StrafeRating::Good
        } else {
            StrafeRating::Slow
        };

        let sample = StrafeSample {
            from_key: if from_a {
                self.strafe_key_a
            } else {
                self.strafe_key_b
            },
            to_key: if from_a {
                self.strafe_key_b
            } else {
                self.strafe_key_a
            },
            overlap_ms,
            gap_ms,
            rating,
        };
        self.history.push_front(sample);
        while self.history.len() > 20 {
            self.history.pop_back();
        }
    }

    pub fn avg_overlap_ms(&self) -> f32 {
        if self.history.is_empty() {
            return 0.0;
        }
        self.history.iter().map(|s| s.overlap_ms).sum::<f32>() / self.history.len() as f32
    }

    pub fn avg_gap_ms(&self) -> f32 {
        if self.history.is_empty() {
            return 0.0;
        }
        self.history.iter().map(|s| s.gap_ms).sum::<f32>() / self.history.len() as f32
    }

    pub fn clean_percent(&self) -> f32 {
        if self.history.is_empty() {
            return 0.0;
        }
        let ok = self
            .history
            .iter()
            .filter(|s| matches!(s.rating, StrafeRating::Perfect))
            .count();
        (ok as f32 / self.history.len() as f32) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn counter_strafe_measures_overlap_and_gap_accurately() {
        let mut lab = InputLabState::default();
        let t0 = Instant::now();

        // Hold A
        lab.push_travel(31, 2.0, t0);
        // Overlap: press D while A is still held
        lab.push_travel(33, 2.0, t0 + Duration::from_millis(50));
        // Release A 18ms later -> Perfect overlap (18ms)
        lab.push_travel(31, 0.0, t0 + Duration::from_millis(68));

        assert_eq!(lab.history.len(), 1);
        assert_eq!(lab.history[0].from_key, 31);
        assert_eq!(lab.history[0].to_key, 33);
        assert!((lab.history[0].overlap_ms - 18.0).abs() < 1.0);
        assert_eq!(lab.history[0].rating, StrafeRating::Perfect);

        // Release D, then 40ms gap before pressing A -> Good gap (40ms)
        lab.push_travel(33, 0.0, t0 + Duration::from_millis(120));
        lab.push_travel(31, 2.0, t0 + Duration::from_millis(160));

        assert_eq!(lab.history.len(), 2);
        assert_eq!(lab.history[0].from_key, 33);
        assert_eq!(lab.history[0].to_key, 31);
        assert!((lab.history[0].gap_ms - 40.0).abs() < 1.0);
        assert_eq!(lab.history[0].rating, StrafeRating::Good);
    }
}
