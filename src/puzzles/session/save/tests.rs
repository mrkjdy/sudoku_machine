use serde_json::{json, Value};

use super::*;

// A fixed board with a seed that generates different givens today.
const CLASSIC_V1: &str = r#"{
    "updated_at_ms": 1700000000000,
    "session": {
        "version": "1",
        "playthrough_id": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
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
            ]
        }
    }
}"#;

#[test]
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

    let save = SavedPlaythrough::new(&session, 42).unwrap();
    let saved: SavedPlaythrough =
        serde_json::from_str(&serde_json::to_string(&save).unwrap()).unwrap();
    let restored = saved.restore().unwrap();

    assert_eq!(saved.updated_at_ms(), 42);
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

#[test]
fn restores_the_v1_board_even_when_its_seed_generates_a_different_board() {
    let save: SavedPlaythrough = serde_json::from_str(CLASSIC_V1).unwrap();
    let mut session = save.restore().unwrap();
    let generated = GameSession::from_seed(PuzzleType::Classic, session.seed().into());
    assert_ne!(
        session.definition().unwrap().givens(),
        generated.definition().unwrap().givens()
    );
    assert_eq!(session.value(0, 1), Some(3));
    assert_eq!(session.value(0, 2), Some(5));
    assert_eq!(session.value(8, 0), Some(3));
    assert_eq!(session.elapsed(), Duration::new(12, 345_678_901));
    let saved = SavedPlaythrough::new(&session, save.updated_at_ms()).unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::from_str::<Value>(CLASSIC_V1).unwrap()
    );

    assert!(!session.set_entry(0, 1, None));
    assert!(session.set_entry(0, 2, None));
    session.advance_time(Duration::from_secs(1));
    assert_eq!(session.value(0, 2), None);
    assert_eq!(session.elapsed(), Duration::new(13, 345_678_901));
}

#[test]
fn rejects_missing_malformed_and_unsupported_records() {
    for json in ["", "null", "{", "{}"] {
        assert!(serde_json::from_str::<SavedPlaythrough>(json).is_err());
    }

    for (field, value) in [
        ("/updated_at_ms", json!(-1)),
        ("/session/playthrough_id", Value::Null),
        ("/session/version", json!("2")),
        ("/session/puzzle/variant", json!("knight")),
        ("/session/puzzle/givens/0", json!([1, 2])),
        ("/session/puzzle/entries", json!([])),
        ("/session/elapsed/secs", json!(-1)),
    ] {
        let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
        *record.pointer_mut(field).unwrap() = value;
        assert!(
            serde_json::from_value::<SavedPlaythrough>(record).is_err(),
            "accepted invalid {field}"
        );
    }
}

#[test]
fn rejects_the_development_save_formats() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    assert!(serde_json::from_value::<SavedPlaythrough>(record["session"].clone()).is_err());

    let fields = record.as_object_mut().unwrap();
    let timestamp = fields.remove("updated_at_ms").unwrap();
    fields.insert("archived_at_ms".to_owned(), timestamp);
    assert!(serde_json::from_value::<SavedPlaythrough>(record).is_err());
}

#[test]
fn rejects_invalid_givens_and_entries() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    for digit in [5, 10] {
        record["session"]["puzzle"]["givens"][0][1] = json!(digit);
        let saved: SavedPlaythrough = serde_json::from_value(record.clone()).unwrap();
        assert!(matches!(
            saved.restore(),
            Err(SessionSaveError::InvalidGivens(_))
        ));
    }
    record["session"]["puzzle"]["givens"][0][1] = json!(3);

    for (col, digit) in [(0, 5), (2, 0), (2, 10)] {
        record["session"]["puzzle"]["entries"][0][col] = json!(digit);
        let saved: SavedPlaythrough = serde_json::from_value(record.clone()).unwrap();
        assert!(
            matches!(saved.restore(), Err(SessionSaveError::InvalidEntry { row: 0, col: actual_col, digit: actual_digit }) if actual_col == col && actual_digit == digit)
        );
        record["session"]["puzzle"]["entries"][0][col] = Value::Null;
    }
}

#[test]
fn rejects_consistent_givens_with_no_solution() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    record["session"]["puzzle"]["givens"][0][3] = json!(2);
    let saved: SavedPlaythrough = serde_json::from_value(record).unwrap();

    assert!(matches!(
        saved.restore(),
        Err(SessionSaveError::InvalidGivens(PuzzleError::NoSolution))
    ));
}

#[test]
fn advancing_restored_time_cannot_overflow() {
    let save: SavedPlaythrough = serde_json::from_str(CLASSIC_V1).unwrap();
    let mut session = save.restore().unwrap();
    session.advance_time(Duration::MAX - session.elapsed());
    let saved = SavedPlaythrough::new(&session, save.updated_at_ms()).unwrap();
    let mut restored = saved.restore().unwrap();

    restored.advance_time(Duration::from_secs(1));

    assert_eq!(restored.elapsed(), Duration::MAX);
}

#[cfg(debug_assertions)]
#[test]
fn cannot_save_an_unplayable_session() {
    let session = GameSession::from_seed(PuzzleType::Knight, "test".into());
    assert!(matches!(
        SavedPlaythrough::new(&session, 42),
        Err(SessionSaveError::UnsupportedPuzzleType(PuzzleType::Knight))
    ));
}
