//! The Telltale interpreter that takes a [`Telltale`] program as input and outputs
//! a string of valid Rust that is semantically equivalent to the program.
//!
//! That is, for every program in the set of valid triples `(INPUT, prog, OUTPUT)`
//! in the semantics for Telltale, the compiler must produce target Rust that,
//! when compiled by `rustc` and executed, the resulting program will
//! have the same input/output pairs as the interpreter.

use std::collections::HashSet;
use telltale_core::{Argument, Function, FunctionCall, IntExpr, Parameter, Statement, Telltale};

#[derive(Debug, Default)]
pub struct TelltaleCompiler {}

impl TelltaleCompiler {
    pub fn compile(&mut self, prog: &Telltale) -> String {
        let mut code = String::new();

        assert!(
            prog.globals.is_empty(),
            "Global variables are not supported yet"
        );

        for function in prog.functions.values() {
            code.push_str(&self.compile_function(function, prog));
            code.push('\n');
        }

        code
    }

    fn is_impure(function: &Function, name: &str) -> bool {
        function
            .impure_designation
            .as_ref()
            .is_some_and(|impure| impure.variables.iter().any(|v| v.name == name))
    }

    fn compile_function(&self, function: &Function, prog: &Telltale) -> String {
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

                    if Self::is_impure(function, &var.name) {
                        format!("{}: &mut usize", var.name)
                    } else {
                        format!("{}: &usize", var.name)
                    }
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

        code.push_str(&format!(
            "fn {}({}){} {{\n",
            function.name,
            parameters.join(", "),
            return_type
        ));

        for statement in &function.body.statements {
            code.push_str("    ");

            code.push_str(&self.compile_statement(statement, &mut references, function, prog));

            code.push('\n');
        }

        code.push_str("}\n");

        code
    }

    fn compile_variable(name: &str, references: &HashSet<String>) -> String {
        if references.contains(name) {
            format!("*{}", name)
        } else {
            name.to_string()
        }
    }

    fn compile_expr(expr: &IntExpr, references: &HashSet<String>) -> String {
        match expr {
            IntExpr::Const(value) => value.to_string(),

            IntExpr::Var(var) => Self::compile_variable(&var.name, references),

            IntExpr::Add(lhs, rhs) => format!(
                "({} + {})",
                Self::compile_expr(lhs, references),
                Self::compile_expr(rhs, references)
            ),

            IntExpr::Sub(lhs, rhs) => format!(
                "({} - {})",
                Self::compile_expr(lhs, references),
                Self::compile_expr(rhs, references)
            ),

            IntExpr::Mult(lhs, rhs) => format!(
                "({} * {})",
                Self::compile_expr(lhs, references),
                Self::compile_expr(rhs, references)
            ),

            IntExpr::Div(lhs, rhs) => format!(
                "({} / {})",
                Self::compile_expr(lhs, references),
                Self::compile_expr(rhs, references)
            ),
        }
    }

    fn compile_statement(
        &self,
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
                    format!("let _: usize = {}; return;", value)
                } else {
                    format!("return {};", value)
                }
            }

            Statement::FunctionCall(call) => self.compile_call(call, references, prog),
        }
    }

    fn compile_call(
        &self,
        call: &FunctionCall,
        references: &HashSet<String>,
        prog: &Telltale,
    ) -> String {
        if call.function_name == "print" {
            let arguments: Vec<String> = call
                .arguments
                .iter()
                .map(|arg| match arg {
                    Argument::IntExpr(expr) => Self::compile_expr(expr, references),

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
                (Argument::IntExpr(expr), Parameter::Value(_)) => {
                    Self::compile_expr(expr, references)
                }

                (Argument::Reference(var), Parameter::Reference(param_var)) => {
                    let variable = Self::compile_variable(&var.name, references);

                    if Self::is_impure(target, &param_var.name) {
                        format!("&mut {}", variable)
                    } else {
                        format!("&{}", variable)
                    }
                }

                _ => panic!("Function argument type mismatch"),
            })
            .collect();

        format!("{}({});", call.function_name, arguments.join(", "))
    }
}
