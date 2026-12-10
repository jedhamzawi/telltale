
// Telltale parser

use std::collections::HashMap;

use telltale_core::{
    Argument, Body, Function, FunctionCall, ImpureDesignation, IntExpr, MAIN_FN_NAME, Parameter,
    Statement, Telltale, Variable,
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
    Identifier(String),
    Number(usize),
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
            TokenKind::Identifier(name) => format!("identifier `{name}`"),
            TokenKind::Number(number) => format!("number `{number}`"),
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

    fn tokenize(
        mut self,
    ) -> Result<(Vec<Token>, usize, usize), TelltaleParseError> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.peek() {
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

                while let Some(next) = self.peek() {
                    if next.is_ascii_digit() {
                        number.push(
                            self.advance().expect("peeked character exists"),
                        );
                    } else {
                        break;
                    }
                }

                let value = number.parse::<usize>().map_err(|_| {
                    TelltaleParseError::InvalidNumber { line, column }
                })?;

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

                while let Some(next) = self.peek() {
                    if next.is_ascii_alphanumeric() || next == '_' {
                        word.push(
                            self.advance().expect("peeked character exists"),
                        );
                    } else {
                        break;
                    }
                }

                let kind = match word.as_str() {
                    "fn" => TokenKind::Fn,
                    "var" => TokenKind::Var,
                    "return" => TokenKind::Return,
                    "impure" => TokenKind::Impure,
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
                '=' => TokenKind::Equal,
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '&' => TokenKind::Reference,

                unexpected => {
                    return Err(
                        TelltaleParseError::UnexpectedCharacter {
                            character: unexpected,
                            line,
                            column,
                        },
                    );
                }
            };

            self.advance();

            tokens.push(Token {
                kind,
                line,
                column,
            });
        }

        let (eof_line, eof_column) = self.location();

        Ok((tokens, eof_line, eof_column))
    }
}

fn tokenize(
    input: &str,
) -> Result<(Vec<Token>, usize, usize), TelltaleParseError> {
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
    fn new(
        tokens: Vec<Token>,
        eof_line: usize,
        eof_column: usize,
    ) -> Self {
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
            .map(|token| (token.line, token.column))
            .unwrap_or((self.eof_line, self.eof_column))
    }

    fn unexpected_token(&self) -> TelltaleParseError {
        let (line, column) = self.current_location();

        let found = self
            .peek()
            .map(|token| token.kind.description())
            .unwrap_or_else(|| "end of input".to_string());

        TelltaleParseError::UnexpectedToken {
            found,
            line,
            column,
        }
    }

    fn expect(
        &mut self,
        expected: TokenKind,
    ) -> Result<(), TelltaleParseError> {
        if self.peek().map(|token| &token.kind) == Some(&expected) {
            self.advance();
            Ok(())
        } else {
            Err(self.unexpected_token())
        }
    }

    fn expect_identifier(
        &mut self,
    ) -> Result<String, TelltaleParseError> {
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

        while self.peek().is_some() {
            let (function_line, function_column) =
                self.current_location();

            let function = self.parse_function()?;
            let name = function.name.clone();

            if functions.contains_key(&name) {
                return Err(TelltaleParseError::DuplicateFunction {
                    name,
                    line: function_line,
                    column: function_column,
                });
            }

            function_locations.insert(
                name.clone(),
                (function_line, function_column),
            );

            functions.insert(name, function);
        }

        let main = functions.get(MAIN_FN_NAME).ok_or_else(|| {
            TelltaleParseError::MissingMainFunction {
                line: self.eof_line,
                column: self.eof_column,
            }
        })?;

        // Main must not have parameters.
        if !main.parameters.is_empty() {
            let (line, column) = function_locations
                .get(MAIN_FN_NAME)
                .copied()
                .unwrap_or((self.eof_line, self.eof_column));

            return Err(TelltaleParseError::UnexpectedToken {
                found:
                    "parameters on `main` (main must not have parameters)"
                        .to_string(),
                line,
                column,
            });
        }

        Ok(Telltale {
            functions,
            globals: Vec::new(),
        })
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
    fn parse_effects(
        &mut self,
    ) -> Result<Option<ImpureDesignation>, TelltaleParseError> {
        if !self.allow(TokenKind::Impure) {
            return Ok(None);
        }

        self.expect(TokenKind::LeftParen)?;

        let mut variables = Vec::new();

        if self.peek().map(|token| &token.kind)
            != Some(&TokenKind::RightParen)
        {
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
    fn parse_parameters(
        &mut self,
    ) -> Result<Vec<Parameter>, TelltaleParseError> {
        let mut parameters = Vec::new();

        if self.peek().map(|token| &token.kind)
            == Some(&TokenKind::RightParen)
        {
            return Ok(parameters);
        }

        loop {
            let is_reference = self.allow(TokenKind::Reference);

            let name = self.expect_identifier()?;

            if is_reference {
                parameters.push(Parameter::Reference(
                    Variable::new(name),
                ));
            } else {
                parameters.push(Parameter::Value(
                    Variable::new(name),
                ));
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

        while self.peek().map(|token| &token.kind)
            != Some(&TokenKind::RightBrace)
        {
            if self.peek().is_none() {
                return Err(self.unexpected_token());
            }

            statements.push(self.parse_statement()?);
        }

        Ok(Body { statements })
    }

    fn parse_statement(
        &mut self,
    ) -> Result<Statement, TelltaleParseError> {
        match self.peek().map(|token| &token.kind) {
            // var x; or var x = 10;
            Some(TokenKind::Var) => {
                self.advance();

                let name = self.expect_identifier()?;

                let variable = Variable { name };

                if self.allow(TokenKind::Equal) {
                    let expression = self.parse_expression(0)?;

                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::Declaration(
                        variable,
                        Some(expression),
                    ))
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

            // x = 10; or print(10);
            Some(TokenKind::Identifier(_)) => {
                let name = self.expect_identifier()?;

                if self.allow(TokenKind::Equal) {
                    let expression = self.parse_expression(0)?;

                    self.expect(TokenKind::Semicolon)?;

                    Ok(Statement::Assignment(
                        Variable { name },
                        expression,
                    ))
                } else if self.peek().map(|token| &token.kind)
                    == Some(&TokenKind::LeftParen)
                {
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

// 7. PARSE ARITHMETIC EXPRESSIONS
// Implemented using precedence climbing.

impl Parser {
    fn parse_expression(
        &mut self,
        min_precedence: u8,
    ) -> Result<IntExpr, TelltaleParseError> {
        let mut left = self.parse_primary()?;

        loop {
            let precedence = match self.peek().map(|token| &token.kind) {
                Some(TokenKind::Plus | TokenKind::Minus) => 1,
                Some(TokenKind::Star | TokenKind::Slash) => 2,
                _ => break,
            };

            if precedence < min_precedence {
                break;
            }

            let operator = self
                .advance()
                .expect("operator was just peeked")
                .kind;

            let right = self.parse_expression(precedence + 1)?;

            left = match operator {
                TokenKind::Plus => {
                    IntExpr::Add(Box::new(left), Box::new(right))
                }

                TokenKind::Minus => {
                    IntExpr::Sub(Box::new(left), Box::new(right))
                }

                TokenKind::Star => {
                    IntExpr::Mult(Box::new(left), Box::new(right))
                }

                TokenKind::Slash => {
                    IntExpr::Div(Box::new(left), Box::new(right))
                }

                _ => unreachable!(
                    "only arithmetic operators reach this point"
                ),
            };
        }

        Ok(left)
    }

    // Parse numbers, variables and parentheses.
    fn parse_primary(&mut self) -> Result<IntExpr, TelltaleParseError> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Number(number),
                ..
            }) => Ok(IntExpr::Const(number)),

            Some(Token {
                kind: TokenKind::Identifier(name),
                line,
                column,
            }) => {
                // Function calls cannot currently be represented
                // as IntExpr in the existing core AST.
                if self.peek().map(|token| &token.kind)
                    == Some(&TokenKind::LeftParen)
                {
                    return Err(TelltaleParseError::UnexpectedToken {
                        found:
                            "function call in an integer expression"
                                .to_string(),
                        line,
                        column,
                    });
                }

                Ok(IntExpr::Var(Variable { name }))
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
    fn parse_call_after_name(
        &mut self,
        name: String,
    ) -> Result<FunctionCall, TelltaleParseError> {
        self.expect(TokenKind::LeftParen)?;

        let mut arguments = Vec::new();

        if self.peek().map(|token| &token.kind)
            != Some(&TokenKind::RightParen)
        {
            loop {
                // Check whether this argument is a reference.
                if self.allow(TokenKind::Reference) {
                    let variable_name = self.expect_identifier()?;

                    arguments.push(Argument::Reference(
                        Variable::new(variable_name),
                    ));
                } else {
                    let expression = self.parse_expression(0)?;

                    arguments.push(Argument::IntExpr(expression));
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
    pub fn parse(
        &self,
        raw: &str,
    ) -> Result<Telltale, TelltaleParseError> {
        if raw.trim().is_empty() {
            let (line, column) = source_end_location(raw);

            return Err(TelltaleParseError::EmptyInput {
                line,
                column,
            });
        }

        let (tokens, eof_line, eof_column) = tokenize(raw)?;

        let mut parser = Parser::new(
            tokens,
            eof_line,
            eof_column,
        );

        parser.parse_program()
    }
}

// 10. TESTS

#[cfg(test)]
mod tests {
    use telltale_core::Argument;

    use super::*;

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

    #[test]
    fn empty_prog() {
        let program = parse_ok("fn main() {}");

        assert_eq!(program, Telltale::default());
    }

    #[test]
    fn empty_input_has_location() {
        assert_eq!(
            parse_error(""),
            TelltaleParseError::EmptyInput {
                line: 1,
                column: 1,
            }
        );
    }

    #[test]
    fn whitespace_input_has_location() {
        assert_eq!(
            parse_error("   \n  "),
            TelltaleParseError::EmptyInput {
                line: 2,
                column: 3,
            }
        );
    }

    #[test]
    fn variable_declaration() {
        let program = parse_ok("fn main() { var x; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[0],
            Statement::Declaration(_, None)
        ));
    }

    #[test]
    fn variable_initialization() {
        let program = parse_ok("fn main() { var x = 10; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[0],
            Statement::Declaration(
                _,
                Some(IntExpr::Const(10))
            )
        ));
    }

    #[test]
    fn assignment() {
        let program =
            parse_ok("fn main() { var x = 10; x = 20; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[1],
            Statement::Assignment(_, IntExpr::Const(20))
        ));
    }

    #[test]
    fn return_statement() {
        let program = parse_ok("fn main() { return 10; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[0],
            Statement::Return(IntExpr::Const(10))
        ));
    }

    #[test]
    fn addition() {
        let program =
            parse_ok("fn main() { var x = 10 + 20; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[0],
            Statement::Declaration(
                _,
                Some(IntExpr::Add(_, _))
            )
        ));
    }

    #[test]
    fn operator_precedence() {
        let program =
            parse_ok("fn main() { var x = 10 + 20 * 3; }");

        let main = program.functions.get("main").unwrap();

        match &main.body.statements[0] {
            Statement::Declaration(
                _,
                Some(IntExpr::Add(left, right)),
            ) => {
                assert!(matches!(**left, IntExpr::Const(10)));

                assert!(matches!(**right, IntExpr::Mult(_, _)));
            }

            _ => panic!("Incorrect expression AST"),
        }
    }

    #[test]
    fn parentheses() {
        let program =
            parse_ok("fn main() { var x = (10 + 20) * 3; }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            main.body.statements[0],
            Statement::Declaration(
                _,
                Some(IntExpr::Mult(_, _))
            )
        ));
    }

    #[test]
    fn function_parameters() {
        let program = parse_ok(
            "fn add(x, y) { return x + y; } fn main() {}",
        );

        let add = program.functions.get("add").unwrap();

        assert_eq!(add.parameters.len(), 2);
    }

    #[test]
    fn function_call() {
        let program = parse_ok("fn main() { print(10); }");

        let main = program.functions.get("main").unwrap();

        assert!(matches!(
            &main.body.statements[0],
            Statement::FunctionCall(FunctionCall {
                function_name,
                arguments
            }) if function_name == "print"
                && arguments == &vec![
                    Argument::IntExpr(IntExpr::Const(10))
                ]
        ));
    }

    #[test]
    fn function_call_arguments() {
        let program = parse_ok("fn main() { add(10, 20); }");

        let main = program.functions.get("main").unwrap();

        match &main.body.statements[0] {
            Statement::FunctionCall(call) => {
                assert_eq!(call.function_name, "add");
                assert_eq!(call.arguments.len(), 2);
            }

            _ => panic!("Expected function call"),
        }
    }

    #[test]
    fn impure_function() {
        let program = parse_ok(
            "fn impure(x) update(y) {} fn main() {}",
        );

        let update = program.functions.get("update").unwrap();

        assert!(update.impure_designation.is_some());

        assert_eq!(
            update.impure_designation
                .as_ref()
                .unwrap()
                .variables
                .len(),
            1
        );
    }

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
    fn missing_brace_reports_eof() {
        assert!(matches!(
            parse_error("fn main() {"),
            TelltaleParseError::UnexpectedToken {
                found,
                ..
            } if found == "end of input"
        ));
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
    fn comments() {
        let program =
            parse_ok("fn main() { // comment\n var x = 10; }");

        let main = program.functions.get("main").unwrap();

        assert_eq!(main.body.statements.len(), 1);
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
                    vec![
                        Argument::IntExpr(
                            IntExpr::Var(Variable::new("x"))
                        ),
                        Argument::IntExpr(
                            IntExpr::Var(Variable::new("x"))
                        ),
                    ]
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

    #[test]
    fn error_contains_unexpected_token() {
        let error = parse_error("fn main() { var = 10; }");

        assert_eq!(
            error.to_string(),
            "Unexpected token `=` at line 1, column 17"
        );
    }
}
