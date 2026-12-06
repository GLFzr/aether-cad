//! Errors of the standard-part library.
//!
//! The library is a *closed* catalog: every lookup is either answered from the dimension tables or
//! refused with an explicit error that names the family, the requested designation and the
//! designations that do exist. There is deliberately no "return an empty part" / "silently fall
//! back to the nearest size" path — a standard part that is not in the tables must not be
//! substituted by an approximation (that would be a wrong part number on a BOM).

use std::fmt;

/// Everything the library can refuse, with the data needed to act on it.
#[derive(Debug, Clone, PartialEq)]
pub enum StandardsError {
    /// The embedded dimension table itself is malformed (a library packaging bug, not user input).
    Metadata(String),
    /// A family name that the tables do not contain.
    UnknownFamily { family: String, available: Vec<String> },
    /// A family that exists but has no such designation.
    UnknownSize {
        family: String,
        designation: String,
        available: Vec<String>,
    },
    /// A category name that the tables do not contain.
    UnknownCategory { category: String, available: Vec<String> },
    /// A size row is missing a parameter its generator needs.
    MissingParameter {
        family: String,
        designation: String,
        parameter: String,
    },
    /// A size row carries a parameter that cannot describe a solid.
    InvalidParameter {
        family: String,
        designation: String,
        parameter: String,
        value: f64,
        reason: String,
    },
    /// The row's dimensions are individually positive but mutually impossible (e.g. a wall thicker
    /// than half the section).
    InconsistentSize {
        family: String,
        designation: String,
        reason: String,
    },
    /// A generator named by the data file does not exist in this build.
    UnknownGenerator { family: String, generator: String },
    /// The kernel refused to build the geometry, or the geometric result was degenerate.
    Geometry {
        family: String,
        designation: String,
        reason: String,
    },
    /// An assembly request referenced an instance that was never declared, or declared it twice.
    AssemblySpec(String),
}

impl fmt::Display for StandardsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Metadata(reason) => write!(f, "standard-part dimension table is malformed: {reason}"),
            Self::UnknownFamily { family, available } => write!(
                f,
                "unknown standard-part family '{family}'; known families: {}",
                if available.is_empty() {
                    "none".to_string()
                } else {
                    available.join(", ")
                }
            ),
            Self::UnknownSize {
                family,
                designation,
                available,
            } => write!(
                f,
                "standard-part family '{family}' has no size '{designation}'; available sizes: {}",
                if available.is_empty() {
                    "none".to_string()
                } else {
                    available.join(", ")
                }
            ),
            Self::UnknownCategory { category, available } => write!(
                f,
                "unknown standard-part category '{category}'; known categories: {}",
                available.join(", ")
            ),
            Self::MissingParameter {
                family,
                designation,
                parameter,
            } => write!(
                f,
                "standard part '{family} {designation}' is missing the required dimension '{parameter}' \
                 in the dimension table"
            ),
            Self::InvalidParameter {
                family,
                designation,
                parameter,
                value,
                reason,
            } => write!(
                f,
                "standard part '{family} {designation}': dimension '{parameter}' = {value} mm is not \
                 usable ({reason})"
            ),
            Self::InconsistentSize {
                family,
                designation,
                reason,
            } => write!(
                f,
                "standard part '{family} {designation}' has mutually inconsistent dimensions: {reason}"
            ),
            Self::UnknownGenerator { family, generator } => write!(
                f,
                "standard-part family '{family}' names generator '{generator}', which this build does \
                 not implement"
            ),
            Self::Geometry {
                family,
                designation,
                reason,
            } => write!(
                f,
                "standard part '{family} {designation}' could not be built as a solid: {reason}"
            ),
            Self::AssemblySpec(reason) => write!(f, "standard-part assembly request is invalid: {reason}"),
        }
    }
}

impl std::error::Error for StandardsError {}

pub type Result<T> = std::result::Result<T, StandardsError>;
