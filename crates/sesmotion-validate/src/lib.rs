//! Rule engine and scene validation rules for SesMotion.

pub mod config;
pub mod rules;

pub use config::{
    PlatformProfile, RuleId, RuleSeverity, SafeZoneMargins, ValidationConfig, ValidationSeverity,
};
pub use rules::{validate_project, ValidationIssue};
