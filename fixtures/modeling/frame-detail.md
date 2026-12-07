# Arched Window Frame Fixture

This fixture defines an arched window frame for testing the modeling kernel qualification.

## Geometry Description

Profile: 1200 × 1600 with a radius 1275 arc, 980 × 1180 through opening
Instances: six instances at 1350 × 1750 pitch
Origin: EPSG:28992

## Analytical Results

Expected areas, volumes, section area and exchange results derived analytically;
tolerance 0.01 mm linear, 1e-6 relative; six failure cases.

## Operations to Test

1. Sketch
2. Extrude  
3. Cut
4. Instance
5. Edit one shared dimension
6. Section
7. Export STEP
8. Reopen STEP and validate units, volume, bbox, circle entity for the arc, and second-round-trip losses

## Failure Cases

- Near-coincident cut
- Invalid profile