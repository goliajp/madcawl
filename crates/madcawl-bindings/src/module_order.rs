//! The cycles of the modules being linked: their strongly connected
//! components by static import (Tarjan's algorithm, with an explicit
//! stack so that a deep graph does not use the native one).

use std::collections::HashMap;

pub(crate) struct Cycles {
    /// The component of each module.
    comp: HashMap<u32, usize>,
}

impl Cycles {
    /// Whether an import of `a` from `b` stays inside a cycle: they are
    /// one module, or in one component.
    pub(crate) fn same(&self, a: u32, b: u32) -> bool {
        a == b || self.comp.get(&a).is_some_and(|c| self.comp.get(&b) == Some(c))
    }
}

/// The components of `nodes`, following `deps` only to other `nodes`.
pub(crate) fn cycles(nodes: &[u32], deps: impl Fn(u32) -> Vec<u32>) -> Cycles {
    let at: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, &m)| (m, i)).collect();
    let n = nodes.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let edges: Vec<Vec<usize>> = nodes.iter().map(|&m| deps(m).iter().filter_map(|d| at.get(d).copied()).collect()).collect();
    let (mut next, mut stack, mut comp) = (0, Vec::new(), HashMap::new());
    for start in 0..n {
        if index[start] != usize::MAX {
            continue;
        }
        let mut work = vec![(start, 0usize)];
        (index[start], low[start], on[start]) = (next, next, true);
        next += 1;
        stack.push(start);
        while let Some(&(v, e)) = work.last() {
            if let Some(&w) = edges[v].get(e) {
                work.last_mut().expect("a node").1 += 1;
                if index[w] == usize::MAX {
                    (index[w], low[w], on[w]) = (next, next, true);
                    next += 1;
                    stack.push(w);
                    work.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            work.pop();
            if let Some(&(u, _)) = work.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    comp.insert(nodes[w], v);
                    if w == v {
                        break;
                    }
                }
            }
        }
    }
    Cycles { comp }
}

#[cfg(test)]
mod tests {
    use super::cycles;

    #[test]
    fn modules_in_one_cycle_share_a_component() {
        // 1 -> 2 -> 3 -> 1, 3 -> 4, 4 -> 9 (not being linked)
        let deps = |m: u32| match m {
            1 => vec![2],
            2 => vec![3],
            3 => vec![1, 4],
            4 => vec![9],
            _ => vec![],
        };
        let c = cycles(&[4, 3, 2, 1], deps);
        assert!(c.same(1, 3) && c.same(2, 1) && c.same(4, 4));
        assert!(!c.same(3, 4) && !c.same(4, 9));
    }
}
