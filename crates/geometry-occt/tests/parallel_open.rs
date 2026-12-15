//! First use of OCCT in a fresh test process, with sessions opened at the same time.

#![cfg(feature = "native")]

use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::SectionPlane;
use ludwig_geometry::profile::Profile;
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use std::sync::Barrier;

#[test]
fn parallel_open_section_and_step_round_trip() {
    const WORKERS: usize = 12;
    let root = std::env::temp_dir().join(format!("ludwig-occt-parallel-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let ready = Barrier::new(WORKERS);
    std::thread::scope(|threads| {
        let root = &root;
        let ready = &ready;
        for worker in 0..WORKERS {
            threads.spawn(move || {
                ready.wait();
                let mut kernel = ludwig_geometry_occt::open().unwrap();
                let profile = Profile::rectangle("box", DVec2::ZERO, DVec2::new(12.0, 10.0), 1e-6).unwrap();
                let solid = kernel.prism(&profile, 0.0, PositiveDepthMm::from_mm(8.0).unwrap()).unwrap();
                let plane = SectionPlane { origin: [0.0, 0.0, 4.0], normal: [0.0, 0.0, 1.0] };
                let section = kernel.section(solid, &plane).unwrap();
                assert_eq!(section.len(), 1);
                assert!(section[0].closed);
                assert_eq!(section[0].edges.len(), 4);
                let path = root.join(format!("{worker}.step"));
                let unit = if worker % 2 == 0 { LengthUnit::Millimetre } else { LengthUnit::Metre };
                assert!(kernel.write_step(solid, &path, unit).unwrap().bytes > 1_000);
                let reloaded = kernel.read_step(&path).unwrap().shape;
                assert!((kernel.mass(reloaded).unwrap().volume_mm3 - 960.0).abs() <= 1e-6);
                std::fs::remove_file(path).unwrap();
            });
        }
    });
    std::fs::remove_dir(&root).unwrap();
}
