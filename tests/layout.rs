//! The scenarios of `docs/scenarios/layout.md`.

use loopness::session::layout::{
    self, Kind, Node, choose_column, has_width_for_a_column, place, row_limit, stack,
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
