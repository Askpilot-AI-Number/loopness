//! The scenarios of `docs/scenarios/layout.md`.

use loopness::session::layout::{
    self, ColumnCell, Kind, Node, choose_column, has_width_for_a_column, place, row_limit, stack,
};

/// A layout of tmux 3.7c: 3 panes, the second column with 2 panes.
const SAMPLE: &str = "21be,200x50,0,0{100x50,0,0,0,99x50,101,0[99x25,101,0,1,99x24,101,26,2]}";

/// The same layout in the JSON form of tmux 3.8 (`layout_append_v2` in `layout-custom.c`).
const SAMPLE_JSON: &str = concat!(
    r#"{"V":2,"L":{"t":"h","w":200,"h":50,"x":0,"y":0,"c":["#,
    r#"{"t":"p","w":100,"h":50,"x":0,"y":0,"a":true,"i":0,"I":"%0"},"#,
    r#"{"t":"v","w":99,"h":50,"x":101,"y":0,"c":["#,
    r#"{"t":"p","w":99,"h":25,"x":101,"y":0,"l":0,"i":1,"I":"%1"},"#,
    r#"{"t":"p","w":99,"h":24,"x":101,"y":26,"i":2,"I":"%2"}]}]}}"#
);

#[test]
fn sc100_the_layout_text() {
    let tree = layout::parse(SAMPLE).unwrap();

    assert_eq!(layout::text(&tree), SAMPLE);
    assert_eq!(layout::panes(&tree), [0, 1, 2]);
    assert_eq!(layout::checksum(&layout::print(&tree)), "21be");

    // tmux 3.8 gives JSON. loopness reads it, and gives tmux the text that each version reads.
    let json = layout::parse(SAMPLE_JSON).unwrap();
    assert_eq!(json, tree);
    assert_eq!(layout::text(&json), SAMPLE);
}

#[test]
fn sc101_the_column_of_a_new_pane() {
    let limit = row_limit(50);
    assert_eq!(limit, 4);
    // The width for a new column.
    assert_eq!(choose_column(&[1, 1], limit, true, Some(0)), None);
    // The column with the fewest panes, not the column of the Architect.
    assert_eq!(choose_column(&[1, 3, 2], limit, false, Some(0)), Some(2));
    // Each other column is full: the column of the Architect.
    assert_eq!(choose_column(&[1, 4, 4], limit, false, Some(0)), Some(0));
    // Each column is full: the fewest panes, and the column of the Architect last.
    assert_eq!(choose_column(&[4, 4, 5], limit, false, Some(0)), Some(1));
}

#[test]
fn sc102_the_ratio_of_the_other_panes() {
    let mut tree = Node {
        w: 80,
        h: 41,
        x: 0,
        y: 0,
        kind: Kind::Column(vec![Node::pane(1, 80, 30), Node::pane(2, 80, 10)]),
    };
    place(&mut tree, 0, 0, 80, 41).unwrap();

    let mut tree = stack(tree, 2, 3, true).unwrap();
    place(&mut tree, 0, 0, 80, 41).unwrap();

    let sizes = layout::pane_sizes(&tree);
    let heights: Vec<usize> = sizes.iter().map(|(_, _, h)| *h).collect();
    assert_eq!(layout::panes(&tree), [1, 2, 3]);
    // 39 rows for the cells: the new pane gets 1 of 3, and the others keep 3 to 1.
    assert_eq!(heights, [20, 6, 13]);
}

#[test]
fn sc103_the_width_for_a_column() {
    let narrow = Node::pane(1, 120, 40);
    assert!(!has_width_for_a_column(&narrow, 1, 120, 40, &[]));
    let wide = Node::pane(1, 121, 40);
    assert!(has_width_for_a_column(&wide, 1, 121, 40, &[]));
}

/// A column of the cells, with the height of the cells and of their border lines, at the top of
/// the window.
fn column(w: usize, cells: Vec<Node>) -> Node {
    let h = cells.iter().map(|cell| cell.h).sum::<usize>() + cells.len() - 1;
    let mut node = Node {
        w,
        h,
        x: 0,
        y: 0,
        kind: Kind::Column(cells),
    };
    place(&mut node, 0, 0, w, h).unwrap();
    node
}

fn heights(node: &Node) -> Vec<usize> {
    layout::pane_sizes(node)
        .iter()
        .map(|(_, _, h)| *h)
        .collect()
}

fn error<T: std::fmt::Debug>(result: anyhow::Result<T>) -> String {
    format!("{:#}", result.unwrap_err())
}

#[test]
fn sc298_a_layout_text_that_is_not_valid() {
    // With no checksum: the same tree. A first part of 4 characters that are not all hex digits
    // is not a checksum.
    let body = SAMPLE.split_once(',').unwrap().1;
    assert_eq!(layout::parse(body).unwrap(), layout::parse(SAMPLE).unwrap());
    assert_eq!(layout::parse("99x9,0,0,5").unwrap(), Node::pane(5, 99, 9));

    assert_eq!(
        error(layout::parse(&format!("{SAMPLE}x"))),
        format!(
            "layout text: text that is not expected at character {}",
            body.len()
        )
    );
    assert_eq!(
        error(layout::parse("x50,0,0,0")),
        "layout text: a number is missing at character 0"
    );
    assert_eq!(
        error(layout::parse("200x50;0,0,0")),
        "layout text: ',' is missing at character 6"
    );
    let json = |version: u32, kind: &str, id: &str| {
        format!(r#"{{"V":{version},"L":{{"t":"{kind}","w":1,"h":1,"x":0,"y":0,"I":"{id}"}}}}"#)
    };
    assert_eq!(
        layout::parse(&json(2, "p", "%7")).unwrap(),
        Node::pane(7, 1, 1)
    );
    assert_eq!(
        error(layout::parse(&json(3, "p", "%7"))),
        "layout JSON: the version 3 is not known"
    );
    assert_eq!(
        error(layout::parse(&json(2, "p", "7"))),
        "layout JSON: the pane ID `7` is not valid"
    );
    assert_eq!(
        error(layout::parse(&json(2, "q", "%7"))),
        "layout JSON: the cell type `q` is not known"
    );
}

#[test]
fn sc299_a_nested_layout() {
    // A column with a row in it, and a column in that row: the panes 1 and 2 are a column at the
    // left of the pane 3, and the pane 4 is below them.
    let text =
        "100x50,0,0[100x30,0,0{50x30,0,0[50x15,0,0,1,50x14,0,16,2],49x30,51,0,3},100x19,0,31,4]";
    let tree = layout::parse(text).unwrap();

    let stacked = stack(tree.clone(), 1, 5, true).unwrap();
    assert_eq!(layout::panes(&stacked), [1, 5, 2, 3, 4]);
    // The cell of the pane 3 in the outer column is the row, with the column of the panes 1 and 2:
    // 2 rows for the top pane 1, 1 row for the pane 2 and 1 border line.
    assert_eq!(
        layout::column_cell(&tree, 3),
        Some(ColumnCell {
            height: 30,
            min: 4,
            even: 24,
        })
    );
    // The pane 1 has its own column in the row: only that column changes.
    let mut resized = tree.clone();
    assert_eq!(layout::resize_cell(&mut resized, 1, 10).unwrap(), 10);
    assert_eq!(heights(&resized), [10, 19, 30, 19]);
}

#[test]
fn sc300_the_limits_of_a_layout() {
    // The last pane of a column.
    let alone = column(80, vec![Node::pane(1, 80, 10)]);
    assert_eq!(layout::remove(alone, 1), None);

    // A window that is too small.
    let mut row = Node {
        w: 2,
        h: 10,
        x: 0,
        y: 0,
        kind: Kind::Row(vec![Node::pane(1, 1, 10), Node::pane(2, 1, 10)]),
    };
    assert_eq!(
        error(place(&mut row, 0, 0, 2, 10)),
        "the window is too narrow for the layout"
    );
    // 1 column for each pane and 1 for the border line is enough.
    place(&mut row, 0, 0, 3, 10).unwrap();
    let mut two = column(80, vec![Node::pane(1, 80, 5), Node::pane(2, 80, 5)]);
    assert_eq!(
        error(place(&mut two, 0, 0, 80, 2)),
        "the window has too few rows for the layout"
    );
    assert!(!has_width_for_a_column(&Node::pane(1, 2, 3), 1, 2, 3, &[]));

    // No cell, and no pane.
    assert_eq!(
        error(stack(two.clone(), 9, 3, true)),
        "the layout has no cell of the panes [9]"
    );
    assert_eq!(
        error(layout::resize_cell(&mut Node::pane(1, 80, 10), 1, 5)),
        "the pane is alone in its column"
    );
    assert_eq!(
        error(layout::resize_cell(&mut two, 9, 5)),
        "the layout has no pane %9"
    );
    let mut wide = Node {
        w: 80,
        h: 10,
        x: 0,
        y: 0,
        kind: Kind::Row(vec![Node::pane(1, 40, 10), Node::pane(2, 39, 10)]),
    };
    assert_eq!(
        error(layout::resize_cell(&mut wide, 9, 5)),
        "the layout has no pane %9"
    );

    // Each other cell is at its smallest height: the cell below gives the rows, and for the last
    // cell, the cell above.
    let mut low = column(
        80,
        vec![
            Node::pane(1, 80, 6),
            Node::pane(2, 80, 1),
            Node::pane(3, 80, 1),
        ],
    );
    assert_eq!(layout::resize_cell(&mut low, 1, 4).unwrap(), 4);
    assert_eq!(heights(&low), [4, 3, 1]);
    let mut lowest = column(
        80,
        vec![
            Node::pane(1, 80, 2),
            Node::pane(2, 80, 1),
            Node::pane(3, 80, 1),
        ],
    );
    assert_eq!(layout::resize_cell(&mut lowest, 3, 2).unwrap(), 1);
    assert_eq!(heights(&lowest), [2, 1, 1]);

    // The rounding loses a row: the largest cell gets it.
    let mut even = column(
        80,
        vec![
            Node::pane(1, 80, 3),
            Node::pane(2, 80, 2),
            Node::pane(3, 80, 2),
            Node::pane(4, 80, 2),
        ],
    );
    assert_eq!(layout::resize_cell(&mut even, 1, 2).unwrap(), 2);
    assert_eq!(heights(&even).iter().sum::<usize>(), 9);
    assert_eq!(heights(&even)[0], 2);

    // The top pane needs 2 rows, and the column has no row to give.
    let mut full = column(
        80,
        vec![
            Node::pane(1, 80, 1),
            Node::pane(2, 80, 1),
            Node::pane(3, 80, 1),
        ],
    );
    assert_eq!(
        error(layout::resize_cell(&mut full, 1, 1)),
        "the column has too few rows"
    );
}

#[test]
fn sc597_a_box_leaves_the_height_of_the_other_boxes() {
    let tree = || {
        let heights = [20, 7, 11, 5];
        let panes = (1..).zip(heights).map(|(id, h)| Node::pane(id, 80, h));
        column(80, panes.collect())
    };
    // The box 4 needs 12 rows. Without `kept`, the box 2 gives a row too.
    let mut shared = tree();
    assert_eq!(layout::resize_cell(&mut shared, 4, 12).unwrap(), 12);
    assert_eq!(heights(&shared), [16, 6, 9, 12]);
    let mut beside = tree();
    let given = layout::resize_cell_beside(&mut beside, 4, 12, &[2]).unwrap();
    assert_eq!(given, 12);
    assert_eq!(heights(&beside), [15, 7, 9, 12]);
    // The column cannot give all rows: the box 2 still keeps its height.
    let mut low = tree();
    let given = layout::resize_cell_beside(&mut low, 4, 60, &[2]).unwrap();
    assert_eq!(given, 43 - 7 - 2 - 1);
    assert_eq!(heights(&low), [2, 7, 1, 33]);
    // A column in a row: the same rule.
    let mut row = Node {
        w: 161,
        h: 46,
        x: 0,
        y: 0,
        kind: Kind::Row(vec![tree(), Node::pane(9, 80, 46)]),
    };
    place(&mut row, 0, 0, 161, 46).unwrap();
    let given = layout::resize_cell_beside(&mut row, 4, 12, &[2]).unwrap();
    assert_eq!(given, 12);
    assert_eq!(heights(&row), [15, 7, 9, 12, 46]);
}

#[test]
fn sc597_boxes_in_1_column_come_to_rest() {
    // 2 or 3 services, each with its box below it, in each height of the column. In turn, each box
    // asks for its rows as `review box` does. No box changes a height after some rounds: before, the
    // boxes of a low column took the rows from each other at each read.
    for wanted in [vec![7, 7], vec![7, 2], vec![2, 2, 2], vec![7, 8, 7]] {
        let boxes: Vec<u32> = (1..=wanted.len() as u32).map(|at| at * 2).collect();
        let small = 3 * wanted.len();
        for more in 0..40 {
            let cells = boxes.iter().flat_map(|id| {
                let rows = if *id == 2 { 2 + more } else { 2 };
                [Node::pane(id - 1, 80, rows), Node::pane(*id, 80, 1)]
            });
            let mut tree = column(80, cells.collect());
            let mut changes = 0;
            for round in 0..10 {
                changes = 0;
                for (id, rows) in boxes.iter().zip(&wanted) {
                    let others: Vec<u32> = boxes.iter().copied().filter(|b| b != id).collect();
                    let mut new = tree.clone();
                    if layout::fit_cell(&mut new, *id, *rows, &others).unwrap() {
                        assert!(round < 5, "{wanted:?} with {more} rows more");
                        tree = new;
                        changes += 1;
                    }
                }
            }
            assert_eq!(changes, 0);
            // Each box has its rows when the services keep 1 row, and the top pane 2 rows.
            let sum = wanted.iter().sum::<usize>() + wanted.len() + 1;
            if small + more >= sum {
                let sizes = heights(&tree);
                let got: Vec<usize> = sizes.into_iter().skip(1).step_by(2).collect();
                assert_eq!(got, wanted, "{more} rows more");
            }
        }
    }

    // The box 2 has too many rows, and only the box 3 can take them: no change.
    let mut full = column(
        80,
        vec![
            Node::pane(1, 80, 2),
            Node::pane(2, 80, 5),
            Node::pane(3, 80, 2),
        ],
    );
    assert!(!layout::fit_cell(&mut full, 2, 2, &[3]).unwrap());
    // The column has no row to give.
    let mut low = column(80, vec![Node::pane(1, 80, 2), Node::pane(2, 80, 1)]);
    assert!(!layout::fit_cell(&mut low, 2, 2, &[]).unwrap());
}

#[test]
fn sc597_the_title_line_of_a_box_at_the_top() {
    // The cell of a pane at the top of the window has its title line too: 7 rows need 8 cells.
    let mut top = column(80, vec![Node::pane(1, 80, 2), Node::pane(2, 80, 30)]);
    assert!(layout::fit_cell(&mut top, 1, 7, &[]).unwrap());
    assert_eq!(heights(&top), [8, 24]);
    // The height is correct now.
    assert!(!layout::fit_cell(&mut top, 1, 7, &[]).unwrap());
    // The pane below it has its title line in the border.
    assert!(layout::fit_cell(&mut top, 2, 7, &[]).unwrap());
    assert_eq!(heights(&top), [25, 7]);
    // The column cannot give all rows: the second try changes nothing.
    assert!(layout::fit_cell(&mut top, 1, 60, &[]).unwrap());
    assert_eq!(heights(&top), [31, 1]);
    assert!(!layout::fit_cell(&mut top, 1, 60, &[]).unwrap());
    // In a row: a box in the first line of the window, and a box below.
    let columns = [1, 3].map(|id| {
        let cells = vec![Node::pane(id, 80, 2), Node::pane(id + 1, 80, 30)];
        column(80, cells)
    });
    let mut row = Node {
        w: 161,
        h: 33,
        x: 0,
        y: 0,
        kind: Kind::Row(columns.to_vec()),
    };
    place(&mut row, 0, 0, 161, 33).unwrap();
    assert!(layout::fit_cell(&mut row, 3, 2, &[]).unwrap());
    assert!(layout::fit_cell(&mut row, 2, 4, &[]).unwrap());
    assert_eq!(heights(&row), [28, 4, 3, 29]);
}

#[test]
fn sc597_the_swaps_to_an_order() {
    let swaps = |order: &[u32], wanted: &[u32]| layout::swaps(order.to_vec(), wanted);
    assert_eq!(swaps(&[1, 2, 3], &[1, 2, 3]).unwrap(), []);
    // Each swap puts 1 pane at its place: (the pane, the pane that is there).
    assert_eq!(swaps(&[1, 3, 2], &[1, 2, 3]).unwrap(), [(2, 3)]);
    assert_eq!(swaps(&[1, 2, 3], &[3, 1, 2]).unwrap(), [(3, 1), (1, 2)]);
    // A pane opened or closed after the read of the layout.
    let text = "the panes of the window changed during the command";
    assert_eq!(error(swaps(&[1, 2, 3], &[1, 2])), text);
    assert_eq!(error(swaps(&[1, 2], &[1, 2, 3])), text);
}
