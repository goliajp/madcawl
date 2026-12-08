//! What a request is for, as Fetch's request destination names it, and
//! the RFC 9218 priority it asks an HTTP/2 server for.

/// The discriminant is the value the content process sends the network
/// process; an existing one never changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Destination {
    /// `fetch()`, XMLHttpRequest and anything else with no destination
    #[default]
    Empty = 0,
    /// a top-level navigation
    Document = 1,
    /// an iframe's document
    Iframe = 2,
    Style = 3,
    /// a classic or module script
    Script = 4,
    Worker = 5,
    Font = 6,
    Image = 7,
    /// audio, video and their text tracks
    Media = 8,
}

/// Each destination's urgency (0 the most urgent, 7 the least) and
/// whether its response is of use as it arrives, as browsers ask for
/// them: documents and the sheets and scripts that block their rendering
/// first, then fonts, then everything else, images last and incremental.
pub const PRIORITIES: [(Destination, u8, bool); 9] = [
    (Destination::Document, 0, true),
    (Destination::Style, 0, false),
    (Destination::Iframe, 1, true),
    (Destination::Script, 1, false),
    (Destination::Worker, 1, false),
    (Destination::Font, 2, false),
    (Destination::Empty, 3, false),
    (Destination::Media, 4, true),
    (Destination::Image, 5, true),
];

/// RFC 9218's urgency when a request names none.
const DEFAULT_URGENCY: u8 = 3;

impl Destination {
    /// The destination of a wire value; `None` for one this stack does
    /// not know.
    pub fn from_wire(v: u64) -> Option<Destination> {
        Self::ALL.into_iter().find(|d| d.wire() == v)
    }

    /// The wire value `from_wire` reads.
    pub fn wire(self) -> u64 {
        self as u64
    }

    const ALL: [Destination; 9] = [
        Destination::Empty,
        Destination::Document,
        Destination::Iframe,
        Destination::Style,
        Destination::Script,
        Destination::Worker,
        Destination::Font,
        Destination::Image,
        Destination::Media,
    ];

    /// Its urgency and incremental flag from `PRIORITIES`.
    pub fn priority(self) -> (u8, bool) {
        PRIORITIES.iter().find(|(d, ..)| *d == self).map(|&(_, u, i)| (u, i)).expect("every destination has a priority")
    }

    /// The value of its `priority` header, a structured-field dictionary
    /// that leaves out what equals the default; `None` when all of it
    /// does.
    pub fn priority_header(self) -> Option<String> {
        let (u, i) = self.priority();
        match (u == DEFAULT_URGENCY, i) {
            (true, false) => None,
            (true, true) => Some("i".to_owned()),
            (false, false) => Some(format!("u={u}")),
            (false, true) => Some(format!("u={u}, i")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_destination_maps_to_its_priority_header() {
        let got: Vec<_> = Destination::ALL.iter().map(|d| (*d, d.priority_header())).collect();
        let want = [
            (Destination::Empty, None),
            (Destination::Document, Some("u=0, i")),
            (Destination::Iframe, Some("u=1, i")),
            (Destination::Style, Some("u=0")),
            (Destination::Script, Some("u=1")),
            (Destination::Worker, Some("u=1")),
            (Destination::Font, Some("u=2")),
            (Destination::Image, Some("u=5, i")),
            (Destination::Media, Some("u=4, i")),
        ];
        assert_eq!(got, want.map(|(d, h)| (d, h.map(str::to_owned))));
    }

    #[test]
    fn every_destination_has_one_priority_and_a_wire_value_that_reads_back() {
        for d in Destination::ALL {
            assert_eq!(PRIORITIES.iter().filter(|(p, ..)| *p == d).count(), 1, "{d:?}");
            assert_eq!(Destination::from_wire(d.wire()), Some(d));
        }
        assert_eq!(Destination::from_wire(9), None);
    }

    #[test]
    fn wire_values_are_pinned() {
        let got: Vec<_> = Destination::ALL.iter().map(|d| (*d, d.wire())).collect();
        let want = [
            (Destination::Empty, 0),
            (Destination::Document, 1),
            (Destination::Iframe, 2),
            (Destination::Style, 3),
            (Destination::Script, 4),
            (Destination::Worker, 5),
            (Destination::Font, 6),
            (Destination::Image, 7),
            (Destination::Media, 8),
        ];
        assert_eq!(got, want);
    }
}
