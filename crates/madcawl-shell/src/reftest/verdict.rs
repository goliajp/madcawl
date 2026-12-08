//! How a case's references combine into one verdict, as wptrunner
//! walks them.

use super::Fuzzy;

/// A picture a case compares: the test page or its reference `i`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Pic {
    Test,
    Ref(usize),
}

/// One comparison: the two pictures, whether they must match (`==`) or
/// differ (`!=`), and the allowance they are judged under.
type Step = (Pic, Pic, bool, Fuzzy);

/// The comparisons after `from` that check the `!=` references `ne`:
/// `from` against the first, then the test page against each of them,
/// all exact but the first, judged under `first`.
fn mismatch_walk(from: Pic, first: Fuzzy, ne: &[usize]) -> Vec<Step> {
    let Some((&m1, rest)) = ne.split_first() else {
        return Vec::new();
    };
    let mut steps = vec![(from, Pic::Ref(m1), false, first)];
    let mut prev = m1;
    for &m in rest {
        steps.push((Pic::Ref(prev), Pic::Test, false, Fuzzy::EXACT));
        steps.push((Pic::Test, Pic::Ref(m), false, Fuzzy::EXACT));
        prev = m;
    }
    steps
}

/// Whether a case whose references are `==` (true) or `!=` (false) as
/// `refs` says passes, with the difference that decided it, comparing
/// pictures with `diff`. It follows wptrunner: `ReftestTest.from_manifest`
/// (wptrunner/wpttest.py) turns the references into one chain per `==`
/// reference, the test page matching it and that reference differing
/// from the first `!=` one, then the first `!=` reference differing from
/// the test page and the test page from each later one; with no `==`
/// reference the chain starts with the test page against the first `!=`
/// one. `RefTestImplementation.run_test` (wptrunner/executors/base.py)
/// passes the case when any chain passes all its comparisons. Only the
/// first comparison of each chain takes the case's fuzzy allowance;
/// every later one is exact, the test page's included. So with one `==` and one `!=`
/// reference the test page is never compared with the `!=` one. On a
/// pass the difference is the chain's first comparison, on a failure
/// the comparison that broke the first chain.
pub(super) fn verdict(
    refs: &[bool],
    fuzzy: Fuzzy,
    mut diff: impl FnMut(Pic, Pic) -> std::io::Result<(u64, u8)>,
) -> std::io::Result<(bool, u64, u8)> {
    let pick =
        |want: bool| -> Vec<usize> { (0..refs.len()).filter(|&i| refs[i] == want).collect() };
    let (eq, ne) = (pick(true), pick(false));
    let chains: Vec<Vec<Step>> = match eq.is_empty() {
        true => vec![mismatch_walk(Pic::Test, fuzzy, &ne)],
        false => eq
            .iter()
            .map(|&r| {
                let mut c = vec![(Pic::Test, Pic::Ref(r), true, fuzzy)];
                c.extend(mismatch_walk(Pic::Ref(r), Fuzzy::EXACT, &ne));
                c
            })
            .collect(),
    };
    let mut broke = None;
    'chains: for chain in &chains {
        let mut first = None;
        for &(a, b, must_match, f) in chain {
            let (n, max) = diff(a, b)?;
            first.get_or_insert((n, max));
            if f.equal(n, max) != must_match {
                broke.get_or_insert((n, max));
                continue 'chains;
            }
        }
        let (n, max) = first.expect("a case has at least one reference");
        return Ok((true, n, max));
    }
    let (n, max) = broke.expect("a case has at least one reference");
    Ok((false, n, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The verdict over pictures that are one gray level each, the test
    /// page `test` and reference `i` `refs[i].1`: two pictures differ in
    /// one pixel by the gap between their levels. The comparisons made
    /// are kept in `made`.
    fn judged(test: u8, refs: &[(bool, u8)], fuzzy: Fuzzy, made: &mut Vec<(Pic, Pic)>) -> bool {
        let level = |p: Pic| match p {
            Pic::Test => test,
            Pic::Ref(i) => refs[i].1,
        };
        let must: Vec<bool> = refs.iter().map(|r| r.0).collect();
        verdict(&must, fuzzy, |a, b| {
            made.push((a, b));
            let d = level(a).abs_diff(level(b));
            Ok((u64::from(d > 0), d))
        })
        .unwrap()
        .0
    }

    const NEAR: Fuzzy = Fuzzy {
        max_diff: (0, 5),
        total: (0, 10),
    };

    #[test]
    fn references_are_combined_as_wptrunner_walks_them() {
        let mut made = Vec::new();
        let mut j = |t, r: &[(bool, u8)], f| judged(t, r, f, &mut made);
        // one `==` reference matching is enough, and every `!=` one must differ
        assert!(j(10, &[(true, 99), (true, 10)], Fuzzy::EXACT));
        assert!(!j(10, &[(true, 10), (false, 10)], Fuzzy::EXACT), "all-ne");
        assert!(!j(10, &[(false, 50), (false, 10)], Fuzzy::EXACT));
        assert!(j(10, &[(false, 50), (false, 60)], Fuzzy::EXACT));
        // the fuzzy allowance makes a near `!=` reference equal when the
        // test page is compared with it first
        assert!(!j(10, &[(false, 12)], NEAR));
        // later `!=` comparisons are exact: a near one still differs
        assert!(j(10, &[(false, 50), (false, 12)], NEAR));
        assert!(j(10, &[(true, 11), (false, 50), (false, 12)], NEAR));
        // after a near `==` match, the `!=` reference is compared with
        // that `==` reference, exactly
        assert!(j(10, &[(true, 12), (false, 14)], NEAR));
        assert!(!j(10, &[(true, 12), (false, 12)], NEAR));
        // with one `==` and one `!=` reference, the test page is never
        // compared with the `!=` one: here they are the same picture
        made.clear();
        assert!(judged(10, &[(true, 12), (false, 10)], NEAR, &mut made));
        assert_eq!(made, [(Pic::Test, Pic::Ref(0)), (Pic::Ref(0), Pic::Ref(1))]);
        // with two, it is
        made.clear();
        assert!(!judged(
            10,
            &[(true, 12), (false, 10), (false, 50)],
            NEAR,
            &mut made
        ));
        assert_eq!(
            made,
            [
                (Pic::Test, Pic::Ref(0)),
                (Pic::Ref(0), Pic::Ref(1)),
                (Pic::Ref(1), Pic::Test)
            ]
        );
        // a `==` reference left after one passed is not looked at
        made.clear();
        assert!(judged(
            10,
            &[(true, 10), (true, 99)],
            Fuzzy::EXACT,
            &mut made
        ));
        assert_eq!(made, [(Pic::Test, Pic::Ref(0))]);
    }
}
