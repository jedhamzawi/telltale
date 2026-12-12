//! Telltale parser

use std::collections::HashMap;

use telltale_core::{
    Argument, BinOp, Body, Expr, Function, FunctionCall, GlobalAssignment, ImpureDesignation,
    Integer, MAIN_FN_NAME, Parameter, Statement, Telltale, UnaryOp, Variable,
};

mod error;
pub use error::TelltaleParseError;

// 1. TOKENS

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Fn,
    Var,
    Return,
    Impure,
    If,
    Else,
    While,
    Identifier(String),
    Number(Integer),
    Bool(bool),
    Reference,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Comma,
    Semicolon,
    Equal,
    Plus,
    Minus,
    Star,
    Slash,
    Bang,
    Less,
    EqualEqual,
}

/// A token together with the location at which it begins.
#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: TokenKind,
    line: usize,
    column: usize,
}

impl TokenKind {
    /// A readable representation used in parser error messages.
    fn description(&self) -> String {
        match self {
            TokenKind::Fn => "`fn`".to_string(),
            TokenKind::Var => "`var`".to_string(),
            TokenKind::Return => "`return`".to_string(),
            TokenKind::Impure => "`impure`".to_string(),
            TokenKind::If => "`if`".to_string(),
            TokenKind::Else => "`else`".to_string(),
            TokenKind::While => "`while`".to_string(),
            TokenKind::Identifier(name) => format!("identifier `{name}`"),
            TokenKind::Number(number) => format!("number `{number}`"),
            TokenKind::Bool(boolean) => format!("boolean `{boolean}`"),
            TokenKind::Reference => "`&`".to_string(),
            TokenKind::LeftParen => "`(`".to_string(),
            TokenKind::RightParen => "`)`".to_string(),
            TokenKind::LeftBrace => "`{`".to_string(),
            TokenKind::RightBrace => "`}`".to_string(),
            TokenKind::Comma => "`,`".to_string(),
            TokenKind::Semicolon => "`;`".to_string(),
            TokenKind::Equal => "`=`".to_string(),
            TokenKind::Plus => "`+`".to_string(),
            TokenKind::Minus => "`-`".to_string(),
            TokenKind::Star => "`*`".to_string(),
            TokenKind::Slash => "`/`".to_string(),
            TokenKind::Bang => "`!`".to_string(),
            TokenKind::Less => "`<`".to_string(),
            TokenKind::EqualEqual => "`==`".to_string(),
        }
    }
}

// 2. TOKENIZER

struct Lexer {
    chars: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            position: 0,
            line: 1,
            column: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.position + 1).copied()
    }

    fn location(&self) -> (usize, usize) {
        (self.line, self.column)
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.position += 1;

        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }

        Some(ch)
    }

    fn tokenize(mut self) -> Result<(Vec<Token>, usize, usize), TelltaleParseError> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.peek() {
            // ignore all whitespace
            if ch.is_whitespace() {
                self.advance();
                continue;
            }

            // Ignore single-line comments.
            if ch == '/' && self.peek_next() == Some('/') {
                self.advance();
                self.advance();

                while let Some(comment_char) = self.peek() {
                    self.advance();

                    if comment_char == '\n' {
                        break;
                    }
                }

                continue;
            }

            let (line, column) = self.location();

            // Read integer literals.
            if ch.is_ascii_digit() {
                let mut number = String::new();

                // this loop checks the current char twice, but the tradeoff
                // is we only have one line to push and expect chars
                while let Some(next) = self.peek() {
                    if next.is_ascii_digit() {
                        number.push(self.advance().expect("peeked character exists"));
                    } else {
                        break;
                    }
                }

                let value = number
                    .parse::<usize>()
                    .map_err(|_| TelltaleParseError::InvalidNumber { line, column })?;

                tokens.push(Token {
                    kind: TokenKind::Number(value),
                    line,
                    column,
                });

                continue;
            }

            // Read complete words and classify keywords.
            if ch.is_ascii_alphabetic() || ch == '_' {
                let mut word = String::new();

                // this loop checks the current char twice, but the tradeoff
                // is we only have one line to push and expect chars
                while let Some(next) = self.peek() {
                    if next.is_ascii_alphanumeric() || next == '_' {
                        word.push(self.advance().expect("peeked character exists"));
                    } else {
                        break;
                    }
                }

                let kind = match word.as_str() {
                    "fn" => TokenKind::Fn,
                    "var" => TokenKind::Var,
                    "return" => TokenKind::Return,
                    "impure" => TokenKind::Impure,
                    "true" => TokenKind::Bool(true),
                    "false" => TokenKind::Bool(false),
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "while" => TokenKind::While,
                    _ => TokenKind::Identifier(word),
                };

                tokens.push(Token { kind, line, column });
                continue;
            }

            // Convert punctuation and operators into tokens.
            let kind = match ch {
                '(' => TokenKind::LeftParen,
                ')' => TokenKind::RightParen,
                '{' => TokenKind::LeftBrace,
                '}' => TokenKind::RightBrace,
                ',' => TokenKind::Comma,
                ';' => TokenKind::Semicolon,
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '&' => TokenKind::Reference,
                '<' => TokenKind::Less,
                '!' => TokenKind::Bang,
                '=' => {
                    if self.peek_next().is_some_and(|next_ch| next_ch == '=') {
                        // we have '==', so assume equal
                        self.advance();
                        TokenKind::EqualEqual
                    } else {
                        // next char is something else, so assume assign
                        TokenKind::Equal
                    }
                }

                unexpected => {
                    return Err(TelltaleParseError::UnexpectedCharacter {
                        character: unexpected,
                        line,
                        column,
                    });
                }
            };

            self.advance();

            tokens.push(Token { kind, line, column });
        }

        let (eof_line, eof_column) = self.location();

        Ok((tokens, eof_line, eof_column))
    }
}

fn tokenize(input: &str) -> Result<(Vec<Token>, usize, usize), TelltaleParseError> {
    Lexer::new(input).tokenize()
}

// 3. PARSER STRUCT

struct Parser {
    tokens: Vec<Token>,
    position: usize,
    eof_line: usize,
    eof_column: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>, eof_line: usize, eof_column: usize) -> Self {
        Self {
            tokens,
            position: 0,
            eof_line,
            eof_column,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.peek()?.clone();
        self.position += 1;
        Some(token)
    }

    fn current_location(&self) -> (usize, usize) {
        self.peek()
            .map_or((self.eof_line, self.eof_column), |token| {
                (token.line, token.column)
            })
    }

    fn unexpected_token(&self) -> TelltaleParseError {
        let (line, column) = self.current_location();

        let found = self.peek().map_or_else(
            || "end of input".to_string(),
            |token| token.kind.description(),
        );

        TelltaleParseError::UnexpectedToken {
            found,
            line,
            column,
        }
    }

    // clippy: allowing the value here just makes calling the function way more ergonomic
    #[allow(clippy::needless_pass_by_value)]
    fn expect(&mut self, expected: TokenKind) -> Result<(), TelltaleParseError> {
        if self.peek().map(|token| &token.kind) == Some(&expected) {
            self.advance();
            Ok(())
        } else {
            Err(self.unexpected_token())
        }
    }

    fn expect_identifier(&mut self) -> Result<String, TelltaleParseError> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                ..
            }) => Ok(name),

            Some(token) => Err(TelltaleParseError::UnexpectedToken {
                found: token.kind.description(),
                line: token.line,
                column: token.column,
            }),

            None => Err(self.unexpected_token()),
        }
    }

    // clippy: allowing the value here just makes calling the function way more ergonomic
    #[allow(clippy::needless_pass_by_value)]
    fn allow(&mut self, allowed: TokenKind) -> bool {
        if self.peek().map(|token| &token.kind) == Some(&allowed) {
            self.advance();
            true
        } else {
            false
        }
    }
}

// 4. PARSE THE COMPLETE PROGRAM

impl Parser {
    fn parse_program(&mut self) -> Result<Telltale, TelltaleParseError> {
        let mut functions = HashMap::new();
        let mut function_locations = HashMap::new();
        let mut globals = Vec::new();

        while let Some(token) = self.peek() {
            if token.kind == TokenKind::Var {
                globals.push(self.parse_global()?);
                continue;
            }

            let (function_line, function_column) = self.current_location();

            let function = self.parse_function()?;
            let name = function.name.clone();

            if functions.contains_key(&name) {
                return Err(TelltaleParseError::DuplicateFunction {
                    name,
                    line: function_line,
                    column: function_column,
                });
            }

            function_locations.insert(name.clone(), (function_line, function_column));

            functions.insert(name, function);
        }

        let main = functions
            .get(MAIN_FN_NAME)
            .ok_or(TelltaleParseError::MissingMainFunction {
                line: self.eof_line,
                column: self.eof_column,
            })?;

        // Main must not have parameters.
        if !main.parameters.is_empty() {
            let (line, column) = function_locations
                .get(MAIN_FN_NAME)
                .copied()
                .unwrap_or((self.eof_line, self.eof_column));

            return Err(TelltaleParseError::UnexpectedToken {
                found: "parameters on `main` (main must not have parameters)".to_string(),
                line,
                column,
            });
        }

        Ok(Telltale { functions, globals })
    }

    // Parse var x = 10; outside of any function. Unlike a local
    // declaration, the initial value is required.
    fn parse_global(&mut self) -> Result<GlobalAssignment, TelltaleParseError> {
        self.expect(TokenKind::Var)?;

        let name = self.expect_identifier()?;

        self.expect(TokenKind::Equal)?;

        let expression = self.parse_expression(0)?;

        self.expect(TokenKind::Semicolon)?;

        Ok(GlobalAssignment(Variable { name }, expression))
    }
}

// 5. PARSE FUNCTION DECLARATIONS

impl Parser {
    fn parse_function(&mut self) -> Result<Function, TelltaleParseError> {
        self.expect(TokenKind::Fn)?;

        let impure_designation = self.parse_effects()?;

        let name = self.expect_identifier()?;

        self.expect(TokenKind::LeftParen)?;

        let parameters = self.parse_parameters()?;

        self.expect(TokenKind::RightParen)?;

        self.expect(TokenKind::LeftBrace)?;

        let body = self.parse_body()?;

        self.expect(TokenKind::RightBrace)?;

        Ok(Function {
            name,
            impure_designation,
            parameters,
            body,
        })
    }

    // Parse impure(x, y).
    fn parse_effects(&mut self) -> Result<Option<ImpureDesignation>, TelltaleParseError> {
        if !self.allow(TokenKind::Impure) {
            return Ok(None);
        }

        self.expect(TokenKind::LeftParen)?;

        let mut variables = Vec::new();

        if self.peek().map(|token| &token.kind) != Some(&TokenKind::RightParen) {
            loop {
                let name = self.expect_identifier()?;

                variables.push(Variable { name });

                if !self.allow(TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(TokenKind::RightParen)?;

        Ok(Some(ImpureDesignation { variables }))
    }

    // Parse function parameters.
    fn parse_parameters(&mut self) -> Result<Vec<Parameter>, TelltaleParseError> {
        let mut parameters = Vec::new();

        if self.peek().map(|token| &token.kind) == Some(&TokenKind::RightParen) {
            return Ok(parameters);
        }

        loop {
            let is_reference = self.allow(TokenKind::Reference);

            let name = self.expect_identifier()?;

            if is_reference {
                parameters.push(Parameter::Reference(Variable::new(name)));
            } else {
                parameters.push(Parameter::Value(Variable::new(name)));
            }

            if !self.allow(TokenKind::Comma) {
                break;
            }
        }

        Ok(parameters)
    }
}

// 6. PARSE FUNCTION BODY AND STATEMENTS

impl Parser {
    fn parse_body(&mut self) -> Result<Body, TelltaleParseError> {
        let mut statements = Vec::new();

        while self.peek().map(|token| &token.kind) != Some(&TokenKind::RightBrace) {
            if self.peek().is_none() {
                return Err(self.unexpected_token());
            }

            statements.push(self.parse_statement()?);
        }

        Ok(Body { statements })
    }

    fn parse_statement(&mut self) -> Result<Statement, TelltaleParseError> {
        match self.peek().map(|token| &token.kind) {
            // var x; or var x = 10;
            Some(TokenKind::Var) => {
                self.advance();

                let name = self.expect_identifier()?;

                let variable = Variable { name };

                if self.allow(TokenKind::Equal) {
                    let expression = self.parse_expression(0)?;

                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::Declaration(variable, Some(expression)))
                } else {
                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::Declaration(variable, None))
                }
            }

            // return x;
            Some(TokenKind::Return) => {
                self.advance();

                let expression = self.parse_expression(0)?;

                self.expect(TokenKind::Semicolon)?;

                Ok(Statement::Return(expression))
            }

            Some(TokenKind::If) => {
                self.advance();
                // TODO: do we need to handle parens? I think no
                let condition = self.parse_expression(0)?;

                self.expect(TokenKind::LeftBrace)?;
                let mut statements_if_true = Vec::new();
                while let Some(token) = self.peek()
                    && token.kind != TokenKind::RightBrace
                {
                    let statement = self.parse_statement()?;
                    statements_if_true.push(statement);
                }
                self.advance();

                // the else block is optional; without one, the false branch is empty
                let mut statements_if_false = Vec::new();
                if self.allow(TokenKind::Else) {
                    self.expect(TokenKind::LeftBrace)?;
                    while let Some(token) = self.peek()
                        && token.kind != TokenKind::RightBrace
                    {
                        let statement = self.parse_statement()?;
                        statements_if_false.push(statement);
                    }
                    self.advance();
                }
                Ok(Statement::If(
                    condition,
                    statements_if_true,
                    statements_if_false,
                ))
            }

            Some(TokenKind::While) => {
                self.advance();
                // TODO: do we need to handle parens? I think no
                let condition = self.parse_expression(0)?;

                self.expect(TokenKind::LeftBrace)?;
                let mut body = Vec::new();
                while let Some(token) = self.peek()
                    && token.kind != TokenKind::RightBrace
                {
                    let statement = self.parse_statement()?;
                    body.push(statement);
                }
                self.advance();
                Ok(Statement::While(condition, body))
            }

            // x = 10; or print(10);
            Some(TokenKind::Identifier(_)) => {
                let name = self.expect_identifier()?;

                if self.allow(TokenKind::Equal) {
                    let expression = self.parse_expression(0)?;

                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::Assignment(Variable { name }, expression))
                } else if self.peek().map(|token| &token.kind) == Some(&TokenKind::LeftParen) {
                    let call = self.parse_call_after_name(name)?;

                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::FunctionCall(call))
                } else {
                    Err(self.unexpected_token())
                }
            }

            _ => Err(self.unexpected_token()),
        }
    }
}

// 7. PARSE EXPRESSIONS

impl Parser {
    /// Precedence and AST operator for a token, if it's a binary operator.
    fn binary_operator(kind: &TokenKind) -> Option<(u8, BinOp)> {
        match kind {
            TokenKind::Less => Some((1, BinOp::LessThan)),
            TokenKind::EqualEqual => Some((1, BinOp::Equal)),
            TokenKind::Plus => Some((2, BinOp::Add)),
            TokenKind::Minus => Some((2, BinOp::Sub)),
            TokenKind::Star => Some((3, BinOp::Mult)),
            TokenKind::Slash => Some((3, BinOp::Div)),
            _ => None,
        }
    }

    fn parse_expression(&mut self, min_precedence: u8) -> Result<Expr, TelltaleParseError> {
        let mut left = self.parse_unary()?;

        while let Some((precedence, operator)) = self
            .peek()
            .and_then(|token| Self::binary_operator(&token.kind))
        {
            if precedence < min_precedence {
                break;
            }

            self.advance().expect("operator was just peeked");
            let right = self.parse_expression(precedence + 1)?;
            left = Expr::BinOp(operator, Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, TelltaleParseError> {
        // prefix operators like '!' bind tighter than any binary operator,
        // so `!x < 3` parses as `(!x) < 3`
        if self.peek().map(|token| &token.kind) == Some(&TokenKind::Bang) {
            self.advance().expect("'!' was just peeked");
            let operand = self.parse_unary()?;
            return Ok(Expr::UnaryOp(UnaryOp::Not, Box::new(operand)));
        }

        self.parse_primary()
    }

    // Parse literals, variables and parentheses.
    fn parse_primary(&mut self) -> Result<Expr, TelltaleParseError> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Number(number),
                ..
            }) => Ok(Expr::Int(number)),

            Some(Token {
                kind: TokenKind::Bool(true),
                ..
            }) => Ok(Expr::Bool(true)),

            Some(Token {
                kind: TokenKind::Bool(false),
                ..
            }) => Ok(Expr::Bool(false)),

            Some(Token {
                kind: TokenKind::Identifier(name),
                line,
                column,
            }) => {
                // Function calls cannot currently be represented
                // in the core AST.
                if self.peek().map(|token| &token.kind) == Some(&TokenKind::LeftParen) {
                    return Err(TelltaleParseError::UnexpectedToken {
                        found: "function call in an expression".to_string(),
                        line,
                        column,
                    });
                }

                Ok(Expr::Var(Variable { name }))
            }

            Some(Token {
                kind: TokenKind::LeftParen,
                ..
            }) => {
                let expression = self.parse_expression(0)?;

                self.expect(TokenKind::RightParen)?;

                Ok(expression)
            }

            Some(token) => Err(TelltaleParseError::UnexpectedToken {
                found: token.kind.description(),
                line: token.line,
                column: token.column,
            }),

            None => Err(self.unexpected_token()),
        }
    }
}

// 8. PARSE FUNCTION CALLS

impl Parser {
    fn parse_call_after_name(&mut self, name: String) -> Result<FunctionCall, TelltaleParseError> {
        self.expect(TokenKind::LeftParen)?;

        let mut arguments = Vec::new();

        if self.peek().map(|token| &token.kind) != Some(&TokenKind::RightParen) {
            loop {
                // Check whether this argument is a reference.
                if self.allow(TokenKind::Reference) {
                    let variable_name = self.expect_identifier()?;

                    arguments.push(Argument::Reference(Variable::new(variable_name)));
                } else {
                    let expression = self.parse_expression(0)?;

                    arguments.push(Argument::Expr(expression));
                }

                if !self.allow(TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(TokenKind::RightParen)?;

        Ok(FunctionCall {
            function_name: name,
            arguments,
        })
    }
}

// Return the location immediately after the final character.

fn source_end_location(source: &str) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;

    for ch in source.chars() {
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }

    (line, column)
}

// 9. PUBLIC TELLTALE PARSER

#[derive(Default)]
pub struct TelltaleParser {}

impl TelltaleParser {
    pub fn parse(&self, raw: &str) -> Result<Telltale, TelltaleParseError> {
        if raw.trim().is_empty() {
            let (line, column) = source_end_location(raw);

            return Err(TelltaleParseError::EmptyInput { line, column });
        }

        let (tokens, eof_line, eof_column) = tokenize(raw)?;

        let mut parser = Parser::new(tokens, eof_line, eof_column);

        parser.parse_program()
    }
}

// 10. TESTS

#[cfg(test)]
mod tests {
    use super::*;

    // convenience functions

    fn parse_ok(source: &str) -> Telltale {
        TelltaleParser::default()
            .parse(source)
            .expect("Parsing should succeed")
    }

    fn parse_error(source: &str) -> TelltaleParseError {
        TelltaleParser::default()
            .parse(source)
            .expect_err("Parsing should fail")
    }

    /// Parses `source` and returns the statements in `main`'s body.
    fn main_statements(source: &str) -> Vec<Statement> {
        let mut program = parse_ok(source);

        program
            .functions
            .remove("main")
            .expect("program should have a main function")
            .body
            .statements
    }

    /// Parses `var x = <source>;` inside `main` and returns the initializer.
    fn parse_initializer(source: &str) -> Expr {
        let statements = main_statements(&format!("fn main() {{ var x = {source}; }}"));

        match statements.into_iter().next() {
            Some(Statement::Declaration(_, Some(expr))) => expr,
            other => panic!("Expected an initialized declaration, got {other:?}"),
        }
    }

    fn int(value: Integer) -> Expr {
        Expr::Int(value)
    }

    fn var(name: &str) -> Expr {
        Expr::Var(Variable::new(name))
    }

    fn binop(operator: BinOp, left: Expr, right: Expr) -> Expr {
        Expr::BinOp(operator, Box::new(left), Box::new(right))
    }

    fn not(operand: Expr) -> Expr {
        Expr::UnaryOp(UnaryOp::Not, Box::new(operand))
    }

    // Programs and input

    #[test]
    fn empty_prog() {
        let program = parse_ok("fn main() {}");

        assert_eq!(program, Telltale::default());
    }

    #[test]
    fn empty_input_has_location() {
        assert_eq!(
            parse_error(""),
            TelltaleParseError::EmptyInput { line: 1, column: 1 }
        );
    }

    #[test]
    fn whitespace_input_has_location() {
        assert_eq!(
            parse_error("   \n  "),
            TelltaleParseError::EmptyInput { line: 2, column: 3 }
        );
    }

    #[test]
    fn comments() {
        let statements = main_statements("fn main() { // comment\n var x = 10; }");

        assert_eq!(statements.len(), 1);
    }

    #[test]
    fn globals_keep_source_order() {
        let program = parse_ok("var x = 10; fn main() {} var y = x + 1; fn f() {} var z = true;");

        assert_eq!(
            program.globals,
            vec![
                GlobalAssignment(Variable::new("x"), int(10)),
                GlobalAssignment(Variable::new("y"), binop(BinOp::Add, var("x"), int(1))),
                GlobalAssignment(Variable::new("z"), Expr::Bool(true)),
            ]
        );
        assert_eq!(program.functions.len(), 2);
    }

    // Statements

    #[test]
    fn variable_declaration() {
        let statements = main_statements("fn main() { var x; }");

        assert!(matches!(statements[0], Statement::Declaration(_, None)));
    }

    #[test]
    fn variable_initialization() {
        assert_eq!(parse_initializer("10"), int(10));
    }

    #[test]
    fn assignment() {
        let statements = main_statements("fn main() { var x = 10; x = 20; }");

        let Statement::Assignment(_, expr) = &statements[1] else {
            panic!("Expected assignment, got {:?}", statements[1]);
        };

        assert_eq!(*expr, int(20));
    }

    #[test]
    fn return_statement() {
        let statements = main_statements("fn main() { return 10; }");

        let Statement::Return(expr) = &statements[0] else {
            panic!("Expected return, got {:?}", statements[0]);
        };

        assert_eq!(*expr, int(10));
    }

    // Integer expressions

    #[test]
    fn addition() {
        assert_eq!(
            parse_initializer("10 + 20"),
            binop(BinOp::Add, int(10), int(20))
        );
    }

    #[test]
    fn variable_in_expression() {
        assert_eq!(
            parse_initializer("y + 1"),
            binop(BinOp::Add, var("y"), int(1))
        );
    }

    #[test]
    fn operator_precedence() {
        assert_eq!(
            parse_initializer("10 + 20 * 3"),
            binop(BinOp::Add, int(10), binop(BinOp::Mult, int(20), int(3)))
        );
    }

    #[test]
    fn left_associativity() {
        // (10 - 2) - 3, not 10 - (2 - 3)
        assert_eq!(
            parse_initializer("10 - 2 - 3"),
            binop(BinOp::Sub, binop(BinOp::Sub, int(10), int(2)), int(3))
        );
    }

    #[test]
    fn parentheses() {
        assert_eq!(
            parse_initializer("(10 + 20) * 3"),
            binop(BinOp::Mult, binop(BinOp::Add, int(10), int(20)), int(3))
        );
    }

    // Boolean expressions

    #[test]
    fn boolean_literals() {
        assert_eq!(parse_initializer("true"), Expr::Bool(true));
        assert_eq!(parse_initializer("false"), Expr::Bool(false));
    }

    #[test]
    fn less_than() {
        assert_eq!(
            parse_initializer("y < 10"),
            binop(BinOp::LessThan, var("y"), int(10))
        );
    }

    #[test]
    fn comparison_binds_looser_than_arithmetic() {
        // (1 + 2) == 3
        assert_eq!(
            parse_initializer("1 + 2 == 3"),
            binop(BinOp::Equal, binop(BinOp::Add, int(1), int(2)), int(3))
        );
    }

    #[test]
    fn negation() {
        assert_eq!(parse_initializer("!true"), not(Expr::Bool(true)));
        assert_eq!(parse_initializer("!!y"), not(not(var("y"))));
    }

    #[test]
    fn not_binds_tightest() {
        // (!y) < 3
        assert_eq!(
            parse_initializer("!y < 3"),
            binop(BinOp::LessThan, not(var("y")), int(3))
        );

        // Parentheses override it
        assert_eq!(
            parse_initializer("!(y < 3)"),
            not(binop(BinOp::LessThan, var("y"), int(3)))
        );
    }

    #[test]
    fn mixed_types_parse() {
        // Type errors are the interpreter's job, not the parser's
        assert_eq!(
            parse_initializer("true + 1"),
            binop(BinOp::Add, Expr::Bool(true), int(1))
        );
    }

    #[test]
    fn function_call_in_expression_is_rejected() {
        assert!(matches!(
            parse_error("fn main() { var x = f(10); }"),
            TelltaleParseError::UnexpectedToken { found, .. }
                if found == "function call in an expression"
        ));
    }

    #[test]
    fn if_statement() {
        let program = parse_ok(
            "fn add_if(x, y) { if true { x = x + 1; return x + y; } else { return x + 1; } } fn main() {}",
        );

        let add_if = program.functions.get("add_if").unwrap();

        let if_statement = add_if.body.statements.first().unwrap();
        matches!(if_statement, Statement::If(Expr::Bool(true), _, _));
        match if_statement {
            Statement::If(expr, statements_if_true, statements_if_false) => {
                assert_eq!(expr, &Expr::Bool(true), "condition not parsed correctly");
                let mut statements_iter = statements_if_true.iter();
                let true_statement = statements_iter.next().expect("true body empty");
                assert_eq!(
                    true_statement,
                    &Statement::Assignment(
                        Variable::new("x"),
                        Expr::BinOp(
                            BinOp::Add,
                            Box::new(Expr::Var(Variable::new("x"))),
                            Box::new(Expr::Int(1))
                        )
                    )
                );
                let true_statement = statements_iter
                    .next()
                    .expect("true body not parsed correctly");
                assert_eq!(
                    true_statement,
                    &Statement::Return(Expr::BinOp(
                        BinOp::Add,
                        Box::new(Expr::Var(Variable::new("x"))),
                        Box::new(Expr::Var(Variable::new("y")))
                    ))
                );
                let false_statement = statements_if_false.first().expect("true body empty");
                assert_eq!(
                    false_statement,
                    &Statement::Return(Expr::BinOp(
                        BinOp::Add,
                        Box::new(Expr::Var(Variable::new("x"))),
                        Box::new(Expr::Int(1))
                    ))
                );
            }
            _ => panic!("if statement not parsed as if statement"),
        }
    }

    #[test]
    fn if_statement_without_else() {
        let statements = main_statements("fn main() { if true { return 1; } return 2; }");

        assert_eq!(
            statements,
            vec![
                Statement::If(
                    Expr::Bool(true),
                    vec![Statement::Return(int(1))],
                    Vec::new()
                ),
                Statement::Return(int(2)),
            ]
        );
    }

    #[test]
    fn nested_if_statement() {
        let program = parse_ok(
            "fn func(x, y) { if (true) { if (false) { return x; } else { return y; } } else { return x; } } fn main() {}",
        );

        let add_if = program.functions.get("func").unwrap();

        let if_statement = add_if.body.statements.first().unwrap();
        matches!(if_statement, Statement::If(Expr::Bool(true), _, _));
        match if_statement {
            Statement::If(expr, statements_if_true, statements_if_false) => {
                assert_eq!(expr, &Expr::Bool(true), "condition not parsed correctly");
                let true_statement = statements_if_true.first().expect("true body empty");
                match true_statement {
                    Statement::If(nested_expr, nested_statements_true, nested_statements_false) => {
                        assert_eq!(nested_expr, &Expr::Bool(false));
                        let true_statement = nested_statements_true
                            .first()
                            .expect("nested true body empty");
                        assert_eq!(
                            true_statement,
                            &Statement::Return(Expr::Var(Variable::new("x")))
                        );
                        let false_statement = nested_statements_false
                            .first()
                            .expect("nested false body empty");
                        assert_eq!(
                            false_statement,
                            &Statement::Return(Expr::Var(Variable::new("y")))
                        );
                    }
                    _ => panic!("nested if statement not parsed as if statement"),
                }
                let false_statement = statements_if_false.first().expect("false body empty");
                assert_eq!(
                    false_statement,
                    &Statement::Return(Expr::Var(Variable::new("x")))
                );
            }
            _ => panic!("if statement not parsed as if statement"),
        }
    }

    #[test]
    fn while_statement() {
        let program =
            parse_ok("fn loop_func(x, y) { while true { x = x + 1; return x + y; } } fn main() {}");

        let loop_func = program.functions.get("loop_func").unwrap();

        let while_statement = loop_func.body.statements.first().unwrap();
        matches!(while_statement, Statement::While(Expr::Bool(true), _));
        match while_statement {
            Statement::While(expr, body) => {
                assert_eq!(expr, &Expr::Bool(true), "condition not parsed correctly");
                let mut body_iter = body.iter();
                let stmt = body_iter.next().expect("body empty");
                assert_eq!(
                    stmt,
                    &Statement::Assignment(
                        Variable::new("x"),
                        Expr::BinOp(
                            BinOp::Add,
                            Box::new(Expr::Var(Variable::new("x"))),
                            Box::new(Expr::Int(1))
                        )
                    )
                );
                let stmt = body_iter.next().expect("body not parsed correctly");
                assert_eq!(
                    stmt,
                    &Statement::Return(Expr::BinOp(
                        BinOp::Add,
                        Box::new(Expr::Var(Variable::new("x"))),
                        Box::new(Expr::Var(Variable::new("y")))
                    ))
                );
            }
            _ => panic!("while statement not parsed as while statement"),
        }
    }

    // Functions

    #[test]
    fn function_parameters() {
        let program = parse_ok("fn add(x, y) { return x + y; } fn main() {}");

        let add = program.functions.get("add").unwrap();

        assert_eq!(add.parameters.len(), 2);
    }

    #[test]
    fn function_call() {
        let statements = main_statements("fn main() { print(10); }");

        let Statement::FunctionCall(call) = &statements[0] else {
            panic!("Expected function call, got {:?}", statements[0]);
        };

        assert_eq!(call.function_name, "print");
        assert_eq!(call.arguments, vec![Argument::Expr(int(10))]);
    }

    #[test]
    fn function_call_arguments() {
        let statements = main_statements("fn main() { add(10, 20); }");

        let Statement::FunctionCall(call) = &statements[0] else {
            panic!("Expected function call, got {:?}", statements[0]);
        };

        assert_eq!(call.function_name, "add");
        assert_eq!(
            call.arguments,
            vec![Argument::Expr(int(10)), Argument::Expr(int(20))]
        );
    }

    #[test]
    fn impure_function() {
        let program = parse_ok("fn impure(x) update(y) {} fn main() {}");

        let update = program.functions.get("update").unwrap();

        assert!(update.impure_designation.is_some());

        assert_eq!(
            update.impure_designation.as_ref().unwrap().variables.len(),
            1
        );
    }

    #[test]
    fn function_values() {
        let program = parse_ok(
            "fn add(x, y) { return x + y; } \
             fn main() { var x = 10; add(x, x); }",
        );

        let main = program.functions.get("main").unwrap();
        let add = program.functions.get("add").unwrap();

        match main.body.statements.get(1) {
            Some(Statement::FunctionCall(call)) => {
                assert_eq!(
                    call.arguments,
                    vec![Argument::Expr(var("x")), Argument::Expr(var("x"))]
                );
            }

            _ => panic!("main body was parsed incorrectly"),
        }

        assert_eq!(
            add.parameters,
            vec![
                Parameter::Value(Variable::new("x")),
                Parameter::Value(Variable::new("y")),
            ]
        );
    }

    #[test]
    fn function_references() {
        let program = parse_ok(
            "fn add(&x, &y) { return x + y; } \
             fn main() { \
                 var x = 10; \
                 var y = 10; \
                 add(&x, &y); \
             }",
        );

        let main = program.functions.get("main").unwrap();
        let add = program.functions.get("add").unwrap();

        match main.body.statements.get(2) {
            Some(Statement::FunctionCall(call)) => {
                assert_eq!(
                    call.arguments,
                    vec![
                        Argument::Reference(Variable::new("x")),
                        Argument::Reference(Variable::new("y")),
                    ]
                );
            }

            _ => panic!("main body was parsed incorrectly"),
        }

        assert_eq!(
            add.parameters,
            vec![
                Parameter::Reference(Variable::new("x")),
                Parameter::Reference(Variable::new("y")),
            ]
        );
    }

    // Errors

    #[test]
    fn missing_main_reports_eof_location() {
        assert_eq!(
            parse_error("fn add(x, y) {}"),
            TelltaleParseError::MissingMainFunction {
                line: 1,
                column: 16,
            }
        );
    }

    #[test]
    fn main_with_parameters_reports_location() {
        assert!(matches!(
            parse_error("fn main(x) {}"),
            TelltaleParseError::UnexpectedToken { .. }
        ));
    }

    #[test]
    fn duplicate_function_reports_location() {
        assert_eq!(
            parse_error("fn main() {}\nfn main() {}"),
            TelltaleParseError::DuplicateFunction {
                name: "main".to_string(),
                line: 2,
                column: 1,
            }
        );
    }

    #[test]
    fn missing_semicolon_reports_found_token() {
        assert!(matches!(
            parse_error("fn main() { var x = 10 }"),
            TelltaleParseError::UnexpectedToken {
                found,
                line: 1,
                column: 24
            } if found == "`}`"
        ));
    }

    #[test]
    fn uninitialized_global_is_rejected() {
        assert_eq!(
            parse_error("var x; fn main() {}"),
            TelltaleParseError::UnexpectedToken {
                found: "`;`".to_string(),
                line: 1,
                column: 6,
            }
        );
    }

    #[test]
    fn missing_brace_reports_eof() {
        assert!(matches!(
            parse_error("fn main() {"),
            TelltaleParseError::UnexpectedToken { found, .. }
                if found == "end of input"
        ));
    }

    #[test]
    fn missing_block_brace_reports_eof() {
        for source in [
            "fn main() { if true {",
            "fn main() { if true { return 1; } else {",
            "fn main() { while true {",
        ] {
            assert!(matches!(
                parse_error(source),
                TelltaleParseError::UnexpectedToken { found, .. }
                    if found == "end of input"
            ));
        }
    }

    #[test]
    fn invalid_character_reports_location() {
        assert_eq!(
            parse_error("fn main() { @ }"),
            TelltaleParseError::UnexpectedCharacter {
                character: '@',
                line: 1,
                column: 13,
            }
        );
    }

    #[test]
    fn error_contains_unexpected_token() {
        let error = parse_error("fn main() { var = 10; }");

        assert_eq!(
            error.to_string(),
            "Unexpected token `=` at line 1, column 17"
        );
    }
}
