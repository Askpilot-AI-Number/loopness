//! The scenarios SC388 and SC389 of `docs/scenarios/init.md`: the rows and the keys of the question
//! form. They need no terminal, so each system runs them.

use loopness::ui::form::{Choice, End, Form, Given, Head, Kind, Question};

const UP: &str = "\x1b[A";
const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";
const LEFT: &str = "\x1b[D";
const SHIFT_TAB: &str = "\x1b[Z";

fn choice(value: &str, detail: &str) -> Choice {
    Choice {
        value: value.to_lowercase(),
        label: value.to_string(),
        detail: detail.to_string(),
    }
}

fn question(
    id: &str,
    step: &'static str,
    kind: Kind<'static>,
    default: &[&str],
) -> Question<'static> {
    Question {
        id: id.to_string(),
        step,
        title: format!("The {id}"),
        help: format!("Help for {id}."),
        kind,
        default: default.iter().map(|text| text.to_string()).collect(),
    }
}

/// 4 kinds of questions. The integration flow has 1 question more.
fn questions(given: &Given) -> Vec<Question<'static>> {
    let no_space = |text: &str| text.contains(' ').then(|| "No space.".to_string());
    let mut questions = vec![
        question("name", "Project", Kind::Text(Box::new(no_space)), &["shop"]),
        question(
            "flow",
            "Project",
            Kind::One(vec![choice("Trunk", "1 branch"), choice("Integration", "")]),
            &["trunk"],
        ),
    ];
    if given
        .get("flow")
        .is_some_and(|flow| flow[0] == "integration")
    {
        questions.push(question(
            "branch",
            "Project",
            Kind::Text(Box::new(no_space)),
            &["develop"],
        ));
    }
    let folders = ["Api", "Web", "Old"].map(|name| choice(name, "folder"));
    questions.push(question(
        "services",
        "Services",
        Kind::Many(folders.to_vec()),
        &["api", "web"],
    ));
    questions.push(question(
        "new",
        "Services",
        Kind::List(Box::new(no_space)),
        &[],
    ));
    questions
}

fn form() -> Form<'static> {
    let head = Head {
        title: "Set up".to_string(),
        detail: "~/code/shop".to_string(),
        text: "What the form does.".to_string(),
    };
    Form::new(head, Box::new(questions))
}

/// Type `keys`. The result is the end of the form.
fn press(form: &mut Form, keys: &str) -> Option<End> {
    let (end, rest) = form.input(keys.as_bytes());
    assert!(rest.is_empty(), "{keys:?}: {rest:?}");
    end
}

fn screen(form: &Form, width: usize, height: usize) -> String {
    let rows = form.frame(width, height);
    assert!(rows.len() <= height, "{} rows: {rows:#?}", rows.len());
    for row in &rows {
        assert!(row.chars().count() <= width, "{row:?}");
    }
    let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
    rows.join("\n")
}

fn given(form: &Form, id: &str) -> String {
    form.given().get(id).expect(id).join(" ")
}

#[test]
fn sc388_the_rows_of_the_form() {
    let mut form = form();
    let line = "─".repeat(50);

    // A text, in a window with no space for the banner.
    assert_eq!(
        screen(&form, 50, 14),
        format!(
            "  Set up  ~/code/shop\n  What the form does.\n{line}\n  ■ Project    □ Services    □ Submit\n\n  \
             The name                       question 1 of 4\n  Help for name.\n\n  ❯ shop▏\n\n{line}\n  \
             Enter record   ← previous   → next   Ctrl-C can…"
        )
    );
    // The banner of 1 row needs 3 rows more, and the banner of 5 rows needs 7.
    let small = "\n  █  █  █  Loopness\n\n  Set up";
    assert!(!screen(&form, 80, 14).contains('█'));
    assert!(screen(&form, 80, 15).starts_with(small));
    assert!(screen(&form, 80, 18).starts_with(small));
    let large = screen(&form, 80, 19);
    assert_eq!(large.matches("▄▄▄      ▄▄▄      ▄▄▄").count(), 1, "{large}");
    assert_eq!(large.matches("███      ███      ███").count(), 3, "{large}");
    assert!(screen(&form, 76, 40).starts_with(small));
    assert!(!screen(&form, 77, 40).starts_with(small));
    // A wrong text shows its error. The end of a long text is at the cursor.
    press(&mut form, " b\r");
    assert!(screen(&form, 80, 24).contains("\n  ❯ shop b▏\n    ✗ No space.\n"));
    press(&mut form, &"x".repeat(60));
    assert!(screen(&form, 40, 24).contains(&format!("\n  ❯ {}▏\n", "x".repeat(34))));

    // 1 choice, with the steps and the number of the question.
    let mut form = super_form("\r");
    let text = screen(&form, 80, 24);
    assert!(text.contains("question 2 of 4"), "{text}");
    assert!(
        text.contains("\n  ❯ 1. Trunk        1 branch\n    2. Integration\n"),
        "{text}"
    );
    assert!(text.ends_with("  ↑↓ select   Enter record   ← previous   → next   Ctrl-C cancel"));
    press(&mut form, DOWN);
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("\n    1. Trunk        1 branch\n  ❯ 2. Integration\n"),
        "{text}"
    );

    // More choices, with their marks. A step with each answer is complete.
    press(&mut form, &format!("{UP}\r"));
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("\n  ✓ Project    ■ Services    □ Submit\n"),
        "{text}"
    );
    assert!(
        text.contains("\n  ❯ ■ Api  folder\n    ■ Web  folder\n    □ Old  folder\n"),
        "{text}"
    );
    assert!(
        text.contains("  ↑↓ move   Space select   Enter record   ← previous"),
        "{text}"
    );
    press(&mut form, &DOWN.repeat(2));

    // A list, and the last page.
    press(&mut form, "\rqueue\rjobs");
    let text = screen(&form, 80, 24);
    assert!(text.contains("\n    ✓ queue\n  ❯ jobs▏\n"), "{text}");
    assert!(
        text.contains("  Enter add, empty to go on   Backspace remove   ←"),
        "{text}"
    );
    press(&mut form, "\r\r");
    assert_eq!(
        screen(&form, 50, 18),
        format!(
            "  Set up  ~/code/shop\n  What the form does.\n{line}\n  ✓ Project    ✓ Services    ■ Submit\n\n  \
             Check your answers\n\n    The name              shop\n    The flow              Trunk\n    \
             The services          Api, Web\n    The new               queue, jobs\n\n  \
             ❯ 1. Submit the answers\n    2. Go to the first question\n\n{line}\n  \
             ↑↓ select   Enter   ← previous   Ctrl-C cancel"
        )
    );
    // A narrow window cuts the texts. The folder keeps its end.
    let text = screen(&form, 20, 30);
    assert!(text.contains("\n  Set up  …code/shop\n"), "{text}");
    assert!(text.contains("\n  ■ Submit\n\n"), "{text}");
    assert!(text.contains("\n    The name  shop\n"), "{text}");
    assert!(text.contains("\n    The serv… Api, …\n"), "{text}");
    let row = "  ✓ Project    ✓ Services    ■ Submit";
    let width = row.chars().count();
    assert!(screen(&form, width, 30).contains(&format!("\n{row}\n")));
    assert!(screen(&form, width - 1, 30).contains("\n  ■ Submit\n"));
}

#[test]
fn sc388_a_list_that_is_longer_than_the_window() {
    let letters = || {
        let choices = ["A", "B", "C", "D", "E", "F"].map(|name| choice(name, ""));
        question("letter", "", Kind::One(choices.to_vec()), &[])
    };
    let mut form = Form::one(letters);
    // The rows between the title with its help and the line above the keys.
    let body = |form: &Form, height: usize| {
        let text = screen(form, 40, height);
        let start = text.find("The letter\n").expect(&text) + 11;
        let end = text[start..].find("\n\n─").expect(&text) + start;
        text[start..end].to_string()
    };
    let all = "  ❯ 1. A\n    2. B\n    3. C\n    4. D\n    5. E\n    6. F";
    let help = "  Help for letter.\n\n";
    assert_eq!(body(&form, 14), format!("{help}{all}"));
    assert_eq!(
        body(&form, 13),
        format!("{help}\n  ❯ 1. A\n    2. B\n    3. C\n    ↓ 3 more")
    );
    press(&mut form, "4");
    assert_eq!(
        body(&form, 13),
        format!("{help}    ↑ 1 more\n    2. B\n    3. C\n  ❯ 4. D\n    ↓ 2 more")
    );
    // A lower window has no help.
    press(&mut form, "6");
    assert_eq!(body(&form, 11), "\n    ↑ 4 more\n    5. E\n  ❯ 6. F\n");
    assert_eq!(body(&form, 10), "\n    ↑ 5 more\n  ❯ 6. F\n");
    assert_eq!(body(&form, 9), "\n  ❯ 6. F");
    assert_eq!(body(&form, 8), "\n  ❯ 6. F");
    // The columns of a choice: the detail gets the space that the label leaves.
    let form = Form::one(|| {
        let choices = vec![choice("Trunk", "1 branch"), choice("Integration", "more")];
        question("flow", "", Kind::One(choices), &[])
    });
    let text = screen(&form, 26, 24);
    assert!(
        text.contains("\n  ❯ 1. Trunk        1 bra…\n    2. Integration  more\n"),
        "{text}"
    );
    let text = screen(&form, 14, 24);
    assert!(text.contains("\n  ❯ 1. Trunk\n    2. Integr…\n"), "{text}");
}

#[test]
fn sc388_each_window_from_40_x_12() {
    // The long texts of init, in each state of the form.
    let long = |given: &Given| {
        let mut all = questions(given);
        for question in &mut all {
            question.help =
                "Give the path of each other folder that is a service. Leave it empty to go on."
                    .to_string();
        }
        all
    };
    let keys = [
        "\r",
        "\r",
        " \r",
        "a\rb\rc\rd\re\rf\r",
        "g h\r",
        "\x7f\x7f\x7f\r",
        DOWN,
    ];
    for (width, height) in [(40, 12), (80, 12), (60, 14), (80, 24), (100, 30), (200, 60)] {
        let head = Head {
            title: "Set up a project".to_string(),
            detail: "~/code/a-project-with-a-long-name/of-the-company/and-its-team".to_string(),
            text:
                "Your project, your services and your agents. Nothing changes before the last step."
                    .to_string(),
        };
        let mut form = Form::new(head, Box::new(long));
        for key in keys {
            let text = screen(&form, width, height);
            assert!(
                text.contains('❯') || text.contains('✗'),
                "{width} x {height}: {text}"
            );
            assert!(
                text.contains("\n  ↑↓") || text.contains("\n  Enter"),
                "{text}"
            );
            press(&mut form, key);
        }
        // The second choice of the last page is on the screen.
        let text = screen(&form, width, height);
        assert!(
            text.contains("❯ 2. Go to the first question"),
            "{width} x {height}: {text}"
        );
    }
}

/// The form after the keys `keys`.
fn super_form(keys: &str) -> Form<'static> {
    let mut form = form();
    assert_eq!(press(&mut form, keys), None);
    form
}

#[test]
fn sc389_the_keys_of_the_form() {
    // Enter takes each default, and the last Enter submits.
    let mut form = super_form("\r\r\r\r");
    assert_eq!(press(&mut form, "\r"), Some(End::Submit));
    assert_eq!(given(&form, "name"), "shop");
    assert_eq!(given(&form, "flow"), "trunk");
    assert_eq!(given(&form, "services"), "api web");
    assert_eq!(given(&form, "new"), "");
    assert_eq!(
        form.summary()[3],
        ("The new".to_string(), "none".to_string())
    );

    // A text: Backspace takes 1 character, also one with 2 bytes, and a control key does nothing.
    let mut form = super_form("\x7f\x08ü\x7f\x01y-\x08\x08y\r");
    assert_eq!(given(&form, "name"), "shy");
    // A key of no use does nothing: Page Up, and Down in a text.
    let before = screen(&form, 80, 24);
    press(&mut form, "\x1b[5~");
    assert_eq!(screen(&form, 80, 24), before);
    press(&mut form, &format!("{LEFT}{DOWN}"));
    assert!(screen(&form, 80, 24).contains("❯ shy▏"));
    press(&mut form, "\r");
    // The form stays on the question until the text is valid.
    press(&mut form, LEFT);
    press(&mut form, &"\x7f".repeat(9));
    press(&mut form, "a b\r");
    assert!(screen(&form, 80, 24).contains("✗ No space."));
    press(&mut form, "\x7f");
    assert!(
        !screen(&form, 80, 24).contains("✗"),
        "a key removes the error"
    );
    press(&mut form, "\x7fb\r");
    assert_eq!(given(&form, "name"), "ab");

    // 1 choice: the arrows stop at the ends, and a number selects. A number with no choice does
    // nothing.
    let mut form = super_form(&format!("\r{UP}{DOWN}{DOWN}{DOWN}\r"));
    assert_eq!(given(&form, "flow"), "integration");
    press(&mut form, &format!("{LEFT}13{DOWN}{UP}\r"));
    assert_eq!(given(&form, "flow"), "trunk");
    press(&mut form, &format!("{LEFT}2\r"));
    assert_eq!(given(&form, "flow"), "integration");

    // That answer brings 1 more question. The way back shows each answer again, and the way forward
    // goes only over a question that has its answer.
    assert!(screen(&form, 80, 24).contains("question 3 of 5"));
    press(&mut form, RIGHT);
    assert!(screen(&form, 80, 24).contains("question 3 of 5"));
    press(&mut form, LEFT);
    assert!(screen(&form, 80, 24).contains("question 2 of 5"));
    press(&mut form, SHIFT_TAB);
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("question 1 of 5") && text.contains("❯ shop▏"),
        "{text}"
    );
    // The first question has no question before it.
    press(&mut form, LEFT);
    assert!(screen(&form, 80, 24).contains("question 1 of 5"));
    press(&mut form, &format!("{RIGHT}\t"));
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("question 3 of 5") && text.contains("❯ develop▏"),
        "{text}"
    );
    press(&mut form, LEFT);
    assert!(screen(&form, 80, 24).contains("❯ 2. Integration"));
    // The other flow has no such question.
    press(&mut form, "1\r");
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("question 3 of 4") && text.contains("The services"),
        "{text}"
    );

    // More choices: Space marks the selected choice, and a second Space takes the mark away. The
    // values have the order of the choices.
    press(&mut form, &format!(" {DOWN}{DOWN} \r"));
    assert_eq!(given(&form, "services"), "web old");
    press(&mut form, &format!("{LEFT} {DOWN} \r"));
    assert_eq!(given(&form, "services"), "api old");
    press(&mut form, &format!("{LEFT} 3 \r"));
    assert_eq!(given(&form, "services"), "");

    // A number after the last choice selects nothing.
    let mut short = Form::one(|| {
        question(
            "two",
            "",
            Kind::One(vec![choice("A", ""), choice("B", "")]),
            &[],
        )
    });
    assert_eq!(press(&mut short, "3\r"), Some(End::Submit));
    assert_eq!(given(&short, "two"), "a");

    // A list: a name 1 time, with no error in it. Backspace in an empty field takes the last name.
    press(&mut form, "a\rb\ra\r");
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("\n  ❯ a▏\n    ✗ `a` is in the list already.\n"),
        "{text}"
    );
    press(&mut form, "\x7f\x7fc d\r");
    assert!(screen(&form, 80, 24).contains("✗ No space."));
    press(&mut form, "\x7f\x7f\r\r");
    assert_eq!(given(&form, "new"), "a c");

    // The last page: the second choice goes to the first question, and the answers stay.
    press(&mut form, &format!("{DOWN}{DOWN}\r"));
    let text = screen(&form, 80, 24);
    assert!(
        text.contains("question 1 of 4") && text.contains("❯ shop▏"),
        "{text}"
    );
    press(&mut form, &RIGHT.repeat(9));
    assert!(screen(&form, 80, 24).contains("Check your answers"));
    press(&mut form, LEFT);
    assert!(screen(&form, 80, 24).contains("✓ c\n"));
    press(&mut form, RIGHT);
    assert_eq!(press(&mut form, "2\x03"), Some(End::Cancel));

    // 1 question with no last page: its answer ends the form.
    let mut form = Form::one(|| {
        let choices = vec![choice("Keep", ""), choice("Replace", "")];
        question("change", "", Kind::One(choices), &[])
    });
    let line = "─".repeat(40);
    assert_eq!(
        screen(&form, 40, 24),
        format!(
            "{line}\n\n  The change\n  Help for change.\n\n  ❯ 1. Keep\n    2. Replace\n\n{line}\n  \
             ↑↓ select   Enter record   Ctrl-C can…"
        )
    );
    assert_eq!(press(&mut form, &format!("{DOWN}\r")), Some(End::Submit));
    assert_eq!(given(&form, "change"), "replace");
    // The start of a key at the end of the input waits for its rest.
    let (end, rest) = form.input(b"\x1b[");
    assert_eq!((end, rest.as_slice()), (None, b"\x1b[".as_slice()));
}
