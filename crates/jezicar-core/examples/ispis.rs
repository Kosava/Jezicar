//! Ispisuje sve oblike iz ugrađene baze (levo, tabulator, desno). Služi za proveru leksikona:
//! `cargo run -p jezicar-core --example ispis dijalekat`
fn main() {
    let id = std::env::args().nth(1).unwrap_or_else(|| "dijalekat".into());
    let engine = jezicar_core::Engine::builtin();
    let db = engine.database(&id).expect("nepoznata baza");
    for row in db.search("", usize::MAX).0 {
        println!("{}\t{}", row.left, row.right);
    }
}
