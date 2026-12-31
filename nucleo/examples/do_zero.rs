//! Uma instalação do zero, como a de quem acabou de baixar: `do_zero <pasta> <jogo>`. Procura versão nova, baixa o jogo e espera os dados dele. Só lê os saves.
use nucleo::app::{App, Msg, Ponte};
use std::time::{Duration, Instant};
use std::{path::Path, sync::{Mutex, mpsc::channel}};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (base, id) = (Path::new(&a[1]), a[2].as_str());
    println!("versão nova: {:?}", nucleo::atualizador::procurar());
    if let Ok(Some(v)) = nucleo::atualizador::procurar() { println!("baixou a {v}: {:?}, pronta: {:?}", nucleo::atualizador::baixar(base, &v), nucleo::atualizador::pronta(base)); }
    println!("jogos no GitHub: {:?}", nucleo::modulos::indice().map(|i| i.iter().map(|(k, m)| format!("{k} {}", m.numero())).collect::<Vec<_>>()));
    let mut app = App::new(base).unwrap();
    let (manda, chega) = channel();
    let manda = Mutex::new(manda);
    app.comeca(Ponte::nova(move |m| manda.lock().is_ok_and(|p| p.send(m).is_ok())));
    app.command(&serde_json::json!({ "c": "instalar", "jogo": id }));
    let (t, dados) = (Instant::now(), base.join(format!("dados/{id}/mundo.json")));
    while t.elapsed() < Duration::from_secs(170) {
        if let Ok(m) = chega.recv_timeout(Duration::from_millis(200)) { app.trata(m); }
        app.trata(Msg::Tick);
        if let Some(e) = app.preparo.get(id).filter(|p| p.0 == "erro") { println!("erro: {}", e.1); break; }
        if app.preparo.get(id).is_some_and(|p| p.0 == "pronto") { break; }
    }
    let j = app.jogos.iter().find(|j| j.id == id);
    println!("{id}: instalado {}, dados prontos {}, personagem {:?}, {:.0?}", nucleo::modulos::instalado(base, id), dados.exists(), j.and_then(|j| j.atual()).map(|p| p.0.nome.clone()), t.elapsed());
}
