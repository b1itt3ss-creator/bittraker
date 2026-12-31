//! Prova o Jogar do Linux sem jogo: `prova <executável de mentira> <appid> <overlay.dll> <overlay-….json> dx11|dx12 offline|normal [retoma]`.
//! O executável fica numa biblioteca de mentira, em `…/steamapps/common/<pasta>`, com um prefixo do Proton só dele.
fn main() {
    #[cfg(not(windows))]
    nucleo::abrir::cerca::se_chamada();
    let a: Vec<String> = std::env::args().collect();
    let p = nucleo::abrir::Pedido { id: "prova".into(), appid: a[2].parse().unwrap(), exe: a[1].clone().into(), bloqueia: vec!["start_protected_game.exe".into()], overlay: Some(a[3].clone().into()), api: a[5].clone(), aberto: "Aberto".into(), dica: "dica".into(), dados_overlay: a[4].clone().into(), root: nucleo::steam::root().unwrap(), offline: a[6] == "offline" };
    let t = std::time::Instant::now();
    let diz = |s: nucleo::abrir::Status| println!("{:5.1}s {} | {}", t.elapsed().as_secs_f32(), s.estado, s.texto);
    // Como o Bittraker reaberto no meio de uma partida.
    if a.get(7).is_some_and(|r| r == "retoma") { match nucleo::abrir::ja_aberto(&p) { Some(pid) => { println!("achei o ajudante: {pid}"); nucleo::abrir::retomar(p, pid, diz) } None => println!("nada aberto") } return; }
    nucleo::abrir::jogar(p, diz);
}
