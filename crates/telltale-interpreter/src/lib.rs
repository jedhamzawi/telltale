//! The Telltale interpreter that directly executes a [`Telltale`] program

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use telltale_core::{
    Argument, BinOp, Expr, Function, FunctionCall, Integer, MAIN_FN_NAME, Op, Parameter,
    PurityError, Statement, Telltale, UnaryOp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Int(Integer),
    Bool(bool),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{b}"),
        }
    }
}

impl Value {
    /// Checks that both the `lhs` and `rhs` are integers and returns
    /// the inner integers, otherwise returns an error with the offending
    /// value(s) and the operation applied
    fn both_ints(
        bin_op: BinOp,
        lhs: Value,
        rhs: Value,
    ) -> Result<(Integer, Integer), InterpretError> {
        let Self::Int(lhs_int) = lhs else {
            return Err(InterpretError::ExpressionOpIncompatible(
                Op::Bin(bin_op),
                lhs,
                None,
            ));
        };
        let Self::Int(rhs_int) = rhs else {
            return Err(InterpretError::ExpressionOpIncompatible(
                Op::Bin(bin_op),
                rhs,
                None,
            ));
        };
        Ok((lhs_int, rhs_int))
    }

    /// Checks that both the `lhs` and `rhs` are booleans and returns
    /// the inner bools, otherwise returns an error with the offending
    /// value(s) and the operation applied
    fn both_bools(bin_op: BinOp, lhs: Value, rhs: Value) -> Result<(bool, bool), InterpretError> {
        let Self::Bool(lhs_bool) = lhs else {
            return Err(InterpretError::ExpressionOpIncompatible(
                Op::Bin(bin_op),
                lhs,
                None,
            ));
        };
        let Self::Bool(rhs_bool) = rhs else {
            return Err(InterpretError::ExpressionOpIncompatible(
                Op::Bin(bin_op),
                rhs,
                None,
            ));
        };
        Ok((lhs_bool, rhs_bool))
    }

    /// Perform a wrapping add operation on `self` and the `other` value,
    /// returning an error if either of the values is not an integer
    fn wrapping_add(self, other: Self) -> Result<Self, InterpretError> {
        let (lhs, rhs) = Self::both_ints(BinOp::Add, self, other)?;
        Ok(Self::Int(lhs.wrapping_add(rhs)))
    }

    /// Perform a wrapping sub operation on `self` and the `other` value,
    /// returning an error if either of the values is not an integer
    fn wrapping_sub(self, other: Self) -> Result<Self, InterpretError> {
        let (lhs, rhs) = Self::both_ints(BinOp::Sub, self, other)?;
        Ok(Self::Int(lhs.wrapping_sub(rhs)))
    }

    /// Perform a wrapping mul operation on `self` and the `other` value,
    /// returning an error if either of the values is not an integer
    fn wrapping_mul(self, other: Self) -> Result<Self, InterpretError> {
        let (lhs, rhs) = Self::both_ints(BinOp::Mult, self, other)?;
        Ok(Self::Int(lhs.wrapping_mul(rhs)))
    }

    /// Perform an integer division operation on `self` and the `other` value,
    /// returning an error if either of the values is not an integer or
    /// if `other` is 0
    fn div(self, other: Self) -> Result<Self, InterpretError> {
        let (lhs, rhs) = Self::both_ints(BinOp::Div, self, other)?;
        if rhs == 0 {
            return Err(InterpretError::DivisionByZero);
        }
        Ok(Self::Int(lhs / rhs))
    }

    /// Perform a less than operation on `self` and the `other` value,
    /// returning an error if either of the values is not an integer
    fn lt(self, other: Self) -> Result<Self, InterpretError> {
        let (lhs, rhs) = Self::both_ints(BinOp::LessThan, self, other)?;
        Ok(Self::Bool(lhs < rhs))
    }

    /// Perform an equals operation on `self` and the `other` value,
    /// returning an error if the values are not the same type
    fn eq(self, other: Self) -> Result<Self, InterpretError> {
        if let Ok((lhs, rhs)) = Self::both_ints(BinOp::Equal, self, other) {
            Ok(Self::Bool(lhs == rhs))
        } else if let Ok((lhs, rhs)) = Self::both_bools(BinOp::Equal, self, other) {
            Ok(Self::Bool(lhs == rhs))
        } else {
            Err(InterpretError::ExpressionOpIncompatible(
                Op::Bin(BinOp::Equal),
                self,
                Some(other),
            ))
        }
    }

    /// Performs a unary not operation on the value, returning an error
    /// if the value is not a boolean
    fn not(self) -> Result<Self, InterpretError> {
        if let Value::Bool(boolean) = self {
            Ok(Value::Bool(!boolean))
        } else {
            Err(InterpretError::ExpressionOpIncompatible(
                Op::Unary(UnaryOp::Not),
                self,
                None,
            ))
        }
    }
}

type Slot = Rc<RefCell<Option<Value>>>;
type Scope = HashMap<String, Slot>;

#[derive(Debug, Clone, PartialEq)]
pub enum InterpretError {
    MissingMainFunction,
    UndefinedFunction(String),
    UndefinedVariable(String),
    UninitializedVariable(String),
    /// The expression (or pair of expressions) are not compatible with the given
    /// operation
    ExpressionOpIncompatible(Op, Value, Option<Value>),
    InvalidCondition(Expr),
    ArityMismatch {
        function_name: String,
        expected: usize,
        found: usize,
    },
    ReferenceRequiresVariable,
    ValueExpectedForReferenceParam(String),
    DivisionByZero,
    PurityError(PurityError),
}

impl fmt::Display for InterpretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingMainFunction => {
                write!(f, "program is missing '{MAIN_FN_NAME}' function")
            }
            Self::UndefinedFunction(name) => write!(f, "undefined function '{name}'"),
            Self::UndefinedVariable(name) => write!(f, "undefined variable '{name}'"),
            Self::UninitializedVariable(name) => {
                write!(f, "use of uninitialized variable '{name}'")
            }
            Self::ExpressionOpIncompatible(op, value, maybe_other_value) => {
                if let Some(other_value) = maybe_other_value {
                    write!(
                        f,
                        "values '{value}' and '{other_value}' are not compatible with operation '{op}'"
                    )
                } else {
                    write!(f, "value '{value}' is not compatible with operation '{op}'")
                }
            }
            Self::InvalidCondition(_expr) => {
                // TODO: output the expression
                write!(f, "expression is not a valid condition")
            }
            Self::ArityMismatch {
                function_name,
                expected,
                found,
            } => write!(
                f,
                "function '{function_name}' expected {expected} argument(s), found {found}"
            ),
            Self::ReferenceRequiresVariable => {
                write!(f, "reference argument '&' must refer to a variable")
            }
            Self::ValueExpectedForReferenceParam(param) => write!(
                f,
                "reference parameter '{param}' requires a '&<var>' argument"
            ),
            Self::DivisionByZero => write!(f, "attempt to divide by zero"),
            Self::PurityError(purity_err) => write!(f, "purity error: {purity_err}"),
        }
    }
}

impl std::error::Error for InterpretError {}

impl From<PurityError> for InterpretError {
    fn from(err: PurityError) -> Self {
        Self::PurityError(err)
    }
}

enum ExecOutcome {
    Continue,
    Return(Value),
}

#[derive(Debug, Default)]
pub struct TelltaleInterpreter {
    globals: Scope,
}

impl TelltaleInterpreter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Execute a Telltale program  at main
    pub fn interpret(&mut self, prog: &Telltale) -> Result<(), InterpretError> {
        // drop the return value
        self.interpret_with_return(prog).map(|_| ())
    }

    /// Execute a Telltale program starting at main and return its exit/return value
    ///
    /// In Telltale, the main function may return a value as an output
    pub fn interpret_with_return(
        &mut self,
        prog: &Telltale,
    ) -> Result<Option<Value>, InterpretError> {
        // first check that purity is valid
        prog.check_purity()?;
        self.globals.clear();

        // initialize global variables in declaration order
        for global in &prog.globals {
            let val = self.eval_expr(&global.1, &[])?;
            let slot = Rc::new(RefCell::new(Some(val)));
            self.globals.insert(global.0.name.clone(), slot);
        }

        let main_fn = prog
            .functions
            .get(MAIN_FN_NAME)
            .ok_or(InterpretError::MissingMainFunction)?;

        if !main_fn.parameters.is_empty() {
            return Err(InterpretError::ArityMismatch {
                function_name: MAIN_FN_NAME.to_string(),
                expected: 0,
                found: main_fn.parameters.len(),
            });
        }

        self.call_function(MAIN_FN_NAME, &[], &prog.functions, &mut Vec::new())
    }

    fn resolve_slot<'a>(&'a self, name: &str, call_stack: &'a [Scope]) -> Option<&'a Slot> {
        call_stack
            .last()
            .and_then(|scope| scope.get(name))
            .or_else(|| self.globals.get(name))
    }

    fn read_var(&self, name: &str, call_stack: &[Scope]) -> Result<Value, InterpretError> {
        let slot = self
            .resolve_slot(name, call_stack)
            .ok_or_else(|| InterpretError::UndefinedVariable(name.to_string()))?;
        slot.borrow()
            .ok_or_else(|| InterpretError::UninitializedVariable(name.to_string()))
    }

    fn write_var(
        &mut self,
        name: &str,
        value: Value,
        call_stack: &[Scope],
    ) -> Result<(), InterpretError> {
        let slot = self
            .resolve_slot(name, call_stack)
            .ok_or_else(|| InterpretError::UndefinedVariable(name.to_string()))?;
        *slot.borrow_mut() = Some(value);
        Ok(())
    }

    fn eval_expr(&self, expr: &Expr, call_stack: &[Scope]) -> Result<Value, InterpretError> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Var(var) => self.read_var(&var.name, call_stack),
            Expr::BinOp(bin_op, lhs, rhs) => match bin_op {
                BinOp::Add => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.wrapping_add(b)?)
                }
                BinOp::Sub => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.wrapping_sub(b)?)
                }
                BinOp::Mult => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.wrapping_mul(b)?)
                }
                BinOp::Div => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.div(b)?)
                }
                BinOp::LessThan => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.lt(b)?)
                }
                BinOp::Equal => {
                    let a = self.eval_expr(lhs, call_stack)?;
                    let b = self.eval_expr(rhs, call_stack)?;
                    Ok(a.eq(b)?)
                }
            },
            Expr::UnaryOp(unary_op, expr) => match unary_op {
                UnaryOp::Not => {
                    let a = self.eval_expr(expr, call_stack)?;
                    Ok(a.not()?)
                }
            },
        }
    }

    fn call_function(
        &mut self,
        function_name: &str,
        args: &[Argument],
        functions: &HashMap<String, Function>,
        call_stack: &mut Vec<Scope>,
    ) -> Result<Option<Value>, InterpretError> {
        let (param_count, is_main) = {
            let func = functions
                .get(function_name)
                .ok_or_else(|| InterpretError::UndefinedFunction(function_name.to_string()))?;
            (func.parameters.len(), func.name == MAIN_FN_NAME)
        };

        if is_main && !args.is_empty() {
            return Err(InterpretError::ArityMismatch {
                function_name: function_name.to_string(),
                expected: 0,
                found: args.len(),
            });
        }

        if param_count != args.len() {
            return Err(InterpretError::ArityMismatch {
                function_name: function_name.to_string(),
                expected: param_count,
                found: args.len(),
            });
        }

        // evaluate value arguments and bind reference parameters in the caller's environment
        let mut frame: Scope = HashMap::new();

        {
            let func = functions
                .get(function_name)
                .ok_or_else(|| InterpretError::UndefinedFunction(function_name.to_string()))?;

            for (param, arg) in func.parameters.iter().zip(args.iter()) {
                match (param, arg) {
                    (Parameter::Value(param_var), Argument::Expr(expr)) => {
                        let val = self.eval_expr(expr, call_stack)?;
                        frame.insert(param_var.name.clone(), Rc::new(RefCell::new(Some(val))));
                    }
                    (Parameter::Reference(param_var), Argument::Reference(arg_var)) => {
                        let target_slot = self
                            .resolve_slot(&arg_var.name, call_stack)
                            .ok_or_else(|| InterpretError::UndefinedVariable(arg_var.name.clone()))?
                            .clone();
                        frame.insert(param_var.name.clone(), target_slot);
                    }
                    (Parameter::Reference(param_var), Argument::Expr(_)) => {
                        return Err(InterpretError::ValueExpectedForReferenceParam(
                            param_var.name.clone(),
                        ));
                    }
                    (Parameter::Value(_), Argument::Reference(_)) => {
                        return Err(InterpretError::ReferenceRequiresVariable);
                    }
                }
            }
        }

        call_stack.push(frame);
        let exec_res = {
            let body = &functions
                .get(function_name)
                .ok_or_else(|| InterpretError::UndefinedFunction(function_name.to_string()))?
                .body;
            self.exec_statements(&body.statements, functions, call_stack)
        };
        call_stack.pop();

        match exec_res? {
            ExecOutcome::Return(val) => Ok(Some(val)),
            // TODO: what the heck do we return here?
            ExecOutcome::Continue => Ok(None),
        }
    }

    /// Execute the statements of a function body or block in order, stopping
    /// at the first return or runtime error
    fn exec_statements(
        &mut self,
        statements: &[Statement],
        functions: &HashMap<String, Function>,
        call_stack: &mut Vec<Scope>,
    ) -> Result<ExecOutcome, InterpretError> {
        for stmt in statements {
            match self.exec_statement(stmt, functions, call_stack)? {
                ExecOutcome::Continue => {}
                ret @ ExecOutcome::Return(_) => return Ok(ret),
            }
        }
        Ok(ExecOutcome::Continue)
    }

    fn exec_statement(
        &mut self,
        stmt: &Statement,
        functions: &HashMap<String, Function>,
        call_stack: &mut Vec<Scope>,
    ) -> Result<ExecOutcome, InterpretError> {
        match stmt {
            Statement::Declaration(var, init_expr) => {
                let initial_val = match init_expr {
                    Some(expr) => Some(self.eval_expr(expr, call_stack)?),
                    None => None,
                };
                let current_scope = call_stack
                    .last_mut()
                    .expect("active stack frame must exist during statement execution");
                current_scope.insert(var.name.clone(), Rc::new(RefCell::new(initial_val)));
                Ok(ExecOutcome::Continue)
            }

            Statement::Assignment(var, expr) => {
                let val = self.eval_expr(expr, call_stack)?;
                self.write_var(&var.name, val, call_stack)?;
                Ok(ExecOutcome::Continue)
            }

            Statement::Return(expr) => {
                let val = self.eval_expr(expr, call_stack)?;
                Ok(ExecOutcome::Return(val))
            }

            Statement::FunctionCall(FunctionCall {
                function_name,
                arguments,
            }) => {
                self.exec_function_call(function_name, arguments, functions, call_stack)?;
                Ok(ExecOutcome::Continue)
            }
            Statement::If(expr, statements_if_true, statements_if_false) => {
                let Value::Bool(condition) = self.eval_expr(expr, call_stack)? else {
                    return Err(InterpretError::InvalidCondition(expr.clone()));
                };
                let statements = if condition {
                    statements_if_true
                } else {
                    statements_if_false
                };
                self.exec_statements(statements, functions, call_stack)
            }
            Statement::While(expr, statements) => {
                loop {
                    // evaluate the condition for this iteration
                    let Value::Bool(condition) = self.eval_expr(expr, call_stack)? else {
                        return Err(InterpretError::InvalidCondition(expr.clone()));
                    };
                    if !condition {
                        // break from the loop if the condition is not satisfied
                        break;
                    }
                    match self.exec_statements(statements, functions, call_stack)? {
                        ExecOutcome::Continue => {}
                        ret @ ExecOutcome::Return(_) => return Ok(ret),
                    }
                }
                Ok(ExecOutcome::Continue)
            }
        }
    }

    fn exec_function_call(
        &mut self,
        function_name: &str,
        arguments: &[Argument],
        functions: &HashMap<String, Function>,
        call_stack: &mut Vec<Scope>,
    ) -> Result<Option<Value>, InterpretError> {
        // 'print' is a built-in function in Telltale that prints
        // the value to stdout with no newline
        if function_name == "print" {
            for (i, arg) in arguments.iter().enumerate() {
                if i > 0 {
                    print!(" ");
                }
                match arg {
                    Argument::Expr(expr) => {
                        let val = self.eval_expr(expr, call_stack)?;
                        print!("{val}");
                    }
                    Argument::Reference(var) => {
                        let val = self.read_var(&var.name, call_stack)?;
                        print!("{val}");
                    }
                }
            }
            println!();
            return Ok(None);
        }

        if !functions.contains_key(function_name) {
            return Err(InterpretError::UndefinedFunction(function_name.to_string()));
        }

        self.call_function(function_name, arguments, functions, call_stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use telltale_core::*;

    /// Runs a program with only a `main` function containing `statements`
    fn run_main(statements: Vec<Statement>) -> Result<Option<Value>, InterpretError> {
        let mut prog = Telltale::default();
        prog.functions.get_mut(MAIN_FN_NAME).unwrap().body = Body { statements };
        TelltaleInterpreter::new().interpret_with_return(&prog)
    }

    #[test]
    fn test_reference_parameter_mutates_caller_variable() {
        let mut functions = HashMap::new();
        functions.insert(
            "add_to".to_string(),
            Function {
                name: "add_to".to_string(),
                impure_designation: None,
                parameters: vec![
                    Parameter::Reference(Variable::new("target")),
                    Parameter::Value(Variable::new("delta")),
                ],
                body: Body {
                    statements: vec![Statement::Assignment(
                        Variable::new("target"),
                        Expr::BinOp(
                            BinOp::Add,
                            Box::new(Expr::Var(Variable::new("target"))),
                            Box::new(Expr::Var(Variable::new("delta"))),
                        ),
                    )],
                },
            },
        );
        functions.insert(
            MAIN_FN_NAME.to_string(),
            Function {
                name: MAIN_FN_NAME.to_string(),
                impure_designation: None,
                parameters: vec![],
                body: Body {
                    statements: vec![
                        Statement::Declaration(Variable::new("x"), Some(Expr::Int(10))),
                        Statement::FunctionCall(FunctionCall {
                            function_name: "add_to".to_string(),
                            arguments: vec![
                                Argument::Reference(Variable::new("x")),
                                Argument::Expr(Expr::Int(5)),
                            ],
                        }),
                        Statement::Return(Expr::Var(Variable::new("x"))),
                    ],
                },
            },
        );

        let prog = Telltale {
            functions,
            globals: Vec::new(),
        };

        let mut interp = TelltaleInterpreter::new();
        let result = interp.interpret_with_return(&prog).unwrap();
        assert_eq!(result, Some(Value::Int(15)));
    }

    #[test]
    fn test_value_parameter_does_not_mutate_caller_variable() {
        let mut functions = HashMap::new();
        functions.insert(
            "inc_copy".to_string(),
            Function {
                name: "inc_copy".to_string(),
                impure_designation: None,
                parameters: vec![Parameter::Value(Variable::new("x"))],
                body: Body {
                    statements: vec![
                        Statement::Assignment(
                            Variable::new("x"),
                            Expr::BinOp(
                                BinOp::Add,
                                Box::new(Expr::Var(Variable::new("x"))),
                                Box::new(Expr::Int(1)),
                            ),
                        ),
                        Statement::Return(Expr::Var(Variable::new("x"))),
                    ],
                },
            },
        );
        functions.insert(
            MAIN_FN_NAME.to_string(),
            Function {
                name: MAIN_FN_NAME.to_string(),
                impure_designation: None,
                parameters: vec![],
                body: Body {
                    statements: vec![
                        Statement::Declaration(Variable::new("x"), Some(Expr::Int(10))),
                        Statement::FunctionCall(FunctionCall {
                            function_name: "inc_copy".to_string(),
                            arguments: vec![Argument::Expr(Expr::Var(Variable::new("x")))],
                        }),
                        Statement::Return(Expr::Var(Variable::new("x"))),
                    ],
                },
            },
        );

        let prog = Telltale {
            functions,
            globals: Vec::new(),
        };

        let mut interp = TelltaleInterpreter::new();
        let result = interp.interpret_with_return(&prog).unwrap();
        assert_eq!(result, Some(Value::Int(10)));
    }

    #[test]
    fn test_div_is_integer_division() {
        assert_eq!(Value::Int(10).div(Value::Int(2)), Ok(Value::Int(5)));
        // the remainder is dropped
        assert_eq!(Value::Int(7).div(Value::Int(2)), Ok(Value::Int(3)));
        assert_eq!(
            Value::Int(7).div(Value::Int(0)),
            Err(InterpretError::DivisionByZero)
        );
    }

    #[test]
    fn test_return_in_if_exits_function() {
        // the return must skip the rest of the block and of the function
        let result = run_main(vec![
            Statement::Declaration(Variable::new("x"), Some(Expr::Int(0))),
            Statement::If(
                Expr::Bool(true),
                vec![
                    Statement::Return(Expr::Int(1)),
                    Statement::Assignment(Variable::new("x"), Expr::Int(2)),
                ],
                vec![],
            ),
            Statement::Return(Expr::Int(3)),
        ]);
        assert_eq!(result, Ok(Some(Value::Int(1))));
    }

    #[test]
    fn test_return_in_while_exits_function() {
        let result = run_main(vec![
            Statement::While(Expr::Bool(true), vec![Statement::Return(Expr::Int(1))]),
            Statement::Return(Expr::Int(2)),
        ]);
        assert_eq!(result, Ok(Some(Value::Int(1))));
    }

    #[test]
    fn test_error_in_block_is_not_dropped() {
        // the valid statement after the error must not hide it
        let block = || {
            vec![
                Statement::Assignment(Variable::new("missing"), Expr::Int(1)),
                Statement::Assignment(Variable::new("run"), Expr::Bool(false)),
            ]
        };
        let declare_run = || Statement::Declaration(Variable::new("run"), Some(Expr::Bool(true)));
        let condition = || Expr::Var(Variable::new("run"));
        let expected = Err(InterpretError::UndefinedVariable("missing".to_string()));

        let result = run_main(vec![
            declare_run(),
            Statement::If(condition(), block(), vec![]),
        ]);
        assert_eq!(result, expected);

        let result = run_main(vec![declare_run(), Statement::While(condition(), block())]);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_function_cannot_access_caller_variable() {
        let mut functions = HashMap::new();
        functions.insert(
            "f".to_string(),
            Function {
                name: "f".to_string(),
                impure_designation: None,
                parameters: vec![],
                body: Body {
                    statements: vec![Statement::Assignment(Variable::new("x"), Expr::Int(2))],
                },
            },
        );
        functions.insert(
            MAIN_FN_NAME.to_string(),
            Function {
                name: MAIN_FN_NAME.to_string(),
                impure_designation: None,
                parameters: vec![],
                body: Body {
                    statements: vec![
                        Statement::Declaration(Variable::new("x"), Some(Expr::Int(1))),
                        Statement::FunctionCall(FunctionCall {
                            function_name: "f".to_string(),
                            arguments: vec![],
                        }),
                        Statement::Return(Expr::Var(Variable::new("x"))),
                    ],
                },
            },
        );

        let prog = Telltale {
            functions,
            globals: Vec::new(),
        };

        let mut interp = TelltaleInterpreter::new();
        let result = interp.interpret_with_return(&prog);
        assert_eq!(
            result,
            Err(InterpretError::UndefinedVariable("x".to_string()))
        );
    }

    // TODO: many, many more unit tests needed lol
    // they're just a pain to write; maybe we need to write test fixtures
    // that we know parse correctly, then interpret those
}
