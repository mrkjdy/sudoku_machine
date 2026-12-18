use serde_json::{json, Value};

use super::*;

// A fixed board with a seed that generates different givens today.
const CLASSIC_V1: &str = r#"{
    "version": "1",
    "playthrough_id": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    "created_at_ms": 10,
    "last_played_at_ms": 15,
    "saved_at_ms": 20,
    "seed": "test",
    "elapsed": {"secs": 12, "nanos": 345678901},
    "puzzle": {
        "variant": "classic",
        "givens": [
            [5, 3, null, null, 7, null, null, null, null],
            [6, null, null, 1, 9, 5, null, null, null],
            [null, 9, 8, null, null, null, null, 6, null],
            [8, null, null, null, 6, null, null, null, 3],
            [4, null, null, 8, null, 3, null, null, 1],
            [7, null, null, null, 2, null, null, null, 6],
            [null, 6, null, null, null, null, 2, 8, null],
            [null, null, null, 4, 1, 9, null, null, 5],
            [null, null, null, null, 8, null, null, 7, 9]
        ],
        "entries": [
            [null, null, 5, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [null, null, null, null, null, null, null, null, null],
            [3, null, null, null, null, null, null, null, null]
        ],
        "candidates": [
            [0, 0, 0, 10, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0]
        ]
    }
}"#;

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn classic_save_round_trips() {
    let mut session = GameSession::from_seed(PuzzleType::Classic, "café 🧩".into());
    let givens = session.definition().unwrap().givens();
    let (row, col) = givens
        .iter()
        .enumerate()
        .find_map(|(row, values)| {
            values
                .iter()
                .position(Option::is_none)
                .map(|col| (row, col))
        })
        .unwrap();
    assert!(session.set_entry(row, col, Some(7)));
    session.advance_time(Duration::new(123, 456_789_012));

    let record = capture(&session, 20);
    let saved = restore(&record).unwrap();
    assert_eq!(saved.saved_at_ms, 20);
    let restored = saved.session;
    assert_eq!(restored.created_at_ms(), session.created_at_ms());
    assert_eq!(restored.last_played_at_ms(), session.last_played_at_ms());

    assert_eq!(restored.playthrough_id(), session.playthrough_id());
    assert_eq!(restored.puzzle_type(), session.puzzle_type());
    assert_eq!(restored.seed(), session.seed());
    assert_eq!(
        restored.definition().unwrap().givens(),
        session.definition().unwrap().givens()
    );
    assert_eq!(restored.entries(), session.entries());
    assert_eq!(restored.elapsed(), session.elapsed());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn restores_the_v1_board_even_when_its_seed_generates_a_different_board() {
    let mut session = restore(CLASSIC_V1).unwrap().session;
    let generated = GameSession::from_seed(PuzzleType::Classic, session.seed().into());
    assert_ne!(
        session.definition().unwrap().givens(),
        generated.definition().unwrap().givens()
    );
    assert_eq!(session.value(0, 1), Some(3));
    assert_eq!(session.value(0, 2), Some(5));
    assert_eq!(session.value(8, 0), Some(3));
    assert_eq!(
        session.candidates()[0][3].iter().collect::<Vec<_>>(),
        [2, 4]
    );
    assert_eq!(session.elapsed(), Duration::new(12, 345_678_901));
    assert_eq!(session.created_at_ms(), 10);
    assert_eq!(session.last_played_at_ms(), 15);
    assert_eq!(
        serde_json::from_str::<Value>(&capture(&session, 20)).unwrap(),
        serde_json::from_str::<Value>(CLASSIC_V1).unwrap()
    );

    let retry = session.retry();
    assert_ne!(retry.playthrough_id(), session.playthrough_id());
    assert_ne!(retry.created_at_ms(), session.created_at_ms());
    assert_eq!(retry.last_played_at_ms(), retry.created_at_ms());
    assert_eq!(retry.seed(), session.seed());
    assert_eq!(
        retry.definition().unwrap().givens(),
        session.definition().unwrap().givens()
    );
    assert!(retry.entries().iter().flatten().all(Option::is_none));
    assert_eq!(*retry.candidates(), ClassicCandidates::default());
    assert_eq!(retry.elapsed(), Duration::ZERO);
    assert_eq!(session.value(0, 2), Some(5));

    assert!(!session.set_entry(0, 1, None));
    assert!(session.set_entry(0, 2, None));
    session.advance_time(Duration::ZERO);
    assert_eq!(session.last_played_at_ms(), 15);
    session.advance_time(Duration::from_secs(1));
    assert_eq!(session.created_at_ms(), 10);
    assert!(session.last_played_at_ms() > 15);
    assert_eq!(session.value(0, 2), None);
    assert_eq!(session.elapsed(), Duration::new(13, 345_678_901));
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn rejects_missing_malformed_and_unsupported_records() {
    for json in ["", "null", "{", "{}"] {
        assert!(restore(json).is_none());
    }

    for (field, value) in [
        ("/version", json!("2")),
        ("/last_played_at_ms", json!(null)),
        ("/puzzle/variant", json!("knight")),
        ("/puzzle/givens/0", json!([1, 2])),
        ("/puzzle/entries", json!([])),
        ("/elapsed/secs", json!(-1)),
    ] {
        let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
        *record.pointer_mut(field).unwrap() = value;
        assert!(
            restore(&record.to_string()).is_none(),
            "accepted invalid {field}"
        );
    }

    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    record.as_object_mut().unwrap().remove("last_played_at_ms");
    assert!(restore(&record.to_string()).is_none());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn v1_requires_candidates_on_empty_cells_in_the_classic_digit_range() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    for (col, marks) in [(0, 1), (2, 1), (3, 512)] {
        record["puzzle"]["candidates"][0][col] = json!(marks);
        assert!(restore(&record.to_string()).is_none());
        record["puzzle"]["candidates"][0][col] = json!(0);
    }

    record["puzzle"]
        .as_object_mut()
        .unwrap()
        .remove("candidates");
    assert!(restore(&record.to_string()).is_none());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn a_candidate_edit_is_a_save_change_even_with_the_same_number_of_marks() {
    let mut session = restore(CLASSIC_V1).unwrap().session;
    let record = PlaythroughRecord::capture(&session, 20).unwrap();
    assert!(record.matches(&session, true));
    assert!(session.edit_candidates(0, 3, Some(2)));
    assert!(session.edit_candidates(0, 3, Some(3)));
    assert!(!record.matches(&session, true));
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn rejects_invalid_givens_and_entries() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    for digit in [5, 10] {
        record["puzzle"]["givens"][0][1] = json!(digit);
        assert!(restore(&record.to_string()).is_none());
    }
    record["puzzle"]["givens"][0][1] = json!(3);

    for (col, digit) in [(0, 5), (2, 0), (2, 10)] {
        record["puzzle"]["entries"][0][col] = json!(digit);
        assert!(restore(&record.to_string()).is_none());
        record["puzzle"]["entries"][0][col] = Value::Null;
    }
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn rejects_consistent_givens_with_no_solution() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    record["puzzle"]["givens"][0][3] = json!(2);

    assert!(restore(&record.to_string()).is_none());
}

#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn advancing_restored_time_cannot_overflow() {
    let mut session = restore(CLASSIC_V1).unwrap().session;
    session.advance_time(Duration::MAX - session.elapsed());
    let mut restored = restore(&capture(&session, 20)).unwrap().session;

    restored.advance_time(Duration::from_secs(1));

    assert_eq!(restored.elapsed(), Duration::MAX);
}

#[cfg(debug_assertions)]
#[cfg_attr(not(target_family = "wasm"), test)]
#[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
fn cannot_save_an_unplayable_session() {
    let session = GameSession::from_seed(PuzzleType::Knight, "test".into());
    assert!(PlaythroughRecord::capture(&session, 20).is_none());
}

fn capture(session: &GameSession, saved_at_ms: u64) -> String {
    serde_json::to_string(&PlaythroughRecord::capture(session, saved_at_ms).unwrap()).unwrap()
}

fn restore(json: &str) -> Option<SavedPlaythrough> {
    serde_json::from_str::<PlaythroughRecord>(json)
        .ok()?
        .restore()
}
