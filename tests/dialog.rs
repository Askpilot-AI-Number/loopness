//! SC127 of `docs/scenarios/buttons.md` and more: the frames and the answers of the popups. They need
//! no tmux, so each system runs them, but SC341 runs the popup program with a tmux server.

mod common;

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
        for (width, height) in [(width, height), (width + 10, height + 5)] {
            let frame = popup.frame(width, height);
            assert_eq!(frame.rows.len(), height, "{popup:?}");
            for (answer, area) in &frame.areas {
                assert!(
                    inside(area, width, height),
                    "{answer}: {area:?} in {width}x{height}"
                );
            }
            let codes: Vec<i32> = frame.areas.iter().map(|(code, _)| *code).collect();
            for answer in &answers {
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

    // The exact sizes. The question: 1 empty row, its line, 1 empty row and the 4 rows of the
    // footer. A detail adds 1 empty row and its line. The refusal: the 3 rows of the heading, 2
    // empty rows, its reason, 1 empty row and the footer.
    let detail = Popup::Question {
        question: "Close api?".to_string(),
        detail: "The pane stops.".to_string(),
    };
    assert_eq!(question.size(), (64, 7));
    assert_eq!(detail.size(), (64, 9));
    assert_eq!(refusal.size(), (64, 11));
    // The move map: 3 columns of 22 cells, 2 spaces between them, and 2 cells at each side. The
    // tallest column has 3 places, with 1 empty row between 2 places.
    assert_eq!(map.size(), (74, 17));
    assert_eq!(wide_map().size(), (98, 17));

    // A title is in the middle of its row.
    let frame = question.frame(64, 7);
    assert_eq!(
        strip(&frame.rows[1]),
        format!("{}Close api?", " ".repeat(27))
    );
    let frame = refusal.frame(64, 11);
    assert_eq!(
        strip(&frame.rows[1]),
        format!("{}Minimize is not permitted", " ".repeat(19))
    );
    // Each button has its exact area. Yes is 2 cells from the left edge, and No is 2 cells from
    // the right edge. Both are in the 3 rows under the first footer row.
    assert_eq!(
        question.frame(64, 7).areas,
        [(YES, (3, 16, 5, 7)), (NO, (49, 62, 5, 7))]
    );
    // The labels are in the middle of their buttons.
    assert_eq!(
        strip(&question.frame(64, 7).rows[5]),
        format!("       Yes{}      No", " ".repeat(38))
    );

    // The move map: each place has its exact area, and each column its exact cells.
    let frame = map.frame(74, 17);
    assert_eq!(
        frame.areas,
        [
            (CHOICE + 3, (51, 72, 8, 8)),
            (CHOICE, (3, 24, 10, 10)),
            (CHOICE + 1, (27, 48, 10, 10)),
            (CHOICE + 2, (27, 48, 12, 12)),
            (CANCEL, (59, 72, 15, 17)),
        ]
    );
    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    let cells = |text: &str| {
        let space = 22 - text.len();
        format!(
            "{}{text}{}",
            " ".repeat(space / 2),
            " ".repeat(space - space / 2)
        )
    };
    // The test drops the spaces at the end of a row.
    let line = |a: &str, b: &str, c: &str| {
        format!("  {}  {}  {}", cells(a), cells(b), cells(c))
            .trim_end()
            .to_string()
    };
    assert_eq!(
        plain[5],
        format!(
            "    {}",
            "Click a pane to switch with it. Click a + place to move api there."
        )
    );
    assert_eq!(
        plain[7..13],
        [
            line("architect", "api", "+ new column"),
            line("", "", ""),
            line("+ bottom", "web", ""),
            line("", "", ""),
            line("", "+ bottom", ""),
            String::new(),
        ]
    );
    // In a narrower popup, each column has fewer cells: 4 columns in 81 cells have 17 cells each.
    assert_eq!(
        wide_map().frame(81, 17).areas,
        [
            (CHOICE + 4, (42, 58, 8, 8)),
            (CHOICE + 3, (61, 77, 8, 8)),
            (CHOICE, (4, 20, 10, 10)),
            (CHOICE + 1, (23, 39, 10, 10)),
            (CHOICE + 2, (23, 39, 12, 12)),
            (CANCEL, (66, 79, 15, 17)),
        ]
    );
}

fn needs_you(panes: &[&str]) -> Popup {
    Popup::NeedsYou {
        panes: panes.iter().map(|pane| pane.to_string()).collect(),
    }
}

#[test]
fn sc541_the_frame_of_the_popup_of_the_icon() {
    let popup = needs_you(&["api", "codereview-api", "codereview-api · tests"]);

    // The 3 rows of the heading, 2 empty rows, 3 panes, 1 empty row and the 4 rows of the footer.
    assert_eq!(popup.size(), (64, 13));
    let frame = popup.frame(64, 13);
    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    assert_eq!(plain[1], format!("{}NEEDS YOU  3", " ".repeat(26)));
    assert_eq!(
        plain[5..9],
        [
            "   api",
            "   codereview-api",
            "   codereview-api · tests",
            ""
        ]
    );
    assert_eq!(plain[11], "      Close");
    // A row has its color from the third cell to the third last cell.
    assert!(
        frame.rows[5].contains(&format!("m api{}\x1b", " ".repeat(56))),
        "{:?}",
        frame.rows[5]
    );
    assert_eq!(
        frame.areas,
        [
            (CHOICE, (3, 62, 6, 6)),
            (CHOICE + 1, (3, 62, 7, 7)),
            (CHOICE + 2, (3, 62, 8, 8)),
            (CANCEL, (3, 16, 11, 13)),
        ]
    );
    for answer in [CHOICE, CHOICE + 1, CHOICE + 2, CANCEL] {
        assert_eq!(
            popup.answer(&press(&frame, answer), &frame.areas).0,
            Some(answer)
        );
    }
    // Escape, C-c, Enter and a press out of the rows and the button give no answer.
    for input in ["\x1b\x1b", "\x03", "\r", "\x1b[<0;2;6M", "\x1b[<0;30;9M"] {
        assert_eq!(
            popup.answer(input.as_bytes(), &frame.areas).0,
            None,
            "{input:?}"
        );
    }
    assert_eq!(popup.gone(), NO);

    // The popup gets the width of a long text, with 3 cells at each side. In a narrower popup, the
    // text loses its end.
    let long = needs_you(&[&"x".repeat(60)]);
    assert_eq!(long.size(), (66, 11));
    let row = |width: usize| strip(&long.frame(width, 11).rows[5]);
    assert_eq!(row(66), format!("   {}", "x".repeat(60)));
    assert_eq!(row(40), format!("   {}", "x".repeat(34)));
}

#[test]
fn sc543_the_frame_of_the_popup_with_no_pane() {
    let popup = needs_you(&[]);

    assert_eq!(popup.size(), (64, 11));
    let frame = popup.frame(64, 11);
    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    assert_eq!(plain[1], format!("{}NEEDS YOU  0", " ".repeat(26)));
    assert_eq!(
        plain[5],
        format!("{}No pane waits for you.", " ".repeat(21))
    );
    assert_eq!(plain[6], "");
    assert_eq!(frame.areas, [(CANCEL, (3, 16, 9, 11))]);
}

/// The move map with a third column, `worker`: with the place "+ new column", 4 columns.
fn wide_map() -> Popup {
    let Popup::Move(mut data) = map() else {
        unreachable!("map() is a move map")
    };
    data.columns.push(MapColumn {
        items: vec![MapItem {
            label: "worker".to_string(),
            choice: Some(4),
            own: false,
        }],
        bottom: None,
    });
    Popup::Move(data)
}

/// SC338 of `docs/scenarios/buttons.md`: the edges of the popups and of their keys.
#[test]
fn sc338_the_edges_of_the_popups_and_their_keys() {
    use loopness::ui::dialog::LogView;

    // A refusal with no reason has no reason rows, and a refusal with no title has 1 empty row.
    let refusal = |title: &str, reason: &str| Popup::Refusal {
        title: title.to_string(),
        reason: reason.to_string(),
    };
    let (_, short) = refusal("Not here", "").size();
    let (_, long) = refusal("Not here", "a reason").size();
    assert_eq!(long, short + 2);
    let empty = refusal("", "");
    let (width, height) = empty.size();
    assert_eq!(height, short);
    let frame = empty.frame(width, height);
    assert_eq!(frame.rows.len(), height);
    assert!(frame.areas.iter().any(|(answer, _)| *answer == OK));
    // The answer when the terminal of the popup goes away: cancel for the move map, else no.
    assert_eq!(map().gone(), CANCEL);
    assert_eq!(refusal("Not here", "").gone(), NO);
    let question = Popup::Question {
        question: "Go on?".to_string(),
        detail: String::new(),
    };
    assert_eq!(question.gone(), NO);
    // The half blocks above a button have the color of the button on the color of the footer.
    let (width, height) = question.size();
    // A report of the terminal (`ESC [0n`) gives no answer, also with its last byte `n`.
    let areas = question.frame(width, height).areas;
    assert_eq!(question.answer(b"\x1b[0n", &areas).0, None);
    // A popup that is narrower than its size: No comes after Yes, also when the right edge is
    // nearer.
    assert_eq!(
        question.frame(35, height).areas,
        [(YES, (3, 16, 5, 7)), (NO, (21, 34, 5, 7))]
    );
    // The codes of the places are 65 to 99: the place 35 would be 100, the code of Yes, so it has
    // no area.
    let last = Popup::Move(MoveMap {
        pane: "api".to_string(),
        columns: vec![MapColumn {
            items: [34, 35]
                .iter()
                .map(|choice| MapItem {
                    label: format!("pane {choice}"),
                    choice: Some(*choice),
                    own: false,
                })
                .collect(),
            bottom: None,
        }],
        new_column: None,
    });
    let codes: Vec<i32> = last
        .frame(last.size().0, last.size().1)
        .areas
        .iter()
        .map(|(code, _)| *code)
        .collect();
    assert_eq!(codes, [CHOICE + 34, CANCEL]);
    let rows = question.frame(width, height).rows;
    for color in ["255;136;0", "158;158;158"] {
        let side = format!("\x1b[38;2;{color};48;2;28;28;28m▄");
        assert!(
            rows.iter().any(|row| row.contains(&side)),
            "{color}: {rows:#?}"
        );
    }

    // The keys of the log popup in their 2 forms: `ESC [` and `ESC O`.
    let entries: Vec<(String, String)> = (1..=60)
        .map(|line| (format!("10:{line:02}"), format!("line {line}")))
        .collect();
    let mut view = LogView::new(entries);
    let frame = view.frame(80, 20);
    let last = view.first_row();
    let mut keys = |input: &[u8]| {
        let (_, rest) = view.answer(input, &frame.areas);
        (view.first_row(), rest)
    };
    // The view has 10 rows, and a page is 1 row less.
    let page = 9;
    assert_eq!(keys(b"\x1b[5~").0, last - page, "Page Up");
    assert_eq!(keys(b"\x1bOB").0, last - page + 1, "the arrow down");
    assert_eq!(keys(b"\x1bOx").0, last - page + 1, "an unknown key");
    assert_eq!(keys(b"\x1b[9~").0, last - page + 1, "an unknown sequence");
    assert_eq!(keys(b"\x1b[A").0, last - page, "the arrow up");
    assert_eq!(
        keys(b"\x1bOA").0,
        last - page - 1,
        "the arrow up with ESC O"
    );
    assert_eq!(keys(b"\x1bOH").0, 0, "Home");
    assert_eq!(keys(b"\x1b[4~").0, last, "End as a number");
    assert_eq!(keys(b"\x1b[1~").0, 0, "Home as a number");
    assert_eq!(keys(b"\x1bOF").0, last, "End");
    // The start of a sequence waits for its end.
    assert_eq!(keys(b"\x1bO"), (last, b"\x1bO".to_vec()));
}

/// SC336 of `docs/scenarios/reviewers.md`: the frame of a text file in the log popup.
#[test]
fn sc336_the_frame_of_a_text_file() {
    use loopness::ui::dialog::LogView;

    let lines: Vec<String> = [
        "# Gate: api — GREEN",
        "",
        "| check | status |",
        "| lint | pass |",
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    let mut view = LogView::text("GATE REPORT · api", lines);
    let rows: Vec<String> = view
        .frame(80, 20)
        .rows
        .iter()
        .map(|row| strip(row))
        .collect();
    assert!(
        rows.iter().any(|row| row.contains("GATE REPORT · api")),
        "{rows:#?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("LOOP LOG")),
        "{rows:#?}"
    );
    // Each line of the file in its row, with no time and no line between 2 lines.
    let first = rows
        .iter()
        .position(|row| row.contains("# Gate: api"))
        .expect("the first line");
    assert!(
        rows[first].starts_with(" # Gate: api — GREEN"),
        "{}",
        rows[first]
    );
    assert!(rows[first + 2].contains("| check | status |"), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains('┈')), "{rows:#?}");
    // A file with more lines than the view: the view starts at its first line.
    let long: Vec<String> = (1..=60).map(|line| format!("line {line}")).collect();
    let mut view = LogView::text("GATE REPORT · api", long);
    let rows: Vec<String> = view
        .frame(80, 20)
        .rows
        .iter()
        .map(|row| strip(row))
        .collect();
    // A row ends with the bar of the view.
    let shows = |line: &str| rows.iter().any(|row| row.starts_with(&format!(" {line} ")));
    assert!(shows("line 1"), "{rows:#?}");
    assert!(!shows("line 60"), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains("The file is empty.")));
    // 80 cells give 77 cells of text: a word of 77 fits in 1 row, and a word of 78 takes 2.
    let rows_of = |line: String| -> Vec<String> {
        LogView::text("T", vec![line, "end".to_string()])
            .frame(80, 20)
            .rows
            .iter()
            .map(|row| strip(row))
            .collect()
    };
    for (length, rows_of_word) in [(77, 1), (78, 2)] {
        let rows = rows_of("x".repeat(length));
        let at = rows.iter().position(|row| row.starts_with(" x")).unwrap();
        assert!(
            rows[at + rows_of_word].trim() == "end",
            "{length}: {rows:#?}"
        );
    }
    // 2 words and the space between them in 77 cells also fit in 1 row.
    let rows = rows_of(format!("{} {}", "x".repeat(38), "y".repeat(38)));
    let at = rows.iter().position(|row| row.starts_with(" x")).unwrap();
    assert_eq!(rows[at + 1].trim(), "end", "{rows:#?}");
    // An empty file: the text in 1 row, the middle row of the view.
    let mut empty = LogView::text("GATE REPORT · api", Vec::new());
    let rows: Vec<String> = empty
        .frame(80, 20)
        .rows
        .iter()
        .map(|row| strip(row))
        .collect();
    let at: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains("The file is empty."))
        .map(|(index, _)| index)
        .collect();
    // The view has 11 rows from the row 5: its middle row is 5 + 11 / 2.
    assert_eq!(at, [10], "{rows:#?}");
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

    // A low terminal: the heading loses its last rows, and Close stays at the bottom.
    let low = view.frame(width, 8);
    assert_eq!((low.rows.len(), low.areas.len()), (8, 1));
    assert_eq!(low.areas[0].1.3, 8);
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
    for input in [&b"\x1b\x1b"[..], b"q", b"\x03", b"\x1b[<0;1;1M"] {
        assert_eq!(view.answer(input, &frame.areas).0, None, "{input:?}");
    }

    // The scroll bar of a text of 20 lines in a view of 10 rows: a thumb of 5 cells, at the top
    // and, after End, at the bottom. A text of 10 lines fits, and it has no bar.
    let bar = |view: &mut LogView| -> String {
        plain(&view.frame(width, height))
            .iter()
            .filter_map(|row| row.chars().last().filter(|cell| matches!(cell, '█' | '│')))
            .collect()
    };
    let text = |count: usize| (1..=count).map(|line| format!("line {line}")).collect();
    let mut twenty = LogView::text("A FILE", text(20));
    assert_eq!(bar(&mut twenty), "█████│││││");
    // The bar is in the last cell of the row: the thumb is light grey, and the track dark grey.
    let rows = twenty.frame(width, height).rows;
    for (cell, color) in [('█', "250"), ('│', "238")] {
        let with = |row: &&String| strip(row).ends_with(cell);
        assert!(
            rows.iter()
                .filter(with)
                .all(|row| strip(row).chars().count() == width)
        );
        assert!(
            rows.iter()
                .filter(with)
                .all(|row| row.contains(&format!("\x1b[38;5;{color};48;2;0;0;0m{cell}"))),
            "{cell}: {rows:#?}"
        );
    }
    let areas = twenty.frame(width, height).areas;
    twenty.answer(b"\x1b[F", &areas);
    assert_eq!(bar(&mut twenty), "│││││█████");
    assert_eq!(bar(&mut LogView::text("A FILE", text(10))), "");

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

    // 80 cells give 56 cells of text after the time: a word of 56 fits in 1 row, and a word of 57
    // takes 2. No dotted line comes before the first line of the log.
    for (length, rows_of_word) in [(56, 1), (57, 2)] {
        let mut view = LogView::new(vec![
            ("2026-12-11 10:00:00".to_string(), "x".repeat(length)),
            ("2026-12-11 10:01:00".to_string(), "end".to_string()),
        ]);
        let rows = plain(&view.frame(80, 20));
        let at = rows
            .iter()
            .position(|row| row.contains("10:00:00"))
            .unwrap();
        assert!(!rows[at - 1].contains('┈'), "{rows:#?}");
        assert!(rows[at + rows_of_word].contains('┈'), "{length}: {rows:#?}");
    }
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

/// The CLIs of the popup tests: Claude Code and Codex are installed, Grok Build is not.
fn model_choice(model: &str, effort: &str, running: bool) -> loopness::ui::model::ModelChoice {
    use loopness::ui::model::{CliChoice, ModelChoice, ModelEntry};
    let entry = |id: &str, label: &str, efforts: &[&str]| ModelEntry {
        id: id.to_string(),
        label: label.to_string(),
        efforts: efforts.iter().map(|e| e.to_string()).collect(),
    };
    let all = ["low", "medium", "high", "xhigh", "max"];
    let cli =
        |key: &str, label: &str, installed: bool, models: Vec<ModelEntry>, model: &str| CliChoice {
            key: key.to_string(),
            label: label.to_string(),
            installed,
            models,
            default_model: model.to_string(),
            default_effort: "medium".to_string(),
        };
    ModelChoice {
        agent: "api".to_string(),
        now: "Claude Code · Opus 5.5 / high".to_string(),
        running,
        clis: vec![
            cli(
                "claude",
                "Claude Code",
                true,
                vec![
                    entry("claude-opus-5-5", "Opus 5.5", &all),
                    entry("claude-sonnet-5-5", "Sonnet 5.5", &all),
                    entry("claude-haiku-5-5", "Haiku 5.5", &["low", "high"]),
                ],
                "claude-opus-5-5",
            ),
            cli(
                "codex",
                "Codex",
                true,
                vec![entry("gpt-5.5", "Gpt 5.5", &["low", "medium", "high"])],
                "gpt-5.5",
            ),
            cli(
                "wide",
                "Wide CLI",
                true,
                vec![
                    entry("w1", "Mistral Medium Latest", &["none", "high"]),
                    entry("w2", "Deepseek V4 Flash One", &["none", "high"]),
                    entry("w3", "Zai Glm 5.3 Flash Two", &["low", "high"]),
                    entry("w4", "Mistral Large 4.0 Three", &["low", "high"]),
                    entry("w5", "Another Long Model Five", &["low", "high"]),
                ],
                "w1",
            ),
            cli(
                "grok",
                "Grok Build",
                false,
                vec![entry("grok-5", "Grok 5", &["low", "high"])],
                "grok-5",
            ),
        ],
        cli: "claude".to_string(),
        model: model.to_string(),
        effort: effort.to_string(),
        result: std::path::PathBuf::from("result.json"),
    }
}

/// A press of the left mouse button on the button `label` of the frame: the first `label` in a row
/// that is not the `Now:` row.
fn click_label(frame: &Frame, label: &str) -> Vec<u8> {
    for (index, row) in frame.rows.iter().enumerate() {
        let plain = strip(row);
        if plain.contains("Now:") {
            continue;
        }
        if let Some(at) = plain.find(label) {
            let column = plain[..at].chars().count() + 1 + label.chars().count() / 2;
            return format!("\x1b[<0;{column};{}M", index + 1).into_bytes();
        }
    }
    panic!("no `{label}` in the frame");
}

#[test]
fn sc162_the_frame_of_the_model_popup() {
    use loopness::ui::model::ModelView;
    let view = ModelView::new(model_choice("claude-opus-5-5", "high", true));
    let (width, height) = view.size(1000);

    let frame = view.frame(width, height);

    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    assert_eq!(frame.rows.len(), height);
    assert!(plain[1].contains("AI agent CLI, model and effort of api"));
    let now = plain
        .iter()
        .position(|row| row.contains("Now: Claude Code · Opus 5.5 / high"));
    assert!(now.is_some(), "{plain:#?}");
    let note = &plain[now.unwrap() + 1];
    assert!(note.contains("The pane runs now."), "{note}");
    // The style of the button of `label`: the last escape sequence before it.
    let style = |label: &str| -> String {
        let row = frame
            .rows
            .iter()
            .find(|row| row.contains(label) && !row.contains("Now:"))
            .unwrap();
        let at = row.find(label).unwrap();
        let start = row[..at].rfind("\x1b[").unwrap();
        row[start..].split('m').next().unwrap().to_string()
    };
    for label in ["Claude Code", "Opus 5.5", "high"] {
        assert_eq!(
            style(label),
            "\x1b[38;5;231;48;2;255;136;0;1",
            "{label}: orange"
        );
    }
    assert_eq!(style("Codex"), "\x1b[38;5;252;48;5;237");
    assert_eq!(
        style("Grok Build"),
        "\x1b[38;5;242;48;5;235",
        "not installed: grey"
    );
    for (_, area) in &frame.areas {
        assert!(inside(area, width, height), "{area:?}");
    }

    let view = ModelView::new(model_choice("claude-haiku-5-5", "low", false));
    let (width, height) = view.size(1000);
    let plain: Vec<String> = view
        .frame(width, height)
        .rows
        .iter()
        .map(|row| strip(row))
        .collect();
    assert!(
        plain
            .iter()
            .any(|row| row.contains("The pane starts its CLI with these values when it opens."))
    );

    // A CLI with a model row that is wider than the CLI row: each button is in the popup, with
    // its full label.
    let mut view = ModelView::new(model_choice("claude-opus-5-5", "high", true));
    let (width, height) = view.size(1000);
    let shown = view.frame(width, height);
    view.answer(&click_label(&shown, "Wide CLI"), &shown.areas);
    let shown = view.frame(width, height);
    for (_, area) in &shown.areas {
        assert!(
            inside(area, width, height),
            "{area:?} in {width} x {height}"
        );
    }
    let plain: Vec<String> = shown.rows.iter().map(|row| strip(row)).collect();
    for label in ["Mistral Medium Latest", "Another Long Model Five"] {
        assert!(
            plain.iter().any(|row| row.contains(label)),
            "{label}: {plain:#?}"
        );
    }

    // The exact width: the widest row is the 5 models of Wide CLI. It has 5 x 26 cells and 4
    // spaces of 2, with 2 cells at each side. The rows: the heading, `Now:`, the note, 2 empty
    // rows, and the 3 rows of buttons, each with its title and an empty row. Then 1 empty row and
    // the footer.
    let view = ModelView::new(model_choice("claude-opus-5-5", "high", true));
    assert_eq!(view.size(1000), (142, 23));
    // Each button has its exact area, and the rows start at the left edge of the widest row.
    let frame = view.frame(142, 23);
    let row_areas = |frame: &Frame, base: i32| -> Vec<Area> {
        frame
            .areas
            .iter()
            .filter(|(code, _)| (base..base + 1000).contains(code))
            .map(|(_, area)| *area)
            .collect()
    };
    assert_eq!(
        row_areas(&frame, 1000),
        [
            (3, 19, 11, 11),
            (22, 38, 11, 11),
            (41, 57, 11, 11),
            (60, 76, 11, 11)
        ]
    );
    assert_eq!(
        row_areas(&frame, 2000),
        [(3, 16, 14, 14), (19, 32, 14, 14), (35, 48, 14, 14)]
    );
    assert_eq!(
        row_areas(&frame, 3000),
        [
            (3, 12, 17, 17),
            (15, 24, 17, 17),
            (27, 36, 17, 17),
            (39, 48, 17, 17),
            (51, 60, 17, 17)
        ]
    );
    assert_eq!(
        strip(&frame.rows[10]),
        "     Claude Code           Codex            Wide CLI          Grok Build"
    );
    // A popup of 50 cells: the CLI buttons get fewer cells, so that their row fits. The effort row
    // wraps. The note takes 2 rows.
    let frame = view.frame(50, 24);
    assert_eq!(
        row_areas(&frame, 1000),
        [
            (3, 12, 12, 12),
            (15, 24, 12, 12),
            (27, 36, 12, 12),
            (39, 48, 12, 12)
        ]
    );
    assert_eq!(
        row_areas(&frame, 2000),
        [(3, 16, 15, 15), (19, 32, 15, 15), (35, 48, 15, 15)]
    );
    assert_eq!(
        row_areas(&frame, 3000),
        [
            (3, 12, 18, 18),
            (15, 24, 18, 18),
            (27, 36, 18, 18),
            (39, 48, 18, 18),
            (3, 12, 19, 19)
        ]
    );
}

#[test]
fn sc163_the_answers_of_the_model_popup() {
    use loopness::ui::model::{ModelView, Selection};
    let selection = |cli: &str, model: &str, effort: &str| Selection {
        cli: cli.to_string(),
        model: model.to_string(),
        effort: effort.to_string(),
    };
    let mut view = ModelView::new(model_choice("claude-opus-5-5", "high", true));
    let (width, height) = view.size(1000);
    let frame = |view: &ModelView| view.frame(width, height);

    let click = click_label(&frame(&view), "Codex");
    assert_eq!(view.answer(&click, &frame(&view).areas).0, None);
    assert_eq!(view.selection(), selection("codex", "gpt-5.5", "medium"));
    let click = click_label(&frame(&view), "Claude Code");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(
        view.selection(),
        selection("claude", "claude-opus-5-5", "high")
    );
    let click = click_label(&frame(&view), "Grok Build");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(
        view.selection().cli,
        "claude",
        "a CLI that is not installed does nothing"
    );
    let click = click_label(&frame(&view), "Sonnet 5.5");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(
        view.selection(),
        selection("claude", "claude-sonnet-5-5", "high")
    );
    let click = click_label(&frame(&view), "Claude Code");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(
        view.selection(),
        selection("claude", "claude-sonnet-5-5", "high"),
        "a click on the selected CLI keeps the selection"
    );
    // A click on the first effort selects it.
    let click = click_label(&frame(&view), "low");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(view.selection().effort, "low");
    // A click on the third model selects it, and it keeps the effort `low`.
    let click = click_label(&frame(&view), "Haiku 5.5");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(
        view.selection(),
        selection("claude", "claude-haiku-5-5", "low")
    );
    // An effort that the model does not have selects the default effort of the CLI.
    let other = ModelView::new(model_choice("claude-opus-5-5", "none", true));
    assert_eq!(other.selection().effort, "medium");

    let shown = frame(&view);
    assert_eq!(
        view.answer(b"\x1b", &shown.areas).0,
        None,
        "Escape does nothing"
    );
    assert_eq!(view.answer(b"\x1b[<0;1;1M", &shown.areas).0, None);
    assert_eq!(view.answer(b"x", &shown.areas).0, None);
    assert_eq!(view.answer(&press(&shown, OK), &shown.areas).0, Some(OK));
    assert_eq!(view.answer(b"s", &shown.areas).0, Some(OK));
    assert_eq!(
        view.answer(&press(&shown, CANCEL), &shown.areas).0,
        Some(CANCEL)
    );
    assert_eq!(view.answer(b"c", &shown.areas).0, Some(CANCEL));
}

/// The reviewers popup: the lead on Opus 5.5 / high, the tests part on Haiku 5.5 / low.
fn reviewers_choice() -> loopness::ui::reviewers::ReviewersChoice {
    use loopness::ui::model::ModelChoice;
    use loopness::ui::reviewers::{ReviewerChoice, ReviewersChoice};
    let entry = |key: &str, title: &str, model: &str, effort: &str| ReviewerChoice {
        key: key.to_string(),
        title: title.to_string(),
        model: ModelChoice {
            agent: key.to_string(),
            ..model_choice(model, effort, false)
        },
    };
    ReviewersChoice {
        reviewers: vec![
            entry("codereview", "Lead", "claude-opus-5-5", "high"),
            entry(
                "codereview.correctness",
                "Correctness",
                "claude-opus-5-5",
                "high",
            ),
            entry(
                "codereview.scenarios",
                "Scenarios",
                "claude-opus-5-5",
                "high",
            ),
            entry("codereview.tests", "Tests", "claude-haiku-5-5", "low"),
            entry("codereview.security", "Security", "claude-opus-5-5", "high"),
        ],
        result: std::path::PathBuf::from("result.json"),
    }
}

/// The style of the first button `label` of the frame: the last escape sequence before it.
fn style_of(frame: &Frame, label: &str) -> String {
    let row = frame.rows.iter().find(|row| row.contains(label)).unwrap();
    let at = row.find(label).unwrap();
    let start = row[..at].rfind("\x1b[").unwrap();
    row[start..].split('m').next().unwrap().to_string()
}

const ORANGE: &str = "\x1b[38;5;231;48;2;255;136;0;1";

#[test]
fn sc220_the_frame_of_the_reviewers_popup() {
    use loopness::ui::reviewers::ReviewersView;
    let view = ReviewersView::new(reviewers_choice());
    let (width, height) = view.size(1000);

    let frame = view.frame(width, height);

    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    assert_eq!(frame.rows.len(), height);
    assert!(
        plain[1].contains("AI agent CLI, model and effort of each reviewer"),
        "{plain:#?}"
    );
    assert!(
        plain
            .iter()
            .any(|row| row.contains("A part that runs keeps its model."))
    );
    let selector = plain
        .iter()
        .find(|row| row.contains("Lead") && row.contains("Security"))
        .expect("the selector row");
    for title in ["Correctness", "Scenarios", "Tests"] {
        assert!(selector.contains(title), "{selector}");
    }
    for label in ["Lead", "Claude Code", "Opus 5.5", "high"] {
        assert_eq!(style_of(&frame, label), ORANGE, "{label}: orange");
    }
    assert_ne!(style_of(&frame, "Tests"), ORANGE);
    for (_, area) in &frame.areas {
        assert!(inside(area, width, height), "{area:?}");
    }
    // The exact width: the widest row is the models of Wide CLI, as in the CLI popup. The rows:
    // the heading, the note, 2 empty rows, and the selector row with its title and an empty row.
    // Then the 3 rows of buttons, each with its title and an empty row, 1 empty row and the footer.
    assert_eq!((width, height), (142, 25));
    // The selector row starts at the left edge of the widest row.
    let selector: Vec<Area> = frame
        .areas
        .iter()
        .filter(|(code, _)| *code >= 4000)
        .map(|(_, area)| *area)
        .collect();
    assert_eq!(
        selector,
        [
            (3, 16, 10, 10),
            (19, 32, 10, 10),
            (35, 48, 10, 10),
            (51, 64, 10, 10),
            (67, 80, 10, 10)
        ]
    );
}

/// The catalog with the model cache `cache` of Codex, and a config with `api`, `web` and the
/// reviewers on Codex: `api` and the lead use the hidden model, `web` and the tests part do not.
fn account(cache: &str) -> (loopness::config::Config, loopness::catalog::Clis) {
    let home = tempfile::TempDir::new().unwrap();
    common::write(&home.path().join(common::MODEL_CACHE_FILE), cache);
    let clis = loopness::catalog::clis_with(None).unwrap();
    let clis = clis.with_model_caches(Some(home.path()));
    let text = "schema = 1\n[project]\nname = \"shop\"\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\
                [agents]\ncli = \"claude\"\n[agents.codereview]\ncli = \"claude\"\n\
                [reviewers.parts.tests]\ncli = \"claude\"\n\
                [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\
                [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n";
    // `parse` checks the config with the catalog of the computer: set the models after it.
    let mut config = loopness::config::parse(text, std::path::Path::new("loopness.toml")).unwrap();
    let values = |model: &str| {
        let text = |value: &str| Some(value.to_string());
        (text("codex"), text(model), text("low"))
    };
    let api = &mut config.services[0];
    (api.cli, api.model, api.effort) = values("gpt-c");
    let web = &mut config.services[1];
    (web.cli, web.model, web.effort) = values("gpt-a");
    let lead = config.agents.codereview.as_mut().unwrap();
    (lead.cli, lead.model, lead.effort) = values("gpt-c");
    let tests = config.reviewers.parts.get_mut("tests").unwrap();
    (tests.cli, tests.model, tests.effort) = values("gpt-a");
    (config, clis)
}

#[test]
fn sc427_the_popup_keeps_the_model_of_the_agent_now() {
    use loopness::ui::model::{ModelView, Selection, choice};
    let (config, clis) = account(common::MODEL_CACHE);
    let popup = |agent: &str| {
        let data = choice(&config, &clis, agent, false, "result.json".into()).unwrap();
        let codex = data.clis.iter().find(|cli| cli.key == "codex").unwrap();
        let models: Vec<String> = codex.models.iter().map(|m| m.id.clone()).collect();
        (models, ModelView::new(data))
    };

    let (models, mut view) = popup("api");

    assert_eq!(models, ["gpt-b", "gpt-a", "gpt-c"]);
    let (width, height) = view.size(1000);
    let frame = view.frame(width, height);
    let row = frame.rows.iter().find(|row| row.contains("Gpt B")).unwrap();
    let shown = strip(row);
    assert_eq!(
        shown.split_whitespace().collect::<Vec<_>>().join(" "),
        "Gpt B Gpt A Gpt C"
    );
    let at = row.find("Gpt C").unwrap();
    let start = row[..at].rfind("\x1b[").unwrap();
    assert!(row[start..].starts_with(ORANGE), "{row:?}");
    assert_eq!(view.answer(b"s", &frame.areas).0, Some(OK));
    assert_eq!(
        view.selection(),
        Selection {
            cli: "codex".to_string(),
            model: "gpt-c".to_string(),
            effort: "low".to_string(),
        }
    );
    assert_eq!(popup("web").0, ["gpt-b", "gpt-a"]);
    // The hidden model is the last button, also with a priority between 2 listed models.
    let between = common::MODEL_CACHE.replace("\"priority\": 2", "\"priority\": 4");
    let (config, clis) = account(&between);
    let data = choice(&config, &clis, "api", false, "result.json".into()).unwrap();
    let codex = data.clis.iter().find(|cli| cli.key == "codex").unwrap();
    let models: Vec<&str> = codex.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(models, ["gpt-b", "gpt-a", "gpt-c"]);
}

#[test]
fn sc433_a_part_does_not_follow_the_lead_to_a_model_that_it_does_not_have() {
    use loopness::ui::reviewers::{ReviewersView, choice};
    let (config, clis) = account(common::MODEL_CACHE);
    let data = choice(&config, &clis, "result.json".into()).unwrap();
    let mut view = ReviewersView::new(data);
    let (width, height) = view.size(1000);
    let mut click = |label: &str| {
        let frame = view.frame(width, height);
        view.answer(&click_label(&frame, label), &frame.areas);
        let models = view.selections();
        ["codereview", "codereview.security", "codereview.tests"]
            .map(|key| models[key].model.clone())
    };

    assert_eq!(click("Gpt A"), ["gpt-a", "gpt-a", "gpt-a"]);
    assert_eq!(click("Gpt C"), ["gpt-c", "gpt-c", "gpt-a"]);
}

/// The popup data with 2 CLIs: Claude Code with `count` models, each with a label of 13 characters,
/// and Codex with 1 model.
fn many_models(count: usize) -> loopness::ui::model::ModelChoice {
    let mut data = model_choice("m1", "high", false);
    data.clis.truncate(2);
    let model = data.clis[0].models[0].clone();
    data.clis[0].models = (1..=count)
        .map(|number| loopness::ui::model::ModelEntry {
            id: format!("m{number}"),
            label: format!("Model Number{number}"),
            ..model.clone()
        })
        .collect();
    data
}

#[test]
fn sc431_the_model_row_wraps() {
    use loopness::ui::model::ModelView;
    use loopness::ui::reviewers::{ReviewerChoice, ReviewersChoice, ReviewersView};
    let reviewers = |count: usize| {
        let reviewer = |key: &str| ReviewerChoice {
            key: key.to_string(),
            title: key.to_string(),
            model: many_models(count),
        };
        ReviewersView::new(ReviewersChoice {
            reviewers: vec![reviewer("Lead"), reviewer("Tests")],
            result: "result.json".into(),
        })
    };
    let areas = |frame: &Frame, base: i32| -> Vec<Area> {
        let codes = base..base + 1000;
        let found = frame.areas.iter().filter(|(code, _)| codes.contains(code));
        found.map(|(_, area)| *area).collect()
    };
    // The model buttons of a frame of `width` cells, as 1 number of buttons for each row.
    let check = |frame: &Frame, width: usize| -> Vec<usize> {
        let models = areas(frame, 2000);
        assert_eq!(models.len(), 9);
        let top = models[0].2;
        let mut rows: Vec<usize> = Vec::new();
        for (index, (left, right, y, bottom)) in models.iter().enumerate() {
            assert!(*right <= width && y == bottom && right - left == 15);
            rows.resize(rows.len().max(y - top + 1), 0);
            rows[y - top] += 1;
            // The cells of the area have the full label of the button.
            let cells: String = strip(&frame.rows[y - 1])
                .chars()
                .skip(left - 1)
                .take(16)
                .collect();
            assert_eq!(cells.trim(), format!("Model Number{}", index + 1));
        }
        let effort = areas(frame, 3000)[0].2;
        assert_eq!(effort, models[8].2 + 3, "a title and an empty row between");
        rows
    };

    let mut view = ModelView::new(many_models(9));
    let frame = view.frame(100, 30);
    assert_eq!(check(&frame, 100), [5, 4]);
    let (width, height) = view.size(100);
    assert!(width <= 100);
    assert_eq!(check(&view.frame(width, height), width), [5, 4]);
    assert_eq!(height, ModelView::new(many_models(5)).size(100).1 + 1);
    assert_eq!(view.size(164), (164, height - 1));
    assert_eq!(view.size(163).1, height);
    assert_eq!(check(&view.frame(164, 30), 164), [9]);
    // A click on a button of the second row selects its model, and only this button is orange.
    view.answer(&click_label(&frame, "Model Number7"), &frame.areas);
    assert_eq!(view.selection().model, "m7");
    let frame = view.frame(100, 30);
    for number in 1..=9 {
        let orange = style_of(&frame, &format!("Model Number{number}")) == ORANGE;
        assert_eq!(orange, number == 7, "{number}");
    }
    // The height has space for the CLI with the most model rows, also when a different CLI is the
    // selection.
    view.answer(&click_label(&frame, "Codex"), &frame.areas);
    assert_eq!(view.selection().cli, "codex");
    assert_eq!(view.size(100), (width, height));
    // A label of more than 24 characters is not cut.
    let mut data = many_models(2);
    data.clis[0].models[1].label = "A Model With A Very Long Label".to_string();
    let frame = ModelView::new(data).frame(100, 30);
    let long = |row: &String| strip(row).contains("A Model With A Very Long Label");
    assert!(frame.rows.iter().any(long));

    let mut view = reviewers(9);
    let frame = view.frame(100, 30);
    assert_eq!(check(&frame, 100), [5, 4]);
    let (width, height) = view.size(100);
    assert_eq!(check(&view.frame(width, height), width), [5, 4]);
    assert_eq!(height, reviewers(5).size(100).1 + 1);
    // In 164 cells, the note also takes 1 row and not 2.
    assert_eq!(view.size(164), (164, height - 2));
    assert_eq!(check(&view.frame(164, 30), 164), [9]);
    view.answer(&click_label(&frame, "Codex"), &frame.areas);
    assert_eq!(view.size(100), (width, height));
}

const LONG_EFFORTS: [&str; 7] = [
    "low",
    "medium",
    "high",
    "xhigh",
    "max",
    "ultra",
    "persistent",
];

/// The popup data with 2 CLIs: Claude Code with a model that has the efforts `efforts` and a model
/// with 2 short efforts, and Codex with 1 model that has 3 short efforts.
fn effort_choice(efforts: &[&str]) -> loopness::ui::model::ModelChoice {
    let mut data = model_choice("claude-opus-5-5", "high", false);
    data.clis.truncate(2);
    data.clis[0].models.remove(1);
    data.clis[0].models[0].efforts = efforts.iter().map(|e| e.to_string()).collect();
    data
}

/// The label and the area of each effort button of the frame. The label is the text in the cells
/// of the area.
fn effort_buttons(frame: &Frame) -> Vec<(String, Area)> {
    let efforts = frame
        .areas
        .iter()
        .filter(|(code, _)| (3000..4000).contains(code));
    efforts
        .map(|(_, area)| {
            let (left, right, top, _) = *area;
            let row = strip(&frame.rows[top - 1]);
            let cells = row.chars().skip(left - 1).take(right - left + 1);
            (cells.collect::<String>().trim().to_string(), *area)
        })
        .collect()
}

/// `labels` with `areas`, in the form of `effort_buttons`.
fn labeled(labels: &[&str], areas: &[Area]) -> Vec<(String, Area)> {
    assert_eq!(labels.len(), areas.len());
    let labels = labels.iter().map(|label| label.to_string());
    labels.zip(areas.iter().copied()).collect()
}

#[test]
fn sc435_an_effort_button_shows_its_full_label() {
    use loopness::ui::model::ModelView;
    let view = ModelView::new(effort_choice(&LONG_EFFORTS));

    let frame = view.frame(100, 23);

    let areas = [
        (3, 14, 17, 17),
        (17, 28, 17, 17),
        (31, 42, 17, 17),
        (45, 56, 17, 17),
        (59, 70, 17, 17),
        (73, 84, 17, 17),
        (87, 98, 17, 17),
    ];
    assert_eq!(effort_buttons(&frame), labeled(&LONG_EFFORTS, &areas));
    // The popup asks tmux for the cells of this row, and 1 cell less wraps the row.
    assert_eq!(view.size(1000), (100, 23));
    assert_eq!(view.size(99).1, 24);
}

#[test]
fn sc436_the_effort_row_wraps() {
    use loopness::ui::model::ModelView;
    use loopness::ui::reviewers::{ReviewerChoice, ReviewersChoice, ReviewersView};
    let short = &LONG_EFFORTS[..5];
    // The areas of 5 buttons, then 2, from the column `left` and the row `top`.
    let wrapped = |left: usize, top: usize| {
        let area = |index: usize| {
            let (left, top) = (left + index % 5 * 14, top + index / 5);
            (left, left + 11, top, top)
        };
        labeled(&LONG_EFFORTS, &(0..7).map(area).collect::<Vec<_>>())
    };

    let mut view = ModelView::new(effort_choice(&LONG_EFFORTS));
    let frame = view.frame(78, 24);
    assert_eq!(effort_buttons(&frame), wrapped(6, 17));
    for (_, area) in &frame.areas {
        assert!(inside(area, 78, 24), "{area:?}");
    }
    let (width, height) = view.size(78);
    assert_eq!((width, height), (72, 24));
    assert_eq!(
        effort_buttons(&view.frame(width, height)),
        wrapped(3, 17),
        "the popup with its own size"
    );
    assert_eq!(height, ModelView::new(effort_choice(short)).size(78).1 + 1);
    // A click on a button of the second row selects its effort, and only this button is orange.
    view.answer(&click_label(&frame, "persistent"), &frame.areas);
    assert_eq!(view.selection().effort, "persistent");
    let shown = view.frame(78, 24);
    for label in LONG_EFFORTS {
        let orange = style_of(&shown, &format!(" {label} ")) == ORANGE;
        assert_eq!(orange, label == "persistent", "{label}");
    }
    // The popup keeps its height with a model and with a CLI that have 1 effort row.
    for (label, model) in [("Haiku 5.5", "claude-haiku-5-5"), ("Codex", "gpt-5.5")] {
        view.answer(&click_label(&frame, label), &frame.areas);
        assert_eq!(view.selection().model, model);
        assert_eq!(view.size(78), (width, height), "{label}");
    }
    // 5 models are 2 model rows. With the 2 effort rows, the popup has 2 rows more than the 23 rows
    // of 1 model row and 1 effort row, also with the selection Codex, which has 1 and 1.
    let mut data = effort_choice(&LONG_EFFORTS);
    let model = data.clis[0].models[1].clone();
    data.clis[0].models.resize(5, model);
    let mut view = ModelView::new(data);
    assert_eq!(view.size(78), (72, 25));
    let frame = view.frame(72, 25);
    view.answer(&click_label(&frame, "Codex"), &frame.areas);
    assert_eq!(view.selection().cli, "codex");
    assert_eq!(view.size(78), (72, 25));

    let reviewers = |efforts: &[&str]| {
        let reviewer = |key: &str| ReviewerChoice {
            key: key.to_string(),
            title: key.to_string(),
            model: effort_choice(efforts),
        };
        ReviewersView::new(ReviewersChoice {
            reviewers: vec![reviewer("Lead"), reviewer("Tests")],
            result: "result.json".into(),
        })
    };
    let mut view = reviewers(&LONG_EFFORTS);
    let (width, height) = view.size(78);
    assert_eq!(width, 72);
    assert_eq!(height, reviewers(short).size(78).1 + 1);
    let frame = view.frame(width, height);
    let top = effort_buttons(&frame)[0].1.2;
    assert_eq!(effort_buttons(&frame), wrapped(3, top));
    view.answer(&click_label(&frame, "Codex"), &frame.areas);
    assert_eq!(view.size(78), (width, height));
}

#[test]
fn sc437_a_row_of_short_efforts_keeps_its_buttons() {
    use loopness::ui::model::ModelView;
    let short = &LONG_EFFORTS[..5];
    let row = |top: usize| {
        [
            (3, 12, top, top),
            (15, 24, top, top),
            (27, 36, top, top),
            (39, 48, top, top),
            (3, 12, top + 1, top + 1),
        ]
    };

    let view = ModelView::new(effort_choice(&short[..3]));
    let (width, height) = view.size(1000);
    let sizes: Vec<usize> = effort_buttons(&view.frame(width, height))
        .iter()
        .map(|(_, (left, right, _, _))| right - left + 1)
        .collect();
    assert_eq!(sizes, [10, 10, 10]);

    // In 50 cells, the note takes 2 rows.
    let frame = ModelView::new(effort_choice(short)).frame(50, 25);
    assert_eq!(effort_buttons(&frame), labeled(short, &row(18)));
}

/// SC339 of `docs/scenarios/board.md`: input with no answer in the model and reviewers popups.
#[test]
fn sc339_input_with_no_answer() {
    use loopness::ui::model::ModelView;
    use loopness::ui::reviewers::ReviewersView;

    // The model popup: a key that is not `s` or `c` changes nothing.
    let mut view = ModelView::new(model_choice("claude-opus-5-5", "high", false));
    let before = view.selection();
    let (width, height) = view.size(1000);
    let frame = view.frame(width, height);
    assert_eq!(view.answer(b"x", &frame.areas).0, None);
    assert_eq!(view.selection(), before);
    // The reviewers popup: a press outside each area and a key that is not `s` or `c` change
    // nothing.
    let mut view = ReviewersView::new(reviewers_choice());
    let (width, height) = view.size(1000);
    let frame = view.frame(width, height);
    let before = view.selections();
    let outside = (1..=height)
        .find(|y| {
            !frame
                .areas
                .iter()
                .any(|(_, (_, _, top, bottom))| (top..=bottom).contains(&y))
        })
        .expect("a row with no area");
    let input = format!("\x1b[<0;1;{outside}Mx");
    assert_eq!(view.answer(input.as_bytes(), &frame.areas).0, None);
    assert_eq!(view.selections(), before);
}

#[test]
fn sc221_the_answers_of_the_reviewers_popup() {
    use loopness::ui::model::Selection;
    use loopness::ui::reviewers::ReviewersView;
    let mut view = ReviewersView::new(reviewers_choice());
    let (width, height) = view.size(1000);
    let frame = |view: &ReviewersView| view.frame(width, height);

    let click = click_label(&frame(&view), "Tests");
    assert_eq!(view.answer(&click, &frame(&view).areas).0, None);

    let shown = frame(&view);
    assert_eq!(style_of(&shown, "Tests"), ORANGE);
    assert_eq!(style_of(&shown, "Haiku 5.5"), ORANGE);
    assert_eq!(style_of(&shown, "low"), ORANGE);
    let click = click_label(&shown, "Sonnet 5.5");
    view.answer(&click, &shown.areas);
    let click = click_label(&frame(&view), "Lead");
    view.answer(&click, &frame(&view).areas);
    assert_eq!(style_of(&frame(&view), "Opus 5.5"), ORANGE);
    let selections = view.selections();
    assert_eq!(selections.len(), 5);
    assert_eq!(
        selections["codereview.tests"],
        Selection {
            cli: "claude".to_string(),
            model: "claude-sonnet-5-5".to_string(),
            effort: "low".to_string(),
        }
    );
    assert_eq!(selections["codereview"].model, "claude-opus-5-5");
    // A part with the values of the lead follows a change of the lead; a part with its own
    // values keeps them.
    let click = click_label(&frame(&view), "Codex");
    view.answer(&click, &frame(&view).areas);
    let selections = view.selections();
    assert_eq!(selections["codereview"].cli, "codex");
    assert_eq!(
        selections["codereview.correctness"],
        selections["codereview"]
    );
    assert_eq!(selections["codereview.tests"].model, "claude-sonnet-5-5");
    let click = click_label(&frame(&view), "Claude Code");
    view.answer(&click, &frame(&view).areas);
    let shown = frame(&view);
    assert_eq!(view.answer(&press(&shown, OK), &shown.areas).0, Some(OK));
    assert_eq!(view.answer(b"s", &shown.areas).0, Some(OK));
    assert_eq!(
        view.answer(&press(&shown, CANCEL), &shown.areas).0,
        Some(CANCEL)
    );
    assert_eq!(view.answer(b"c", &shown.areas).0, Some(CANCEL));
}

/// The text of each row of a frame.
fn texts(frame: &Frame) -> String {
    frame
        .rows
        .iter()
        .map(|row| strip(row))
        .collect::<Vec<_>>()
        .join("\n")
}

fn sync_choice() -> loopness::ui::sync::SyncChoice {
    loopness::ui::sync::SyncChoice {
        work: "fix".to_string(),
        service: "api".to_string(),
        base: "develop".to_string(),
        folder: ".loopness/works/fix/tree/api".to_string(),
        branch: "work/fix".to_string(),
        behind: Some(2),
        ahead: Some(1),
        files: Some(0),
        warnings: vec![
            "The agent of api works now. Its files can change while it works.".to_string(),
        ],
        root: std::path::PathBuf::from("/srv/shop"),
        env: Vec::new(),
    }
}

#[test]
fn sc249_the_sync_popup() {
    use loopness::ui::sync::{SyncAnswer, SyncEvent, SyncPopup};
    let mut popup = SyncPopup::new(sync_choice());

    let question = popup.frame(100, 24);

    let text = texts(&question);
    for part in [
        "WORK SYNC  api",
        "Bring the worktree of api forward to origin/develop?",
        ".loopness/works/fix/tree/api · branch work/fix",
        "↓ 2 new commits on origin/develop (at the last fetch) · ↑ 1 own commit · 0 files not committed",
        "Fast-forward only: a branch with commits of its own stays as it is.",
        "⚠ The agent of api works now.",
        "Sync",
        "Cancel",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(
        popup.answer(b"n", &question.areas).0,
        Some(SyncAnswer::End(CANCEL))
    );
    assert_eq!(
        popup.answer(b"y", &question.areas).0,
        Some(SyncAnswer::Start)
    );
    assert_eq!(
        popup.answer(&press(&question, 1), &question.areas).0,
        Some(SyncAnswer::Start),
        "a click on Sync"
    );
    assert_eq!(
        popup.answer(&press(&question, CANCEL), &question.areas).0,
        Some(SyncAnswer::End(CANCEL)),
        "a click on Cancel"
    );
    assert_eq!(popup.answer(b"x", &question.areas).0, None);
    // The question comes right after the heading, and 1 empty row is between 2 lines.
    let plain: Vec<String> = question.rows.iter().map(|row| strip(row)).collect();
    assert!(plain[5].contains("Bring the worktree of api"), "{plain:#?}");
    assert_eq!(plain[6], "", "{plain:#?}");
    assert!(plain[7].contains("branch work/fix"), "{plain:#?}");
    popup.start();
    let running = popup.frame(100, 24);
    assert!(texts(&running).contains("The sync runs. Close ends the popup after it."));
    assert_eq!(
        popup.answer(b"\r", &running.areas).0,
        None,
        "no end while it runs"
    );
    let view = popup.view.as_mut().unwrap();
    // The worktree of a repository with 2 services: its label has both.
    for event in [
        SyncEvent::Start {
            work: "fix".to_string(),
            worktrees: vec!["api, worker".to_string()],
        },
        SyncEvent::Progress {
            worktree: "api, worker".to_string(),
            part: 0.3,
            step: "fetch: counting objects 50%".to_string(),
        },
        SyncEvent::Done {
            worktree: "api, worker".to_string(),
            ok: true,
            text: "HEAD = origin/develop · 2 new commits".to_string(),
            moved: 2,
        },
        SyncEvent::End { ok: true },
    ] {
        view.apply(&event);
    }
    let end = popup.frame(100, 24);
    let text = texts(&end);
    for part in [
        "✔ api, worker",
        "100%",
        "HEAD = origin/develop · 2 new commits",
        "1/1 worktrees",
        "1 of 1 worktrees are at origin/develop · 2 new commits in all",
        "Close",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(
        popup.answer(b"\r", &end.areas).0,
        Some(SyncAnswer::End(100))
    );
    // A press on Close also gives 100, and a different key does nothing.
    assert_eq!(
        popup.answer(&press(&end, 3), &end.areas).0,
        Some(SyncAnswer::End(100))
    );
    assert_eq!(popup.answer(b"x", &end.areas).0, None);
}

fn close_choice() -> loopness::ui::worktree::CloseChoice {
    loopness::ui::worktree::CloseChoice {
        work: "fix".to_string(),
        service: "api".to_string(),
        folder: ".loopness/works/fix/tree/api".to_string(),
        branch: "work/fix".to_string(),
        files: Vec::new(),
        commits: Vec::new(),
        commit_files: Vec::new(),
        reviews: Vec::new(),
        busy: false,
        services: vec!["api".to_string()],
        root: std::path::PathBuf::from("/srv/shop"),
        env: Vec::new(),
    }
}

/// SC340 of `docs/scenarios/board.md`: the edges of the sync view and of the close popup.
#[test]
fn sc340_the_edges_of_the_sync_view_and_the_close_popup() {
    use loopness::ui::sync::{SyncEvent, SyncView};
    use loopness::ui::worktree::{CloseAnswer, ClosePopup};

    // A sync that does not start: its error, also with no color.
    let mut sync = SyncView::new("main");
    sync.apply(&SyncEvent::Error {
        text: "the work fix has no worktree".to_string(),
    });
    assert!(sync.finished() && !sync.good());
    let lines = sync.lines(80, false, "");
    assert!(
        lines
            .iter()
            .any(|line| line == " ✖ the work fix has no worktree"),
        "{lines:#?}"
    );
    // A worktree whose sync fails with no safe cause gets the red mark.
    let mut sync = SyncView::new("main");
    sync.apply(&SyncEvent::Start {
        work: "fix".to_string(),
        worktrees: vec!["api".to_string()],
    });
    sync.apply(&SyncEvent::Done {
        worktree: "api".to_string(),
        ok: false,
        text: "git said no".to_string(),
        moved: 0,
    });
    let lines = sync.lines(80, false, "");
    assert!(
        lines
            .iter()
            .any(|line| line.contains('✖') && line.contains("git said no")),
        "{lines:#?}"
    );

    // The summary bar shows the mean of the rows: 1 row at 50% and 1 row at 0% give 25%.
    let mut sync = SyncView::new("main");
    sync.apply(&SyncEvent::Start {
        work: "fix".to_string(),
        worktrees: vec!["api".to_string(), "web".to_string()],
    });
    sync.apply(&SyncEvent::Progress {
        worktree: "api".to_string(),
        part: 0.5,
        step: "fetch".to_string(),
    });
    let lines = sync.lines(80, false, "");
    let summary = lines
        .iter()
        .find(|line| line.contains("0/2 worktrees"))
        .expect("the summary line");
    let (full, empty) = (summary.matches('▇').count(), summary.matches('░').count());
    assert_eq!(
        full,
        ((full + empty) as f64 * 0.25).round() as usize,
        "{summary}"
    );
    // In 80 cells, with names of 3 letters, the bar of a row has (80 - 3 - 14) / 3 = 21 cells. The
    // summary bar has the cells of the name, 7 cells and the bar of a row: 31 cells.
    let row = &lines[0];
    assert_eq!(
        row.matches('▇').count() + row.matches('░').count(),
        21,
        "{row}"
    );
    assert_eq!(full + empty, 31, "{summary}");
    // In color, each part has its color: the name is white and bold.
    let colored = sync.lines(80, true, "");
    assert!(colored[0].contains("\x1b[0;38;5;231;1mapi"), "{colored:#?}");
    // A long failure continues on the next rows, under the bar, 8 cells from the left edge.
    let mut sync = SyncView::new("main");
    sync.apply(&SyncEvent::Start {
        work: "fix".to_string(),
        worktrees: vec!["api".to_string(), "web".to_string()],
    });
    for (worktree, ok, text) in [
        ("api", true, "HEAD = origin/main"),
        (
            "web",
            false,
            "the merge stops: the branch work/fix has commits of its own on origin",
        ),
    ] {
        sync.apply(&SyncEvent::Done {
            worktree: worktree.to_string(),
            ok,
            text: text.to_string(),
            moved: 0,
        });
    }
    sync.apply(&SyncEvent::End { ok: false });
    let lines = sync.lines(80, false, "");
    assert!(
        lines[1].ends_with("  the merge stops: the branch work/fix has"),
        "{lines:#?}"
    );
    assert_eq!(
        lines[2],
        format!("{}commits of its own on origin", " ".repeat(8))
    );
    // The end line counts only the worktrees whose sync is good.
    assert!(
        lines
            .iter()
            .any(|line| line.contains("1 of 2 worktrees are at origin/main.")),
        "{lines:#?}"
    );
    // The mark of a row that runs is the frame of the spinner at its time: a new frame each
    // 80 ms. A check needs a time that stays in 1 frame from the start to the end of the read.
    const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let spin = loopness::ui::sync::SPIN_MILLIS;
    let before = std::time::Instant::now();
    let mut sync = SyncView::new("main");
    let made = before.elapsed();
    sync.apply(&SyncEvent::Progress {
        worktree: "api".to_string(),
        part: 0.1,
        step: "fetch".to_string(),
    });
    let mut checked = 0;
    for _ in 0..6 {
        std::thread::sleep(std::time::Duration::from_millis(170));
        let low = before.elapsed().saturating_sub(made).as_millis() as u64 / spin;
        let lines = sync.lines(80, false, "");
        let high = before.elapsed().as_millis() as u64 / spin;
        if low == high {
            let mark = lines[0].chars().nth(1).unwrap();
            assert_eq!(mark, SPINNER[low as usize % SPINNER.len()], "{}", lines[0]);
            checked += 1;
        }
    }
    assert!(checked >= 3, "{checked} reads in 1 frame");

    // The close popup: more files than the list shows, an agent that works, and no services.
    let files: Vec<String> = (1..=30).map(|file| format!("file{file}.txt")).collect();
    let busy = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        busy: true,
        services: Vec::new(),
        commits: vec!["1a2b3c4 own".to_string()],
        commit_files: files,
        ..close_choice()
    });
    let frame = busy.frame(100, 40);
    let text = texts(&frame);
    assert!(text.contains("… and 22 more"), "{text}");
    // A list of 8 files shows each file.
    let eight = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        commits: vec!["1a2b3c4 own".to_string()],
        commit_files: (1..=8).map(|file| format!("file{file}.txt")).collect(),
        ..close_choice()
    });
    let listed = texts(&eight.frame(100, 40));
    assert!(
        listed.contains("file8.txt") && !listed.contains("more"),
        "{listed}"
    );
    assert!(
        text.contains("⚠ An agent of api works now. The close stops it."),
        "{text}"
    );
    // A press on Close starts it, a press out of each area and another key do nothing.
    assert_eq!(
        busy.answer(&press(&frame, 1), &frame.areas).0,
        Some(CloseAnswer::Start)
    );
    assert_eq!(busy.answer(b"\x1b[<0;1;1Mx", &frame.areas).0, None);
    // While the close runs, each input waits. The result with notes shows them.
    let running = ClosePopup {
        running: true,
        ..busy.clone()
    };
    assert_eq!(running.answer(b"y", &frame.areas).0, None);
    let done = ClosePopup {
        result: Some((
            0,
            vec!["a note".to_string(), "the worktree is closed".to_string()],
        )),
        ..busy
    };
    let frame = done.frame(100, 40);
    let text = texts(&frame);
    assert!(
        text.contains("the worktree is closed") && text.contains("a note"),
        "{text}"
    );
    // The result comes right after the heading, and 1 empty row is before its notes. A good result
    // is green, and a failure is red.
    let plain: Vec<String> = frame.rows.iter().map(|row| strip(row)).collect();
    assert!(plain[5].contains("the worktree is closed"), "{plain:#?}");
    assert_eq!(plain[6], "", "{plain:#?}");
    assert!(plain[7].contains("a note"), "{plain:#?}");
    let color = |code: i32| -> bool {
        let popup = ClosePopup {
            result: Some((code, vec!["the end".to_string()])),
            ..done.clone()
        };
        let green = "\x1b[38;2;0;255;0;48;2;0;0;0;1mthe end";
        popup
            .frame(100, 40)
            .rows
            .iter()
            .any(|row| row.contains(green))
    };
    assert!(color(0));
    assert!(!color(1));
}

#[test]
fn sc250_the_close_popup() {
    use loopness::ui::worktree::{CloseAnswer, ClosePopup};
    let blocked = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        files: vec!["draft.txt".to_string()],
        ..close_choice()
    });

    let frame = blocked.frame(100, 30);

    let text = texts(&frame);
    assert!(text.contains("CLOSE WORKTREE  api"), "{text}");
    assert!(text.contains("draft.txt"), "{text}");
    assert!(
        text.contains("1 file not committed. The close is not possible"),
        "{text}"
    );
    // Only OK: no area of the Close button (1).
    assert!(text.contains("OK"), "{text}");
    assert!(
        !frame.areas.iter().any(|(code, _)| *code == 1),
        "{:?}",
        frame.areas
    );
    assert_eq!(blocked.answer(b"y", &frame.areas).0, None, "no close");
    assert_eq!(
        blocked.answer(b"\r", &frame.areas).0,
        Some(CloseAnswer::End(CANCEL))
    );
    let commits = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        commits: vec!["1a2b3c4 own".to_string()],
        commit_files: vec!["own.txt".to_string()],
        ..close_choice()
    });
    let frame = commits.frame(100, 30);
    let text = texts(&frame);
    assert!(
        text.contains(
            "⚠ 1 commit not on origin, with 1 file. The branch work/fix keeps them after the close."
        ),
        "{text}"
    );
    assert!(
        text.contains("own.txt") && text.contains("Close") && text.contains("Cancel"),
        "{text}"
    );
    assert!(!text.contains("No change"), "{text}");
    assert!(text.contains("1a2b3c4 own"), "the commit itself: {text}");
    let two = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        services: vec!["api".to_string(), "worker".to_string()],
        ..close_choice()
    });
    let text = texts(&two.frame(100, 30));
    assert!(text.contains("The panes of api, worker close"), "{text}");
    let review = ClosePopup::new(loopness::ui::worktree::CloseChoice {
        reviews: vec!["codereview-api".to_string()],
        ..close_choice()
    });
    let text = texts(&review.frame(100, 30));
    assert!(
        text.contains("A review of api runs now (codereview-api)"),
        "{text}"
    );
    assert!(!text.contains("Cancel"), "{text}");
    let mut clean = ClosePopup::new(close_choice());
    let frame = clean.frame(100, 30);
    assert!(texts(&frame).contains("✓ No change: nothing of the worktree is lost."));
    // 1 service: its 1 pane closes. No agent works, so there is no warning.
    assert!(texts(&frame).contains("The pane of api closes"));
    assert!(!texts(&frame).contains("works now"));
    assert_eq!(
        clean.answer(b"n", &frame.areas).0,
        Some(CloseAnswer::End(CANCEL))
    );
    assert_eq!(clean.answer(b"y", &frame.areas).0, Some(CloseAnswer::Start));
    clean.running = true;
    clean.result = Some((0, vec!["worktree removed: api (a note)".to_string()]));
    let frame = clean.frame(100, 30);
    assert!(texts(&frame).contains("worktree removed: api (a note)"));
    // After the close, a different key does nothing, and a press on OK (the area 3) ends the
    // popup, as Enter does.
    assert_eq!(clean.answer(b"x", &frame.areas).0, None);
    assert_eq!(
        clean.answer(&press(&frame, 3), &frame.areas).0,
        Some(CloseAnswer::End(OK))
    );
    assert_eq!(
        clean.answer(b"\r", &frame.areas).0,
        Some(CloseAnswer::End(OK))
    );
}

/// SC341 of `docs/scenarios/buttons.md`: the end of a popup when its terminal goes away. The popup
/// reads the terminal of a pane of the test. It is not in the session of that terminal, so it gets
/// no SIGHUP: when the pane closes, it reads the end of its input.
#[cfg(unix)]
#[test]
fn sc341_a_popup_whose_terminal_goes_away() {
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    let server = common::TmuxServer::new();
    server.raw(&[
        "new-session",
        "-d",
        "-s",
        "p",
        "-x",
        "100",
        "-y",
        "40",
        "sleep 600",
    ]);
    let folder = tempfile::TempDir::new().unwrap();
    let log = folder.path().join("loop.log");
    std::fs::write(&log, "").unwrap();
    // A new pane: its terminal and its window.
    let window = || -> (String, String) {
        let out = server.raw(&[
            "new-window",
            "-d",
            "-t",
            "=p",
            "-P",
            "-F",
            "#{pane_tty}\t#{window_id}",
            "sleep 600",
        ]);
        let (tty, id) = out.trim().split_once('\t').expect("the facts of the pane");
        (tty.to_string(), id.to_string())
    };
    // Each popup gets its own error file: a popup that fails at its start also ends with 2, the
    // code of Cancel. The folder of the test is its home: it reads no file of the person.
    let count = std::cell::Cell::new(0);
    let errors = std::cell::RefCell::new(Vec::new());
    // A `stty` that writes its arguments into `stty.log`, then runs the real `stty`.
    let bin = folder.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let stty_log = folder.path().join("stty.log");
    let real = loopness::detect::program::find("stty").expect("the tests need stty");
    std::fs::write(
        bin.join("stty"),
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            stty_log.display(),
            real.display()
        ),
    )
    .unwrap();
    common::set_mode(&bin.join("stty"), 0o755);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let spawn = |json: &str, tty: &str, out: Stdio| -> Child {
        count.set(count.get() + 1);
        let data = folder.path().join(format!("data-{}.json", count.get()));
        let error = folder.path().join(format!("error-{}.txt", count.get()));
        std::fs::write(&data, json).unwrap();
        errors.borrow_mut().push(error.clone());
        loopness::process::start(
            Command::new(env!("CARGO_BIN_EXE_loopness"))
                .env(common::PROGRAM.0, common::PROGRAM.1)
                .arg("popup")
                .arg(format!("@{}", data.display()))
                .env("HOME", folder.path())
                .env("XDG_CONFIG_HOME", folder.path().join(".config"))
                .env("PATH", &path)
                .stdin(std::fs::File::open(tty).unwrap())
                .stdout(out)
                .stderr(std::fs::File::create(&error).unwrap()),
        )
        .unwrap()
    };
    let code = |mut child: Child| {
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                let error = std::fs::read_to_string(errors.borrow().last().unwrap()).unwrap();
                assert_eq!(error, "", "the popup failed");
                return status.code();
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the popup did not end"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // Wait until the popup draws its first frame into the file `out`.
    let drawn = |out: &std::path::Path| {
        let start = Instant::now();
        while std::fs::metadata(out).map_or(0, |meta| meta.len()) == 0 {
            assert!(start.elapsed() < Duration::from_secs(10), "no frame");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let json = |value: serde_json::Value| value.to_string();
    let kinds = [
        (
            "question",
            r#"{"kind":"question","question":"Go on?","detail":""}"#.to_string(),
            NO,
        ),
        ("log", json(serde_json::json!({ "log": log })), NO),
        (
            "text",
            json(serde_json::json!({ "file": log, "title": "GATE REPORT · api" })),
            NO,
        ),
        (
            "model",
            json(serde_json::json!({ "model": model_choice("claude-opus-5-5", "high", false) })),
            CANCEL,
        ),
        (
            "reviewers",
            json(serde_json::json!({ "reviewers": reviewers_choice() })),
            CANCEL,
        ),
        (
            "sync",
            json(serde_json::json!({ "sync": sync_choice() })),
            CANCEL,
        ),
        (
            "close",
            json(serde_json::json!({ "close": close_choice() })),
            CANCEL,
        ),
        (
            "wait",
            json(serde_json::json!({ "wait": wait_choice("pull", folder.path()) })),
            loopness::ui::dialog::CLOSE,
        ),
    ];
    for (kind, data, answer) in &kinds {
        // The output goes away: the first draw fails.
        let (tty, _) = window();
        assert_eq!(
            code(spawn(data, &tty, common::closed_pipe().into())),
            Some(*answer),
            "{kind}: no output"
        );
        // The input goes away: a key that gives no answer first, then the end of the pane.
        let (tty, id) = window();
        let out = folder.path().join(format!("{kind}.out"));
        let child = spawn(data, &tty, std::fs::File::create(&out).unwrap().into());
        drawn(&out);
        // The popup reads the key at once. At the hangup, the terminal drops a key that no
        // program read.
        server.raw(&["send-keys", "-t", &id, "x"]);
        std::thread::sleep(Duration::from_millis(1000));
        server.raw(&["kill-window", "-t", &id]);
        assert_eq!(code(child), Some(*answer), "{kind}: no input");
    }
    // A sync that cannot start: its folder does not exist, or it is not a project. The popup shows
    // the error, and it ends with its terminal.
    for root in [folder.path().join("missing"), folder.path().to_path_buf()] {
        let data = json(serde_json::json!({
            "sync": loopness::ui::sync::SyncChoice { root: root.clone(), ..sync_choice() }
        }));
        let (tty, id) = window();
        let out = folder.path().join("sync.out");
        let child = spawn(&data, &tty, std::fs::File::create(&out).unwrap().into());
        std::thread::sleep(Duration::from_millis(500));
        server.raw(&["send-keys", "-t", &id, "y"]);
        // Outside a project, the sync ends with no event: the popup shows the last line of its
        // error output.
        let error = if root.exists() {
            "loopness: no project"
        } else {
            "✖"
        };
        let start = Instant::now();
        while !std::fs::read_to_string(&out)
            .unwrap_or_default()
            .contains(error)
        {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{root:?}: no error"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        server.raw(&["kill-window", "-t", &id]);
        assert_eq!(code(child), Some(CANCEL), "{root:?}");
    }
    // The live popups read the size of their terminal each second. After a resize to 80 cells, they
    // draw their frame again: the title of 14 cells has (80 - 14) / 2 = 33 cells before it.
    let wait = wait_choice("pull", folder.path());
    for (data, title, answer) in [
        (
            serde_json::json!({ "sync": sync_choice() }),
            "WORK SYNC  api",
            CANCEL,
        ),
        (
            serde_json::json!({ "wait": wait }),
            "WAITS FOR  api",
            loopness::ui::dialog::CLOSE,
        ),
    ] {
        let (tty, id) = window();
        let out = folder.path().join("resize.out");
        let data = json(data);
        std::fs::write(&stty_log, "").unwrap();
        let begin = Instant::now();
        let child = spawn(&data, &tty, std::fs::File::create(&out).unwrap().into());
        drawn(&out);
        std::thread::sleep(Duration::from_millis(1500));
        server.raw(&["resize-window", "-t", &id, "-x", "80", "-y", "40"]);
        let title = format!(
            "m{}\x1b[38;2;255;255;255;48;2;255;136;0;1m{title}",
            " ".repeat(33)
        );
        let start = Instant::now();
        while !std::fs::read_to_string(&out)
            .unwrap_or_default()
            .contains(&title)
        {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "no frame of 80 cells"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        server.raw(&["kill-window", "-t", &id]);
        assert_eq!(code(child), Some(answer));
        // It reads the size 1 time each second, not at each frame of the spinner (80 ms) or of the
        // loader (150 ms).
        let reads = std::fs::read_to_string(&stty_log)
            .unwrap()
            .lines()
            .filter(|line| *line == "size")
            .count();
        let seconds = begin.elapsed().as_secs() as usize;
        assert!(reads <= seconds + 2, "{reads} reads in {seconds} s");
    }
    // A close of a worktree whose command cannot start: its folder does not exist. The popup shows
    // the error, and it ends with its terminal.
    let data = json(serde_json::json!({
        "close": loopness::ui::worktree::CloseChoice {
            root: folder.path().join("missing"),
            ..close_choice()
        }
    }));
    let (tty, id) = window();
    let out = folder.path().join("close.out");
    let child = spawn(&data, &tty, std::fs::File::create(&out).unwrap().into());
    std::thread::sleep(Duration::from_millis(500));
    server.raw(&["send-keys", "-t", &id, "y"]);
    let start = Instant::now();
    while !std::fs::read_to_string(&out)
        .unwrap_or_default()
        .contains("os error")
    {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no error of the close"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    server.raw(&["kill-window", "-t", &id]);
    assert_eq!(code(child), Some(CANCEL));
    // A Save that cannot write the file of its answer gives Cancel.
    let missing = folder.path().join("missing/result.json");
    let saves = [
        json(
            serde_json::json!({ "model": loopness::ui::model::ModelChoice {
            result: missing.clone(),
            ..model_choice("claude-opus-5-5", "high", false)
        } }),
        ),
        json(
            serde_json::json!({ "reviewers": loopness::ui::reviewers::ReviewersChoice {
            result: missing.clone(),
            ..reviewers_choice()
        } }),
        ),
    ];
    for data in saves {
        let (tty, id) = window();
        let out = folder.path().join("save.out");
        let child = spawn(&data, &tty, std::fs::File::create(&out).unwrap().into());
        drawn(&out);
        server.raw(&["send-keys", "-t", &id, "s"]);
        assert_eq!(code(child), Some(CANCEL), "{data}");
        assert!(!missing.exists());
    }
}

/// SC580 and SC582 of `docs/scenarios/board.md`: each kind of popup that is too high for its terminal
/// of 78 x 22 cells, the inner size of a popup in a terminal of 80 x 24.
#[cfg(unix)]
#[test]
fn sc582_each_kind_of_popup_scrolls() {
    let reviewers = loopness::ui::reviewers::ReviewersChoice {
        reviewers: vec![loopness::ui::reviewers::ReviewerChoice {
            key: "codereview".to_string(),
            title: "Lead".to_string(),
            model: many_models(30),
        }],
        result: "result.json".into(),
    };
    let mut sync = sync_choice();
    sync.warnings = (1..=9).map(|number| format!("Warning {number}")).collect();
    let mut close = close_choice();
    close.files = (1..=8).map(|number| format!("file-{number}")).collect();
    close.commits = (1..=8).map(|number| format!("commit-{number}")).collect();
    let question = serde_json::json!({
        "kind": "question", "question": "Go on?", "detail": format!("{}the-end", "word ".repeat(300)),
    });
    close.commit_files = vec!["own.txt".to_string()];
    let folder = tempfile::TempDir::new().unwrap();
    wait_board(folder.path(), "pr", "");
    let checks: Vec<_> = (1..=20)
        .map(|number| serde_json::json!({ "name": format!("check-{number}"), "bucket": "pass" }))
        .collect();
    let checks = serde_json::Value::from(checks);
    let open = loopness::vcs::PullState::Open;
    wait_pull(folder.path(), PULL_URL, open, checks, None);
    // The popup, a text of its first rows, a text of its last row, and the button of its footer.
    for (data, first, last, button) in [
        (question, "Go on?", "the-end", " Yes "),
        (
            serde_json::json!({ "model": many_models(30) }),
            "Now:",
            " xhigh ",
            " Save ",
        ),
        (
            serde_json::json!({ "reviewers": reviewers }),
            "of each reviewer",
            " xhigh ",
            " Save ",
        ),
        (
            serde_json::json!({ "sync": sync }),
            "WORK SYNC",
            "Warning 9",
            " Sync ",
        ),
        (
            serde_json::json!({ "close": close }),
            "CLOSE WORKTREE",
            "own.txt",
            " OK",
        ),
        (
            serde_json::json!({ "wait": wait_choice("pull", folder.path()) }),
            "WAITS FOR",
            "Next:",
            " Open on GitHub",
        ),
    ] {
        let file = folder.path().join("data.json");
        std::fs::write(&file, data.to_string()).unwrap();
        let server = common::TmuxServer::new();
        let script = format!(
            "{}={} '{}' popup '@{}'; sleep 60",
            common::PROGRAM.0,
            common::PROGRAM.1,
            env!("CARGO_BIN_EXE_loopness"),
            file.display()
        );
        server.raw(&[
            "new-session",
            "-d",
            "-s",
            "p",
            "-x",
            "78",
            "-y",
            "22",
            "sh",
            "-c",
            &script,
        ]);
        // The screen with `mark` in the row above the buttons. The popup draws its rows from the
        // top, so its frame is complete only when the last row has the lower half blocks of a
        // button.
        let frame = |mark: &str| -> String {
            let start = std::time::Instant::now();
            loop {
                let screen = server.raw(&["capture-pane", "-p", "-t", "=p:"]);
                let row = |index: usize| screen.lines().nth(index).unwrap_or_default();
                if row(18).contains(mark) && row(21).contains('▀') {
                    return screen;
                }
                assert!(
                    start.elapsed() < common::WAIT,
                    "no complete frame with `{mark}`:\n{screen}"
                );
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        };

        let screen = frame(" below");

        assert!(
            screen.contains(first) && screen.contains(button),
            "{screen}"
        );
        assert!(!screen.contains(last), "{screen}");
        assert!(!screen.contains(" above"), "{screen}");
        server.raw(&["send-keys", "-t", "=p:", "End"]);
        let screen = frame(" above");
        assert!(screen.contains(last) && screen.contains(button), "{screen}");
        assert!(!screen.contains(" below"), "{screen}");
        server.raw(&["send-keys", "-t", "=p:", "Home"]);
        let screen = frame(" below");
        assert!(screen.contains(first), "{screen}");
    }
}

/// SC342 of `docs/scenarios/buttons.md`: the data of a popup that is not valid.
#[test]
fn sc342_the_data_of_a_popup_that_is_not_valid() {
    let popup = |data: &str| {
        let output = loopness::process::output(
            std::process::Command::new(env!("CARGO_BIN_EXE_loopness"))
                .env(common::PROGRAM.0, common::PROGRAM.1)
                .args(["popup", data]),
        )
        .unwrap();
        assert!(!output.status.success(), "{data}");
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let error = popup("abc");
    assert!(error.contains("an odd number of hex digits"), "{error}");
    let missing = std::env::temp_dir().join("loopness-no-such-popup/data.json");
    let error = popup(&format!("@{}", missing.display()));
    assert!(
        error.contains("cannot read the data of the popup in"),
        "{error}"
    );
}

/// A click on a row of `WAITS` of `kind` in a project with the state folder `state`.
fn wait_choice(kind: &str, state: &std::path::Path) -> loopness::ui::wait::WaitChoice {
    serde_json::from_value(serde_json::json!({
        "kind": kind, "service": "api", "folder": "~/shop/api", "tasks": ["B33"], "dispatch": false,
        "state": state, "root": state,
    }))
    .unwrap()
}

/// Write the board file with the task B33 of `api`, and a task of a different service.
fn wait_board(state: &std::path::Path, status: &str, note: &str) {
    let task = |id: &str, service: &str, status: &str, note: &str| {
        serde_json::json!({
            "id": id, "service": service, "title": "Move the board", "status": status, "note": note,
            "ship_at": "2026-12-12T11:39:00Z",
            "created": "2026-12-12T10:00:00Z", "updated": "2026-12-12T11:00:00Z",
        })
    };
    let items = [
        task("B33", "api", status, note),
        task("B34", "web", "pr", ""),
    ];
    let board = serde_json::json!({ "next": 35, "items": items });
    std::fs::write(state.join("board.json"), board.to_string()).unwrap();
}

/// Write `waits.json` with the pull request 83 of `api`: its URL, its state, its checks and the
/// problem of the last read.
fn wait_pull(
    state: &std::path::Path,
    url: &str,
    pull: loopness::vcs::PullState,
    checks: serde_json::Value,
    problem: Option<&str>,
) {
    let waits = serde_json::json!({ "pulls": [{
        "service": "api", "branch": "feat/waits", "read": "2026-12-12T12:01:10Z",
        "problem": problem, "tasks": ["B33"], "since": "2026-12-12T11:39:00Z",
        "pull": { "number": 83, "url": url, "base": "main", "head": "abc", "state": pull,
                  "mergeable": null, "merge_commit": null, "checks": checks },
    }]});
    std::fs::write(state.join("waits.json"), waits.to_string()).unwrap();
}

const PULL_URL: &str = "https://github.com/octo/api/pull/83";
/// 2026-12-12T12:01:30Z.
fn wait_now() -> i64 {
    loopness::messaging::log::parse_stamp("2026-12-12T12:01:30Z").unwrap()
}

fn wait_frame(popup: &loopness::ui::wait::WaitPopup) -> Frame {
    popup.frame(90, 34, wait_now(), std::time::Duration::ZERO)
}

/// The rows of the popup that have a text, with no space at the 2 ends.
fn wait_texts(popup: &loopness::ui::wait::WaitPopup) -> Vec<String> {
    let text = texts(&wait_frame(popup));
    let rows = text.lines().map(|row| row.trim().to_string());
    rows.filter(|row| !row.is_empty()).collect()
}

fn wait_check(name: &str, bucket: &str, start: &str, end: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name, "bucket": bucket,
        "startedAt": format!("2026-12-12T{start}:00Z"), "completedAt": end,
    })
}

#[test]
fn sc587_the_frame_of_the_popup_of_a_pull_request() {
    use loopness::ui::wait::WaitPopup;
    use loopness::vcs::PullState;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    wait_board(state, "pr", "");
    let year_1 = "0001-01-01T00:00:00Z";
    wait_pull(
        state,
        PULL_URL,
        PullState::Open,
        serde_json::json!([
            wait_check("checks (ubuntu)", "pass", "11:40", "2026-12-12T11:52:00Z"),
            wait_check("mutants (2 of 8)", "pending", "11:46", year_1),
            wait_check("docs", "skipping", "11:40", "2026-12-12T11:40:00Z"),
            wait_check("quality", "fail", "11:40", "2026-12-12T11:48:00Z"),
            wait_check("release", "skipping", "11:40", "2026-12-12T11:40:00Z"),
            { "name": "old", "bucket": "cancel", "startedAt": year_1, "completedAt": year_1 },
            { "name": "status", "bucket": "pass", "startedAt": "1970-01-01T00:00:00Z",
              "completedAt": "2026-12-12T11:52:00Z" },
        ]),
        None,
    );
    // The local time is 1 hour east of UTC.
    let mut popup = WaitPopup::new(wait_choice("pull", state), 3600);
    popup.read();

    let rows = wait_texts(&popup);

    let expected = [
        "WAITS FOR  api",
        "The board waits for the checks of pull request 83.",
        "Task:    B33 Move the board",
        "Branch:  feat/waits",
        PULL_URL,
        "6 of 7 checks ended.  Since 12:39 (22 min).  Last read: 13:01:10.",
        "✗ quality            8 min",
        "✗ old",
        "▂ mutants (2 of 8)  15 min",
        "✓ checks (ubuntu)   12 min",
        "✓ status",
        "– 2 skipped",
        "Next: the Architect gets CHECKS PASSED or CHECKS FAILED, and continues the loop.",
    ];
    assert_eq!(rows[..expected.len()], expected);
    // The loader has the next character after 150 ms.
    let later = popup.frame(90, 34, wait_now(), std::time::Duration::from_millis(150));
    assert!(!texts(&later).contains("▂ mutants"));
    assert!(texts(&later).contains("mutants (2 of 8)  15 min"));

    // The 2 buttons, and their keys.
    use loopness::ui::wait::WaitAnswer::{Close, Open};
    let frame = wait_frame(&popup);
    let answer = |input: &[u8]| popup.answer(input, &frame.areas).0;
    assert_eq!(answer(&click_label(&frame, "Open on GitHub")), Some(Open));
    assert_eq!(answer(&click_label(&frame, "Close")), Some(Close));
    for (key, expected) in [
        ("o", Some(Open)),
        ("O", Some(Open)),
        ("c", Some(Close)),
        ("C", Some(Close)),
        ("\r", Some(Close)),
        ("\n", Some(Close)),
        ("xo", Some(Open)),
        ("x", None),
    ] {
        assert_eq!(answer(key.as_bytes()), expected, "{key:?}");
    }
    // Half a mouse sequence waits for its rest.
    let (none, rest) = popup.answer(b"\x1b[<0;1", &frame.areas);
    assert_eq!((none, rest), (None, b"\x1b[<0;1".to_vec()));

    // A narrow popup cuts a long name, and the time stays.
    let narrow = popup.frame(30, 60, wait_now(), std::time::Duration::ZERO);
    // A long text after a label continues below its start.
    let rows = texts(&narrow);
    assert!(rows.contains("  Task:    B33 Move the"), "{rows}");
    assert!(rows.contains("\n           board"), "{rows}");
    assert!(
        texts(&narrow).contains("▂ mutants (2 of   15 min"),
        "{}",
        texts(&narrow)
    );
}

#[test]
fn sc587_the_states_and_the_end_in_the_popup() {
    use loopness::ui::wait::WaitPopup;
    use loopness::vcs::PullState;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let mut popup = WaitPopup::new(wait_choice("pull", state), 0);
    // A board file that is not valid changes nothing.
    std::fs::write(state.join("board.json"), "{").unwrap();
    popup.read();
    assert!(!texts(&wait_frame(&popup)).contains("The wait ended."));
    // No read yet, then a read with no pull request.
    wait_board(state, "pr", "");
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[1], "The board waits for the pull request of api.");
    assert_eq!(
        rows[3],
        "Since 11:00 (1 h).  The board did not read it yet."
    );
    assert_eq!(
        rows[4],
        "Next: the service opens the pull request. Then the board waits for its checks."
    );
    assert!(!texts(&wait_frame(&popup)).contains("Open on GitHub"));
    // The key does nothing with no URL.
    popup.open();
    popup.collect();

    let pass = || serde_json::json!({ "name": "tests", "bucket": "pass" });
    let fail = || serde_json::json!({ "name": "lint", "bucket": "fail" });
    for (pull, checks, first, next) in [
        (
            PullState::Open,
            serde_json::json!([]),
            "The board waits for the checks of pull request 83.",
            "Next: when no check comes in the 120 seconds",
        ),
        (
            PullState::Open,
            serde_json::json!([pass()]),
            "The checks of pull request 83 passed. The Architect got CHECKS PASSED.",
            "Next: the Architect merges the pull request, and the task ends.",
        ),
        (
            PullState::Open,
            serde_json::json!([pass(), fail()]),
            "1 check of pull request 83 failed. The Architect got CHECKS FAILED.",
            "Next: the Architect sends the cause to the service.",
        ),
        (
            PullState::Merged,
            serde_json::json!([pass()]),
            "Pull request 83 is merged.",
            "Next: the Architect ends the task.",
        ),
        (
            PullState::Closed,
            serde_json::json!([pass()]),
            "Pull request 83 is closed with no merge.",
            "Next: a person or the Architect decides.",
        ),
    ] {
        let none = checks == serde_json::json!([]);
        wait_pull(state, PULL_URL, pull, checks, Some("no network"));
        popup.read();
        let rows = wait_texts(&popup);
        assert_eq!(rows[1], first);
        assert!(!rows.iter().any(|row| row.contains("skipped")), "{rows:#?}");
        let found = rows.iter().any(|row| row.starts_with(next));
        assert!(found, "no `{next}` in {rows:#?}");
        assert!(rows.contains(&"The board cannot read GitHub: no network".to_string()));
        let start = if none { "Since 11:39" } else { "1 of 1 check " };
        let start = if first.starts_with("1 check") {
            "2 of 2 checks "
        } else {
            start
        };
        assert!(rows[5].starts_with(start), "{}", rows[5]);
    }

    // No check: the message to the Architect counts only for the head commit of the pull request.
    let none = serde_json::json!([]);
    wait_pull(state, PULL_URL, PullState::Open, none, None);
    for (head, told, first, next) in [
        (
            "abc",
            serde_json::json!([]),
            "The board waits for",
            "when no check",
        ),
        (
            "old",
            serde_json::json!(["nocheck"]),
            "The board waits for",
            "when no check",
        ),
        (
            "abc",
            serde_json::json!(["nocheck"]),
            "Pull request 83 has no check. The Architect got CHECKS NONE.",
            "the Architect merges the pull request, and the task ends.",
        ),
    ] {
        let mut board = loopness::board::load(state).unwrap();
        let seen = serde_json::json!({
            "branch": "feat/waits", "head": head, "since": "2026-12-12T11:39:00Z", "told": told,
        });
        board.items[0].pull = Some(serde_json::from_value(seen).unwrap());
        loopness::board::save(state, &board).unwrap();
        popup.read();
        let rows = wait_texts(&popup);
        assert!(rows[1].starts_with(first), "{head} {told}: {rows:#?}");
        let next = format!("Next: {next}");
        assert!(rows.iter().any(|row| row.starts_with(&next)), "{rows:#?}");
    }

    // The end of the wait: the last read stays, also when a new read has a different pull request.
    wait_board(state, "done", "merged abc1234");
    std::fs::write(state.join("waits.json"), "{}").unwrap();
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[1], "The wait ended.");
    assert_eq!(rows[2], "Task:    B33 Move the board");
    assert_eq!(rows[3], "B33 is done: merged abc1234");
    assert!(rows.contains(&PULL_URL.to_string()), "{rows:#?}");
    assert!(
        !rows.iter().any(|row| row.starts_with("Next:")),
        "{rows:#?}"
    );
    wait_board(state, "build", "");
    popup.read();
    assert_eq!(wait_texts(&popup)[3], "B33 is in build");
    // The task is not on the board: the popup keeps its title.
    std::fs::write(state.join("board.json"), r#"{"next": 35, "items": []}"#).unwrap();
    popup.read();
    let rows = wait_texts(&popup);
    let expected = [
        "The wait ended.",
        "Task:    B33 Move the board",
        "B33 is not on the board now.",
    ];
    assert_eq!(rows[1..4], expected);
    assert!(!texts(&wait_frame(&popup)).contains("in build"));

    // 1 of the 2 tasks of a wait is not on the board.
    wait_board(state, "done", "merged abc1234");
    let mut choice = wait_choice("pull", state);
    choice.tasks.insert(0, "B7".to_string());
    let mut popup = WaitPopup::new(choice, 0);
    popup.read();
    let expected = [
        "The wait ended.",
        "Task:    B33 Move the board",
        "B7 is not on the board now.",
        "B33 is done: merged abc1234",
    ];
    assert_eq!(wait_texts(&popup)[1..5], expected);
}

#[test]
fn sc587_a_hostile_waits_file() {
    use loopness::ui::wait::WaitPopup;
    use loopness::vcs::PullState;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    wait_board(state, "pr", "");
    let hostile = "\u{1b}]0;MARK\u{7}\u{1b}[2Jna\nme\u{9b}31m";
    for url in [
        "https://github.com/octo/api/pull/83\u{1b}[31m",
        "--web",
        "http://github.com/octo/api/pull/83",
        "https://github.com/octo/api/pull/",
        "https://github.com/octo/api/pull/83/files",
        "https://github.com/octo/api/issues/83",
        "https://github.com//api/pull/83",
        "https://git hub.com/octo/api/pull/83",
        "https://github.com/octo/a?i/pull/83",
        "file:///octo/api/pull/83",
    ] {
        assert!(!loopness::vcs::github::is_pull_url(url), "{url}");
        let checks = serde_json::json!([{ "name": hostile, "bucket": "pass" }]);
        wait_pull(state, url, PullState::Open, checks, Some(hostile));
        let mut popup = WaitPopup::new(wait_choice("pull", state), 0);
        popup.read();
        let frame = wait_frame(&popup);
        let rows = frame.rows.join("");
        // Only the colors of the popup itself are escape sequences.
        let own = |part: &str| {
            let end = part.find(|c: char| c.is_ascii_alphabetic());
            part.starts_with('[') && end.is_some_and(|at| "mKH".contains(&part[at..=at]))
        };
        assert!(rows.split('\x1b').skip(1).all(own), "{rows:?}");
        assert!(!rows.contains(['\u{7}', '\u{9b}', '\n']), "{rows:?}");
        assert!(texts(&frame).contains("]0;MARK[2Jname31m"));
        assert!(!texts(&frame).contains("Open on GitHub"), "{url}");
    }
    for url in [PULL_URL, "https://git.example.com/a-b/c_d.e/pull/1"] {
        assert!(loopness::vcs::github::is_pull_url(url), "{url}");
    }
}

#[test]
fn sc588_the_frame_of_the_popup_of_a_commit() {
    use loopness::ui::wait::WaitPopup;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    wait_board(state, "ship", "");
    let mut popup = WaitPopup::new(wait_choice("commit", state), 0);
    popup.read();
    assert_eq!(
        wait_texts(&popup)[4],
        "Since 11:39 (22 min).  The board did not look yet."
    );
    let commit = |files: usize, problem: Option<&str>| {
        let waits = serde_json::json!({ "commits": [{
            "service": "api", "read": "2026-12-12T12:01:10Z", "files": files, "problem": problem,
        }]});
        std::fs::write(state.join("waits.json"), waits.to_string()).unwrap();
    };
    commit(4, None);
    popup.read();

    let rows = wait_texts(&popup);

    let expected = [
        "WAITS FOR  api",
        "The board waits for your commit in api.",
        "Task:    B33 Move the board",
        "Folder:  ~/shop/api",
        "4 uncommitted files.  Since 11:39 (22 min).  Last look: 12:01:10.",
        "Next: The board looks each 30 seconds. After your commit, the task is done, and the",
        "Architect gets COMMITTED.",
    ];
    assert_eq!(rows[..expected.len()], expected);
    assert!(!texts(&wait_frame(&popup)).contains("Open on GitHub"));
    commit(1, None);
    popup.read();
    assert!(wait_texts(&popup)[4].starts_with("1 uncommitted file.  Since"));
    commit(0, Some("not a git repository"));
    popup.read();
    let rows = wait_texts(&popup);
    assert!(rows[4].starts_with("Since 11:39"), "{rows:#?}");
    assert_eq!(
        rows[5],
        "The board cannot read the folder: not a git repository"
    );

    let mut choice = wait_choice("commit", state);
    choice.dispatch = true;
    let mut popup = WaitPopup::new(choice, 0);
    popup.read();
    assert_eq!(
        wait_texts(&popup)[1],
        "The board waits for the ship dispatch of the Architect, or for your commit in api."
    );
    wait_board(state, "done", "committed abc1234");
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[1], "The wait ended.");
    assert_eq!(rows[3], "B33 is done: committed abc1234");
}

/// Write `waits.json` with the stuck reviewer `name`.
fn wait_reviewer(state: &std::path::Path, name: &str, services: &[&str], since: &str, told: &str) {
    let waits = serde_json::json!({ "reviewers": [
        { "name": name, "services": services, "since": since, "told": told },
    ]});
    std::fs::write(state.join("waits.json"), waits.to_string()).unwrap();
}

#[test]
fn sc596_the_popup_of_a_stuck_reviewer() {
    use loopness::ui::wait::WaitAnswer::{Close, Go};
    use loopness::ui::wait::WaitPopup;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let mut choice = wait_choice("reviewer", state);
    choice.service = "codereview-api".to_string();
    choice.tasks = Vec::new();
    assert_eq!(WaitPopup::size(&choice), (90, 16));
    // The local time is 1 hour east of UTC.
    let mut popup = WaitPopup::new(choice, 3600);
    let (since, told) = ("2026-12-12T11:27:00Z", "2026-12-12T11:57:10Z");
    let services = ["api (idle)", "web (no pane)"];
    wait_reviewer(state, "codereview-api", &services, since, told);
    popup.read();

    let next = [
        "Next: the Architect reads the pane, finds the run that hangs, and tells the reviewer",
        "to stop it and continue. Loopness never closes the reviewer.",
    ];
    let rows = wait_texts(&popup);
    assert_eq!(
        rows[..6],
        [
            "WAITS FOR  codereview-api",
            "The reviewer codereview-api is idle, and its review is not complete.",
            "Services: api (idle), web (no pane)",
            "Since 12:27 (34 min).  Message to the Architect: 12:57:10.",
            next[0],
            next[1],
        ]
    );

    // The 2 buttons, and their keys. `o` is the key of a pull request.
    let frame = wait_frame(&popup);
    let answer = |input: &[u8]| popup.answer(input, &frame.areas).0;
    assert_eq!(answer(&click_label(&frame, "Go to the pane")), Some(Go));
    assert_eq!(answer(&click_label(&frame, "Close")), Some(Close));
    for (key, expected) in [
        ("g", Some(Go)),
        ("G", Some(Go)),
        ("o", None),
        ("c", Some(Close)),
        ("\r", Some(Close)),
    ] {
        assert_eq!(answer(key.as_bytes()), expected, "{key:?}");
    }

    // The reviewer works again, and a different one is stuck: the popup keeps its last values.
    wait_reviewer(state, "codereview-web", &["web (idle)"], since, told);
    popup.read();
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(
        rows[..4],
        [
            "WAITS FOR  codereview-api",
            "The wait ended.",
            "Services: api (idle), web (no pane)",
            "Message to the Architect: 12:57:10.",
        ]
    );
    assert!(!texts(&wait_frame(&popup)).contains("Next: "));
    assert!(texts(&wait_frame(&popup)).contains("Go to the pane"));

    // It is stuck again. A control character of the file does not go to the terminal.
    let bad = ["api\x1b]0;x\x07 (idle)"];
    wait_reviewer(state, "codereview-api", &bad, "no time", "\x1b[2J");
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[2], "Services: api]0;x (idle)");
    assert!(rows[3].starts_with("Next: "), "{rows:#?}");
    let raw = wait_frame(&popup).rows.join("");
    assert!(!raw.contains('\x07') && !raw.contains("\x1b[2J"));

    // A long list of services continues below its start.
    let many = ["service-with-a-long-name (idle)"; 4];
    wait_reviewer(state, "codereview-api", &many, since, told);
    popup.read();
    let rows = texts(&wait_frame(&popup));
    assert!(
        rows.contains("\n            service-with-a-long-name"),
        "{rows}"
    );
}

/// Write the board file with the messages `messages`: the ID, the text, the time, the cause and the end.
fn wait_messages(state: &std::path::Path, messages: &[(u32, &str, &str, &str, Option<&str>)]) {
    let message = |(id, text, since, cause, end): &(u32, &str, &str, &str, Option<&str>)| {
        serde_json::json!({
            "id": id, "text": text, "fact": "commit", "since": since,
            "tried": "2026-12-12T12:01:10Z", "cause": cause, "end": end,
        })
    };
    let messages: Vec<_> = messages.iter().map(message).collect();
    let board = serde_json::json!({ "next": 1, "items": [], "messages": messages });
    std::fs::write(state.join("board.json"), board.to_string()).unwrap();
}

fn message_popup(state: &std::path::Path, ids: &[u32]) -> loopness::ui::wait::WaitPopup {
    let mut choice = wait_choice("message", state);
    choice.service = "architect".to_string();
    choice.tasks = Vec::new();
    choice.messages = ids.to_vec();
    // The local time is 1 hour east of UTC.
    let mut popup = loopness::ui::wait::WaitPopup::new(choice, 3600);
    popup.read();
    popup
}

const ONE: &str = "CHECKS PASSED api: pull request 7, 21 checks. Board item B1.";
const TWO: &str = "MERGED web: pull request 8, not by the loop. Board item B2.";
const DRAFT: &str = "the input line has text";

#[test]
fn sc604_the_popup_of_the_messages() {
    use loopness::ui::wait::WaitAnswer::{Close, Go};
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let since = "2026-12-12T11:58:30Z";
    wait_messages(state, &[(4, ONE, since, DRAFT, None)]);
    let mut popup = message_popup(state, &[4]);

    let rows = wait_texts(&popup);
    assert_eq!(
        rows[..8],
        [
            "WAITS FOR  architect",
            "The board has 1 message for the Architect, and it cannot type it.",
            "Cause:   the input line has text",
            "Since:   12:58 (3 min).  Last try: 13:01:10.",
            ONE,
            "Next: submit or delete the text in the input line of the Architect.",
            "The board tries again each 5 seconds.",
            rows[7].as_str(),
        ]
    );
    let frame = wait_frame(&popup);
    let answer = |input: &[u8]| popup.answer(input, &frame.areas).0;
    assert_eq!(answer(&click_label(&frame, "Go to the pane")), Some(Go));
    assert_eq!(answer(&click_label(&frame, "Close")), Some(Close));
    assert_eq!(answer(b"g"), Some(Go));
    assert_eq!(answer(b"o"), None);

    // A second message comes, with a different cause at the last try. A message with no refusal is
    // not in the popup.
    let earlier = "2026-12-12T11:51:30Z";
    let new = (6, "NEW", since, "", None);
    wait_messages(
        state,
        &[
            (4, ONE, since, "no pane", None),
            (5, TWO, earlier, "no pane", None),
            new,
        ],
    );
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(
        rows[1..7],
        [
            "The board has 2 messages for the Architect, and it cannot type them.",
            "Cause:   no pane",
            "Since:   12:51 (10 min).  Last try: 13:01:10.",
            ONE,
            TWO,
            "Next: run `loopness pane open architect`.",
        ]
    );
    assert!(!texts(&wait_frame(&popup)).contains("NEW"));

    // 1 message ended: the other one still waits.
    wait_messages(
        state,
        &[
            (4, ONE, since, DRAFT, Some("dropped")),
            (5, TWO, earlier, DRAFT, None),
        ],
    );
    popup.read();
    let rows = wait_texts(&popup);
    assert!(rows[1].starts_with("The board has 1 message "), "{rows:#?}");
    assert!(!rows.iter().any(|row| row == ONE), "{rows:#?}");

    // The Architect got the other one. The popup stays as it is when the messages go.
    wait_messages(state, &[(5, TWO, earlier, DRAFT, Some("got"))]);
    popup.read();
    let ended = [
        "WAITS FOR  architect",
        "The wait ended.",
        "The Architect got the message.",
        "Since:   12:51.  Last try: 13:01:10.",
        TWO,
        "The message is not true any more: loopness does not send it.",
        "Since:   12:58.  Last try: 13:01:10.",
        ONE,
    ];
    assert_eq!(wait_texts(&popup)[..8], ended);
    wait_messages(state, &[(9, "NEW", since, DRAFT, None)]);
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[..8], ended);
    assert!(!rows.iter().any(|row| row.contains("Next: ")), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains("Cause: ")), "{rows:#?}");
}

#[test]
fn sc604_the_texts_of_each_cause_and_each_end() {
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let since = "2026-12-12T11:58:30Z";
    let open = "Next: run `loopness pane open architect`.";
    for (cause, next) in [
        (
            "the pane waits for a person",
            "Next: answer the question in the pane of the Architect.",
        ),
        ("the CLI of the pane ended", open),
        ("no pane", open),
        (
            "tmux gave an error",
            "Next: The board tries again each 5 seconds.",
        ),
    ] {
        wait_messages(state, &[(1, ONE, since, cause, None)]);
        let rows = wait_texts(&message_popup(state, &[1]));
        assert_eq!(rows[2], format!("Cause:   {cause}"));
        assert_eq!(rows[5], next);
        let tries = |row: &&String| row.contains("The board tries again each 5 seconds.");
        assert_eq!(rows.iter().filter(tries).count(), 1, "{rows:#?}");
    }

    // No agent has a pane: `loopness pane open architect` gives an error there.
    wait_messages(state, &[(1, ONE, since, "no pane", None)]);
    let file = state.join("board.json");
    let mut board: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    board["messages"][0]["alone"] = true.into();
    std::fs::write(&file, board.to_string()).unwrap();
    let rows = wait_texts(&message_popup(state, &[1]));
    assert_eq!(rows[2], "Cause:   no pane");
    assert_eq!(
        rows[5],
        "Next: run `loopness --stop`, then `loopness`: the start restores the Architect."
    );

    let end = |end: &str, count: u32| {
        let messages: Vec<_> = (1..=count)
            .map(|id| (id, ONE, since, DRAFT, Some(end)))
            .collect();
        wait_messages(state, &messages);
        let ids: Vec<u32> = (1..=count).collect();
        // The message ended between the click and the first read of the popup.
        let rows = wait_texts(&message_popup(state, &ids));
        assert_eq!(rows[1], "The wait ended.");
        rows[2].clone()
    };
    for (name, one, more) in [
        (
            "got",
            "The Architect got the message.",
            "The Architect got the messages.",
        ),
        (
            "stays",
            "The text is in the input line of the Architect, and its CLI did not take it.",
            "The texts are in the input line of the Architect, and its CLI did not take them.",
        ),
        (
            "dropped",
            "The message is not true any more: loopness does not send it.",
            "The messages are not true any more: loopness does not send them.",
        ),
    ] {
        assert_eq!(end(name, 1), one);
        assert_eq!(end(name, 2), more);
    }

    // A control character of the board file does not go to the terminal, and a time that is not
    // valid does not show.
    let bad = "CHECKS\x1b]0;x\x07 PASSED";
    wait_messages(state, &[(1, bad, "no time", "a \x1b[2J cause", None)]);
    let popup = message_popup(state, &[1]);
    let raw = wait_frame(&popup).rows.join("");
    assert!(!raw.contains('\x07') && !raw.contains("\x1b[2J") && !raw.contains("\x1b]0"));
    let rows = wait_texts(&popup);
    assert_eq!(rows[3], "Last try: 13:01:10.");
}

/// Write the board file with B33 of `api`, a `pr` task, and 1 message. An empty `text`: no message.
fn board_with_message(
    state: &std::path::Path,
    fact: serde_json::Value,
    text: &str,
    end: Option<&str>,
) {
    wait_board(state, "pr", "");
    if text.is_empty() {
        return;
    }
    let file = state.join("board.json");
    let mut board: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    // The drop of a message takes its event away.
    let told: &[&str] = match end {
        Some("dropped") => &[],
        _ => &["passed", "failed", "nocheck"],
    };
    board["items"][0]["pull"] = serde_json::json!({
        "branch": "feat/waits", "head": "abc", "since": "2026-12-12T11:39:00Z", "told": told,
    });
    board["messages"] = serde_json::json!([{
        "id": 1, "text": text, "fact": fact, "since": "2026-12-12T11:58:30Z", "end": end,
    }]);
    std::fs::write(&file, board.to_string()).unwrap();
}

#[test]
fn sc604_a_popup_tells_the_delivery_only_after_it() {
    use loopness::ui::wait::WaitPopup;
    use loopness::vcs::PullState;
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let checks = |service: &str, head: &str, event: &str| {
        serde_json::json!({ "pull": {
            "service": service, "tasks": ["B30"], "head": head, "event": event,
        } })
    };
    let first = |popup: &mut WaitPopup| {
        popup.read();
        wait_texts(popup)[1..3].join(" ")
    };
    let new = || WaitPopup::new(wait_choice("pull", state), 0);
    let pass = serde_json::json!({ "name": "tests", "bucket": "pass" });
    let fail = serde_json::json!({ "name": "lint", "bucket": "fail" });
    for (word, event, buckets, result) in [
        (
            "CHECKS PASSED",
            "passed",
            serde_json::json!([pass]),
            "The checks of pull request 83 passed.",
        ),
        (
            "CHECKS FAILED",
            "failed",
            serde_json::json!([pass, fail]),
            "1 check of pull request 83 failed.",
        ),
        (
            "CHECKS NONE",
            "nocheck",
            serde_json::json!([]),
            "Pull request 83 has no check.",
        ),
    ] {
        wait_pull(state, PULL_URL, PullState::Open, buckets, None);
        // The message was made for B30. It is about the pull request of B33 too.
        let own = || checks("api", "abc", event);
        let line = format!("{word} api: pull request 83.");
        let got = format!("{result} The Architect got {word}.");
        let waits = format!("{result} The message {word} waits for the Architect.");
        let has = |popup: &mut WaitPopup, text: &str| {
            let row = first(popup);
            assert!(row.starts_with(text), "{text}: {row}");
        };
        let mut popup = new();
        board_with_message(state, own(), &line, None);
        has(&mut popup, &waits);
        // A good delivery with no refusal removes the message from the file.
        board_with_message(state, checks("web", "abc", event), "OTHER", None);
        has(&mut popup, &got);
        // The end in the file, for a new popup.
        for (end, text) in [
            ("got", got.clone()),
            (
                "stays",
                format!(
                    "{result} The board typed {word} into the input line of the Architect, and its CLI did not take it."
                ),
            ),
            (
                "dropped",
                match event {
                    // The board waits again before it tells this event.
                    "nocheck" => "The board waits for the checks of pull request 83.".to_string(),
                    _ => format!(
                        "{result} The message {word} is not true any more: loopness does not send it."
                    ),
                },
            ),
        ] {
            board_with_message(state, own(), &line, Some(end));
            has(&mut new(), &text);
        }
        // After the drop, the board has a new message for the event, and the Architect got it.
        let file = state.join("board.json");
        let change = |old: &str, new: &str| {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.contains(old), "{text}");
            std::fs::write(&file, text.replace(old, new)).unwrap();
        };
        change("\"told\":[]", &format!("\"told\":[\"{event}\"]"));
        has(&mut new(), &got);
        // The event has no message yet: the next read of the pull request makes it.
        if event != "nocheck" {
            change(&format!("\"told\":[\"{event}\"]"), "\"told\":[]");
            change("\"end\":\"dropped\"", "\"end\":\"got\"");
            change("\"head\":\"abc\",\"event\"", "\"head\":\"old\",\"event\"");
            has(&mut new(), &waits);
        }
        // The message of a different head commit, a different service, or a different event.
        for fact in [
            checks("api", "old", event),
            checks("web", "abc", event),
            checks("api", "abc", "merged"),
        ] {
            board_with_message(state, fact, &line, None);
            has(&mut new(), &got);
        }
    }
}

#[test]
fn sc604_the_message_of_a_stuck_reviewer_waits() {
    let folder = tempfile::TempDir::new().unwrap();
    let state = folder.path();
    let mut choice = wait_choice("reviewer", state);
    choice.service = "codereview-api".to_string();
    choice.tasks = Vec::new();
    let new = || loopness::ui::wait::WaitPopup::new(choice.clone(), 3600);
    let (since, told) = ("2026-12-12T11:27:00Z", "2026-12-12T11:57:10Z");
    let fact = |name: &str, told: &str| {
        let told = loopness::messaging::log::parse_stamp(told).unwrap();
        serde_json::json!({ "reviewer": { "name": name, "told": told } })
    };
    let own = || fact("codereview-api", told);
    let stuck = || wait_reviewer(state, "codereview-api", &["api (idle)"], since, told);
    let line = "REVIEWER IDLE codereview-api: idle for 30 minutes.";
    let got = "Since 12:27 (34 min).  Message to the Architect: 12:57:10.";
    let waits = "Since 12:27 (34 min).  The message REVIEWER IDLE waits for the Architect.";
    stuck();
    board_with_message(state, own(), line, None);
    let mut popup = new();
    popup.read();
    assert_eq!(wait_texts(&popup)[3], waits);
    // The next step stays the one of the reviewer, also when no agent has a pane.
    let file = state.join("board.json");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("\"id\":1,", "\"id\":1,\"alone\":true,")).unwrap();
    popup.read();
    let rows = wait_texts(&popup);
    assert!(
        rows[4].starts_with("Next: the Architect reads the pane"),
        "{rows:#?}"
    );

    // The reviewer works again, then the board drops the message. The popup never tells a delivery.
    wait_reviewer(state, "codereview-web", &["web (idle)"], since, told);
    popup.read();
    let rows = wait_texts(&popup);
    assert_eq!(rows[1], "The wait ended.");
    assert_eq!(
        rows[3],
        "The message REVIEWER IDLE waits for the Architect."
    );
    let dropped = "The message REVIEWER IDLE is not true any more: loopness does not send it.";
    board_with_message(state, own(), line, Some("dropped"));
    popup.read();
    assert_eq!(wait_texts(&popup)[3], dropped);
    // The end stays in the popup when the file does not have the message now.
    board_with_message(state, own(), "", None);
    popup.read();
    assert_eq!(wait_texts(&popup)[3], dropped);
    // The same is true when the file has only a different message.
    board_with_message(state, fact("codereview-web", told), line, None);
    popup.read();
    assert_eq!(wait_texts(&popup)[3], dropped);

    // The Architect got the message.
    stuck();
    board_with_message(state, own(), line, None);
    let mut popup = new();
    popup.read();
    assert_eq!(wait_texts(&popup)[3], waits);
    // A new message with the same ID is a different message.
    board_with_message(state, fact("codereview-web", told), line, None);
    popup.read();
    assert_eq!(wait_texts(&popup)[3], got);

    // The message waited, and it arrived at 13:20:05: the popup shows that time, not the time of the mark.
    board_with_message(state, own(), line, Some("got"));
    let text = std::fs::read_to_string(&file).unwrap();
    let late = "\"id\":1,\"tried\":\"2026-12-12T12:20:05Z\",";
    std::fs::write(&file, text.replace("\"id\":1,", late)).unwrap();
    let mut popup = new();
    popup.read();
    assert_eq!(
        wait_texts(&popup)[3],
        "Since 12:27 (34 min).  Message to the Architect: 13:20:05."
    );

    // A message of an earlier idle period is not the message of this one.
    board_with_message(state, fact("codereview-api", since), line, None);
    let mut popup = new();
    popup.read();
    assert_eq!(wait_texts(&popup)[3], got);
}
