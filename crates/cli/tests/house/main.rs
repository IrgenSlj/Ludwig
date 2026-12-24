//! The showpiece (PLAN FH1): the Farnsworth House (Ludwig Mies van der Rohe, 1951), built through the command table alone,
//! in chapters. Each chapter is a test of its own: it names the commands it proves, and compares what they made with the
//! survey (`fixtures/modeling/farnsworth-house.md`).

mod build;
mod core;
mod drawings;
mod floors;
mod glass;
mod stairs;
mod steel;
mod survey;
mod views;
mod villa;

use build::House;

/// The chapters in their order.
const CHAPTERS: [fn(&mut House); 7] =
    [steel::build, floors::build, glass::build, core::build, stairs::build, views::build, drawings::build];

fn whole() -> House {
    let mut h = House::new();
    for chapter in CHAPTERS {
        chapter(&mut h);
    }
    h
}

#[test]
fn nothing_in_the_house_runs_into_another() {
    let mut h = whole();
    assert_eq!(h.clashes(), Vec::<String>::new());
}

/// The page opens the house from this file. `BLESS=1 cargo test -p ludwig-cli --test house` writes it again.
#[test]
fn the_page_has_the_house_as_it_is_built() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/pad/farnsworth-house.json");
    let built = whole().file();
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(path, &built).expect("written");
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        kept == built,
        "apps/pad/farnsworth-house.json is not the house as its chapters build it: BLESS=1 writes it"
    );
}
