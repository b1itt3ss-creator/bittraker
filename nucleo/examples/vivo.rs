//! Prova a leitura na hora sem jogo: `vivo <pasta do app> <jogo> <pasta do alvo>`, com o `alvo` já aberto pelo ajudante, publicando o que está em `marcas.txt` e `sinais.bin`.
//! Com `nome` no lugar da pasta, só escreve o personagem, que o alvo tem de publicar em `ALVO_PUBLICA`.
//! Põe uma marca nova e mede quanto a janela demora para saber. Usa o `App` de verdade, no ritmo da janela.
use nucleo::app::{App, Msg, Ponte, Saida};
use std::time::{Duration, Instant};
use std::{fs, path::Path, sync::mpsc::channel};

fn cpu() -> f64 { let t = fs::read_to_string("/proc/self/stat").unwrap(); let v: Vec<&str> = t.rsplit(')').next().unwrap().split_whitespace().collect(); (v[11].parse::<f64>().unwrap() + v[12].parse::<f64>().unwrap()) / 100. }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (base, id, alvo) = (Path::new(&a[1]), a[2].as_str(), Path::new(&a[3]));
    let mut app = App::new(base).unwrap();
    let c = app.jogos.iter().find(|j| j.id == id).unwrap().atual().unwrap().0.clone();
    if a[3] == "nome" { print!("{}", c.nome); return; }
    let (cp, abf) = (id == "cyberpunk2077", id == "abioticfactor");
    let mundo: serde_json::Value = serde_json::from_slice(&fs::read(base.join(format!("dados/{id}/mundo.json"))).unwrap()).unwrap();
    // As marcas do save, e uma que falta nele.
    let antes: Vec<u32> = c.flags.bits.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    let caixas: Vec<u64> = mundo["chaves"].as_array().into_iter().flatten().filter_map(|k| k.as_str()?.strip_prefix("b:")?.parse().ok()).collect();
    // No Abiotic, objetos do cenário: só o mapa muda com eles.
    let objetos: Vec<&str> = mundo["chaves"].as_array().into_iter().flatten().filter_map(|k| k.as_str().filter(|k| k.starts_with("a:"))).collect();
    let troca = |f: &str, b: &[u8]| { fs::write(alvo.join("novo.tmp"), b).unwrap(); fs::rename(alvo.join("novo.tmp"), alvo.join(f)).unwrap(); };
    let poe = |mais: bool| if cp {
        let parte = |l: u8, d: Vec<u8>| [vec![l, 0, 0, 0], (d.len() as u32).to_le_bytes().to_vec(), d].concat();
        troca("sinais.bin", &[parte(b'j', vec![1, 0, 0, 0, 1]), parte(b'b', caixas[..100 + 50 * mais as usize].iter().flat_map(|x| x.to_le_bytes()).collect())].concat());
    } else if abf { troca("sinais.bin", [&[c.chave.as_str()], &objetos[..if mais { objetos.len() } else { objetos.len() / 2 }]].concat().join("\n").as_bytes());
    } else { troca("marcas.txt", antes.iter().copied().chain(mais.then_some(10106170)).map(|x| format!("{x:x}\n")).collect::<String>().as_bytes()); };
    poe(false);
    let (manda, chega) = channel();
    let manda = std::sync::Mutex::new(manda);
    app.comeca(Ponte::nova(move |m| manda.lock().is_ok_and(|p| p.send(m).is_ok())));
    println!("retomou: {:?}", app.rodando.as_ref().map(|r| (r.jogo.clone(), r.estado)));
    let (mut feitas, mut proxima) = (0, Instant::now());
    // Roda até `fim` dizer que chega; devolve quando a contagem de feitas mudou pela última vez.
    let mut roda = |app: &mut App, segundos: f64, ate_mudar: bool| {
        let (t, mut mudou) = (Instant::now(), None);
        while t.elapsed().as_secs_f64() < segundos {
            let mut l = vec![];
            while let Ok(m) = chega.try_recv() { l.extend(app.trata(m)); }
            l.extend(app.trata(Msg::Tick));
            for s in l { if let Saida::Progresso(q, v) = s && q == id { let n = v["flags"].as_str().unwrap().matches('1').count(); if n != feitas { feitas = n; mudou = Some(t.elapsed().as_secs_f64()); } } }
            if ate_mudar && mudou.is_some() { break; }
            proxima = (proxima + Duration::from_millis(250)).max(Instant::now()); std::thread::sleep(proxima - Instant::now());
        }
        (feitas, mudou)
    };
    println!("começo: {:?}", roda(&mut app, 8., false));
    let (t, g) = (Instant::now(), cpu());
    roda(&mut app, 6., false);
    println!("CPU parado, acompanhando: {:.2}% de um núcleo", (cpu() - g) / t.elapsed().as_secs_f64() * 100.);
    // O prefixo de outro jogo, com este aberto: não pode achar nada.
    #[cfg(not(windows))]
    if let (Some(certo), Some(outro)) = (std::env::var_os("STEAM_COMPAT_DATA_PATH"), std::env::var_os("OUTRO_PREFIXO")) {
        let acha = |d: std::ffi::OsString| { nucleo::sistema::do_jogo(Some(d.into())); let t = Instant::now(); let p = nucleo::sistema::mapeia(if cp || abf { "BittrakerSinais" } else { "TrackerEldenRing" }); let r = (p.is_some(), t.elapsed()); if let Some(p) = p { nucleo::sistema::solta(p); } r };
        println!("prefixo de outro jogo: {:?}", acha(outro));
        println!("prefixo certo: {:?}", acha(certo));
    }
    for k in 0..6 { std::thread::sleep(Duration::from_millis(k * 170)); poe(k % 2 == 0); println!("{}: {:?}", if k % 2 == 0 { "pegou" } else { "voltou" }, roda(&mut app, 4., true)); }
    if cp {
        // Anda, e o mapa tem de saber; no menu, volta o lugar do save.
        let anda = |app: &mut App, pos: &str| {
            troca("pos.txt", pos.as_bytes());
            let (t, mut veio) = (Instant::now(), None);
            while t.elapsed().as_secs_f64() < 2.5 {
                for s in app.trata(Msg::Tick) { if let Saida::Onde(q, o, vivo) = s && q == id { veio = Some((o[1].to_string(), vivo, (t.elapsed().as_secs_f64() * 100.).round() / 100.)); } }
                if veio.as_ref().is_some_and(|v| pos.is_empty() != v.1 && (pos.is_empty() || v.0.starts_with(&format!("[{}.0,", pos.split(' ').next().unwrap())))) { break; }
                std::thread::sleep(Duration::from_millis(250));
            }
            println!("andou para {pos:?}: {veio:?}");
        };
        for p in ["-1200 850 12 -1.5", "-1190 855 12 -1.2", "-1180 860 12 0", "", "-1170 861 12 0"] { anda(&mut app, p); }
    }
    println!("ESPERANDO O JOGO FECHAR");
    println!("depois de fechar: {:?} {:?}", roda(&mut app, 9., false), app.rodando.as_ref().map(|r| r.estado));
}
