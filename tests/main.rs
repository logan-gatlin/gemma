mod addresses;
mod attach;
mod background;
mod camera;
mod clock;
mod common;
mod curves;
mod data;
mod depth;
mod drawing;
mod drawing_composite;
mod edges;
mod engine;
mod execute;
mod extensions;
mod fixture;
mod fluid;
mod following;
mod groups;
mod hand;
mod held;
mod image_file;
mod images;
mod instances;
mod items;
mod limits;
mod lists;
mod loops;
mod matte;
#[cfg(unix)]
mod mcp;
mod mesh;
#[cfg(target_os = "linux")]
mod meter;
mod motion;
mod packages;
mod passes;
mod patience;
mod ports;
mod profiler;
mod progress;
mod progress_clock;
mod render;
mod rooms;
mod saving;
mod shapes;
mod shown;
mod signals;
mod simulation;
mod solids;
mod sound;
mod space;
mod speed;
mod text;
mod trace;
mod tracking;
mod trim_path;
mod ui;
mod value_recorder;

#[test]
fn every_test_file_belongs_to_this_program() {
    for entry in std::fs::read_dir("tests").unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        let known = include_str!("main.rs").contains(&format!("mod {name};\n"));
        let test = path.extension().is_some_and(|kind| kind == "rs");
        assert!(
            !test || known || name == "main",
            "add `mod {name};` to tests/main.rs"
        );
    }
}
