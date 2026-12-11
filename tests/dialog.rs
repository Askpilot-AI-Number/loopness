//! SC127 of `docs/scenarios/buttons.md`: the frames of the popups. No tmux, so each system runs it.

use loopness::ui::dialog::{
    Area, CANCEL, CHOICE, Frame, MapColumn, MapItem, MoveMap, NO, OK, Popup, YES,
};

/// A press of the left mouse button in the middle of the area of `answer`.
fn press(frame: &Frame, answer: i32) -> Vec<u8> {
    let (_, (left, right, top, _)) = frame
        .areas
        .iter()
        .find(|(code, _)| *code == answer)
        .unwrap_or_else(|| panic!("no area for {answer}: {:?}", frame.areas));
    format!("\x1b[<0;{};{top}M", (left + right) / 2).into_bytes()
}

fn inside(area: &Area, width: usize, height: usize) -> bool {
    let (left, right, top, bottom) = *area;
    left >= 1 && left <= right && right <= width && top >= 1 && top <= bottom && bottom <= height
}

fn map() -> Popup {
    let item = |label: &str, choice: Option<usize>, own: bool| MapItem {
        label: label.to_string(),
        choice,
        own,
    };
    Popup::Move(MoveMap {
        pane: "api".to_string(),
        columns: vec![
            MapColumn {
                items: vec![item("architect", None, false)],
                bottom: Some(0),
            },
            MapColumn {
                items: vec![item("api", None, true), item("web", Some(1), false)],
                bottom: Some(2),
            },
        ],
        new_column: Some(3),
    })
}

#[test]
fn sc127_the_frames_of_the_popups() {
    let question = Popup::Question {
        question: "Close api?".to_string(),
        detail: String::new(),
    };
    let refusal = Popup::Refusal {
        title: "Minimize is not permitted".to_string(),
        reason: "The pane of api is the only pane in its column.".to_string(),
    };
    let map = map();

    // The rows fit the size, and each button has its area in the popup.
    for (popup, answers) in [
        (&question, vec![YES, NO]),
        (&refusal, vec![OK]),
        (
            &map,
            vec![CHOICE, CHOICE + 1, CHOICE + 2, CHOICE + 3, CANCEL],
        ),
    ] {
        let (width, height) = popup.size();
        for (width, height) in [
            (width, height),
            (width, height - 2),
            (width + 10, height + 5),
        ] {
            let frame = popup.frame(width, height);
            assert_eq!(frame.rows.len(), height, "{popup:?}");
            for (answer, area) in &frame.areas {
                assert!(
                    inside(area, width, height),
                    "{answer}: {area:?} in {width}x{height}"
                );
            }
            // With fewer rows, the body loses its last rows, and the footer stays.
            let codes: Vec<i32> = frame.areas.iter().map(|(code, _)| *code).collect();
            let footer = answers
                .iter()
                .filter(|answer| **answer < CHOICE || **answer >= YES);
            let wanted: Vec<&i32> = if height < popup.size().1 {
                footer.collect()
            } else {
                answers.iter().collect()
            };
            for answer in wanted {
                assert!(
                    codes.contains(answer),
                    "no area for {answer} in {width}x{height}"
                );
            }
        }
    }
    let frame = question.frame(question.size().0, question.size().1);
    assert!(frame.rows.iter().any(|row| row.contains("Close api?")));

    // A press in an area gives the answer of the area.
    for (popup, answers) in [
        (&question, vec![YES, NO]),
        (&refusal, vec![OK]),
        (&map, vec![CHOICE, CHOICE + 1, CHOICE + 3, CANCEL]),
    ] {
        let frame = popup.frame(popup.size().0, popup.size().1);
        for answer in answers {
            assert_eq!(
                popup.answer(&press(&frame, answer), &frame.areas).0,
                Some(answer)
            );
        }
    }

    // The keys: y and n for a question, Enter and o for a refusal. The move map has no keys.
    let frame = question.frame(question.size().0, question.size().1);
    assert_eq!(question.answer(b"y", &frame.areas).0, Some(YES));
    assert_eq!(question.answer(b"N", &frame.areas).0, Some(NO));
    let frame = refusal.frame(refusal.size().0, refusal.size().1);
    assert_eq!(refusal.answer(b"\r", &frame.areas).0, Some(OK));
    assert_eq!(refusal.answer(b"o", &frame.areas).0, Some(OK));
    assert_eq!(refusal.answer(b"y", &frame.areas).0, None);
    let frame = map.frame(map.size().0, map.size().1);
    assert_eq!(map.answer(b"y\r", &frame.areas).0, None);

    // Escape, C-c, an arrow key, a release and a press out of the areas give no answer.
    let frame = question.frame(question.size().0, question.size().1);
    let release = String::from_utf8(press(&frame, YES))
        .unwrap()
        .replace('M', "m");
    for input in [
        b"\x1b\x1b".to_vec(),
        b"\x03".to_vec(),
        b"\x1b[A".to_vec(),
        release.into_bytes(),
        b"\x1b[<0;1;1M".to_vec(),
        b"\x1b[<2;5;5M".to_vec(),
    ] {
        assert_eq!(question.answer(&input, &frame.areas).0, None, "{input:?}");
    }
    // The start of a mouse event waits for the rest of it.
    let event = press(&frame, YES);
    let (answer, rest) = question.answer(&event[..4], &frame.areas);
    assert_eq!((answer, rest.as_slice()), (None, &event[..4]));
    let mut joined = rest;
    joined.extend_from_slice(&event[4..]);
    assert_eq!(question.answer(&joined, &frame.areas).0, Some(YES));
}
