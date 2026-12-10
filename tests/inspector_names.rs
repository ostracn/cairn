#[path = "../src/model/names.rs"]
mod names;

#[test]
fn rejects_every_control_character() {
    for b in 0u8..=0x1f {
        let c = b as char;
        for n in [format!("a{c}b"), format!("{c}a"), format!("a{c}.txt")] {
            assert!(
                names::validate(&n).is_err(),
                "control char {b:#x} accepted in {n:?}"
            );
        }
    }
}
