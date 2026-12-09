//! Static analysis tool for Telltale
//!
//! Infers information about a Telltale program, particular about variables' purity
//! and where they may be mutated

use std::collections::HashMap;

use telltale_core::{Statement, Telltale};

mod error;

pub use error::AnalyzerError;

type VariableMutableFunctionMap = HashMap<String, Vec<String>>;

/// A basic block is a list of statement always executed together
///
/// Control *never* flows into the middle of a basic block
///
/// Telltale has no conditionals or loops right now, so we're
/// going to define each statement as its own basic block with a
/// single element, otherwise every program would just be a single
/// basic block for each function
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
/// A node contains the basic block a basic block
struct Node {}

pub struct TelltaleAnalyzer {
    var_mut_map: VariableMutableFunctionMap,
}

impl TelltaleAnalyzer {
    #[must_use]
    pub fn analyze(prog: &Telltale) -> Self {
        // TODO: first, I need a CFG; otherwise I won't be able to tell the order
        // that things are happening (when variables are passed);
        // functions are in a HashMap and aren't ordered obviously;
        // For now, since there are no branches or loops, every CFG will be
        // perfectly linear
        todo!()
    }

    fn build_cfg(prog: &Telltale) {
        todo!()
    }

    fn build_vars_mut_func_map(prog: &Telltale) -> VariableMutableFunctionMap {
        // TODO: first, globals
        // We can tell when a global is referenced if no parameters have the
        // same name *and* there are no declarations with the same name.
        // If a parameter has the same name, the global cannot be accessed.
        // If there are declarations with the same name, only lines *before*
        // that declaration are relevant.
        for global_var in prog.globals.iter().map(|global| &global.0) {
            // for function in prog.functions
        }
        todo!()
    }
}
