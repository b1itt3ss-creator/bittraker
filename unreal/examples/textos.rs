// textos <pasta> <idioma> [padrão]: os textos do jogo
fn main() {
    let a: Vec<String> = std::env::args().collect(); let p = unreal::loja::Pak::abrir(&std::path::Path::new(&a[1]).join("Content/Paks/pakchunk0-Windows.pak")).unwrap();
    if a.len() < 3 { let mut l: Vec<_> = p.arqs.iter().map(|(k, v)| format!("{k} {}", v.1)).collect(); l.sort(); println!("{}", l.join("\n")); return; }
    for (n, _) in p.arqs.iter().filter(|(n, _)| n.ends_with(".locres") && n.contains(&format!("/{}/", a[2]))) { let t = unreal::loja::locres(p.ler(n).unwrap()).unwrap(); eprintln!("{n} {}", t.len()); let mut l: Vec<_> = t.iter().map(|((g, k), v)| format!("{g}|{k}|{}", v.replace('\n', "\\n").replace('\r', ""))).collect(); l.sort(); println!("{}", l.join("\n")); }
}
