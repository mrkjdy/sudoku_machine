use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{
    BitSet16, ClassicCandidates, ClassicDefinition, ClassicRules, GameSession, Grid, PlaythroughId,
    PuzzleType, NUM_ROWS,
};

#[derive(Serialize, Deserialize)]
pub(crate) struct PlaythroughRecord {
    version: RecordVersion,
    playthrough_id: PlaythroughId,
    created_at_ms: u64,
    last_played_at_ms: u64,
    saved_at_ms: u64,
    seed: String,
    elapsed: Duration,
    puzzle: SavedPuzzle,
}

#[derive(Serialize, Deserialize)]
enum RecordVersion {
    #[serde(rename = "1")]
    V1,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "variant", rename_all = "snake_case")]
enum SavedPuzzle {
    Classic {
        givens: Grid<NUM_ROWS, NUM_ROWS>,
        entries: Grid<NUM_ROWS, NUM_ROWS>,
        candidates: ClassicCandidates,
    },
}

pub(crate) struct SavedPlaythrough {
    pub(crate) session: GameSession,
    pub(crate) saved_at_ms: u64,
}

impl PlaythroughRecord {
    pub(crate) fn capture(session: &GameSession, saved_at_ms: u64) -> Option<Self> {
        Some(Self {
            version: RecordVersion::V1,
            playthrough_id: session.playthrough_id(),
            created_at_ms: session.created_at_ms(),
            last_played_at_ms: session.last_played_at_ms(),
            saved_at_ms,
            seed: session.seed().to_owned(),
            elapsed: session.elapsed(),
            puzzle: SavedPuzzle::Classic {
                givens: *session.definition()?.givens(),
                entries: *session.entries(),
                candidates: *session.candidates(),
            },
        })
    }

    pub(crate) fn id(&self) -> PlaythroughId {
        self.playthrough_id
    }

    pub(crate) fn matches(&self, session: &GameSession, playing: bool) -> bool {
        let SavedPuzzle::Classic {
            entries,
            candidates,
            ..
        } = &self.puzzle;
        let elapsed = session.elapsed();
        // The clues, seed and creation timestamp are fixed for a playthrough.
        // Last played advances with elapsed time and follows the same save cadence.
        self.id() == session.playthrough_id()
            && entries == session.entries()
            && candidates == session.candidates()
            && (self.elapsed == elapsed
                || (playing
                    && self.elapsed < elapsed
                    && self.elapsed.as_secs() == elapsed.as_secs()))
    }

    pub(crate) fn restore(self) -> Option<SavedPlaythrough> {
        let SavedPuzzle::Classic {
            givens,
            entries,
            candidates,
        } = self.puzzle;
        let classic = ClassicDefinition::new(givens, ClassicRules).ok()?;
        if classic.count_solutions_bounded(1) == 0 {
            return None;
        }
        let allowed = BitSet16::from(classic.digits());
        let mut session = GameSession {
            playthrough_id: self.playthrough_id,
            created_at_ms: self.created_at_ms,
            last_played_at_ms: self.last_played_at_ms,
            puzzle_type: PuzzleType::Classic,
            seed: self.seed,
            classic: Some(classic),
            entries: Grid::default(),
            candidates: ClassicCandidates::default(),
            elapsed: self.elapsed,
        };
        for (row, values) in entries.into_iter().enumerate() {
            for (col, value) in values.into_iter().enumerate() {
                if value.is_some() && !session.set_entry(row, col, value) {
                    return None;
                }
                let marks = candidates[row][col];
                if !marks.is_empty()
                    && (session.value(row, col).is_some() || marks.intersection(&allowed) != marks)
                {
                    return None;
                }
            }
        }
        session.candidates = candidates;
        Some(SavedPlaythrough {
            session,
            saved_at_ms: self.saved_at_ms,
        })
    }
}

#[cfg(test)]
mod tests;
