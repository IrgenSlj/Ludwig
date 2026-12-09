//! Attribute mesh representations and attributes.
//!
//! This module implements the data models, attribute layers, caches, sharing and 
//! conversion contracts for the geometry system.

use std::collections::HashMap;
use std::fmt;

use crate::base::{GeometryError, F32, F64};

/// Domain enumeration for attribute storage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Domain {
    Vertex,
    Edge,
    Face,
    Corner,
    CurvePoint,
}

impl fmt::Display for Domain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Domain::Vertex => write!(f, "Vertex"),
            Domain::Edge => write!(f, "Edge"),
            Domain::Face => write!(f, "Face"),
            Domain::Corner => write!(f, "Corner"),
            Domain::CurvePoint => write!(f, "CurvePoint"),
        }
    }
}

/// Attribute type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttrType {
    F32,
    F32x2,
    F32x3,
    F32x4,
    I32,
    I32x2,
    I32x3,
    U8,
    U8x4,
    Bool,
    F64,
    F64x3,
}

impl fmt::Display for AttrType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttrType::F32 => write!(f, "F32"),
            AttrType::F32x2 => write!(f, "F32x2"),
            AttrType::F32x3 => write!(f, "F32x3"),
            AttrType::F32x4 => write!(f, "F32x4"),
            AttrType::I32 => write!(f, "I32"),
            AttrType::I32x2 => write!(f, "I32x2"),
            AttrType::I32x3 => write!(f, "I32x3"),
            AttrType::U8 => write!(f, "U8"),
            AttrType::U8x4 => write!(f, "U8x4"),
            AttrType::Bool => write!(f, "Bool"),
            AttrType::F64 => write!(f, "F64"),
            AttrType::F64x3 => write!(f, "F64x3"),
        }
    }
}

/// Data container for attribute values
#[derive(Debug, Clone)]
pub enum AttrData {
    F32(Vec<F32>),
    F32x2(Vec<[F32; 2]>),
    F32x3(Vec<[F32; 3]>),
    F32x4(Vec<[F32; 4]>),
    I32(Vec<i32>),
    I32x2(Vec<[i32; 2]>),
    I32x3(Vec<[i32; 3]>),
    U8x4(Vec<[u8; 4]>),
    Bool(BitSpan),
    F64(Vec<F64>),
    F64x3(Vec<[F64; 3]>),
}

/// Represents a span of bits for boolean attributes  
#[derive(Debug, Clone)]
pub struct BitSpan {
    data: Vec<u64>,
    len: usize,
}

impl BitSpan {
    /// Creates a new empty bit span
    pub fn new() -> Self {
        Self { 
            data: Vec::new(), 
            len: 0,
        }
    }

    /// Creates a new bit span with specified length
    pub fn with_len(len: usize) -> Self {
        let num_words = (len + 63) / 64;
        Self { 
            data: vec![0u64; num_words], 
            len,
        }
    }

    /// Gets the value of a specific bit
    pub fn get(&self, index: usize) -> bool {
        if index >= self.len {
            return false;
        }
        let word_index = index / 64;
        let bit_index = index % 64;
        (self.data[word_index] & (1u64 << bit_index)) != 0
    }

    /// Sets a specific bit to true or false
    pub fn set(&mut self, index: usize, value: bool) {
        if index >= self.len {
            return;
        }
        let word_index = index / 64;
        let bit_index = index % 64;
        if value {
            self.data[word_index] |= 1u64 << bit_index;
        } else {
            self.data[word_index] &= !(1u64 << bit_index);
        }
    }

    /// Gets the length of the bit span
    pub fn len(&self) -> usize {
        self.len
    }

    /// Checks if the bit span is empty
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Clears all bits to false
    pub fn clear(&mut self) {
        for word in &mut self.data {
            *word = 0;
        }
    }
}

/// An attribute layer definition
#[derive(Debug, Clone)]
pub struct AttrLayer {
    pub name: String,
    pub domain: Domain,
    pub data: AttrData,
}

impl AttrLayer {
    /// Creates a new attribute layer with specified properties
    pub fn new(name: String, domain: Domain, data: AttrData) -> Self {
        Self { name, domain, data }
    }

    /// Gets the length of this attribute layer based on its data type
    pub fn len(&self) -> usize {
        match &self.data {
            AttrData::F32(v) => v.len(),
            AttrData::F32x2(v) => v.len(),
            AttrData::F32x3(v) => v.len(),
            AttrData::F32x4(v) => v.len(),
            AttrData::I32(v) => v.len(),
            AttrData::I32x2(v) => v.len(),
            AttrData::I32x3(v) => v.len(),
            AttrData::U8x4(v) => v.len(),
            AttrData::Bool(v) => v.len(),
            AttrData::F64(v) => v.len(),
            AttrData::F64x3(v) => v.len(),
        }
    }

    /// Checks if the attribute layer is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Gets the type of attribute data stored in this layer  
    pub fn attr_type(&self) -> AttrType {
        match &self.data {
            AttrData::F32(_) => AttrType::F32,
            AttrData::F32x2(_) => AttrType::F32x2,
            AttrData::F32x3(_) => AttrType::F32x3,
            AttrData::F32x4(_) => AttrType::F32x4,
            AttrData::I32(_) => AttrType::I32,
            AttrData::I32x2(_) => AttrType::I32x2,
            AttrData::I32x3(_) => AttrType::I32x3,
            AttrData::U8x4(_) => AttrType::U8x4,
            AttrData::Bool(_) => AttrType::Bool,
            AttrData::F64(_) => AttrType::F64,
            AttrData::F64x3(_) => AttrType::F64x3,
        }
    }
}

/// Storage for multiple attribute layers
#[derive(Debug, Clone)]
pub struct AttributeStorage {
    layers: Vec<AttrLayer>,
    // Fast lookup by (domain, name)
    index: HashMap<(Domain, String), usize>,
}

impl AttributeStorage {
    /// Creates a new empty attribute storage
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Adds a new attribute layer to the storage
    pub fn add_layer(&mut self, layer: AttrLayer) -> Result<(), GeometryError> {
        let key = (layer.domain, layer.name.clone());
        
        // Check if this layer already exists
        if self.index.contains_key(&key) {
            return Err(GeometryError::InvalidValue(
                format!("Layer '{}' already exists in domain {:?}", layer.name, layer.domain)
            ));
        }
        
        let index = self.layers.len();
        self.layers.push(layer);
        self.index.insert(key, index);
        Ok(())
    }

    /// Gets a reference to an attribute layer
    pub fn get_layer(&self, domain: Domain, name: &str) -> Option<&AttrLayer> {
        self.index.get(&(domain, name.to_string()))
            .map(|&idx| &self.layers[idx])
    }

    /// Gets a mutable reference to an attribute layer
    pub fn get_layer_mut(&mut self, domain: Domain, name: &str) -> Option<&mut AttrLayer> {
        if let Some(&idx) = self.index.get(&(domain, name.to_string())) {
            Some(&mut self.layers[idx])
        } else {
            None
        }
    }

    /// Checks if a layer exists for given domain and name
    pub fn contains(&self, domain: Domain, name: &str) -> bool {
        self.index.contains_key(&(domain, name.to_string()))
    }

    /// Removes a layer by domain and name
    pub fn remove_layer(&mut self, domain: Domain, name: &str) -> Result<(), GeometryError> {
        let key = (domain, name.to_string());
        
        if let Some(idx) = self.index.remove(&key) {
            // Remove the layer from the vector
            self.layers.remove(idx);
            
            // Rebuild the index since positions may have shifted
            self.rebuild_index();
            Ok(())
        } else {
            Err(GeometryError::InvalidValue(
                format!("Layer '{}' not found in domain {:?}", name, domain)
            ))
        }
    }

    /// Renames a layer
    pub fn rename_layer(&mut self, domain: Domain, old_name: &str, new_name: String) -> Result<(), GeometryError> {
        let key = (domain, old_name.to_string());
        
        if let Some(&idx) = self.index.get(&key) {
            // Get the existing layer
            let mut layer = self.layers[idx].clone();
            
            // Remove old key
            self.index.remove(&key);
            
            // Update layer name
            layer.name = new_name.clone();
            
            // Add updated layer back
            self.layers[idx] = layer;
            self.index.insert((domain, new_name), idx);
            
            Ok(())
        } else {
            Err(GeometryError::InvalidValue(
                format!("Layer '{}' not found in domain {:?}", old_name, domain)
            ))
        }
    }

    /// Gets the number of layers
    pub fn len(&self) -> usize {
        self.layers.len()
    }

    /// Checks if storage is empty
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// Rebuilds the internal index map after modifications
    fn rebuild_index(&mut self) {
        self.index.clear();
        for (idx, layer) in self.layers.iter().enumerate() {
            let key = (layer.domain, layer.name.clone());
            self.index.insert(key, idx);
        }
    }
}

/// A span of data for access patterns (simplified version)
pub struct Span<'a, T: 'static> {
    data: &'a [T],
}

impl<'a, T: 'static> Span<'a, T> {
    /// Creates a new span from slice
    pub fn new(data: &'a [T]) -> Self {
        Self { data }
    }

    /// Gets the length of the span 
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Checks if the span is empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Gets an element at index (panics if out of bounds)
    pub fn get(&self, index: usize) -> &T {
        &self.data[index]
    }

    /// Gets a slice for the span
    pub fn as_slice(&self) -> &[T] {
        self.data
    }
}

/// A mutable span of data for access patterns (simplified version)
pub struct SpanMut<'a, T: 'static> {
    data: &'a mut [T],
}

impl<'a, T: 'static> SpanMut<'a, T> {
    /// Creates a new mutable span from slice
    pub fn new(data: &'a mut [T]) -> Self {
        Self { data }
    }

    /// Gets the length of the span 
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Checks if the span is empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Gets an element at index (panics if out of bounds)
    pub fn get(&self, index: usize) -> &T {
        &self.data[index]
    }

    /// Gets a mutable element at index (panics if out of bounds)
    pub fn get_mut(&mut self, index: usize) -> &mut T {
        &mut self.data[index]
    }

    /// Gets a slice for the span
    pub fn as_slice(&self) -> &[T] {
        self.data
    }

    /// Gets a mutable slice for the span
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data
    }
}

/// Trait defining how to access attributes from storage
pub trait AttributeAccessor {
    fn get_f32x3(&self, domain: Domain, name: &str) -> Option<Span<'_, [F32; 3]>>;
    fn get_mut_f32x3(&mut self, domain: Domain, name: &str) -> Option<SpanMut<'_, [F32; 3]>>;
    fn get_i32(&self, domain: Domain, name: &str) -> Option<Span<'_, i32>>;
    fn contains(&self, domain: Domain, name: &str) -> bool;
    fn domain_len(&self, domain: Domain) -> usize;
}

/// Normal domain enumeration for normals
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalDomain {
    Face,
    Vertex,
    Corner,
}

/// Runtime mesh data with caches and derived information
#[derive(Debug, Clone)]
#[expect(dead_code, reason = "cache slots reserved for spec 02; filled when mesh caches land")]
pub struct MeshRuntime {
    // adjacency / lookup caches
    // Note: These would be properly implemented with OnceCache in a real implementation
    vert_to_face: Option<Vec<Vec<i32>>>,  // GroupedSpan<i32> would be used in practice  
    corner_to_face: Option<Vec<i32>>,
    edge_to_corner: Option<Vec<Vec<i32>>>,  // GroupedSpan<i32> would be used in practice
    loose_verts: Option<Vec<bool>>,
    loose_edges: Option<Vec<bool>>,
    // geometry caches
    corner_tris: Option<(Vec<[i32; 3]>, Vec<i32>)>, // tris + source face per tri
    bounds: Option<[[F32; 3]; 2]>,  // min and max bounds
    face_normals: Option<Vec<[F32; 3]>>,
    vert_normals: Option<Vec<[F32; 3]>>,
    // spatial caches (would be implemented with BVH in practice)
    bvh_tris: Option<()>,
    bvh_edges: Option<()>,
}

impl MeshRuntime {
    /// Creates a new empty runtime storage
    pub fn new() -> Self {
        Self {
            vert_to_face: None,
            corner_to_face: None,
            edge_to_corner: None,
            loose_verts: None,
            loose_edges: None,
            corner_tris: None,
            bounds: None,
            face_normals: None,
            vert_normals: None,
            bvh_tris: None,
            bvh_edges: None,
        }
    }
}

/// Attribute mesh - the evaluated split-array mesh representation
#[derive(Debug, Clone)]
pub struct AttrMesh {
    // topology
    pub positions: Vec<[F32; 3]>,      // vertex domain, dense 
    pub edges: Vec<[i32; 2]>,          // edge domain
    pub face_offsets: Vec<i32>,        // len = faces + 1
    pub corner_verts: Vec<i32>,        // len = total corners
    pub corner_edges: Vec<i32>,       // len = total corners
    
    // everything else  
    pub attrs: AttributeStorage,
    
    // derived, lazily built
    pub runtime: MeshRuntime,
}

impl AttrMesh {
    /// Creates a new empty attribute mesh
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            edges: Vec::new(),
            face_offsets: Vec::new(),
            corner_verts: Vec::new(),
            corner_edges: Vec::new(),
            attrs: AttributeStorage::new(),
            runtime: MeshRuntime::new(),
        }
    }

    /// Gets the number of vertices
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Gets the number of edges
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Gets the number of faces
    pub fn face_count(&self) -> usize {
        self.face_offsets.len().saturating_sub(1)
    }

    /// Gets the number of corners
    pub fn corner_count(&self) -> usize {
        self.corner_verts.len()
    }
    
    /// Checks if the mesh is empty (no vertices)
    pub fn is_empty(&self) -> bool {
        self.vertex_count() == 0
    }
    
    /// Gets a range for the given face's corners
    pub fn face_range(&self, f: usize) -> std::ops::Range<usize> {
        if f >= self.face_count() {
            return 0..0;
        }
        let start = self.face_offsets[f] as usize;
        let end = self.face_offsets[f + 1] as usize;
        start..end
    }
    
    /// Gets the vertices for a given face
    pub fn face_verts(&self, f: usize) -> &[i32] {
        if f >= self.face_count() || self.corner_verts.is_empty() {
            return &[];
        }
        let range = self.face_range(f);
        &self.corner_verts[range]
    }

    /// Gets the edges for a given face
    pub fn face_edges(&self, f: usize) -> &[i32] {
        if f >= self.face_count() || self.corner_edges.is_empty() {
            return &[];
        }
        let range = self.face_range(f);
        &self.corner_edges[range]
    }
    
    /// Validates the face offsets invariant
    pub fn validate_face_offsets(&self) -> bool {
        if self.face_offsets.is_empty() {
            return true;  // Empty mesh is valid
        }
        
        // Check that first offset is 0
        if self.face_offsets[0] != 0 {
            return false;
        }
        
        // Check that offsets are non-decreasing
        for i in 1..self.face_offsets.len() {
            if self.face_offsets[i] < self.face_offsets[i - 1] {
                return false;
            }
        }
        
        // Check that last offset equals corner count
        if self.face_offsets[self.face_offsets.len() - 1] != self.corner_count() as i32 {
            return false;
        }
        
        true
    }
}

impl Default for AttrMesh {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_domain_display() {
        assert_eq!(format!("{}", Domain::Vertex), "Vertex");
        assert_eq!(format!("{}", Domain::Edge), "Edge");  
        assert_eq!(format!("{}", Domain::Face), "Face");
        assert_eq!(format!("{}", Domain::Corner), "Corner");
        assert_eq!(format!("{}", Domain::CurvePoint), "CurvePoint");
    }

    #[test]
    fn test_attr_type_display() {
        assert_eq!(format!("{}", AttrType::F32), "F32");
        assert_eq!(format!("{}", AttrType::F32x3), "F32x3");
        assert_eq!(format!("{}", AttrType::I32), "I32");
        assert_eq!(format!("{}", AttrType::U8x4), "U8x4");
        assert_eq!(format!("{}", AttrType::Bool), "Bool");
    }

    #[test]
    fn test_attribute_storage() {
        let mut storage = AttributeStorage::new();
        
        // Test adding layer
        let layer = AttrLayer::new(
            "position".to_string(), 
            Domain::Vertex, 
            AttrData::F32x3(vec![[0.0; 3]; 3])
        );
        
        assert!(storage.add_layer(layer).is_ok());
        
        // Test getting existing layer
        let retrieved = storage.get_layer(Domain::Vertex, "position").unwrap();
        assert_eq!(retrieved.name, "position");
        assert_eq!(retrieved.domain, Domain::Vertex);
        
        // Test layer count
        assert_eq!(storage.len(), 1);
        
        // Test removing layer  
        assert!(storage.remove_layer(Domain::Vertex, "position").is_ok());
        assert_eq!(storage.len(), 0);
    }

    #[test]
    fn test_attr_mesh() {
        let mut mesh = AttrMesh::new();
        
        // Test initial state
        assert_eq!(mesh.vertex_count(), 0);
        assert_eq!(mesh.edge_count(), 0);
        assert_eq!(mesh.face_count(), 0);
        assert_eq!(mesh.corner_count(), 0);
        
        // Test adding a vertex
        mesh.positions.push([1.0, 2.0, 3.0]);
        assert_eq!(mesh.vertex_count(), 1);
        
        // Test adding face_offsets
        mesh.face_offsets = vec![0, 4];  // One face covering 4 corners
        mesh.corner_verts = vec![0, 1, 2, 3];
        mesh.corner_edges = vec![0, 1, 2, 3];
        
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.corner_count(), 4);
    }

    #[test]
    fn test_face_offsets_invariant() {
        let mut mesh = AttrMesh::new();
        
        // Empty mesh should be valid
        assert!(mesh.validate_face_offsets());
        
        // Set up a valid face structure
        mesh.face_offsets = vec![0, 4];  // One face with 4 corners
        mesh.corner_verts = vec![0, 1, 2, 3];
        mesh.corner_edges = vec![0, 1, 2, 3];
        
        assert!(mesh.validate_face_offsets());
        
        // Invalid face_offsets (non-decreasing)
        mesh.face_offsets = vec![0, 3, 2];  // This should fail
        assert!(!mesh.validate_face_offsets());
    }

    #[test]
    fn test_bit_span() {
        let mut bits = BitSpan::with_len(10);
        
        // Test setting bits and getting them back
        bits.set(5, true);
        assert!(bits.get(5));
        assert!(!bits.get(6));
        
        bits.set(5, false);
        assert!(!bits.get(5));
        assert_eq!(bits.len(), 10);
    }
}