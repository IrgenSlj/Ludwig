//! Foundations: math, units, tolerance, containers, spatial structures, parallelism, errors.
//!
//! This module implements the foundational types, constants, and utilities used throughout Ludwig's geometry system.

use std::fmt;
use std::ops::{Add, Sub, Mul, Div};

// Basic floating point types
pub type F64 = f64;
pub type F32 = f32;

// Default tolerance values for geometric operations
pub const DEFAULT_TOLERANCE: F64 = 1e-9; // meters
pub const DEFAULT_ANGLE_TOLERANCE: F64 = 1e-9; // radians

/// Error type for all geometry operations in Ludwig
#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    /// An invalid or unexpected value was encountered.
    InvalidValue(String),
    
    /// Mathematical operations that cannot proceed due to singularities.
    SingularOperation(String),
    
    /// Operations that are out of bounds.
    OutOfBounds(String),
    
    /// A topological operation failed (e.g., non-manifold geometry).
    TopologyError(String),
    
    /// An invalid transformation matrix or coordinate system was provided.
    TransformError(String),
    
    /// An operation that couldn't be completed due to precision limits.
    PrecisionError(String),
    
    /// An invalid index was provided
    InvalidIndex,
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeometryError::InvalidValue(msg) => write!(f, "Invalid value: {}", msg),
            GeometryError::SingularOperation(msg) => write!(f, "Singular operation: {}", msg),
            GeometryError::OutOfBounds(msg) => write!(f, "Out of bounds: {}", msg),
            GeometryError::TopologyError(msg) => write!(f, "Topology error: {}", msg),
            GeometryError::TransformError(msg) => write!(f, "Transform error: {}", msg),
            GeometryError::PrecisionError(msg) => write!(f, "Precision error: {}", msg),
            GeometryError::InvalidIndex => write!(f, "Invalid index provided"),
        }
    }
}

impl std::error::Error for GeometryError {}

/// Container type that handles arena-based allocation patterns
#[derive(Debug, Clone)]
pub struct Arena<T> {
    /// The actual data storage.
    data: Vec<T>,
    /// Tracking which indices are currently used.
    used: Vec<bool>,
}

impl<T> Arena<T> {
    /// Creates a new empty arena.
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            used: Vec::new(),
        }
    }

    /// Allocates a new item in the arena.
    pub fn alloc(&mut self, item: T) -> usize {
        // Find first available slot
        if let Some(pos) = self.used.iter().position(|&b| !b) {
            self.data[pos] = item;
            self.used[pos] = true;
            pos
        } else {
            // Need to extend the arena
            self.data.push(item);
            self.used.push(true);
            self.data.len() - 1
        }
    }

    /// Gets an item by index.
    pub fn get(&self, idx: usize) -> Option<&T> {
        if idx < self.data.len() && self.used[idx] {
            Some(&self.data[idx])
        } else {
            None
        }
    }

    /// Gets a mutable reference to an item by index.
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut T> {
        if idx < self.data.len() && self.used[idx] {
            Some(&mut self.data[idx])
        } else {
            None
        }
    }

    /// Frees an item by index.
    pub fn free(&mut self, idx: usize) {
        if idx < self.used.len() {
            self.used[idx] = false;
        }
    }

    /// Returns the number of allocated items.
    pub fn len(&self) -> usize {
        self.used.iter().filter(|&&b| b).count()
    }

    /// Checks if the arena is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Index type for referencing elements in an arena
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Index(pub usize);

impl fmt::Display for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Index({})", self.0)
    }
}

/// A 3D vector with exact precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vector3 {
    pub x: F64,
    pub y: F64,
    pub z: F64,
}

impl Vector3 {
    /// Creates a new zero vector.
    pub fn zero() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }

    /// Creates a new vector with the given coordinates.
    pub fn new(x: F64, y: F64, z: F64) -> Self {
        Self { x, y, z }
    }

    /// Calculates the dot product of two vectors.
    pub fn dot(&self, other: &Self) -> F64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Calculates the cross product of two vectors.
    pub fn cross(&self, other: &Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    /// Calculates the magnitude of the vector.
    pub fn magnitude(&self) -> F64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// Calculates the squared magnitude of the vector.
    pub fn magnitude_squared(&self) -> F64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// Normalizes the vector to unit length.
    pub fn normalize(&self) -> Result<Self, GeometryError> {
        let mag = self.magnitude();
        if mag < DEFAULT_TOLERANCE {
            return Err(GeometryError::SingularOperation("Cannot normalize zero vector".to_string()));
        }
        Ok(Self {
            x: self.x / mag,
            y: self.y / mag,
            z: self.z / mag,
        })
    }

    /// Checks if the vector is nearly zero.
    pub fn is_near_zero(&self) -> bool {
        self.magnitude_squared() < DEFAULT_TOLERANCE * DEFAULT_TOLERANCE
    }
}

impl Add for Vector3 {
    type Output = Self;

    fn add(self, other: Self) -> Self::Output {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }
}

impl Sub for Vector3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self::Output {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

impl Mul<F64> for Vector3 {
    type Output = Self;

    fn mul(self, scalar: F64) -> Self::Output {
        Self {
            x: self.x * scalar,
            y: self.y * scalar,
            z: self.z * scalar,
        }
    }
}

impl Div<F64> for Vector3 {
    type Output = Self;

    fn div(self, scalar: F64) -> Self::Output {
        if scalar.abs() < DEFAULT_TOLERANCE {
            panic!("Division by near-zero scalar");
        }
        Self {
            x: self.x / scalar,
            y: self.y / scalar,
            z: self.z / scalar,
        }
    }
}

/// A 3D point with exact precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3 {
    pub x: F64,
    pub y: F64,
    pub z: F64,
}

impl Point3 {
    /// Creates a new zero point.
    pub fn origin() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }

    /// Creates a new point with the given coordinates.
    pub fn new(x: F64, y: F64, z: F64) -> Self {
        Self { x, y, z }
    }

    /// Calculates the distance to another point.
    pub fn distance_to(&self, other: &Self) -> F64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Calculates the squared distance to another point.
    pub fn distance_squared_to(&self, other: &Self) -> F64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

impl From<Vector3> for Point3 {
    fn from(vec: Vector3) -> Self {
        Self { x: vec.x, y: vec.y, z: vec.z }
    }
}

impl From<Point3> for Vector3 {
    fn from(point: Point3) -> Self {
        Self { x: point.x, y: point.y, z: point.z }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_operations() {
        let v1 = Vector3::new(1.0, 2.0, 3.0);
        let v2 = Vector3::new(4.0, 5.0, 6.0);
        
        // Test addition
        let sum = v1 + v2;
        assert_eq!(sum.x, 5.0);
        assert_eq!(sum.y, 7.0);
        assert_eq!(sum.z, 9.0);
        
        // Test subtraction
        let diff = v2 - v1;
        assert_eq!(diff.x, 3.0);
        assert_eq!(diff.y, 3.0);
        assert_eq!(diff.z, 3.0);
        
        // Test dot product
        let dot = v1.dot(&v2);
        assert_eq!(dot, 32.0);
        
        // Test cross product
        let cross = v1.cross(&v2);
        assert_eq!(cross.x, -3.0);
        assert_eq!(cross.y, 6.0);
        assert_eq!(cross.z, -3.0);
    }

    #[test]
    fn test_vector_normalize() {
        let v = Vector3::new(3.0, 4.0, 0.0);
        let normalized = v.normalize().unwrap();
        let magnitude = normalized.magnitude();
        assert!((magnitude - 1.0).abs() < DEFAULT_TOLERANCE);
    }

    #[test]
    fn test_vector_normalize_zero() {
        let v = Vector3::zero();
        let result = v.normalize();
        assert!(result.is_err());
    }
}