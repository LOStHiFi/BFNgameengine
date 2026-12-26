//! Minimal, deterministic rhythm-game judgement core.
//!
//! This is deliberately independent of rendering, audio and input devices:
//! callers feed it note times and hit times in milliseconds, and it returns
//! judgements. That keeps the timing rules unit-testable and replayable,
//! which is the part a rhythm game cannot afford to get fuzzy.

/// A single note on a lane, scheduled at an absolute song time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub lane: u8,
    pub time_ms: i64,
}

/// How a hit (or a missed note) was judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgement {
    Perfect,
    Great,
    Good,
    Miss,
}

impl Judgement {
    /// Score value of this judgement. Misses are worth nothing.
    pub fn score(self) -> u32 {
        match self {
            Judgement::Perfect => 300,
            Judgement::Great => 200,
            Judgement::Good => 100,
            Judgement::Miss => 0,
        }
    }

    /// Whether this judgement keeps a combo alive.
    pub fn keeps_combo(self) -> bool {
        !matches!(self, Judgement::Miss)
    }
}

/// Inclusive timing windows, in milliseconds either side of the note.
///
/// Defaults are a starting point for tuning, not a claim about any
/// existing game's windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingWindows {
    pub perfect_ms: i64,
    pub great_ms: i64,
    pub good_ms: i64,
}

impl Default for TimingWindows {
    fn default() -> Self {
        Self {
            perfect_ms: 40,
            great_ms: 80,
            good_ms: 120,
        }
    }
}

impl TimingWindows {
    /// Judge a hit by its signed error: negative is early, positive is late.
    /// Hits outside the widest window do not consume the note at all, so
    /// they return `None` rather than `Miss`.
    pub fn judge_error(&self, error_ms: i64) -> Option<Judgement> {
        let abs = error_ms.abs();
        if abs <= self.perfect_ms {
            Some(Judgement::Perfect)
        } else if abs <= self.great_ms {
            Some(Judgement::Great)
        } else if abs <= self.good_ms {
            Some(Judgement::Good)
        } else {
            None
        }
    }

    /// A note becomes a miss once song time passes this point unhit.
    pub fn miss_deadline(&self, note: &Note) -> i64 {
        note.time_ms + self.good_ms
    }
}

/// Running score/combo state for one play.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScoreState {
    pub score: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub miss: u32,
}

impl ScoreState {
    pub fn apply(&mut self, judgement: Judgement) {
        self.score += judgement.score();
        match judgement {
            Judgement::Perfect => self.perfect += 1,
            Judgement::Great => self.great += 1,
            Judgement::Good => self.good += 1,
            Judgement::Miss => self.miss += 1,
        }
        if judgement.keeps_combo() {
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
        } else {
            self.combo = 0;
        }
    }
}

/// The result of one input against the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitResult {
    pub note_index: usize,
    pub judgement: Judgement,
    /// Signed timing error in milliseconds: negative early, positive late.
    pub error_ms: i64,
}

/// A chart being played: notes plus which of them are already resolved.
#[derive(Debug, Clone)]
pub struct Chart {
    notes: Vec<Note>,
    resolved: Vec<bool>,
    pub windows: TimingWindows,
    pub state: ScoreState,
}

impl Chart {
    /// Notes may be given in any order; they are sorted by time.
    pub fn new(mut notes: Vec<Note>, windows: TimingWindows) -> Self {
        notes.sort_by_key(|note| (note.time_ms, note.lane));
        let resolved = vec![false; notes.len()];
        Self {
            notes,
            resolved,
            windows,
            state: ScoreState::default(),
        }
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn is_finished(&self) -> bool {
        self.resolved.iter().all(|done| *done)
    }

    /// Register a key press on `lane` at `time_ms`.
    ///
    /// The nearest unresolved note on that lane inside the widest window
    /// is consumed. A press with no note in range is ignored (`None`),
    /// matching how rhythm games treat empty hits.
    pub fn hit(&mut self, lane: u8, time_ms: i64) -> Option<HitResult> {
        let mut best: Option<(usize, i64)> = None;
        for (index, note) in self.notes.iter().enumerate() {
            if self.resolved[index] || note.lane != lane {
                continue;
            }
            let error_ms = time_ms - note.time_ms;
            if self.windows.judge_error(error_ms).is_none() {
                continue;
            }
            if best.map_or(true, |(_, best_error)| error_ms.abs() < best_error.abs()) {
                best = Some((index, error_ms));
            }
        }
        let (note_index, error_ms) = best?;
        let judgement = self.windows.judge_error(error_ms)?;
        self.resolved[note_index] = true;
        self.state.apply(judgement);
        Some(HitResult {
            note_index,
            judgement,
            error_ms,
        })
    }

    /// Resolve every note whose miss deadline has passed by `time_ms`.
    /// Returns how many notes were newly missed.
    pub fn sweep_misses(&mut self, time_ms: i64) -> usize {
        let mut missed = 0;
        for index in 0..self.notes.len() {
            if !self.resolved[index] && time_ms > self.windows.miss_deadline(&self.notes[index]) {
                self.resolved[index] = true;
                self.state.apply(Judgement::Miss);
                missed += 1;
            }
        }
        missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart() -> Chart {
        Chart::new(
            vec![
                Note { lane: 0, time_ms: 1_000 },
                Note { lane: 1, time_ms: 1_500 },
                Note { lane: 0, time_ms: 2_000 },
            ],
            TimingWindows::default(),
        )
    }

    #[test]
    fn windows_are_inclusive_and_signed() {
        let windows = TimingWindows::default();
        assert_eq!(windows.judge_error(-40), Some(Judgement::Perfect));
        assert_eq!(windows.judge_error(41), Some(Judgement::Great));
        assert_eq!(windows.judge_error(-120), Some(Judgement::Good));
        assert_eq!(windows.judge_error(121), None);
    }

    #[test]
    fn hit_consumes_nearest_note_on_the_lane() {
        let mut chart = chart();
        let hit = chart.hit(0, 1_030).expect("note in range");
        assert_eq!(hit.judgement, Judgement::Perfect);
        assert_eq!(hit.error_ms, 30);
        // The same note cannot be hit twice, and the far note is out of range.
        assert_eq!(chart.hit(0, 1_030), None);
        assert_eq!(chart.state.combo, 1);
    }

    #[test]
    fn empty_hit_is_ignored_not_a_miss() {
        let mut chart = chart();
        assert_eq!(chart.hit(3, 1_000), None);
        assert_eq!(chart.state, ScoreState::default());
    }

    #[test]
    fn unhit_notes_miss_after_the_deadline_and_break_combo() {
        let mut chart = chart();
        chart.hit(0, 1_000);
        assert_eq!(chart.sweep_misses(1_620), 0, "deadline is 1500 + 120");
        assert_eq!(chart.sweep_misses(1_621), 1);
        assert_eq!(chart.state.miss, 1);
        assert_eq!(chart.state.combo, 0);
        assert_eq!(chart.state.max_combo, 1);
    }

    #[test]
    fn full_play_scores_and_finishes() {
        let mut chart = chart();
        chart.hit(0, 990); // Perfect, 10ms early
        chart.hit(1, 1_560); // Great, 60ms late
        chart.sweep_misses(3_000); // last note missed
        assert!(chart.is_finished());
        assert_eq!(chart.state.score, 500);
        assert_eq!(chart.state.max_combo, 2);
    }
}
