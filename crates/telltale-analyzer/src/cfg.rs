//! Control-flow graph to analyze Telltale programs
//!
//! Resource on CFG's: <https://en.wikipedia.org/wiki/Control-flow_graph>

use std::collections::HashMap;

use telltale_core::{Statement, Telltale};

/// A basic block is a list of statement always executed together
///
/// Control *never* flows into the middle of a basic block, only
/// into the beginning and out of the end
type BasicBlock = Vec<Statement>;

struct FunctionBasicBlocks {
    /// A map of function names to their basic blocks
    ///
    /// Telltale has no conditionals or loops, so each function
    /// will
    function_block_map: HashMap<String, Vec<BasicBlock>>,
}

/// A node in the control flow graph
///
/// A node contains its basic block, indices of the nodes
/// to which it points, and indices of the nodes that point to it
struct Node {
    basic_block: BasicBlock,
    // TODO: references or indices?
    // TODO: do we need the from_nodes?
    from_nodes: Vec<usize>,
    to_nodes: Vec<usize>,
}

struct Cfg {
    graph: Vec<Node>,
}

impl Cfg {
    fn compute(prog: &Telltale) -> Self {
        todo!()
    }
}
