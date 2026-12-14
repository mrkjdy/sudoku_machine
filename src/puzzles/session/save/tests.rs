use serde_json::{json, Value};

use super::*;

// A fixed board with a seed that generates different givens today.
const CLASSIC_V1: &str = r#"{
    "version": "1",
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

    let restored = GameSession::from_save_json(&session.to_save_json().unwrap()).unwrap();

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
    let mut session = GameSession::from_save_json(CLASSIC_V1).unwrap();
    let generated = GameSession::from_seed(PuzzleType::Classic, session.seed().into());
    assert_ne!(
        session.definition().unwrap().givens(),
        generated.definition().unwrap().givens()
    );
    assert_eq!(session.value(0, 1), Some(3));
    assert_eq!(session.value(0, 2), Some(5));
    assert_eq!(session.value(8, 0), Some(3));
    assert_eq!(session.elapsed(), Duration::new(12, 345_678_901));
    let mut saved: Value = serde_json::from_str(&session.to_save_json().unwrap()).unwrap();
    let playthrough_id = saved.as_object_mut().unwrap().remove("playthrough_id");
    assert_eq!(playthrough_id, Some(json!(session.playthrough_id())));
    assert_eq!(saved, serde_json::from_str::<Value>(CLASSIC_V1).unwrap());
    assert_eq!(
        session.playthrough_id(),
        GameSession::from_save_json(CLASSIC_V1)
            .unwrap()
            .playthrough_id()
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
        assert!(matches!(
            GameSession::from_save_json(json),
            Err(SessionSaveError::Json(_))
        ));
    }

    for (field, value) in [
        ("/version", json!("2")),
        ("/puzzle/variant", json!("knight")),
        ("/puzzle/givens/0", json!([1, 2])),
        ("/puzzle/entries", json!([])),
        ("/elapsed/secs", json!(-1)),
    ] {
        let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
        *record.pointer_mut(field).unwrap() = value;
        assert!(
            matches!(
                GameSession::from_save_json(&record.to_string()),
                Err(SessionSaveError::Json(_))
            ),
            "accepted invalid {field}"
        );
    }
}

#[test]
fn rejects_invalid_givens_and_entries() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    for digit in [5, 10] {
        record["puzzle"]["givens"][0][1] = json!(digit);
        assert!(matches!(
            GameSession::from_save_json(&record.to_string()),
            Err(SessionSaveError::InvalidGivens(_))
        ));
    }
    record["puzzle"]["givens"][0][1] = json!(3);

    for (col, digit) in [(0, 5), (2, 0), (2, 10)] {
        record["puzzle"]["entries"][0][col] = json!(digit);
        assert!(
            matches!(GameSession::from_save_json(&record.to_string()), Err(SessionSaveError::InvalidEntry { row: 0, col: actual_col, digit: actual_digit }) if actual_col == col && actual_digit == digit)
        );
        record["puzzle"]["entries"][0][col] = Value::Null;
    }
}

#[test]
fn rejects_consistent_givens_with_no_solution() {
    let mut record: Value = serde_json::from_str(CLASSIC_V1).unwrap();
    record["puzzle"]["givens"][0][3] = json!(2);

    assert!(matches!(
        GameSession::from_save_json(&record.to_string()),
        Err(SessionSaveError::InvalidGivens(PuzzleError::NoSolution))
    ));
}

#[test]
fn advancing_restored_time_cannot_overflow() {
    let mut session = GameSession::from_save_json(CLASSIC_V1).unwrap();
    session.advance_time(Duration::MAX - session.elapsed());
    let mut restored = GameSession::from_save_json(&session.to_save_json().unwrap()).unwrap();

    restored.advance_time(Duration::from_secs(1));

    assert_eq!(restored.elapsed(), Duration::MAX);
}

#[cfg(debug_assertions)]
#[test]
fn cannot_save_an_unplayable_session() {
    let session = GameSession::from_seed(PuzzleType::Knight, "test".into());
    assert!(matches!(
        session.to_save_json(),
        Err(SessionSaveError::UnsupportedPuzzleType(PuzzleType::Knight))
    ));
}
