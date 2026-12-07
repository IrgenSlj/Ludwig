//! Topology mesh representation for connectivity editing.
//!
//! The TopoMesh is a connectivity edit cage used for direct mesh modelling,
//! profile editing, mesh-based modifiers and mesh booleans. It stores
//! vertex, edge, face and corner connectivities with explicit links between them.

use std::fmt;

use crate::base::{GeometryError, F64, Index};

/// Domain enumeration for topology storage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TopoDomain {
    /// Vertex domain
    Vertex,
    /// Edge domain
    Face,
    /// Corner domain (a vertex-edge-face connection)
    Corner,
}

impl fmt::Display for TopoDomain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TopoDomain::Vertex => write!(f, "vertex"),
            TopoDomain::Face => write!(f, "face"),
            TopoDomain::Corner => write!(f, "corner"),
        }
    }
}

/// A vertex in the topology mesh
#[derive(Debug, Clone)]
pub struct TopoVertex {
    /// Position coordinates
    pub position: [F64; 3],
    /// Index of the next vertex in a loop
    pub next: Option<Index>,
    /// Index of the previous vertex in a loop  
    pub prev: Option<Index>,
}

impl TopoVertex {
    /// Creates a new vertex with given position
    pub fn new(position: [F64; 3]) -> Self {
        Self {
            position,
            next: None,
            prev: None,
        }
    }
}

/// An edge in the topology mesh
#[derive(Debug, Clone)]
pub struct TopoEdge {
    /// Start vertex index
    pub start: Index,
    /// End vertex index
    pub end: Index,
    /// Index of the next edge in a face loop around this edge (in counter-clockwise order)
    pub next: Option<Index>,
    /// Index of the previous edge in a face loop around this edge (in clockwise order)
    pub prev: Option<Index>,
    /// Index of the face on the left side of this edge (when viewing from face's front)
    pub left_face: Option<Index>,
    /// Index of the face on the right side of this edge (when viewing from face's front)
    pub right_face: Option<Index>,
}

impl TopoEdge {
    /// Creates a new edge with given start and end vertices  
    pub fn new(start: Index, end: Index) -> Self {
        Self {
            start,
            end,
            next: None,
            prev: None,
            left_face: None,
            right_face: None,
        }
    }
}

/// A face in the topology mesh
#[derive(Debug, Clone)]
pub struct TopoFace {
    /// The first edge of this face (in a counter-clockwise direction)
    pub edge: Option<Index>,
    /// Index of the next face in the mesh
    pub next: Option<Index>,
    /// Index of the previous face in the mesh  
    pub prev: Option<Index>,
}

impl TopoFace {
    /// Creates a new face with given first edge
    pub fn new(edge: Option<Index>) -> Self {
        Self {
            edge,
            next: None,
            prev: None,
        }
    }
}

/// A corner in the topology mesh (vertex-edge-face connection)
#[derive(Debug, Clone)]
pub struct TopoCorner {
    /// Index of the vertex
    pub vertex: Index,
    /// Index of the edge  
    pub edge: Index,
    /// Index of the face
    pub face: Index,
}

impl TopoCorner {
    /// Creates a new corner with given components
    pub fn new(vertex: Index, edge: Index, face: Index) -> Self {
        Self {
            vertex,
            edge,
            face,
        }
    }
}

/// A topology mesh representation for editing operations.
#[derive(Debug, Clone)]
pub struct TopoMesh {
    /// Vertices in the mesh
    pub vertices: Vec<TopoVertex>,
    /// Edges in the mesh
    pub edges: Vec<TopoEdge>,
    /// Faces in the mesh  
    pub faces: Vec<TopoFace>,
    /// Corners in the mesh (vertex-edge-face connections)
    pub corners: Vec<TopoCorner>,
}

impl TopoMesh {
    /// Creates a new empty topology mesh.
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            edges: Vec::new(), 
            faces: Vec::new(),
            corners: Vec::new(),
        }
    }

    /// Adds a vertex to the mesh and returns its index.
    pub fn add_vertex(&mut self, position: [F64; 3]) -> Result<Index, GeometryError> {
        let index = self.vertices.len();
        self.vertices.push(TopoVertex::new(position));
        Ok(Index(index))
    }

    /// Adds an edge to the mesh and returns its index.
    pub fn add_edge(&mut self, start_vertex: Index, end_vertex: Index) -> Result<Index, GeometryError> {
        // Validate vertex indices
        if start_vertex.0 >= self.vertices.len() || end_vertex.0 >= self.vertices.len() {
            return Err(GeometryError::InvalidIndex);
        }
        
        let index = self.edges.len();
        self.edges.push(TopoEdge::new(start_vertex, end_vertex));
        Ok(Index(index))
    }

    /// Adds a face to the mesh and returns its index.
    pub fn add_face(&mut self, edge: Option<Index>) -> Result<Index, GeometryError> {
        // If we have an edge, validate that it exists
        if let Some(edge_index) = edge {
            if edge_index.0 >= self.edges.len() {
                return Err(GeometryError::InvalidIndex);
            }
        }

        let index = self.faces.len();
        self.faces.push(TopoFace::new(edge));
        Ok(Index(index))
    }

    /// Adds a corner to the mesh and returns its index.
    pub fn add_corner(&mut self, vertex: Index, edge: Index, face: Index) -> Result<Index, GeometryError> {
        // Validate indices
        if vertex.0 >= self.vertices.len() || 
           edge.0 >= self.edges.len() || 
           face.0 >= self.faces.len() {
            return Err(GeometryError::InvalidIndex);
        }

        let index = self.corners.len();
        self.corners.push(TopoCorner::new(vertex, edge, face));
        Ok(Index(index))
    }

    /// Gets the number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Gets the number of edges. 
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Gets the number of faces.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// Gets the number of corners.
    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    /// Checks if a vertex is valid.
    pub fn is_valid_vertex(&self, index: Index) -> bool {
        index.0 < self.vertices.len()
    }

    /// Checks if an edge is valid.
    pub fn is_valid_edge(&self, index: Index) -> bool {
        index.0 < self.edges.len()
    }

    /// Checks if a face is valid.
    pub fn is_valid_face(&self, index: Index) -> bool {
        index.0 < self.faces.len()
    }

    /// Checks if a corner is valid.
    pub fn is_valid_corner(&self, index: Index) -> bool {
        index.0 < self.corners.len()
    }
}

impl Default for TopoMesh {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topo_mesh_creation() {
        let mesh = TopoMesh::new();
        assert_eq!(mesh.vertex_count(), 0);
        assert_eq!(mesh.edge_count(), 0);
        assert_eq!(mesh.face_count(), 0);
        assert_eq!(mesh.corner_count(), 0);
    }

    #[test]
    fn test_topo_mesh_vertex_operations() {
        let mut mesh = TopoMesh::new();
        
        // Add a vertex
        let vertex_index = mesh.add_vertex([1.0, 2.0, 3.0]).unwrap();
        assert_eq!(vertex_index, Index(0));
        assert_eq!(mesh.vertex_count(), 1);
        
        // Check that the vertex is valid
        assert!(mesh.is_valid_vertex(vertex_index));
        assert!(!mesh.is_valid_vertex(Index(1)));
    }

    #[test]
    fn test_topo_mesh_edge_operations() {
        let mut mesh = TopoMesh::new();
        
        // Add vertices first
        let v0 = mesh.add_vertex([0.0, 0.0, 0.0]).unwrap();
        let v1 = mesh.add_vertex([1.0, 1.0, 1.0]).unwrap();
        
        // Add an edge
        let edge_index = mesh.add_edge(v0, v1).unwrap();
        assert_eq!(edge_index, Index(0));
        assert_eq!(mesh.edge_count(), 1);
        
        // Check that the edge is valid
        assert!(mesh.is_valid_edge(edge_index));
        assert!(!mesh.is_valid_edge(Index(1)));
    }

    #[test]
    fn test_topo_mesh_face_operations() {
        let mut mesh = TopoMesh::new();
        
        // Add a face
        let face_index = mesh.add_face(None).unwrap();
        assert_eq!(face_index, Index(0));
        assert_eq!(mesh.face_count(), 1);
        
        // Check that the face is valid
        assert!(mesh.is_valid_face(face_index));
        assert!(!mesh.is_valid_face(Index(1)));
    }

    #[test]
    fn test_topo_mesh_corner_operations() {
        let mut mesh = TopoMesh::new();
        
        // Add vertices and edges first
        let v0 = mesh.add_vertex([0.0, 0.0, 0.0]).unwrap();  
        let e0 = mesh.add_edge(v0, v0).unwrap(); // Self edge for test
        let f0 = mesh.add_face(None).unwrap();
        
        // Add a corner
        let corner_index = mesh.add_corner(v0, e0, f0).unwrap();
        assert_eq!(corner_index, Index(0));
        assert_eq!(mesh.corner_count(), 1);
        
        // Check that the corner is valid
        assert!(mesh.is_valid_corner(corner_index));
    }

    #[test]
    fn test_topo_mesh_error_cases() {
        let mut mesh = TopoMesh::new();
        
        // Try to add invalid edge (non-existent vertices)
        let result = mesh.add_edge(Index(0), Index(1));
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), GeometryError::InvalidIndex);
        
        // Try to add corner with invalid indices
        let v0 = mesh.add_vertex([0.0, 0.0, 0.0]).unwrap();
        let e0 = mesh.add_edge(v0, v0).unwrap();
        let f0 = mesh.add_face(None).unwrap(); 
        
        // Valid case first  
        let result = mesh.add_corner(v0, e0, f0);
        assert!(result.is_ok());
        
        // Now attempt with invalid face index
        let bad_result = mesh.add_corner(v0, e0, Index(5)); // Face index 5 doesn't exist
        assert!(bad_result.is_err());
    }
}