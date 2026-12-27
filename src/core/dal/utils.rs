//! Utility functions for the Data Access Layer
//!
//! This module provides helper functions for parsing and data conversion.

use crate::core::time::Timestamp;

/// Helper function to parse datetime strings
pub fn parse_datetime(s: String) -> Result<Timestamp, rusqlite::Error> {
    s.parse()
        .map_err(|e: crate::core::time::ParseTimestampError| {
            rusqlite::Error::ToSqlConversionFailure(e.into())
        })
}

/// Helper function to parse optional datetime strings
pub fn parse_optional_datetime(s: Option<String>) -> Result<Option<Timestamp>, rusqlite::Error> {
    match s {
        Some(s) => parse_datetime(s).map(Some),
        None => Ok(None),
    }
}
