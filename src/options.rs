//! What can be changed in settings, and how it is saved: a line for each.

/// Concert pitch in Hz.
pub const A4: std::ops::RangeInclusive<u32> = 400..=480;

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Ignore sounds that aren't strings.
    pub focus: bool,
    /// Show any note, not just the tuning's.
    pub chromatic: bool,
    /// Lock to the next string once one is in tune.
    pub advance: bool,
    pub a4: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self { focus: true, chromatic: false, advance: false, a4: 440 }
    }
}

impl Options {
    pub fn to_text(&self) -> String {
        format!("focus {}\nchromatic {}\nadvance {}\na4 {}\n", self.focus, self.chromatic, self.advance, self.a4)
    }

    /// Anything missing or unknown stays as it was at first.
    pub fn from_text(text: &str) -> Self {
        let mut o = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once(' ')) {
            match name {
                "focus" => o.focus = value.parse().unwrap_or(o.focus),
                "chromatic" => o.chromatic = value.parse().unwrap_or(o.chromatic),
                "advance" => o.advance = value.parse().unwrap_or(o.advance),
                "a4" => o.a4 = value.parse().ok().filter(|hz| A4.contains(hz)).unwrap_or(o.a4),
                _ => {}
            }
        }
        o
    }
}

#[test]
fn options_are_kept() {
    let o = Options { focus: false, chromatic: true, advance: true, a4: 432 };
    assert_eq!(Options::from_text(&o.to_text()), o);
    assert_eq!(Options::from_text("a4 9000\nfocus maybe\nnew thing\n\nx"), Options::default());
}
