//! The showpiece (PLAN FH1): the Farnsworth House (Ludwig Mies van der Rohe, 1951), built through the command table alone,
//! in chapters. Each chapter is a test of its own: it names the commands it proves, and compares what they made with the
//! survey (`fixtures/modeling/farnsworth-house.md`).

mod build;
mod core;
mod floors;
mod glass;
mod stairs;
mod steel;
mod survey;

use build::House;

/// The chapters in their order.
const CHAPTERS: [fn(&mut House); 5] = [steel::build, floors::build, glass::build, core::build, stairs::build];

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

/// To look at it: `HOUSE=house.ludwig cargo test -p ludwig-cli --test house write -- --ignored`, then open the file.
#[test]
#[ignore = "writes a file"]
fn write_the_book() {
    std::fs::write(std::env::var("HOUSE").expect("HOUSE names the file"), whole().file()).expect("written");
}
