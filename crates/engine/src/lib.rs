//! Headless document model, typed commands and revisioned transactions.

pub mod base;
pub mod mesh;
pub mod topo_mesh;
pub mod harness;
pub mod kernel_adapters;

use std::fs;
use serde_json::Value;
use crate::base::GeometryError;

/// Loads fixture data from JSON file
pub fn load_fixture(path: &str) -> Result<Value, GeometryError> {
    let contents = fs::read_to_string(path)
        .map_err(|e| GeometryError::InvalidValue(format!("Failed to read fixture: {}", e)))?;
    
    serde_json::from_str(&contents)
        .map_err(|e| GeometryError::InvalidValue(format!("Failed to parse fixture JSON: {}", e)))
}

/// Represents a model operation (as part of the harness)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operation {
    Sketch,
    Extrude,
    Cut,
    Instance,
    EditDimension,
    Section,
    ExportStep,
}

/// A test harness for kernel qualification
pub struct KernelHarness {
    pub fixture_name: String,
    pub operations: Vec<Operation>,
}

impl KernelHarness {
    /// Creates a new kernel harness
    pub fn new(fixture_name: &str) -> Self {
        Self {
            fixture_name: fixture_name.to_string(),
            operations: vec![],
        }
    }
    
    /// Adds an operation to the test sequence
    pub fn add_operation(&mut self, op: Operation) {
        self.operations.push(op);
    }
    
    /// Returns the number of operations in this harness
    pub fn operation_count(&self) -> usize {
        self.operations.len()
    }
}