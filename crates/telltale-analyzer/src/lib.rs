//! Static analysis tool for Telltale
//!
//! Infers information about a Telltale program, particular about variables' purity
//! and where they may be mutated

use std::collections::HashMap;

use telltale_core::{Parameter, PurityError, Statement, Telltale, Variable};

mod cfg;
mod error;

pub use error::AnalyzerError;

/// The variables in a function
struct FunctionVariables {
    /// Parameters for the function
    params: Vec<Parameter>,
    /// Variables declared within the function
    ///
    /// If any variables are identical to parameters,
    /// variables take precedence (shadowing rules)
    // TODO: order matters; we could modify a parameter
    // *before* declaring a variable that shadows it, but
    // considering we are taking impure at face value, we
    // should be okay not taking that into account
    vars: Vec<Variable>,
}

pub struct TelltaleAnalyzer {
    prog: Telltale,
}

// TODO: what do I need to enumerate functions that can mutate a var?
// - first, I need to locate the var by function and name
//   - line number would be most precise (could be multiple of the same name),
//     but we'll just assume the first instance for now
// - then I need to track everywhere that variable is passed
//   - I should travel through CFG recursively, stopping once the variable is out of scope
//     - when do I know it's out of scope?
//   - When I run into a function call, I check whether the variable is passed there
//     and whether the function designates it in the impure designation; if so, add the function
//     to the list
//     - if not, I don't need to enter that function at all
//       - sounds less like a CFG and more like...function scopes

impl TelltaleAnalyzer {
    #[must_use]
    pub fn analyze(prog: Telltale) -> Result<Self, PurityError> {
        // first make sure the purity check passes, otherwise our analysis
        // is meaningless
        prog.check_purity()?;
        // TODO: first, I need a CFG; otherwise I won't be able to tell the order
        // that things are happening (when variables are passed);
        // functions are in a HashMap and aren't ordered obviously;
        // For now, since there are no branches or loops, every CFG will be
        // perfectly linear
        Ok(Self { prog })
    }

    // fn build_function_var_map(prog: &Telltale) -> FunctionVarMap {
    //     // TODO: first, globals
    //     // We can tell when a global is referenced if no parameters have the
    //     // same name *and* there are no declarations with the same name.
    //     // If a parameter has the same name, the global cannot be accessed.
    //     // If there are declarations with the same name, only lines *before*
    //     // that declaration are relevant.
    //     let function_var_map = prog
    //         .functions
    //         .iter()
    //         .fold(FunctionVarMap::new(), |mut map, (function_name, function)| {
    //             function.parameters
    //             map
    //         });
    //     for global_var in prog.globals.iter().map(|global| &global.0) {
    //         // for function in prog.functions
    //     }
    //     todo!()
    // }

    // TODO: error type
    pub fn mutating_functions(
        &self,
        variable: &Variable,
        function_name: &str,
    ) -> Result<Vec<String>, AnalyzerError> {
        let function = self
            .prog
            .functions
            .get(function_name)
            .ok_or_else(|| AnalyzerError::UnknownFunction(function_name.to_string()))?;

        todo!()
    }
}
