pub const TREE_WIDTH: u16 = 38;
pub const TREE_HEIGHT: u16 = 13;

pub struct Node {
    pub letter: Option<char>,
    pub code: &'static str,
    pub col: u16,
    pub row: u16,
}

pub struct Number {
    pub digit: char,
    pub code: &'static str,
}

pub const NODES: &[Node] = &[
    Node {
        letter: None,
        code: "",
        col: 3,
        row: 0,
    },
    Node {
        letter: Some('E'),
        code: ".",
        col: 4,
        row: 0,
    },
    Node {
        letter: Some('T'),
        code: "-",
        col: 2,
        row: 0,
    },
    Node {
        letter: Some('I'),
        code: "..",
        col: 5,
        row: 0,
    },
    Node {
        letter: Some('A'),
        code: ".-",
        col: 4,
        row: 3,
    },
    Node {
        letter: Some('N'),
        code: "-.",
        col: 2,
        row: 3,
    },
    Node {
        letter: Some('M'),
        code: "--",
        col: 1,
        row: 0,
    },
    Node {
        letter: Some('S'),
        code: "...",
        col: 6,
        row: 0,
    },
    Node {
        letter: Some('U'),
        code: "..-",
        col: 5,
        row: 1,
    },
    Node {
        letter: Some('R'),
        code: ".-.",
        col: 5,
        row: 3,
    },
    Node {
        letter: Some('W'),
        code: ".--",
        col: 4,
        row: 5,
    },
    Node {
        letter: Some('D'),
        code: "-..",
        col: 2,
        row: 5,
    },
    Node {
        letter: Some('K'),
        code: "-.-",
        col: 1,
        row: 3,
    },
    Node {
        letter: Some('G'),
        code: "--.",
        col: 1,
        row: 1,
    },
    Node {
        letter: Some('O'),
        code: "---",
        col: 0,
        row: 0,
    },
    Node {
        letter: Some('H'),
        code: "....",
        col: 7,
        row: 0,
    },
    Node {
        letter: Some('V'),
        code: "...-",
        col: 6,
        row: 1,
    },
    Node {
        letter: Some('F'),
        code: "..-.",
        col: 5,
        row: 2,
    },
    Node {
        letter: Some('L'),
        code: ".-..",
        col: 6,
        row: 3,
    },
    Node {
        letter: Some('P'),
        code: ".--.",
        col: 5,
        row: 5,
    },
    Node {
        letter: Some('J'),
        code: ".---",
        col: 4,
        row: 6,
    },
    Node {
        letter: Some('B'),
        code: "-...",
        col: 2,
        row: 6,
    },
    Node {
        letter: Some('X'),
        code: "-..-",
        col: 0,
        row: 5,
    },
    Node {
        letter: Some('C'),
        code: "-.-.",
        col: 1,
        row: 4,
    },
    Node {
        letter: Some('Y'),
        code: "-.--",
        col: 0,
        row: 3,
    },
    Node {
        letter: Some('Z'),
        code: "--..",
        col: 1,
        row: 2,
    },
    Node {
        letter: Some('Q'),
        code: "--.-",
        col: 0,
        row: 1,
    },
];

pub const NUMBERS: &[Number] = &[
    Number {
        digit: '0',
        code: "-----",
    },
    Number {
        digit: '1',
        code: ".----",
    },
    Number {
        digit: '2',
        code: "..---",
    },
    Number {
        digit: '3',
        code: "...--",
    },
    Number {
        digit: '4',
        code: "....-",
    },
    Number {
        digit: '5',
        code: ".....",
    },
    Number {
        digit: '6',
        code: "-....",
    },
    Number {
        digit: '7',
        code: "--...",
    },
    Number {
        digit: '8',
        code: "---..",
    },
    Number {
        digit: '9',
        code: "----.",
    },
];

pub fn node_for_code(code: &str) -> Option<&'static Node> {
    NODES.iter().find(|node| node.code == code)
}

pub fn is_valid_path(path: &str) -> bool {
    let letter_prefix = NODES.iter().any(|node| node.code.starts_with(path));
    let number_prefix =
        NUMBERS.iter().any(|number| number.code.starts_with(path));
    letter_prefix || number_prefix
}

pub fn decode(path: &str) -> Option<char> {
    if let Some(node) = node_for_code(path) {
        return node.letter;
    }
    NUMBERS
        .iter()
        .find(|number| number.code == path)
        .map(|number| number.digit)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        NODES, TREE_HEIGHT, TREE_WIDTH, decode, is_valid_path, node_for_code,
    };

    #[test]
    fn tree_has_all_letters_and_unique_positions() {
        let letters: HashSet<char> =
            NODES.iter().filter_map(|node| node.letter).collect();
        let positions: HashSet<(u16, u16)> =
            NODES.iter().map(|node| (node.col, node.row)).collect();
        assert_eq!(letters.len(), 26);
        assert_eq!(positions.len(), NODES.len());
    }

    #[test]
    fn tree_fits_inside_grid() {
        for node in NODES {
            assert!(node.col * 5 + 3 <= TREE_WIDTH);
            assert!(node.row * 2 < TREE_HEIGHT);
        }
    }

    #[test]
    fn every_node_has_a_straight_edge_from_its_parent() {
        for node in NODES.iter().filter(|node| !node.code.is_empty()) {
            let parent_code =
                node.code.strip_suffix(['.', '-']).unwrap_or_default();
            let parent = node_for_code(parent_code).expect("parent exists");
            let aligned = parent.col == node.col || parent.row == node.row;
            assert!(aligned, "bent edge to {}", node.code);
        }
    }

    #[test]
    fn numbers_and_longer_paths_decode() {
        assert_eq!(decode("-----"), Some('0'));
        assert_eq!(decode(".----"), Some('1'));
        assert_eq!(decode("...--"), Some('3'));
        assert_eq!(decode("....."), Some('5'));
        assert_eq!(decode("----."), Some('9'));
        assert_eq!(decode("..-"), Some('U'));
        assert_eq!(decode("..--"), None);
    }

    #[test]
    fn paths_validate_against_letters_and_numbers() {
        assert!(is_valid_path(""));
        assert!(is_valid_path(".-"));
        assert!(is_valid_path("..--"));
        assert!(is_valid_path("....."));
        assert!(!is_valid_path("......"));
        assert!(!is_valid_path(".-.-"));
    }
}
