// Ported from echarts/src/chart/graph/forceHelper.ts — keep in sync with upstream
/*
* A third-party license is embedded for some of the code in this file:
* Some formulas were originally copied from "d3.js" with some
* modifications made for this project.
* (See more details in the comment of the method "step" below.)
* The use of the source code of this file is also subject to the terms
* and consitions of the license of "d3.js" (BSD-3Clause, see
* </licenses/LICENSE-d3>).
*/

use std::cell::{Cell, OnceCell, RefCell};

use jsvalue::Value;
use zrender::core::platform;
use zrender::core::vector::{self as vec2, scaleAndAdd, VectorArray};
use zrender::core::BoundingRect;

/// upstream: `InputNode` and `LayoutNode`
#[derive(Debug, Clone, Default)]
pub struct LayoutNode {
    /// None until `ForceLayout::new` has put it somewhere
    pub p: Option<VectorArray>,
    pub fixed: bool,
    /// Weight
    pub w: f64,
    /// Repulsion
    pub rep: f64,
    pub pp: VectorArray,
}

impl LayoutNode {
    pub fn point(&self) -> VectorArray {
        self.p.expect("the layout has set the position")
    }
}

/// upstream: `InputEdge` and `LayoutEdge`, with the member that `forceLayout.ts` adds
#[derive(Debug, Clone, Default)]
pub struct LayoutEdge {
    pub ignoreForceLayout: bool,
    /// The indices of the nodes
    pub n1: usize,
    pub n2: usize,

    /// Distance
    pub d: f64,

    pub curveness: f64,
}

pub struct LayoutCfg {
    pub gravity: Value,
    pub friction: Value,
    pub rect: BoundingRect,
}

type BeforeStepCallback = Box<dyn Fn(&mut [LayoutNode], &[LayoutEdge])>;
type AfterStepCallback = Box<dyn Fn(&[LayoutNode], &[LayoutEdge], bool)>;

/// upstream: `ForceLayoutInstance`, what `forceLayout` returns
pub struct ForceLayout {
    nodes: RefCell<Vec<LayoutNode>>,
    edges: Vec<LayoutEdge>,
    center: VectorArray,
    gravity: f64,
    initialFriction: f64,
    friction: Cell<f64>,

    beforeStepCallback: OnceCell<BeforeStepCallback>,
    afterStepCallback: OnceCell<AfterStepCallback>,
}

impl ForceLayout {
    /// upstream: `forceLayout(inNodes, inEdges, opts)`
    pub fn new(mut nodes: Vec<LayoutNode>, edges: Vec<LayoutEdge>, opts: LayoutCfg) -> ForceLayout {
        let rect = opts.rect;
        let width = rect.width;
        let height = rect.height;
        let center = [rect.x + width / 2.0, rect.y + height / 2.0];
        // let scale = opts.scale || 1;
        let gravity = opts.gravity.or(0.1).to_number();

        // Init position
        for n in &mut nodes {
            let p = *n.p.get_or_insert_with(|| {
                let x = width * (platform::random() - 0.5) + center[0];
                let y = height * (platform::random() - 0.5) + center[1];
                [x, y]
            });
            n.pp = p;
        }

        // Formula in 'Graph Drawing by Force-directed Placement'
        // let k = scale * Math.sqrt(width * height / nodes.length);
        // let k2 = k * k;

        // (With a friction that is no finite number, the steps of upstream never finish.)
        let initialFriction = Some(opts.friction.or(0.6).to_number()).filter(|friction| friction.is_finite()).unwrap_or(0.6);
        ForceLayout {
            nodes: RefCell::new(nodes),
            edges,
            center,
            gravity,
            initialFriction,
            friction: Cell::new(initialFriction),
            beforeStepCallback: OnceCell::new(),
            afterStepCallback: OnceCell::new(),
        }
    }

    pub fn warmUp(&self) {
        self.friction.set(self.initialFriction * 0.8);
    }

    pub fn setFixed(&self, idx: usize) {
        self.nodes.borrow_mut()[idx].fixed = true;
    }

    pub fn setUnfixed(&self, idx: usize) {
        self.nodes.borrow_mut()[idx].fixed = false;
    }

    /// Before step hook
    pub fn beforeStep(&self, cb: impl Fn(&mut [LayoutNode], &[LayoutEdge]) + 'static) {
        let _ = self.beforeStepCallback.set(Box::new(cb));
    }

    /// After step hook
    pub fn afterStep(&self, cb: impl Fn(&[LayoutNode], &[LayoutEdge], bool) + 'static) {
        let _ = self.afterStepCallback.set(Box::new(cb));
    }

    /// Some formulas were originally copied from "d3.js"
    /// https://github.com/d3/d3/blob/b516d77fb8566b576088e73410437494717ada26/src/layout/force.js
    /// with some modifications made for this project.
    /// See the license statement at the head of this file.
    ///
    /// @return `finished`, with which upstream calls a callback
    pub fn step(&self) -> bool {
        let mut nodes = self.nodes.borrow_mut();
        let edges = &self.edges;
        if let Some(beforeStepCallback) = self.beforeStepCallback.get() {
            beforeStepCallback(&mut nodes, edges);
        }

        let friction = self.friction.get();

        for e in edges {
            if e.ignoreForceLayout {
                continue;
            }
            let [n1, n2] = [&nodes[e.n1], &nodes[e.n2]];
            let [w1, w2] = [n1.w, n2.w];
            let [fixed1, fixed2] = [n1.fixed, n2.fixed];

            let v12 = vec2::sub(n2.point(), n1.point());
            let d = vec2::len(v12) - e.d;
            let mut w = w2 / (w1 + w2);

            if w.is_nan() {
                w = 0.0;
            }

            let v12 = vec2::normalize(v12);

            if !fixed1 {
                let n1 = &mut nodes[e.n1];
                n1.p = Some(scaleAndAdd(n1.point(), v12, w * d * friction));
            }
            if !fixed2 {
                let n2 = &mut nodes[e.n2];
                n2.p = Some(scaleAndAdd(n2.point(), v12, -(1.0 - w) * d * friction));
            }
        }
        // Gravity
        for n in nodes.iter_mut().filter(|n| !n.fixed) {
            let v12 = vec2::sub(self.center, n.point());
            // let d = vec2.len(v12);
            // vec2.scale(v12, v12, 1 / d);
            // let gravityFactor = gravity;
            n.p = Some(scaleAndAdd(n.point(), v12, self.gravity * friction));
        }

        // Repulsive
        // PENDING
        for i in 0..nodes.len() {
            let (before, after) = nodes.split_at_mut(i + 1);
            let n1 = &mut before[i];
            for n2 in after {
                let mut v12 = vec2::sub(n2.point(), n1.point());
                let mut d = vec2::len(v12);
                if d == 0.0 {
                    // Random repulse
                    let x = platform::random() - 0.5;
                    let y = platform::random() - 0.5;
                    v12 = [x, y];
                    d = 1.0;
                }
                let repFact = (n1.rep + n2.rep) / d / d;
                if !n1.fixed {
                    n1.pp = scaleAndAdd(n1.pp, v12, repFact);
                }
                if !n2.fixed {
                    n2.pp = scaleAndAdd(n2.pp, v12, -repFact);
                }
            }
        }
        for n in nodes.iter_mut().filter(|n| !n.fixed) {
            let v = vec2::sub(n.point(), n.pp);
            let p = scaleAndAdd(n.point(), v, friction);
            n.p = Some(p);
            n.pp = p;
        }

        self.friction.set(friction * 0.992);

        let finished = self.friction.get() < 0.01;

        if let Some(afterStepCallback) = self.afterStepCallback.get() {
            afterStepCallback(&nodes, edges, finished);
        }

        finished
    }
}
