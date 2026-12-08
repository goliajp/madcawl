//! What a request is for, as Fetch's request destination names it, and
//! the RFC 9218 priority it asks an HTTP/2 server for.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Destination {
    /// `fetch()`, XMLHttpRequest and anything else with no destination
    #[default]
    Empty,
    /// a top-level navigation
    Document,
    /// an iframe's document
    Iframe,
    Style,
    /// a classic or module script
    Script,
    Worker,
    Font,
    Image,
    /// audio, video and their text tracks
    Media,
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
        Self::ALL.get(usize::try_from(v).ok()?).copied()
    }

    /// The wire value `from_wire` reads.
    pub fn wire(self) -> u64 {
        Self::ALL.iter().position(|d| *d == self).expect("every destination is listed") as u64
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
}
