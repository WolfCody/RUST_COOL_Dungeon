// SPDX-License-Identifier: GPL-3.0-or-later
//! Ordered, directed room graph over a checked compressed adjacency list.
//! A step from a room costs that room's price. Equal-distance edges preserve
//! insertion order during path descent, exactly as Graph.java does.

use std::{cmp::Reverse, collections::BinaryHeap};

#[derive(Default)]
pub struct RoomGraph {
    queue: BinaryHeap<Reverse<(i32, usize)>>,
    fifo: Vec<usize>,
}

fn valid_graph(offsets: &[i32], edges: &[i32], n: usize) -> Option<()> {
    if offsets.len() != n.checked_add(1)?
        || offsets.first() != Some(&0)
        || *offsets.last()? as usize != edges.len()
        || offsets.windows(2).any(|v| v[0] < 0 || v[0] > v[1])
        || edges.iter().any(|&v| v < 0 || v as usize >= n)
    {
        return None;
    }
    Some(())
}

fn neighbours<'a>(offsets: &[i32], edges: &'a [i32], node: usize) -> &'a [i32] {
    &edges[offsets[node] as usize..offsets[node + 1] as usize]
}

impl RoomGraph {
    /// All nonnegative weights are supported. Return None for an arithmetic
    /// overflow or malformed input so the adapter can preserve legacy hooks.
    pub fn distances(
        &mut self,
        offsets: &[i32],
        edges: &[i32],
        costs: &[i32],
        focus: usize,
        dist: &mut [i32],
    ) -> Option<()> {
        let n = costs.len();
        valid_graph(offsets, edges, n)?;
        if focus >= n || dist.len() != n || costs.iter().any(|&v| v < 0) {
            return None;
        }
        dist.fill(i32::MAX);
        dist[focus] = 0;
        // Uniform prices (including zero) are common in room generation.
        // Every room is reached at most once, so no priority queue is needed.
        if costs.iter().all(|&cost| cost == costs[focus]) {
            let price = costs[focus];
            self.fifo.clear();
            self.fifo.try_reserve(n).ok()?;
            self.fifo.push(focus);
            let mut head = 0;
            while head < self.fifo.len() {
                let node = self.fifo[head];
                head += 1;
                let links = neighbours(offsets, edges, node);
                if links.is_empty() {
                    continue;
                }
                let next = dist[node].checked_add(price)?;
                for &edge in links {
                    let index = edge as usize;
                    if dist[index] > next {
                        dist[index] = next;
                        self.fifo.push(index);
                    }
                }
            }
            return Some(());
        }
        self.queue.clear();
        self.queue.try_reserve(edges.len().saturating_add(1)).ok()?;
        self.queue.push(Reverse((0, focus)));
        while let Some(Reverse((distance, node))) = self.queue.pop() {
            if dist[node] != distance {
                continue;
            }
            let links = neighbours(offsets, edges, node);
            if links.is_empty() {
                continue;
            }
            let next = distance.checked_add(costs[node])?;
            for &edge in links {
                let index = edge as usize;
                if dist[index] > next {
                    dist[index] = next;
                    self.queue.push(Reverse((next, index)));
                }
            }
        }
        Some(())
    }
}

/// Descend the pre-existing distance map. A disconnected or zero-cost plateau
/// returns None as in the Java implementation, even if a route exists.
pub fn build_path(
    offsets: &[i32],
    edges: &[i32],
    distances: &[i32],
    from: usize,
    to: usize,
    result: &mut Vec<i32>,
) -> Option<bool> {
    let n = distances.len();
    valid_graph(offsets, edges, n)?;
    if from >= n || to >= n {
        return None;
    }
    result.clear();
    result.try_reserve(n).ok()?;
    let mut current = from;
    while current != to {
        let mut min = distances[current];
        let mut best = current;
        for &edge in neighbours(offsets, edges, current) {
            let next = edge as usize;
            if distances[next] < min {
                best = next;
                min = distances[next];
            }
        }
        if best == current {
            return Some(false);
        }
        result.push(best as i32);
        current = best;
    }
    Some(true)
}

/// Evaluate a tentative hidden door. The CSR contains normal edges as positive
/// indices and edges through the tentative door encoded as bitwise complements.
/// Keep the final map from 'from', including any re-opened connection.
#[derive(Default)]
pub struct HiddenDoorGraph {
    offsets: Vec<i32>,
    open_edges: Vec<i32>,
    graph: RoomGraph,
}

pub struct HiddenDoorRequest<'a> {
    pub offsets: &'a [i32],
    pub edges: &'a [i32],
    pub costs: &'a [i32],
    pub destinations: &'a [i32],
    pub from: usize,
    pub to: usize,
    pub secrets: bool,
}

impl HiddenDoorGraph {
    fn filter(&mut self, input: &HiddenDoorRequest<'_>, reopen: bool) -> Option<()> {
        self.offsets.clear();
        self.open_edges.clear();
        self.offsets.try_reserve(input.offsets.len()).ok()?;
        self.open_edges.try_reserve(input.edges.len()).ok()?;
        self.offsets.push(0);
        for range in input.offsets.windows(2) {
            for &edge in &input.edges[range[0] as usize..range[1] as usize] {
                if edge >= 0 {
                    self.open_edges.push(edge);
                } else if reopen {
                    self.open_edges.push(!edge);
                }
            }
            self.offsets.push(self.open_edges.len().try_into().ok()?);
        }
        Some(())
    }

    pub fn evaluate(&mut self, input: HiddenDoorRequest<'_>, dist: &mut [i32]) -> Option<bool> {
        let n = input.costs.len();
        if input.offsets.len() != n.checked_add(1)?
            || input.offsets.first() != Some(&0)
            || usize::try_from(*input.offsets.last()?).ok()? != input.edges.len()
            || input.offsets.windows(2).any(|v| v[0] < 0 || v[0] > v[1])
            || input
                .edges
                .iter()
                .any(|&v| (if v < 0 { !v } else { v }) as usize >= n)
            || !input.edges.iter().any(|&v| v < 0)
            || input.from >= n
            || input.to >= n
            || input.destinations.len() != n
            || input.destinations.iter().any(|&v| v != 0 && v != 1)
            || dist.len() != n
        {
            return None;
        }
        self.filter(&input, false)?;
        self.graph.distances(
            &self.offsets,
            &self.open_edges,
            input.costs,
            input.from,
            dist,
        )?;
        let count = |dist: &[i32]| {
            dist.iter()
                .zip(input.destinations)
                .filter(|&(d, included)| *d != i32::MAX && *included == 1)
                .count()
        };
        let mut recompute = false;
        let reopen = if input.secrets {
            if count(dist) < 2 {
                true
            } else {
                self.graph.distances(
                    &self.offsets,
                    &self.open_edges,
                    input.costs,
                    input.to,
                    dist,
                )?;
                recompute = true;
                count(dist) < 2
            }
        } else {
            dist[input.to] == i32::MAX
        };
        if reopen {
            self.filter(&input, true)?;
        }
        if reopen || recompute {
            self.graph.distances(
                &self.offsets,
                &self.open_edges,
                input.costs,
                input.from,
                dist,
            )?;
        }
        // Regular floors reopen even if a directed graph remains disconnected.
        Some(reopen || (!input.secrets && dist[input.to] == i32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighted_cycles_zero_cost_ties_and_disconnected_rooms() {
        // 0 -> 2,1. 1 -> 3. 2 -> 3. 3 -> 0. 4 is isolated.
        let offsets = [0, 2, 3, 4, 5, 5];
        let edges = [2, 1, 3, 3, 0];
        let mut graph = RoomGraph::default();
        let mut dist = [0; 5];
        graph
            .distances(&offsets, &edges, &[2, 6, 0, 1, 1], 0, &mut dist)
            .unwrap();
        assert_eq!(dist, [0, 2, 2, 2, i32::MAX]);
        graph
            .distances(&offsets, &edges, &[2, 1, 1, 1, 1], 3, &mut dist)
            .unwrap();
        assert_eq!(dist, [1, 3, 3, 0, i32::MAX]);
        graph
            .distances(&offsets, &edges, &[1; 5], 0, &mut dist)
            .unwrap();
        assert_eq!(dist, [0, 1, 1, 2, i32::MAX]);
        graph
            .distances(&offsets, &edges, &[0; 5], 0, &mut dist)
            .unwrap();
        assert_eq!(dist, [0, 0, 0, 0, i32::MAX]);
        let mut result = Vec::new();
        assert_eq!(
            build_path(&offsets, &edges, &[3, 1, 1, 0, i32::MAX], 0, 3, &mut result),
            Some(true)
        );
        assert_eq!(result, [2, 3]);
        assert_eq!(
            build_path(&offsets, &edges, &dist, 4, 3, &mut result),
            Some(false)
        );
        assert_eq!(
            build_path(&offsets, &edges, &dist, 3, 3, &mut result),
            Some(true)
        );
        assert!(result.is_empty());
    }

    #[test]
    fn weighted_directed_graph_matches_fifo_reference_for_every_four_room_adjacency_mask() {
        let mut graph = RoomGraph::default();
        let mut edges = Vec::new();
        for mask in 0u32..4096 {
            let mut offsets = [0; 5];
            edges.clear();
            let mut bit = 0;
            for u in 0..4 {
                for v in 0..4 {
                    if u == v {
                        continue;
                    }
                    if mask & (1 << bit) != 0 {
                        edges.push(v as i32);
                    }
                    bit += 1;
                }
                offsets[u + 1] = edges.len() as i32;
            }
            let costs = [0, 1, 3, 11];
            for focus in 0..4 {
                let mut expected = [i32::MAX; 4];
                expected[focus] = 0;
                let mut q = std::collections::VecDeque::from([focus]);
                while let Some(u) = q.pop_front() {
                    for &v in neighbours(&offsets, &edges, u) {
                        let v = v as usize;
                        let d = expected[u] + costs[u];
                        if expected[v] > d {
                            expected[v] = d;
                            q.push_back(v);
                        }
                    }
                }
                let mut actual = [0; 4];
                graph
                    .distances(&offsets, &edges, &costs, focus, &mut actual)
                    .unwrap();
                assert_eq!(actual, expected, "mask {mask}, focus {focus}");
            }
        }
    }

    #[test]
    fn rejects_malformed_and_overflowing_inputs() {
        let mut graph = RoomGraph::default();
        let mut d = [0; 3];
        assert!(graph
            .distances(&[0, 1, 2, 3], &[1, 2, 0], &[i32::MAX - 1, 2, 0], 0, &mut d)
            .is_none());
        assert!(graph
            .distances(&[0, 1, 2, 3], &[1, 3, 0], &[1, 1, 1], 0, &mut d)
            .is_none());
        assert!(graph
            .distances(&[0, 2, 1, 3], &[1, 2, 0], &[1, 1, 1], 0, &mut d)
            .is_none());
        assert!(graph
            .distances(&[0, 1, 2, 3], &[1, 2, 0], &[-1, 2, 0], 0, &mut d)
            .is_none());
    }
    #[test]
    fn hidden_door_graph_handles_bridges_loops_and_connection_only_components() {
        let mut graph = HiddenDoorGraph::default();
        // 0 <-> 1, 1 <-> 2 through the tentative door, 2 <-> 3.
        let offsets = [0, 1, 3, 5, 6];
        let edges = [1, 0, !2, !1, 3, 2];
        let mut dist = [0; 4];
        for (secrets, destinations, reopen, expected) in [
            (false, [1; 4], true, [1, 0, 1, 2]),
            (true, [1; 4], false, [1, 0, i32::MAX, i32::MAX]),
            (true, [1, 1, 0, 1], true, [1, 0, 1, 2]),
            (true, [0, 1, 1, 1], true, [1, 0, 1, 2]),
        ] {
            assert_eq!(
                graph.evaluate(
                    HiddenDoorRequest {
                        offsets: &offsets,
                        edges: &edges,
                        costs: &[1; 4],
                        destinations: &destinations,
                        from: 1,
                        to: 2,
                        secrets,
                    },
                    &mut dist
                ),
                Some(reopen)
            );
            assert_eq!(dist, expected);
        }
        assert_eq!(
            graph.evaluate(
                HiddenDoorRequest {
                    offsets: &[0, 1],
                    edges: &[!7],
                    costs: &[1],
                    destinations: &[1],
                    from: 0,
                    to: 0,
                    secrets: false,
                },
                &mut [0]
            ),
            None
        );
    }
}
