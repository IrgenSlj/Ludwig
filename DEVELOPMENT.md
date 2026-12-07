# Ludwig Development Setup

This document describes how to set up and work with the Ludwig codebase effectively.

## Project Overview

Ludwig is a 2D/3D design application focused on precision drafting and solid modeling. It uses Rust for its core engine with a modular architecture:

- `crates/engine` - Core geometry engine with the main modeling kernel
- `crates/geometry` - Geometry data structures and base types  
- `crates/mcp` - Message Control Protocol adapter (for AI integration)

## Current Development Status

Based on PLAN.md milestone 1, we are in the process of qualifying the modeling kernel by testing two open-source candidates:
- Open CASCADE (Candidate A)
- Truck (Candidate B)

We have a fixture test case involving an arched window frame with specific measurements and tolerance requirements.

## Key Documentation Files

- `docs/ARCHITECTURE.md` - System architecture and boundaries
- `docs/spec/README.md` - Engineering specification 
- `PLAN.md` - Development roadmap and milestones
- `docs/DECISIONS.md` - Recorded architectural decisions

## Building and Testing the Workspace

```bash
# Build the full workspace
cargo build --workspace

# Check all crates for compile issues
cargo check --workspace --locked

# Run tests (if any exist)
cargo test --workspace
```

## Development Approach

### For Milestone 1: Qualify the modeling kernel
1. Complete the harness that can read `frame-detail.json` 
2. Implement adapters for Open CASCADE and Truck libraries
3. Add the required geometry operations: sketch, extrude, cut, instance, edit dimension, section, export STEP
4. Validate against analytical expectations with 0.01mm linear tolerance
5. Test failure cases to ensure proper error handling

### Key Crates to Work With
- `crates/engine/src/base.rs` - Base functionality and definitions 
- `crates/engine/src/mesh.rs` - Mesh representation system
- `crates/engine/src/topo_mesh.rs` - Topology mesh operations
- `crates/geometry/src/lib.rs` - Geometry data structures

## Development Tools Setup

The development environment should include:
- Rust 1.95 (current version)
- Git for version control
- Llvm/clang for compilation 
- Basic Unix tools for scripting and testing

## Testing Strategy

All operations should pass:
- Valid operations within specified tolerance (0.01mm linear, 1e-6 relative)
- Failure cases return typed errors with unchanged document
- Repeatable measurements on clean builds
- Proper STEP export/import validation