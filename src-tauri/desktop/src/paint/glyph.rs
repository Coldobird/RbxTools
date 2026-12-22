//! Glyphs: axis-aligned SVG paths, and which points they cover.

/// A shape made of axis-aligned SVG path data on a square grid.
#[derive(Clone, Copy)]
pub struct Glyph {
    pub grid: u32,
    pub path: &'static str,
}

/// The vertical edges of a glyph's path, for nonzero winding tests.
pub struct Edges(Vec<(f32, f32, f32)>);

impl Glyph {
    pub fn edges(&self) -> Edges {
        let mut edges = Vec::new();
        let mut tokens = Tokens(self.path);
        let (mut start, mut at) = ((0., 0.), (0., 0.));
        let mut command = 'M';
        while let Some(token) = tokens.next_command_or_number() {
            if let Token::Command(next) = token {
                command = next;
                if command.eq_ignore_ascii_case(&'z') {
                    if at.0 == start.0 && at.1 != start.1 {
                        edges.push((at.0, at.1, start.1));
                    }
                    debug_assert!(at.0 == start.0 || at.1 == start.1, "glyph paths must be axis-aligned");
                    at = start;
                    continue;
                }
                continue;
            }
            let Token::Number(value) = token else { unreachable!() };
            let relative = command.is_ascii_lowercase();
            match command.to_ascii_uppercase() {
                'M' => {
                    let y = tokens.number();
                    at = if relative { (at.0 + value, at.1 + y) } else { (value, y) };
                    start = at;
                    // Further pairs after a moveto are linetos.
                    command = if relative { 'l' } else { 'L' };
                }
                'L' => {
                    let y = tokens.number();
                    let to = if relative { (at.0 + value, at.1 + y) } else { (value, y) };
                    debug_assert!(to.0 == at.0 || to.1 == at.1, "glyph paths must be axis-aligned");
                    if to.0 == at.0 && to.1 != at.1 {
                        edges.push((at.0, at.1, to.1));
                    }
                    at = to;
                }
                'H' => at.0 = if relative { at.0 + value } else { value },
                'V' => {
                    let y = if relative { at.1 + value } else { value };
                    edges.push((at.0, at.1, y));
                    at.1 = y;
                }
                other => panic!("unsupported glyph path command {other}"),
            }
        }
        Edges(edges)
    }
}

impl Edges {
    /// Whether a point is inside the path: a ray from it towards +x has a nonzero winding number.
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        let winding: i32 = self
            .0
            .iter()
            .filter(|(ex, ..)| *ex > x)
            .map(|&(_, y0, y1)| {
                if y0 <= y && y < y1 {
                    1
                } else if y1 <= y && y < y0 {
                    -1
                } else {
                    0
                }
            })
            .sum();
        winding != 0
    }
}

enum Token {
    Command(char),
    Number(f32),
}

struct Tokens<'a>(&'a str);

impl Tokens<'_> {
    fn next_command_or_number(&mut self) -> Option<Token> {
        self.0 = self.0.trim_start_matches([' ', ',', '\n']);
        let first = self.0.chars().next()?;
        if first.is_ascii_alphabetic() {
            self.0 = &self.0[1..];
            return Some(Token::Command(first));
        }
        let end = self.0[1..].find(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(self.0.len(), |i| i + 1);
        let (number, rest) = self.0.split_at(end);
        self.0 = rest;
        Some(Token::Number(number.parse().expect("bad number in glyph path")))
    }

    fn number(&mut self) -> f32 {
        match self.next_command_or_number() {
            Some(Token::Number(value)) => value,
            _ => panic!("glyph path is missing a coordinate"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::design::icons;

    #[test]
    fn plus_glyph_fills_its_cross_at_native_size() {
        let edges = icons::PLUS.edges();
        let inside = |x: u32, y: u32| edges.contains((x as f32 + 0.5, y as f32 + 0.5));
        assert!(inside(11, 5) && inside(5, 11) && inside(11, 11));
        assert!(!inside(5, 5) && !inside(19, 19) && !inside(3, 11));
    }

    #[test]
    fn pause_glyph_keeps_its_holes() {
        let edges = icons::PAUSE.edges();
        let inside = |x: f32, y: f32| edges.contains((x, y));
        assert!(inside(4.5, 4.5) && inside(12.5, 4.5));
        assert!(!inside(6.5, 10.5) && !inside(14.5, 10.5), "the bars are outlines with hollow centres");
    }
}
