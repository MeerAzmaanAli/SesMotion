//! CSV and JSON data sources with deterministic content hashing (`P12-T1`).

use std::fs;
use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::StructuredError;

/// Parsed tabular data source with deterministic content hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataTable {
    /// Column names in order.
    pub headers: Vec<String>,
    /// Ordered rows mapping column name -> JSON value.
    pub rows: Vec<IndexMap<String, Value>>,
    /// Deterministic FNV-1a 64-bit hash of the raw source bytes.
    pub content_hash: u64,
}

/// Computes deterministic FNV-1a 64-bit hash of `bytes`.
#[must_use]
pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Loads and parses a `.csv` or `.json` data source file (`P12-T1`).
///
/// # Errors
/// Returns [`StructuredError`] if the file cannot be read or parsed.
pub fn load_data_source(path: &Path) -> Result<DataTable, StructuredError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        StructuredError::new(
            "E_DATA_READ",
            path.display().to_string(),
            format!("failed to read data source: {e}"),
            "Verify the CSV or JSON data file exists and is valid UTF-8.",
        )
    })?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("json") => parse_json_data_str(&raw),
        _ => parse_csv_str(&raw),
    }
}

/// Parses a CSV string into a [`DataTable`].
///
/// # Errors
/// Returns [`StructuredError`] if the CSV has no header row.
pub fn parse_csv_str(csv: &str) -> Result<DataTable, StructuredError> {
    let content_hash = fnv1a_64_bytes(csv.as_bytes());
    let mut lines = csv.lines().map(str::trim).filter(|l| !l.is_empty());
    let header_line = lines.next().ok_or_else(|| {
        StructuredError::new(
            "E_DATA_EMPTY",
            "data.csv",
            "CSV data source is empty",
            "Provide a header row and at least one data row.",
        )
    })?;
    let headers: Vec<String> = header_line
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_owned())
        .collect();

    let mut rows = Vec::new();
    for line in lines {
        let cols: Vec<&str> = line.split(',').collect();
        let mut row = IndexMap::new();
        for (idx, h) in headers.iter().enumerate() {
            let cell = cols
                .get(idx)
                .copied()
                .unwrap_or("")
                .trim()
                .trim_matches('"');
            let val = if let Ok(n) = cell.parse::<f64>() {
                json!(n)
            } else if cell.eq_ignore_ascii_case("true") {
                Value::Bool(true)
            } else if cell.eq_ignore_ascii_case("false") {
                Value::Bool(false)
            } else {
                Value::String(cell.to_owned())
            };
            row.insert(h.clone(), val);
        }
        rows.push(row);
    }

    Ok(DataTable {
        headers,
        rows,
        content_hash,
    })
}

/// Parses a JSON array of objects into a [`DataTable`].
///
/// # Errors
/// Returns [`StructuredError`] if the JSON is not an array of objects.
pub fn parse_json_data_str(raw: &str) -> Result<DataTable, StructuredError> {
    let content_hash = fnv1a_64_bytes(raw.as_bytes());
    let val: Value = serde_json::from_str(raw).map_err(|e| {
        StructuredError::new(
            "E_DATA_INVALID_JSON",
            "data.json",
            format!("invalid JSON data source: {e}"),
            "Provide a JSON array of objects.",
        )
    })?;
    let arr = val.as_array().ok_or_else(|| {
        StructuredError::new(
            "E_DATA_INVALID_JSON",
            "data.json",
            "JSON data source must be an array of objects",
            "Wrap rows in `[ { ... }, ... ]`.",
        )
    })?;
    let mut headers = Vec::new();
    let mut rows = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object().ok_or_else(|| {
            StructuredError::new(
                "E_DATA_INVALID_JSON",
                "data.json",
                "each row in JSON data source must be an object",
                "Ensure every array element is a JSON object.",
            )
        })?;
        let mut row = IndexMap::new();
        for (k, v) in obj {
            if !headers.contains(k) {
                headers.push(k.clone());
            }
            row.insert(k.clone(), v.clone());
        }
        rows.push(row);
    }
    Ok(DataTable {
        headers,
        rows,
        content_hash,
    })
}
