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
