
//! Telltale parser errors

use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelltaleParseError {
    /// Source code is empty or contains only whitespace.
    EmptyInput {
        line: usize,
        column: usize,
    },

    /// A character was encountered that is not part of the language.
    UnexpectedCharacter {
        character: char,
        line: usize,
        column: usize,
    },

    /// A valid token appeared where a different token was expected.
    /// `found` contains a human-readable description of the actual token.
    UnexpectedToken {
        found: String,
        line: usize,
        column: usize,
    },

    /// An integer literal could not be represented as a usize.
    InvalidNumber {
        line: usize,
        column: usize,
    },

    /// The program does not contain a main function.
    MissingMainFunction {
        line: usize,
        column: usize,
    },

    /// A function name was declared more than once.
    DuplicateFunction {
        name: String,
        line: usize,
        column: usize,
    },
}

impl TelltaleParseError {
    /// Returns the 1-based source line and column where the error occurred.
    pub fn location(&self) -> (usize, usize) {
        match self {
            Self::EmptyInput { line, column }
            | Self::UnexpectedCharacter { line, column, .. }
            | Self::UnexpectedToken { line, column, .. }
            | Self::InvalidNumber { line, column }
            | Self::MissingMainFunction { line, column }
            | Self::DuplicateFunction { line, column, .. } => {
                (*line, *column)
            }
        }
    }
}

impl fmt::Display for TelltaleParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput { line, column } => {
                write!(
                    f,
                    "Telltale program is empty at line {line}, column {column}"
                )
            }

            Self::UnexpectedCharacter {
                character,
                line,
                column,
            } => {
                write!(
                    f,
                    "Unexpected character '{character}' at line {line}, column {column}"
                )
            }

            Self::UnexpectedToken {
                found,
                line,
                column,
            } => {
                write!(
                    f,
                    "Unexpected token {found} at line {line}, column {column}"
                )
            }

            Self::InvalidNumber { line, column } => {
                write!(
                    f,
                    "Invalid integer literal at line {line}, column {column}"
                )
            }

            Self::MissingMainFunction { line, column } => {
                write!(
                    f,
                    "Program must contain a main function (reached end of input at line {line}, column {column})"
                )
            }

            Self::DuplicateFunction {
                name,
                line,
                column,
            } => {
                write!(
                    f,
                    "Duplicate function declaration '{name}' at line {line}, column {column}"
                )
            }
        }
    }
}

impl Error for TelltaleParseError {}
