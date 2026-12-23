//! A sheet of paper cut along a line (PLAN A2). Every place where the line enters the paper and leaves it again is spliced into the
//! outlines, once for each side of the cut; followed round, the outlines are then those of the pieces. So a line may cross
//! windows, go in and out many times or come round to itself, by one rule. The pieces' areas are checked against the paper's,
//! and where they do not add up nothing is cut.

use ludwig_math::area::{polygon_area, winding};
use ludwig_math::predicates::{Orientation, orient2d, orient2d_det};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point2;

/// An outline with the paper on its left: each corner, and whether the edge from it to the next is torn. A paper is its outer
/// ring, counter-clockwise, and then its windows, clockwise.
pub type Ring = Vec<(Point2, bool)>;

fn left(a: Point2, b: Point2, p: Point2) -> bool {
    orient2d(a, b, p) != Orientation::Negative
}

/// Where `p` to `q` crosses `a` to `b`: the shares of the way along the two and the point, on `a` to `b`.
fn crossing([p, q]: [Point2; 2], [a, b]: [Point2; 2]) -> Option<(f64, f64, Point2)> {
    if left(p, q, a) == left(p, q, b) || left(a, b, p) == left(a, b, q) {
        return None;
    }
    let share = |from: f64, to: f64| if from == to { 0.0 } else { (from / (from - to)).clamp(0.0, 1.0) };
    let along = share(orient2d_det(p, q, a), orient2d_det(p, q, b));
    Some((share(orient2d_det(a, b, p), orient2d_det(a, b, q)), along, a.lerp(b, along)))
}

/// A line without the loops it makes over itself, and the largest of those loops.
fn untangle(line: &[Point2]) -> (Vec<Point2>, Vec<Point2>) {
    let (mut out, mut largest): (Vec<Point2>, Vec<Point2>) = (Vec::new(), Vec::new());
    for &q in line {
        while let Some(&p) = out.last()
            && p != q
        {
            let mut first: Option<(f64, usize, Point2)> = None;
            // The segment that ends at `p` meets it there and nowhere else.
            for i in 0..out.len().saturating_sub(2) {
                if let Some((u, _, at)) = crossing([p, q], [out[i], out[i + 1]])
                    && first.is_none_or(|f| u < f.0)
                {
                    first = Some((u, i, at));
                }
            }
            let Some((_, i, at)) = first else { break };
            let mut lobe = out.split_off(i + 1);
            lobe.push(at);
            if polygon_area(&lobe).abs() > polygon_area(&largest).abs() {
                largest = lobe;
            }
            if out.last() != Some(&at) {
                out.push(at);
            }
        }
        if out.last() != Some(&q) {
            out.push(q);
        }
    }
    (out, largest)
}

/// What falls out when paper is cut along a line that is drawn to come round: a ring that does not cross itself,
/// counter-clockwise. `None` when there is nothing in it.
pub fn outline(drawn: &[Point2]) -> Option<Vec<Point2>> {
    let mut round = drawn.to_vec();
    round.extend(drawn.first());
    let (mut rest, lobe) = untangle(&round);
    if rest.len() > 1 && rest.first() == rest.last() {
        rest.pop();
    }
    let mut ring = if polygon_area(&lobe).abs() > polygon_area(&rest).abs() { lobe } else { rest };
    let area = polygon_area(&ring);
    if area < 0.0 {
        ring.reverse();
    }
    (area != 0.0).then_some(ring)
}

fn length(line: &[Point2]) -> f64 {
    line.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The line scissors follow, without its knots, and whether it is closed: its ends are within `near`, or it comes round to
/// itself for more than half its way.
pub fn line(drawn: &[Point2], near: f64) -> (Vec<Point2>, bool) {
    let round = drawn.len() > 2 && drawn[0].distance(drawn[drawn.len() - 1]) < near && length(drawn) > 3.0 * near;
    let (open, lobe) = untangle(drawn);
    if (round || 2.0 * length(&lobe) > length(drawn))
        && let Some(ring) = outline(drawn)
    {
        return (ring, true);
    }
    (open, false)
}

struct Node {
    at: Point2,
    torn: bool,
    next: usize,
}

/// Where the line crosses an outline: its segment and the share along it, the edge and the share along that.
struct Cross {
    segment: usize,
    along: f64,
    edge: usize,
    share: f64,
    at: Point2,
    enters: bool,
}

/// Joins node `from` to node `to` by a line of new nodes; from nowhere, the line is closed.
fn run(nodes: &mut Vec<Node>, line: &[Point2], torn: bool, ends: Option<(usize, usize)>) {
    let first = nodes.len();
    for &at in line {
        nodes.push(Node { at, torn, next: nodes.len() + 1 });
    }
    let (from, to) = ends.unwrap_or((nodes.len() - 1, first));
    nodes[from].next = first;
    let last = nodes.len() - 1;
    if last >= first {
        nodes[last].next = to;
    } else {
        nodes[from].next = to;
    }
}

/// The places of the keys in rising order.
fn order(keys: &[(usize, f64)]) -> Vec<usize> {
    let mut places: Vec<usize> = (0..keys.len()).collect();
    sort_by(&mut places, |&a, &b| keys[a].0.cmp(&keys[b].0).then(keys[a].1.total_cmp(&keys[b].1)));
    places
}

/// The pieces of a paper cut along a line, the largest first, each its outer ring and its windows. Empty when it stays in
/// one piece. The line does not cross itself; a closed one goes on from its last point to its first.
pub fn snip(rings: &[Ring], line: &[Point2], closed: bool, torn: bool) -> Vec<Vec<Ring>> {
    let line = &mut line.to_vec();
    let mut nodes: Vec<Node> = Vec::new();
    for ring in rings {
        let first = nodes.len();
        nodes.extend(ring.iter().zip(first + 1..).map(|(&(at, torn), next)| Node { at, torn, next }));
        if let Some(last) = nodes.last_mut() {
            last.next = first;
        }
    }
    let edges = nodes.len();
    let mut met: Vec<Cross> = Vec::new();
    for segment in 0..if closed { line.len() } else { line.len().saturating_sub(1) } {
        let way = [line[segment], line[(segment + 1) % line.len()]];
        for edge in 0..edges {
            let side = [nodes[edge].at, nodes[nodes[edge].next].at];
            if let Some((along, share, at)) = crossing(way, side) {
                let enters = !left(side[0], side[1], way[0]);
                met.push(Cross { segment, along, edge, share, at, enters });
            }
        }
    }
    let keys: Vec<(usize, f64)> = met.iter().map(|c| (c.segment, c.along)).collect();
    let mut met: Vec<&Cross> = order(&keys).into_iter().map(|k| &met[k]).collect();
    if met.is_empty() && closed {
        // Wholly on the paper or wholly off it.
        if rings.iter().filter(|r| inside(r, line[0])).count() % 2 == 1 {
            run(&mut nodes, line, torn, None);
            line.reverse();
            run(&mut nodes, line, torn, None);
        }
        return gather(&nodes, rings);
    }
    if closed && let Some(i) = met.iter().position(|c| c.enters) {
        met.rotate_left(i);
    }
    // Each crossing in use becomes two nodes: where its outline arrives, to go on along the cut, and where it goes on from.
    let (mut cuts, mut ways): (Vec<(usize, f64)>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i + 1 < met.len() {
        let [enter, exit] = [met[i], met[i + 1]];
        i += 1;
        if !enter.enters || exit.enters {
            continue;
        }
        i += 1;
        let mut steps = (exit.segment + line.len() - enter.segment) % line.len();
        if steps == 0 && exit.along < enter.along {
            steps = line.len();
        }
        let mut way: Vec<Point2> = (1..=steps).map(|k| line[(enter.segment + k) % line.len()]).collect();
        let first = nodes.len();
        for c in [enter, exit] {
            nodes.push(Node { at: c.at, torn, next: 0 });
            nodes.push(Node { at: c.at, torn: nodes[c.edge].torn, next: 0 });
            cuts.push((c.edge, -c.share));
        }
        run(&mut nodes, &way, torn, Some((first, first + 3)));
        way.reverse();
        run(&mut nodes, &way, torn, Some((first + 2, first + 1)));
        ways.push(first);
    }
    // From the edge's far end back, each crossing goes on to what follows it.
    for k in order(&cuts) {
        let (edge, arrive) = (cuts[k].0, ways[k / 2] + 2 * (k % 2));
        nodes[arrive + 1].next = nodes[edge].next;
        nodes[edge].next = arrive;
    }
    gather(&nodes, rings)
}

fn corners(ring: &Ring) -> Vec<Point2> {
    ring.iter().map(|c| c.0).collect()
}

/// A point on the outline is not in it.
fn inside(ring: &Ring, p: Point2) -> bool {
    winding(&corners(ring), p).is_some_and(|n| n != 0)
}

/// The outlines followed round, each window with the piece it is in; none when there is one piece, or they do not add up.
fn gather(nodes: &[Node], rings: &[Ring]) -> Vec<Vec<Ring>> {
    let mut seen = vec![false; nodes.len()];
    let (mut pieces, mut windows) = (Vec::new(), Vec::new());
    for start in 0..nodes.len() {
        let (mut ring, mut at) = (Ring::new(), start);
        while !seen[at] {
            seen[at] = true;
            let node = &nodes[at];
            at = node.next;
            if node.at != nodes[at].at {
                ring.push((node.at, node.torn));
            }
        }
        let area = polygon_area(&corners(&ring));
        if area > 0.0 {
            pieces.push((area, area, vec![ring]));
        } else if area < 0.0 {
            windows.push((-area, ring));
        }
    }
    for (area, window) in windows {
        // The smallest piece round it; the piece cut out along the very same line is no larger than it.
        let round = pieces
            .iter_mut()
            .filter(|(outer, _, piece)| *outer > area * (1.0 + 1e-9) && inside(&piece[0], window[0].0));
        let Some((_, net, piece)) = round.min_by(|a, b| a.0.total_cmp(&b.0)) else { return Vec::new() };
        *net -= area;
        piece.push(window);
    }
    let whole: f64 = rings.iter().map(|r| polygon_area(&corners(r))).sum();
    let total: f64 = pieces.iter().map(|p| p.1).sum();
    if pieces.len() < 2 || (total - whole).abs() > 1e-9 * whole || pieces.iter().any(|p| p.1 <= 0.0) {
        return Vec::new();
    }
    let keys: Vec<(usize, f64)> = pieces.iter().map(|p| (0, -p.1)).collect();
    order(&keys).into_iter().map(|k| std::mem::take(&mut pieces[k].2)).collect()
}
