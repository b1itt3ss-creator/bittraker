// save <arquivo.sav>: o save como JSON
fn main() { let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap(); println!("{}", serde_json::json!(unreal::gvas::ler(&b).unwrap())); }
