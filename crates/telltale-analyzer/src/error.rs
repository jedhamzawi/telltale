//! Error type for analysis

use std::fmt;

#[derive(Debug)]
pub enum AnalyzerError {
    Generic(String),
}

impl fmt::Display for AnalyzerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Generic(msg) => write!(f, "Analyzer error: {msg}"),
        }
    }
}

impl std::error::Error for AnalyzerError {}
