//! A number knows what it measures (G2, V156): what is typed for a property is read in one place, for a person and a
//! program, and shown in one place.

use ludwig_book::about::Said;
use ludwig_book::json;
use ludwig_book::measure::{Measure, Unit};

fn measured(value: f64, unit: Unit) -> Option<Said> {
    Some(Said::Measure(Measure { value, unit }))
}

#[test]
fn what_is_typed_is_read_as_what_it_says() {
    let text = |t: &str| Some(Said::Text(t.into()));
    for (typed, said) in [
        ("", None),
        ("  ", None),
        ("Yes", Some(Said::Yes(true))),
        ("no", Some(Said::Yes(false))),
        ("1.1", Some(Said::Number(1.1))),
        ("-3", Some(Said::Number(-3.0))),
        ("30 min", measured(30.0, Unit::Minute)),
        ("2.1m", measured(2.1, Unit::Metre)),
        ("0.18 W/m2K", measured(0.18, Unit::HeatThrough)),
        ("0.18 W/(m²·K)", measured(0.18, Unit::HeatThrough)),
        ("42 db", measured(42.0, Unit::Decibel)),
        ("90°", measured(90.0, Unit::Degree)),
        ("12.5 m2", measured(12.5, Unit::SquareMetre)),
        // No measure, so words.
        ("EI 30", text("EI 30")),
        ("30 panes", text("30 panes")),
        ("30-60 min", text("30-60 min")),
        ("5 m 20", text("5 m 20")),
        ("m", text("m")),
        ("inf", text("inf")),
        ("nan", text("nan")),
        (" oiled oak ", text("oiled oak")),
    ] {
        assert_eq!(Said::typed(typed), said, "{typed}");
    }
}

#[test]
fn what_is_said_is_shown_as_it_can_be_typed_again() {
    for shown in ["yes", "no", "1.1", "30", "30 min", "2.1 m", "0.18 W/m²K", "90°", "60%", "12.5 m²", "EI 30", "-4 °C"]
    {
        let said = Said::typed(shown).unwrap();
        assert_eq!(said.shown(), shown);
        assert_eq!(json::from_str::<Said>(&json::to_string(&said)).unwrap(), said, "{shown}");
    }
    let written = json::to_string(&Said::typed("0.18 W/m2K"));
    assert_eq!(written, r#"{"value":0.18,"unit":"W/m²K"}"#);
    for unit in <Unit as json::Named>::ALL {
        let said = measured(1.5, *unit).unwrap();
        assert_eq!(Said::typed(&said.shown()), Some(said), "every unit is read as it is shown");
    }
}

#[test]
fn a_question_wants_a_length_in_whichever_unit() {
    let said = |t: &str| Said::typed(t).unwrap();
    for (a, b) in [("2.1 m", "2100 mm"), ("210 cm", "2.1 m"), ("0.5 h", "30 min"), ("1.2 t", "1200 kg"), ("3", "3.0")] {
        assert!(said(a).means(&said(b)) && said(b).means(&said(a)), "{a} is {b}");
    }
    for (a, b) in [("2.1 m", "2.2 m"), ("2.1 m", "2.1"), ("30 min", "30 m"), ("1 m", "1 m2"), ("yes", "1")] {
        assert!(!said(a).means(&said(b)), "{a} is not {b}");
    }
    // A program may ask in words.
    assert!(said("30 min").means(&Said::Text("30 min".into())));
}
