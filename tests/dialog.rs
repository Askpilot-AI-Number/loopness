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

/// SC140 of `docs/scenarios/messaging.md`: the frame of the log popup.
#[test]
fn sc140_the_frame_of_the_log_popup() {
    use loopness::ui::dialog::{CLOSE, LogView};

    let entries: Vec<(String, String)> = (1..=30)
        .map(|line| {
            let text = if line == 2 {
                format!("line 2 {}", "word ".repeat(40))
            } else {
                format!("line {line}")
            };
            (format!("2026-12-11 10:{line:02}:00"), text)
        })
        .collect();
    let mut view = LogView::new(entries);
    let (width, height) = (80, 20);
    let plain =
        |frame: &Frame| -> Vec<String> { frame.rows.iter().map(|row| strip(row)).collect() };

    // The view starts at the bottom: the newest line, and no dotted line under it.
    let frame = view.frame(width, height);
    assert_eq!(frame.rows.len(), height);
    let rows = plain(&frame);
    assert!(
        rows.iter().any(|row| row.contains("LOOP LOG · 30 lines")),
        "{rows:#?}"
    );
    let newest = rows
        .iter()
        .position(|row| row.contains("line 30"))
        .expect("the newest line");
    assert!(
        rows[newest].contains("2026-12-11 10:30:00"),
        "{}",
        rows[newest]
    );
    assert!(!rows[newest + 1].contains('┈'));
    assert!(
        rows[newest - 1].contains('┈'),
        "a dotted line between 2 lines"
    );
    // The bar: the log is longer than the view, and the thumb is at the bottom.
    assert!(rows.iter().any(|row| row.ends_with('█')), "{rows:#?}");
    assert!(rows.iter().any(|row| row.ends_with('│')), "{rows:#?}");

    // Home: the first line, and its long text continues on the next row with no time.
    view.answer(b"\x1b[H", &frame.areas);
    let rows = plain(&view.frame(width, height));
    let first = rows
        .iter()
        .position(|row| row.contains("line 2 word"))
        .expect("line 2");
    assert!(
        rows[first + 1].trim_start().starts_with("word"),
        "{}",
        rows[first + 1]
    );
    assert!(!rows[first + 1].contains("2026-"), "{}", rows[first + 1]);
    assert!(
        rows.iter().any(|row| row.contains("10:01:00  line 1")),
        "{rows:#?}"
    );
    // Page Down, the wheel and the arrow keys move the view; End goes to the bottom.
    for (input, moves) in [
        (&b"\x1b[6~"[..], true),
        (&b"\x1b[<65;5;5M"[..], true),
        (&b"\x1b[B"[..], true),
        (&b"\x1bOA"[..], true),
    ] {
        let before = view.first_row();
        view.answer(input, &frame.areas);
        view.frame(width, height);
        assert_eq!(view.first_row() != before, moves, "{input:?}");
    }
    view.answer(b"\x1b[F", &frame.areas);
    let rows = plain(&view.frame(width, height));
    assert!(rows.iter().any(|row| row.contains("line 30")));

    // Enter and a press on Close close the popup. Escape and other keys do not.
    let frame = view.frame(width, height);
    assert_eq!(view.answer(b"\r", &frame.areas).0, Some(CLOSE));
    assert_eq!(
        view.answer(&press(&frame, CLOSE), &frame.areas).0,
        Some(CLOSE)
    );
    for input in [&b"\x1b\x1b"[..], b"q", b"\x03"] {
        assert_eq!(view.answer(input, &frame.areas).0, None, "{input:?}");
    }

    // A word that is longer than the text column continues on the next row.
    let word = "x".repeat(120);
    let mut long = LogView::new(vec![(
        "2026-12-11 10:00:00".to_string(),
        format!("path {word} end"),
    )]);
    let rows = plain(&long.frame(width, height));
    let count: usize = rows.iter().map(|row| row.matches('x').count()).sum();
    assert_eq!(count, 120, "{rows:#?}");

    // A short log has no bar, and an empty log says so.
    let mut short = LogView::new(vec![(
        "2026-12-11 10:00:00".to_string(),
        "only".to_string(),
    )]);
    let rows = plain(&short.frame(width, height));
    assert!(
        !rows
            .iter()
            .any(|row| row.ends_with('█') || row.ends_with('│')),
        "{rows:#?}"
    );
    let mut empty = LogView::new(Vec::new());
    assert!(
        plain(&empty.frame(width, height))
            .iter()
            .any(|row| row.contains("no lines yet"))
    );
}

/// The text of a row with no escape sequences.
fn strip(row: &str) -> String {
    let mut text = String::new();
    let mut chars = row.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            text.push(c);
        }
    }
    text.trim_end().to_string()
}
