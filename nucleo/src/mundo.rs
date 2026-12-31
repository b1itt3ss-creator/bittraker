//! Mapa e itens de um jogo. Os dados saem do próprio jogo instalado, pelo extrator, e ficam em `dados/<jogo>/`.
use idioma::{tf, tr};
use crate::leitores::darksouls3;
use crate::leitores::eldenring::{mochila, nome_vivo};
use crate::leitores::{Flags, Jogo, Personagem};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Child, Command};
use crate::sistema::{mapeia, oculto, prende, solta};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::{fs, ptr};

pub struct Mundo { flags: Vec<u32>, /** Nome do sinal de cada flag e o nível dele, nos jogos sem flags numeradas. */ chaves: Vec<(String, String)>, pub ultimo: String }

/// O que identifica a versão do jogo: tamanho e data do arquivo que muda a cada atualização. `formato` é o `dados` do módulo: muda quando o
/// extrator passa a gravar algo diferente, e o mapa é refeito na próxima abertura.
fn versao(jogo: &Path, idioma: &str, formato: u64) -> Option<String> {
    // Os jogos da FromSoftware mudam o arquivo dos parâmetros, que tem um nome em cada um: Elden Ring, Dark Souls III, II e Remastered. Os outros, algum dos pacotes de dados.
    let parametros = ["regulation.bin", "Data0.bdt", "enc_regulation.bnd.dcx", "param/GameParam/GameParam.parambnd.dcx"].iter().find_map(|a| fs::metadata(jogo.join(a)).ok());
    let pacotes = |d: &str| -> Vec<fs::Metadata> { fs::read_dir(jogo.join(d)).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "pak" || e == "ucas" || e == "archive")).filter_map(|f| f.metadata().ok()).collect() };
    let um = if let Some(m) = parametros { vec![m] } else if jogo.join("Content/Paks").is_dir() { pacotes("Content/Paks") } else if jogo.join("archive/pc/content").is_dir() { pacotes("archive/pc/content") } else { pacotes("Data") };
    let t = um.iter().filter_map(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).max()?.as_secs();
    Some(format!("{formato}:{}:{t}:{idioma}", um.iter().map(|m| m.len()).sum::<u64>()))
}
/// O nome que cada jogo dá ao idioma em uso.
pub fn idioma(jogo: &str) -> &'static str { match (jogo, idioma::ingles()) { ("baldursgate3", true) => "English", ("baldursgate3", _) => "BrazilianPortuguese", ("abioticfactor", true) => "en", ("abioticfactor", _) => "pt-BR", ("cyberpunk2077", true) => "en", ("cyberpunk2077", _) => "pt", (_, true) => "engus", _ => "porbr" } }
/// O desenho do mapa não depende do idioma: trocar de idioma não pede para compilar de novo.
fn versao_mapa(jogo: &Path, formato: u64) -> Option<String> { versao(jogo, "", formato) }
pub fn mapa_pronto(dir: &Path, jogo: &Path, formato: u64) -> bool { dir.join("mapa").is_dir() && versao_mapa(jogo, formato).is_some_and(|v| fs::read_to_string(dir.join("mapa.txt")).is_ok_and(|t| t == v)) }
/// Quantas vezes mais fino que o normal é o desenho que está guardado; 0 se não há desenho.
pub fn nitidez(dir: &Path) -> u8 { if !dir.join("mapa").is_dir() { return 0; } fs::read_to_string(dir.join("mapa/nitidez.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(1) }
/// Tira o desenho e libera o espaço. São milhares de arquivos: a pasta sai do lugar na hora, e `limpar` a apaga em segundo plano.
pub fn apagar_mapa(dir: &Path) -> Result<(), String> {
    let fora = dir.with_extension("fora");
    let _ = fs::remove_dir_all(&fora);
    fs::rename(dir.join("mapa"), &fora).map_err(|e| e.to_string())?;
    for n in ["andares.json", "mapa.txt"] { let _ = fs::remove_file(dir.join(n)); }
    Ok(())
}
/// Apaga o mapa removido e o que sobrou de uma leitura ou compilação que não terminou. Só com o jogo desocupado.
/// O que sobrou muda de nome antes: a pasta de trabalho fica livre na hora, e apagar milhares de arquivos fica para o segundo plano.
pub fn limpar(dir: &Path) {
    // Fechou bem no meio da troca: a pasta antiga ainda é a boa.
    if !dir.exists() { let _ = fs::rename(dir.with_extension("velho"), dir); }
    let mut lixo = vec![dir.with_extension("fora")];
    for e in ["novo", "mapa", "velho"] { let l = dir.with_extension(format!("{e}-fora")); let _ = fs::rename(dir.with_extension(e), &l); lixo.push(l); }
    lixo.retain(|l| l.is_dir());
    if !lixo.is_empty() { std::thread::spawn(move || for l in lixo { let _ = fs::remove_dir_all(l); }); }
}
/// Desenha o mapa de um jogo que não tem um. É a parte demorada, e só acontece quando a pessoa pede. `diz`: quanto já foi, de 0 a 1, e a área em que está.
/// O desenho antigo só sai quando o novo está pronto. `para`: a pessoa desistiu; o erro volta vazio.
#[allow(clippy::too_many_arguments)]
pub fn compilar(extrator: &Path, jogo: &Path, idioma: &str, formato: u64, dir: &Path, nitidez: u8, para: &AtomicBool, diz: impl Fn(f64, &str)) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Read};
    let v = versao_mapa(jogo, formato).ok_or(tr("Não achei os arquivos do jogo."))?;
    let nova = dir.with_extension("mapa");
    let _ = fs::remove_dir_all(&nova);
    fs::create_dir_all(&nova).map_err(|e| e.to_string())?;
    let mut f = oculto(Command::new(extrator)).arg(jogo).arg(&nova).arg("mapa").arg(idioma).arg(nitidez.to_string()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| tf!("Não consegui rodar o extrator: {}", e))?;
    prende(&f);
    // Os dois canos são lidos juntos: um cheio pararia o extrator.
    let erros = f.stderr.take().map(|mut e| std::thread::spawn(move || { let mut t = vec![]; let _ = e.read_to_end(&mut t); String::from_utf8_lossy(&t).into_owned() }));
    for l in f.stdout.take().into_iter().flat_map(|s| BufReader::new(s).lines().map_while(Result::ok)) {
        if let Some((q, n)) = l.strip_prefix("@ ").and_then(|l| l.split_once(' ')) && let Ok(q) = q.parse() { diz(q, n); }
        if para.load(Relaxed) { let _ = f.kill(); }
    }
    let bem = f.wait().map_err(|e| e.to_string())?.success();
    let erros = erros.and_then(|e| e.join().ok()).unwrap_or_default();
    if para.load(Relaxed) { let _ = fs::remove_dir_all(&nova); return Err(String::new()); }
    if !bem { let _ = fs::remove_dir_all(&nova); return Err(tf!("Não consegui ler os arquivos do jogo. {}", erros.lines().last().unwrap_or(""))); }
    // O antigo sai do lugar inteiro: se a troca não der certo, ele volta.
    let (mapa, fora) = (dir.join("mapa"), dir.with_extension("fora"));
    let _ = fs::remove_dir_all(&fora);
    let havia = mapa.is_dir();
    if havia { fs::rename(&mapa, &fora).map_err(|e| e.to_string())?; }
    if let Err(e) = fs::rename(nova.join("mapa"), &mapa).and_then(|_| fs::rename(nova.join("andares.json"), dir.join("andares.json"))) {
        let _ = fs::remove_dir_all(&mapa);
        if havia { let _ = fs::rename(&fora, &mapa); }
        let _ = fs::remove_dir_all(&nova);
        return Err(e.to_string());
    }
    for d in [&fora, &nova] { let _ = fs::remove_dir_all(d); }
    fs::write(dir.join("mapa.txt"), v).map_err(|e| e.to_string())
}
pub fn pronto(dir: &Path, jogo: &Path, idioma: &str, formato: u64) -> bool { versao(jogo, idioma, formato).is_some_and(|v| fs::read_to_string(dir.join("versao.txt")).is_ok_and(|t| t == v)) && Mundo::abrir(dir).is_some() }

/// Roda o extrator numa pasta nova e só troca a antiga se tudo deu certo. Sem `mapa`, o desenho fica para quando a pessoa pedir.
pub fn preparar(extrator: &Path, jogo: &Path, idioma: &str, formato: u64, dir: &Path, mapa: bool) -> Result<(), String> {
    let v = versao(jogo, idioma, formato).ok_or(tr("Não achei os arquivos do jogo."))?;
    let nova = dir.with_extension("novo");
    let _ = fs::remove_dir_all(&nova);
    let roda = |parte: &str| -> Result<Child, String> { let f = oculto(Command::new(extrator)).arg(jogo).arg(&nova).arg(parte).arg(idioma).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| tf!("Não consegui rodar o extrator: {}", e))?; prende(&f); Ok(f) };
    fs::create_dir_all(&nova).map_err(|e| e.to_string())?;
    // As duas partes não dependem uma da outra.
    let mut partes: Vec<Child> = vec![];
    let faz = || -> Result<(), String> {
        for p in ["dados", "mapa"].iter().take(1 + mapa as usize) { partes.push(roda(p)?); }
        while !partes.is_empty() {
            let o = partes.remove(0).wait_with_output().map_err(|e| e.to_string())?;
            if !o.status.success() { return Err(tf!("Não consegui ler os arquivos do jogo. {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or(""))); }
        }
        if Mundo::abrir(&nova).is_none() { return Err(tr("O extrator terminou, mas os dados não abriram.").into()); }
        fs::write(nova.join("versao.txt"), v).map_err(|e| e.to_string())
    };
    let r = faz().and_then(|_| troca(dir, &nova, !mapa && mapa_pronto(dir, jogo, formato)));
    // Uma parte falhou: a outra não pode continuar gravando na pasta que vai ser apagada.
    for f in &mut partes { let _ = f.kill(); let _ = f.wait(); }
    if r.is_err() { let _ = fs::remove_dir_all(&nova); }
    r
}
/// Põe a pasta nova no lugar da antiga. Se não der, a antiga volta. `desenho`: o mapa compilado ainda serve e vai junto.
fn troca(dir: &Path, nova: &Path, desenho: bool) -> Result<(), String> {
    let velha = dir.with_extension("velho");
    let _ = fs::remove_dir_all(&velha);
    if dir.exists() { fs::rename(dir, &velha).map_err(|e| e.to_string())?; }
    if let Err(e) = fs::rename(nova, dir) { let _ = fs::rename(&velha, dir); return Err(e.to_string()); }
    if desenho { for n in ["mapa", "andares.json", "mapa.txt"] { let _ = fs::rename(velha.join(n), dir.join(n)); } }
    let _ = fs::remove_dir_all(&velha);
    Ok(())
}

impl Mundo {
    pub fn abrir(dir: &Path) -> Option<Self> {
        let v: Value = serde_json::from_slice(&fs::read(dir.join("mundo.json")).ok()?).ok()?;
        let mut f = BTreeSet::new();
        for m in v["marcas"].as_array()? {
            f.extend(m["f"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()));
            f.extend(m["so"][0].as_u64());
            f.extend(m["i"].as_array().into_iter().flatten().filter_map(|x| x[2].as_u64()));
        }
        for x in v["missoes"].as_array().into_iter().flatten() { f.extend(x["f"].as_u64()); }
        for x in v["sem_lugar"].as_array().into_iter().flatten() { f.extend(x[2].as_u64()); }
        // Jogos com listas próprias (receitas, e-mails) pedem todas de uma vez.
        if v["todas"] == true { f.extend(1..=v["chaves"].as_array()?.len() as u64); }
        let nome = |i: usize| v["niveis"][v["nivel_da_chave"][i].as_u64()? as usize].as_str();
        let chaves = v["chaves"].as_array().into_iter().flatten().enumerate().map(|(i, c)| (c.as_str().unwrap_or("").into(), nome(i).unwrap_or("").into())).collect();
        Some(Mundo { chaves, flags: f.into_iter().map(|x| x as u32).collect(), ultimo: String::new() })
    }
    /// Progresso para a janela: um caractere por flag, na ordem crescente das flags citadas no mundo.json.
    pub fn progresso(&self, c: &Personagem, vivo: Option<&Vivo>, manual: &[String]) -> Value {
        // Há jogos em que o overlay só diz onde você está: o resto é o do save.
        let vivo = vivo.filter(|v| v.flags.jogo.ao_vivo() && !v.flags.bits.is_empty());
        let f = vivo.map_or(&c.flags, |v| &v.flags);
        let tem = |x: u32| match &c.sinais { Some(s) => self.chaves.get((x as usize).wrapping_sub(1)).is_some_and(|(k, n)| s.tem(k, n)), None => f.tem(x) };
        json!({ "flags": self.flags.iter().map(|x| if tem(*x) { '1' } else { '0' }).collect::<String>(), "itens": vivo.filter(|v| !v.itens.is_empty()).map_or_else(|| c.itens.clone(), |v| v.nomes()), "manual": manual })
    }
}

/// O jogo aberto pelo tracker, lido da memória que o overlay publica.
#[derive(Clone, Default, PartialEq)]
pub struct Vivo { pub mapa: [u8; 4], pub pos: [f32; 4], pub nome: String, pub flags: Flags, /** (item com a categoria no topo, quantidade); vazio se o jogo ainda não montou o inventário. */ pub itens: Vec<[u32; 2]> }
impl Vivo {
    pub fn nomes(&self) -> Vec<String> { let mut v: Vec<String> = self.itens.iter().flat_map(|i| match self.flags.jogo { Jogo::DarkSouls3 => darksouls3::nomes(i[0]), Jogo::DarkSouls1 => crate::leitores::darksouls1::nome(i[0], i[0] & 0x0fff_ffff).into_iter().collect(), Jogo::DarkSouls2 => vec![i[0].to_string()], _ => nome_vivo(i[0]).into_iter().collect() }).collect(); v.sort(); v.dedup(); v }
    pub fn mochila(&self) -> BTreeMap<&'static str, u32> { if self.flags.jogo != Jogo::EldenRing { return BTreeMap::new(); } mochila(|q| self.itens.iter().filter(|i| i[0] == q | 0x4000_0000).map(|i| i[1]).sum()) }
}
/// O progresso que o overlay leu da memória, nos jogos de sinais (ver `Quadro` em `overlay/src/feito.rs`).
pub struct Quadro(*const u8);
impl Quadro {
    pub fn abrir() -> Option<Self> { mapeia("BittrakerSinais").map(Quadro) }
    /// `None` se o overlay está escrevendo agora: na próxima volta dá.
    pub fn ler(&self) -> Option<Vec<u8>> {
        use std::sync::atomic::{fence, Ordering::SeqCst};
        unsafe {
            let u = |o: usize| ptr::read_volatile(self.0.add(o).cast::<u32>());
            let (vez, n) = (u(4), u(8) as usize);
            if u(0) != 0x4b_54_4b_42 || vez % 2 == 1 || n > 4 << 20 { return None; }
            fence(SeqCst);
            let v = std::slice::from_raw_parts(self.0.add(12), n).to_vec();
            fence(SeqCst);
            (u(4) == vez).then_some(v)
        }
    }
}
impl Drop for Quadro { fn drop(&mut self) { solta(self.0); } }
pub struct Canal(*const u8);
impl Canal {
    pub fn abrir() -> Option<Self> { mapeia("TrackerEldenRing").map(Canal) }
    /// `None` no menu inicial e nas telas de carregamento. As flags só vêm se pedidas (1,8 MB).
    pub fn ler(&self, flags: bool, jogo: Jogo) -> Option<Vivo> {
        unsafe {
            let u = |o: usize| ptr::read_volatile(self.0.add(o).cast::<u32>());
            if u(0) != 0x32_45_4b_54 || u(12) == 0 || u(12) == u32::MAX { return None; }
            let m = u(12).to_be_bytes();
            let pos = [0, 1, 2, 3].map(|i| f32::from_bits(u(16 + i * 4)));
            let nome: Vec<u16> = (0..16).map(|i| ptr::read_volatile(self.0.add(32 + i * 2).cast::<u16>())).take_while(|c| *c != 0).collect();
            let n = u(8) as usize;
            // No Remastered e no II a posição vale mesmo quando as marcas não vêm.
            let flags = flags && jogo.ao_vivo() && (n > 0 || !matches!(jogo, Jogo::DarkSouls1 | Jogo::DarkSouls2));
            if flags && !((if jogo == Jogo::DarkSouls2 { 1 } else { 1000 })..=20000).contains(&n) { return None; }
            let l = self.0.add(64 + 20000 * 125);
            let itens = (0..(ptr::read_volatile(l.cast::<u32>()) as usize).min(6000)).map(|i| ptr::read_unaligned(l.add(4 + i * 8).cast::<[u32; 2]>())).collect();
            Some(Vivo { itens, mapa: m, pos, nome: String::from_utf16_lossy(&nome), flags: Flags { bits: if flags { std::slice::from_raw_parts(self.0.add(64), n * jogo.bloco()).to_vec() } else { vec![] }, jogo } })
        }
    }
}
impl Drop for Canal { fn drop(&mut self) { solta(self.0); } }


#[test]
fn troca_sem_perder_o_desenho() {
    let d = std::env::temp_dir().join(format!("bittraker-troca-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    let (dir, nova) = (d.join("x"), d.join("x.novo"));
    let poe = |p: &Path, t: &str| { fs::create_dir_all(p).unwrap(); fs::write(p.join("versao.txt"), t).unwrap(); };
    let tem = || fs::read_to_string(dir.join("versao.txt")).unwrap();
    poe(&dir, "1"); fs::create_dir_all(dir.join("mapa")).unwrap(); fs::write(dir.join("mapa/a.jpg"), "a").unwrap(); fs::write(dir.join("mapa.txt"), "v").unwrap();
    // Sem a pasta nova, a troca falha e tudo fica como estava.
    assert!(troca(&dir, &nova, true).is_err() && tem() == "1" && dir.join("mapa/a.jpg").exists());
    poe(&nova, "2");
    assert!(troca(&dir, &nova, true).is_ok() && tem() == "2" && dir.join("mapa/a.jpg").exists() && dir.join("mapa.txt").exists());
    poe(&nova, "3");
    assert!(troca(&dir, &nova, false).is_ok() && tem() == "3" && !dir.join("mapa").exists() && !d.join("x.velho").exists());
    // Fechado no meio da troca: volta o que estava, e a sobra sai da pasta de trabalho.
    fs::rename(&dir, d.join("x.velho")).unwrap(); poe(&nova, "4");
    limpar(&dir);
    assert!(tem() == "3" && !nova.exists());
    std::thread::sleep(std::time::Duration::from_millis(300));
    fs::remove_dir_all(&d).unwrap();
}

