//! Error type for analysis

use std::fmt;

use telltale_core::Variable;

#[derive(Debug)]
pub enum AnalyzerError {
    Generic(String),
    UnknownFunction(String),
    UnknownVariable(Variable, String),
}

impl fmt::Display for AnalyzerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalyzerError::Generic(msg) => write!(f, "Analyzer error: {msg}"),
            AnalyzerError::UnknownFunction(func) => write!(f, "unknown function '{func}'"),
            AnalyzerError::UnknownVariable(var, func) => {
                write!(f, "unknown variable '{var}' in function '{func}'")
            }
        }
    }
}

impl std::error::Error for AnalyzerError {}
