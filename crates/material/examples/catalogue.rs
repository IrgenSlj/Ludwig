//! Prints the section catalogue in the hatch-pattern text format: `cargo run -p ludwig-material --example catalogue`.

fn main() {
    print!("{}", ludwig_material::pattern::write(&ludwig_material::catalogue::catalogue()));
}
