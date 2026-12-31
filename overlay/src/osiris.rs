//! Baldur's Gate 3: o que a campanha já fez, lido da história do jogo na memória, sem esperar o save. Só leitura.
//! A história mora no `Osiris.dll`: cada banco `DB_…` é uma lista de fatos, os mesmos que o save guarda em `StorySave.bin`.
//! As tabelas são achadas pelo formato, sem endereço fixo. O que não bate com o esperado não é publicado, e vale o save.
use crate::abiotic::copia;
use crate::eldenring::ler;
use crate::entidades::Mundos;
use std::collections::HashMap;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

/// Mais que isto numa lista é leitura de lixo.
const MUITO: usize = 1_000_000;
/// Os bancos que interessam. O leitor do save (`nucleo/src/leitores/baldursgate3.rs`) usa os mesmos.
fn quer(n: &str) -> bool { n.starts_with("DB_Achievements") || matches!(n, "DB_State_Current" | "DB_PartOfTheTeam" | "DB_Dead" | "DB_WaypointUnlocked" | "DB_GlobalFlag" | "DB_QuestIsClosed" | "DB_Avatars") }
fn n4(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn n8(b: &[u8], o: usize) -> u64 { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
fn aponta(p: usize) -> bool { p > 0xffff && p >> 47 == 0 && p % 8 == 0 }
/// Um texto do jogo. Quem está no fim de uma página não pode ser lido em blocos grandes.
fn texto(o: usize) -> Option<String> {
    let mut v = vec![];
    while v.len() < 512 {
        let b = copia(o + v.len(), (32 - (o + v.len()) % 32).min(32));
        if b.is_empty() { return None; }
        match b.iter().position(|c| *c == 0) { Some(i) => { v.extend(&b[..i]); return String::from_utf8(v).ok(); } None => v.extend(b) }
    }
    None
}
/// Quantos há e onde eles estão, de uma tabela por número: o primeiro é o 1.
fn tabela(global: usize) -> Option<(usize, usize)> { let t: usize = ler(global).filter(|t| aponta(*t))?; let (n, l): (u32, usize) = (ler(t)?, ler(t + 8)?); (aponta(l) && (n as usize) < MUITO).then_some((n as usize, l)) }

/// Onde ficam as tabelas do `Osiris.dll` carregado.
pub struct Leitura { nos: usize, bancos: usize, textos: usize, /** Nome e número de cada banco, e as tabelas de que saíram. */ nomes: Vec<(String, u32)>, de: [(usize, usize); 2], ja: HashMap<u64, String> }
impl Leitura {
    /// Só com uma campanha aberta: antes disso as tabelas estão vazias. `dados` é onde o `Osiris.dll` guarda os valores globais.
    pub fn achar(dll: (usize, usize), dados: (usize, usize)) -> Option<Leitura> {
        let dentro = |p: usize| p >= dll.0 && p < dll.0 + dll.1;
        let globais: Vec<usize> = (dados.0..dados.0 + dados.1).step_by(8).collect();
        let (mut nos, mut bancos) = (None, None);
        for g in &globais {
            let Some((n, l)) = tabela(*g).filter(|t| t.0 > 500) else { continue };
            // O banco começa pelo número, e o nó pelo endereço do tipo dele.
            let certo = |d: usize, tipo: usize| [1, 2, n / 2, n].iter().all(|i| ler::<usize>(l + (i - 1) * 8).is_some_and(|o| ler::<u32>(o + d) == Some(*i as u32) && ler::<usize>(o + tipo).is_some_and(dentro)));
            if certo(0, 8) { bancos.get_or_insert(*g); } else if certo(8, 0) { nos.get_or_insert(*g); }
        }
        let mut l = Leitura { nos: nos?, bancos: bancos?, textos: 0, nomes: vec![], de: [(0, 0); 2], ja: HashMap::new() };
        l.nomeia()?;
        // A tabela de textos é a que traduz os personagens da pessoa e os mortos.
        let amostra: Vec<u64> = ["DB_Avatars", "DB_Dead"].iter().filter_map(|b| l.fatos(b)).flatten().filter_map(|f| f.first().map(|v| v.0)).take(12).collect();
        if amostra.is_empty() { return None; }
        l.textos = globais.into_iter().find(|g| { l.textos = *g; amostra.iter().all(|v| l.traduz(*v).is_some_and(|t| t.len() > 36 && t.bytes().all(|c| c.is_ascii_graphic()))) })?;
        Some(l)
    }
    /// O nome não está no banco: está na regra ligada ao nó que o usa.
    fn nomeia(&mut self) -> Option<()> {
        let de = [tabela(self.nos)?, tabela(self.bancos)?];
        if de == self.de { return Some(()); }
        (self.nomes, self.de) = (vec![], [(0, 0); 2]);
        self.ja.clear();
        for no in copia(de[0].1, de[0].0 * 8).chunks_exact(8) {
            let b = copia(n8(no, 0) as usize, 0x20);
            if b.is_empty() { return None; }
            let (regra, banco) = (n8(&b, 0x10) as usize, n4(&b, 0x18));
            if banco == 0 || !aponta(regra) { continue; }
            let Some(n) = ler::<usize>(regra + 0x18).and_then(|a| ler::<usize>(a + 8)).and_then(texto) else { continue };
            if quer(&n) { self.nomes.push((n, banco)); }
        }
        if self.nomes.is_empty() { return None; }
        self.de = de;
        Some(())
    }
    fn traduz(&self, v: u64) -> Option<String> {
        let i = v as usize & 0x1f_ffff;
        if i == 0 { return Some(String::new()); }
        let l: usize = ler(ler::<usize>(ler::<usize>(self.textos).filter(|t| aponta(*t))?).filter(|t| aponta(*t))? + 0x40)?;
        texto(ler(l.checked_add(i * 32)?)?)
    }
    /// Os valores crus de um banco: número ou texto, e o tipo. Se a conta não fecha, o jogo está mexendo nele agora.
    fn fatos(&self, nome: &str) -> Option<Vec<Vec<(u64, u16)>>> {
        let mut v = vec![];
        for (_, i) in self.nomes.iter().filter(|x| x.0 == nome) {
            let b = copia(ler(self.de[1].1 + (*i as usize - 1) * 8)?, 0x20);
            if b.is_empty() || n4(&b, 0) != *i { return None; }
            let (ini, n) = (n8(&b, 0x10) as usize, n4(&b, 0x18) as usize);
            if n > MUITO { return None; }
            let mut o: usize = ler(ini)?;
            for _ in 0..n {
                if o == ini { return None; }
                let f = copia(o, 0x20);
                if f.is_empty() { return None; }
                let q = f[0x18] as usize;
                let c = if q == 0 { vec![] } else { copia(n8(&f, 0x10) as usize, q * 16) };
                if c.len() != q * 16 { return None; }
                v.push(c.chunks_exact(16).map(|x| if x[11] & 8 != 0 { (n8(x, 0), u16::from_le_bytes([x[8], x[9]])) } else { (0, 5) }).collect());
                o = n8(&f, 0) as usize;
            }
            if o != ini { return None; }
        }
        Some(v)
    }
    /// Tudo o que interessa, um fato por linha: o banco e os valores, separados por tabulação. Vazio sem campanha aberta.
    pub fn agora(&mut self) -> Option<Vec<u8>> {
        self.nomeia()?;
        let mut nomes: Vec<String> = self.nomes.iter().map(|x| x.0.clone()).collect();
        nomes.sort(); nomes.dedup();
        let mut linhas = vec![];
        for n in &nomes {
            for f in self.fatos(n)? {
                let mut l = n.clone();
                for (v, t) in f {
                    l.push('\t');
                    match t {
                        1 => l += &(v as u32 as i32).to_string(), 2 => l += &(v as i64).to_string(), 3 => l += &f32::from_bits(v as u32).to_string(),
                        _ => { if !self.ja.contains_key(&v) { let x = self.traduz(v)?; self.ja.insert(v, x); } l += &self.ja[&v]; }
                    }
                }
                linhas.push(l);
            }
        }
        linhas.sort();
        Some(linhas.join("\n").into_bytes())
    }
}

/// As câmeras do jogo aberto, para quem desenha.
pub static CAMERAS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
/// Duas vezes por segundo, fora do desenho.
pub fn iniciar(dados: std::path::PathBuf) {
    if !crate::minimapa::aqui() { return; }
    std::thread::spawn(move || {
        let anota = |t: &str| { let _ = std::fs::write(dados.join("baldursgate3-progresso.log"), t); };
        let Some(mut q) = crate::feito::Quadro::novo() else { return };
        let (mut l, mut antes, mut igual): (Option<Leitura>, usize, u8) = (None, 0, 0);
        let (mut m, mut tentou, mut firme): (Option<Mundos>, u32, u8) = (None, 0, 0);
        let (mut itens, mut falhas) = (vec![], 0u8);
        anota("esperando uma campanha\n");
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let t = std::time::Instant::now();
            if l.is_none() { l = partes().and_then(|(d, g)| Leitura::achar(d, g)); if let Some(l) = &l { anota(&format!("achei {} bancos em {} ms\n", l.nomes.len(), t.elapsed().as_millis())); } }
            // Saindo da campanha as tabelas somem: esquece tudo, e volta a valer o save.
            let Some(x) = l.as_mut() else { continue };
            if tabela(x.bancos).is_none_or(|b| b.0 < 500) { (l, m, antes, tentou, firme) = (None, None, 0, 0, 0); itens.clear(); CAMERAS.lock().unwrap_or_else(|e| e.into_inner()).clear(); q.manda(&[]); continue; }
            // Mexendo agora: fica o último.
            let Some(mut b) = x.agora() else { continue };
            // Ao carregar, os fatos chegam aos poucos: só publica quando param de crescer. Depois disso, cada novo vai na hora.
            let n = b.iter().filter(|c| **c == b'\n').count();
            igual = if n.abs_diff(antes) < 200 && antes != 0 { igual.saturating_add(1) } else { 0 };
            if igual == 6 { anota(&format!("{n} fatos em {} ms\n", t.elapsed().as_millis())); }
            antes = n;
            if igual < 6 { continue; }
            // Itens e câmera: procurar custa mais, então só com a campanha aberta, e cada vez mais espaçado se não achar.
            tentou += 1;
            if m.is_none() && (tentou.is_power_of_two() || tentou % 64 == 0) {
                let t = std::time::Instant::now();
                m = secoes(unsafe { GetModuleHandleW(std::ptr::null()) } as usize).and_then(|(j, d)| Mundos::achar(j, d));
                anota(&format!("{n} fatos\n{} em {} ms\n", match &m { Some(_) => "achei os itens", None => "não achei os itens" }, t.elapsed().as_millis()));
            }
            if let Some(x) = &mut m {
                if tentou % 4 == 0 {
                    let v = x.cameras();
                    let mut c = CAMERAS.lock().unwrap_or_else(|e| e.into_inner());
                    if v.len() != c.len() { anota(&format!("{n} fatos\n{} itens\n{} câmeras\n", itens.len() / 17, v.len())); }
                    *c = v;
                }
                // Num carregamento os itens somem e voltam aos poucos: enquanto a quantidade muda muito, vale o save.
                // O jogo não para enquanto é lido: um item mudando de lugar some por um instante. O que mudou só vale se outra leitura, logo depois, disser o mesmo.
                let mut i = x.itens();
                if firme >= 4 && i.as_ref().is_some_and(|i| *i != itens) {
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    i = i.zip(x.itens()).map(|(a, b)| crate::entidades::confirma(&itens, &a, &b));
                }
                match i {
                    Some(i) => { firme = if i.len().abs_diff(itens.len()) * 20 < i.len() { firme.saturating_add(1) } else { 0 }; (itens, falhas) = (i, 0); }
                    // Lido no meio de uma mudança: vale o de antes.
                    None => { falhas = falhas.saturating_add(1); if falhas > 4 { firme = 0; } }
                }
                if firme >= 4 { b.push(0); b.extend(&itens); }
            }
            q.manda(&b);
        }
    });
}
/// O `Osiris.dll` carregado e os valores globais dele.
fn partes() -> Option<((usize, usize), (usize, usize))> {
    let nome: Vec<u16> = "Osiris.dll\0".encode_utf16().collect();
    secoes(unsafe { GetModuleHandleW(nome.as_ptr()) } as usize)
}
pub fn secoes(base: usize) -> Option<((usize, usize), (usize, usize))> {
    let pe = base + ler::<u32>(base + 0x3c)? as usize;
    let (n, opt, tam): (u16, u16, u32) = (ler(pe + 6)?, ler(pe + 20)?, ler(pe + 24 + 56)?);
    let d = (0..n as usize).map(|i| pe + 24 + opt as usize + i * 40).find(|o| ler::<[u8; 8]>(*o).is_some_and(|n| n.starts_with(b".data\0")))?;
    let [v, o]: [u32; 2] = ler(d + 8)?;
    Some(((base, tam as usize), (base + o as usize, v as usize & !7)))
}
