//! The Telltale compiler that takes a [`Telltale`] program as input and outputs
//! a string of valid Rust that is semantically equivalent to the program.
//!
//! That is, for every program in the set of valid triples `(INPUT, prog, OUTPUT)`
//! in the semantics for Telltale, the compiler must produce target Rust that,
//! when compiled by `rustc` and executed, the resulting program will
//! have the same input/output pairs as the interpreter.

use std::collections::HashSet;
use std::fmt::Write;

use telltale_core::{
    Argument, BinOp, Expr, Function, FunctionCall, Parameter, Statement, Telltale, UnaryOp,
};

#[derive(Debug, Default)]
pub struct TelltaleCompiler {}

impl TelltaleCompiler {
    /// Compile a [`Telltale`] program to a String of valid Rust code
    ///
    /// # Panics
    ///
    /// Panics on error, printing the raw error string to stderr
    pub fn compile(&mut self, prog: &Telltale) -> String {
        self.try_compile(prog)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    pub fn try_compile(&mut self, prog: &Telltale) -> Result<String, String> {
        let mut code = String::from("#![allow(unused)]\n\n");

        if !prog.globals.is_empty() {
            return Err("Global variables are not supported yet".into());
        }
        prog.check_purity().map_err(|error| error.to_string())?;
        for function in prog.functions.values() {
            Self::check_mutations(function, prog)?;
        }

        for function in prog.functions.values() {
            code.push_str(&Self::compile_function(function, prog));
            code.push('\n');
        }

        Ok(code)
    }

    fn is_impure(function: &Function, name: &str) -> bool {
        function
            .impure_designation
            .as_ref()
            .is_some_and(|impure| impure.variables.iter().any(|v| v.name == name))
    }

    // Track references to caller-owned state, excluding shadowing locals.
    fn check_mutations(function: &Function, prog: &Telltale) -> Result<(), String> {
        let mut references: HashSet<String> = function
            .parameters
            .iter()
            .filter_map(|p| match p {
                Parameter::Reference(var) => Some(var.name.clone()),
                Parameter::Value(_) => None,
            })
            .collect();

        let check = |name: &str, references: &HashSet<String>| {
            if references.contains(name) && !Self::is_impure(function, name) {
                Err(format!(
                    "Purity error: impure function not defined for mutation of '{name}' in '{}'; add impure({name})",
                    function.name
                ))
            } else {
                Ok(())
            }
        };

        for statement in &function.body.statements {
            match statement {
                Statement::Declaration(var, _) => {
                    references.remove(&var.name);
                }
                Statement::Assignment(var, _) => check(&var.name, &references)?,
                Statement::FunctionCall(call) if call.function_name != "print" => {
                    let target = prog
                        .functions
                        .get(&call.function_name)
                        .ok_or_else(|| format!("Undefined function '{}'", call.function_name))?;
                    if call.arguments.len() != target.parameters.len() {
                        return Err(format!(
                            "Incorrect number of arguments for '{}'",
                            target.name
                        ));
                    }
                    for (arg, param) in call.arguments.iter().zip(&target.parameters) {
                        match (arg, param) {
                            (Argument::Reference(var), Parameter::Reference(p)) => {
                                if Self::is_impure(target, &p.name) {
                                    check(&var.name, &references)?;
                                }
                            }
                            (Argument::Expr(_), Parameter::Value(_)) => {}
                            _ => {
                                return Err(format!(
                                    "Argument type mismatch for '{}'",
                                    target.name
                                ));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn compile_function(function: &Function, prog: &Telltale) -> String {
        let mut code = String::new();
        let mut references = HashSet::new();

        let parameters: Vec<String> = function
            .parameters
            .iter()
            .map(|param| match param {
                Parameter::Value(var) => {
                    format!("mut {}: usize", var.name)
                }

                Parameter::Reference(var) => {
                    references.insert(var.name.clone());

                    format!("mut {}: &mut usize", var.name)
                }
            })
            .collect();

        let has_return = function
            .body
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Statement::Return(_)));

        let return_type = if has_return && function.name != "main" {
            " -> usize"
        } else {
            ""
        };

        let _ = writeln!(
            code,
            "fn {}({}){} {{",
            function.name,
            parameters.join(", "),
            return_type
        );

        for statement in &function.body.statements {
            code.push_str("    ");

            code.push_str(&Self::compile_statement(
                statement,
                &mut references,
                function,
                prog,
            ));

            code.push('\n');
        }

        code.push_str("}\n");

        code
    }

    fn compile_variable(name: &str, references: &HashSet<String>) -> String {
        if references.contains(name) {
            format!("*{name}")
        } else {
            name.to_string()
        }
    }

    fn compile_expr(expr: &Expr, references: &HashSet<String>) -> String {
        match expr {
            Expr::Int(value) => value.to_string(),
            Expr::Bool(value) => value.to_string(),
            Expr::Var(var) => Self::compile_variable(&var.name, references),
            Expr::BinOp(bin_op, lhs, rhs) => match bin_op {
                // TODO: compiler does not catch when expressions are of the wrong type;
                // with the addition of boolean expressions, we now can't be confident that
                // an expression is appropriate where it's placed (e.g. 'var x = true; x + 1;');
                // we need to have some kind of type-checking in the compiler, otherwise rustc
                // will get mad (as it should)
                //
                // the interpreter does this checking
                BinOp::Add => format!(
                    "({} + {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
                BinOp::Mult => format!(
                    "({} * {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
                BinOp::Sub => format!(
                    "({} - {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
                BinOp::Div => format!(
                    "({} / {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
                BinOp::LessThan => format!(
                    "({} < {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
                BinOp::Equal => format!(
                    "({} == {})",
                    Self::compile_expr(lhs, references),
                    Self::compile_expr(rhs, references)
                ),
            },
            Expr::UnaryOp(unary_op, expr) => match unary_op {
                UnaryOp::Not => format!("(!{})", Self::compile_expr(expr, references)),
            },
        }
    }

    fn compile_statement(
        statement: &Statement,
        references: &mut HashSet<String>,
        function: &Function,
        prog: &Telltale,
    ) -> String {
        match statement {
            Statement::Declaration(var, value) => {
                let code = match value {
                    Some(expr) => format!(
                        "let mut {}: usize = {};",
                        var.name,
                        Self::compile_expr(expr, references)
                    ),

                    None => format!("let mut {}: usize;", var.name),
                };

                // A local declaration shadows a reference parameter.
                references.remove(&var.name);

                code
            }

            Statement::Assignment(var, expr) => {
                format!(
                    "{} = {};",
                    Self::compile_variable(&var.name, references),
                    Self::compile_expr(expr, references)
                )
            }

            Statement::Return(expr) => {
                let value = Self::compile_expr(expr, references);

                if function.name == "main" {
                    format!("let _: usize = {value}; return;")
                } else {
                    format!("return {value};")
                }
            }

            Statement::FunctionCall(call) => Self::compile_call(call, references, prog),
            Statement::If(_expr, _statements, _statements1) => {
                todo!("if statements are not supported currently")
            }
            Statement::While(_expr, _statements) => {
                todo!("while statements are not supported currently")
            }
        }
    }

    fn compile_call(call: &FunctionCall, references: &HashSet<String>, prog: &Telltale) -> String {
        if call.function_name == "print" {
            let arguments: Vec<String> = call
                .arguments
                .iter()
                .map(|arg| match arg {
                    Argument::Expr(expr) => Self::compile_expr(expr, references),

                    Argument::Reference(var) => Self::compile_variable(&var.name, references),
                })
                .collect();

            if arguments.is_empty() {
                return "println!();".to_string();
            }

            let format_string = vec!["{}"; arguments.len()].join(" ");

            return format!("println!(\"{}\", {});", format_string, arguments.join(", "));
        }

        let target = prog
            .functions
            .get(&call.function_name)
            .expect("Undefined function");

        assert_eq!(
            call.arguments.len(),
            target.parameters.len(),
            "Incorrect number of function arguments"
        );

        let arguments: Vec<String> = call
            .arguments
            .iter()
            .zip(target.parameters.iter())
            .map(|(arg, param)| match (arg, param) {
                (Argument::Expr(expr), Parameter::Value(_)) => Self::compile_expr(expr, references),

                (Argument::Reference(var), Parameter::Reference(_)) => {
                    let variable = Self::compile_variable(&var.name, references);

                    format!("&mut {variable}")
                }

                _ => panic!("Function argument type mismatch"),
            })
            .collect();

        format!("{}({});", call.function_name, arguments.join(", "))
    }
}
