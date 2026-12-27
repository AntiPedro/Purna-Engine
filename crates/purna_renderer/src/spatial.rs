//! Median-split bounding hierarchy with stable leaf indices and bottom-up refits.
use super::*;
#[derive(Default)]
pub(super) struct Tree {
    nodes: Vec<Node>,
    roots: Vec<usize>,
    leaves: Vec<usize>,
}
struct Node {
    lo: Vec3,
    hi: Vec3,
    parent: Option<usize>,
    kind: Kind,
}
enum Kind {
    Leaf(usize),
    Branch([usize; 2]),
}
impl Tree {
    pub fn build(boxes: &[(Vec3, Vec3)]) -> Self {
        let mut tree = Self {
            roots: Vec::new(),
            nodes: Vec::with_capacity(2 * boxes.len()),
            leaves: vec![0; boxes.len()],
        };
        if !boxes.is_empty() {
            tree.roots.push(0);
            tree.split(&mut (0..boxes.len()).collect::<Vec<_>>(), boxes, None);
        }
        tree
    }
    fn split(&mut self, ids: &mut [usize], boxes: &[(Vec3, Vec3)], parent: Option<usize>) -> usize {
        let index = self.nodes.len();
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for &i in ids.iter() {
            let (p, h) = boxes[i];
            lo = lo.min(p - h);
            hi = hi.max(p + h);
        }
        self.nodes.push(Node {
            lo,
            hi,
            parent,
            kind: Kind::Leaf(ids[0]),
        });
        if ids.len() == 1 {
            self.leaves[ids[0]] = index;
            return index;
        }
        let size = hi - lo;
        let axis = if size.x >= size.y && size.x >= size.z {
            0
        } else if size.y >= size.z {
            1
        } else {
            2
        };
        let mid = ids.len() / 2;
        ids.select_nth_unstable_by(mid, |&i, &j| boxes[i].0[axis].total_cmp(&boxes[j].0[axis]));
        let (a, b) = ids.split_at_mut(mid);
        let children = [
            self.split(a, boxes, Some(index)),
            self.split(b, boxes, Some(index)),
        ];
        self.nodes[index].kind = Kind::Branch(children);
        index
    }
    // Small append buffer: new leaves are roots until the next balanced build.
    pub fn append(&mut self, (p, h): (Vec3, Vec3)) {
        self.roots.push(self.nodes.len());
        self.leaves.push(self.nodes.len());
        self.nodes.push(Node {
            lo: p - h,
            hi: p + h,
            parent: None,
            kind: Kind::Leaf(self.leaves.len() - 1),
        });
    }
    pub fn compact(&mut self) {
        if self.roots.len() <= 128 {
            return;
        }
        let boxes = self
            .leaves
            .iter()
            .map(|&i| {
                let n = &self.nodes[i];
                ((n.lo + n.hi) * 0.5, (n.hi - n.lo) * 0.5)
            })
            .collect::<Vec<_>>();
        *self = Self::build(&boxes);
    }
    pub fn leaf(&mut self, slot: usize, (p, h): (Vec3, Vec3)) {
        let n = &mut self.nodes[self.leaves[slot]];
        n.lo = p - h;
        n.hi = p + h;
    }
    pub fn refit(&mut self) {
        for i in (0..self.nodes.len()).rev() {
            if let Kind::Branch([a, b]) = self.nodes[i].kind {
                self.nodes[i].lo = self.nodes[a].lo.min(self.nodes[b].lo);
                self.nodes[i].hi = self.nodes[a].hi.max(self.nodes[b].hi);
            }
        }
    }
    pub fn update(&mut self, slot: usize, (p, h): (Vec3, Vec3)) {
        let mut at = self.leaves[slot];
        self.nodes[at].lo = p - h;
        self.nodes[at].hi = p + h;
        while let Some(parent) = self.nodes[at].parent {
            let Kind::Branch([a, b]) = self.nodes[parent].kind else {
                break;
            };
            let lo = self.nodes[a].lo.min(self.nodes[b].lo);
            let hi = self.nodes[a].hi.max(self.nodes[b].hi);
            let n = &mut self.nodes[parent];
            if n.lo == lo && n.hi == hi {
                break;
            }
            n.lo = lo;
            n.hi = hi;
            at = parent;
        }
    }
    pub fn visible(&self, vp: Mat4) -> Vec<usize> {
        let mut result = Vec::new();
        if self.nodes.is_empty() {
            return result;
        }
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| vp.row(i));
        let planes =
            [w + x, w - x, w + y, w - y, z, w - z].map(|p| (p.truncate(), p.truncate().abs(), p.w));
        let mut stack = self.roots.clone();
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i];
            let center = (n.hi + n.lo) * 0.5;
            let half = (n.hi - n.lo) * 0.5;
            if planes
                .iter()
                .any(|(normal, abs, offset)| normal.dot(center) + abs.dot(half) + offset < 0.)
            {
                continue;
            }
            match n.kind {
                Kind::Leaf(slot) => result.push(slot),
                Kind::Branch(pair) => stack.extend(pair),
            }
        }
        result
    }
    pub fn ray(
        &self,
        eye: Vec3,
        dir: Vec3,
        refine: impl Fn(usize, f32) -> Option<f32>,
    ) -> Option<(usize, f32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut stack = self.roots.clone();
        let mut hit = None;
        let mut best = f32::INFINITY;
        'node: while let Some(i) = stack.pop() {
            let n = &self.nodes[i];
            let (mut near, mut far) = (0f32, best);
            for a in 0..3 {
                if dir[a].abs() < 1e-7 {
                    if eye[a] < n.lo[a] || eye[a] > n.hi[a] {
                        continue 'node;
                    }
                    continue;
                }
                let x = (n.lo[a] - eye[a]) / dir[a];
                let y = (n.hi[a] - eye[a]) / dir[a];
                near = near.max(x.min(y));
                far = far.min(x.max(y));
                if near > far {
                    continue 'node;
                }
            }
            match n.kind {
                Kind::Leaf(slot) if near < best => {
                    if let Some(t) = refine(slot, near).filter(|&t| t >= 0. && t < best) {
                        best = t;
                        hit = Some((slot, t));
                    }
                }
                Kind::Branch(pair) => stack.extend(pair),
                _ => {}
            }
        }
        hit
    }
}
#[test]
fn refits_after_motion() {
    let mut tree = Tree::build(&[(Vec3::ZERO, Vec3::ONE), (Vec3::Z * 5., Vec3::ONE)]);
    let hit = |t: &Tree| t.ray(-Vec3::Z * 3., Vec3::Z, |_, near| Some(near));
    assert_eq!(hit(&tree), Some((0, 2.)));
    tree.update(0, (Vec3::X * 9., Vec3::ONE));
    assert_eq!(hit(&tree), Some((1, 7.)));
}

/// Small pose sets update paths immediately. Once the traversal cost approaches
/// a full tree walk, defer the remaining branches until the end of the batch.
#[derive(Default)]
pub(super) struct Refit {
    writes: usize,
    deferred: bool,
}
impl Refit {
    pub fn set(&mut self, tree: &mut Tree, slot: usize, bounds: (Vec3, Vec3)) {
        self.writes += 1;
        self.deferred |= self.writes > tree.leaves.len() / 8;
        if self.deferred {
            tree.leaf(slot, bounds)
        } else {
            tree.update(slot, bounds)
        }
    }
    pub fn finish(self, tree: &mut Tree) {
        if self.deferred {
            tree.refit();
        }
    }
}

#[test]
fn dense_pose_batch_moves_and_restores_ray_hits() {
    let boxes = vec![(Vec3::X * 25., Vec3::ONE); 256];
    let mut tree = Tree::build(&boxes);
    for moved in [true, false] {
        let mut batch = Refit::default();
        for (i, &base) in boxes.iter().enumerate() {
            batch.set(
                &mut tree,
                i,
                if moved {
                    (Vec3::Z * i as f32, Vec3::ONE)
                } else {
                    base
                },
            );
        }
        batch.finish(&mut tree);
        let hit = tree.ray(-Vec3::Z * 3., Vec3::Z, |_, near| Some(near));
        assert_eq!(hit, moved.then_some((0, 2.)));
    }
}
