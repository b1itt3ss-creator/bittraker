//! Os nomes e tipos dos campos, tirados do próprio programa do jogo. Os arquivos vêm sem eles ("unversioned"), mas o executável
//! guarda, para cada classe, estrutura e enumeração, a tabela que a Unreal usa para se montar ao abrir.
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Tipo {
    Bool, I8, I16, I32, I64, U8, U16, U32, U64, F32, F64, Nome, Texto, Rotulo, Objeto, Classe, Fraco, Preguicoso, Suave, Interface, Delega, Multi, Caminho,
    /** Enumeração e o tipo do número guardado. */ Enum(String, Box<Tipo>), Struct(String), Lista(Box<Tipo>), Conjunto(Box<Tipo>), Mapa(Box<Tipo>, Box<Tipo>), Opcional(Box<Tipo>),
}
#[derive(Clone, Debug)]
pub struct Campo { pub nome: String, pub tipo: Tipo, /** Vetor fixo em C. */ pub dim: u16 }
#[derive(Clone, Debug, Default)]
pub struct Molde { pub mae: Option<String>, pub campos: Vec<Campo> }
#[derive(Default)]
pub struct Moldes { pub structs: HashMap<String, Molde>, pub classes: HashMap<String, Molde>, pub enums: HashMap<String, Vec<(String, i64)>> }

struct Pe { m: memmap2::Mmap, base: u64, /** Endereço, tamanho e lugar no arquivo. */ secs: Vec<(u32, u32, u32)>, texto: (u64, u64) }
impl Pe {
    fn abrir(f: &Path) -> Option<Pe> {
        let m = unsafe { memmap2::Mmap::map(&std::fs::File::open(f).ok()?).ok()? };
        let (u2, u4) = (|o: usize| Some(u16::from_le_bytes(m.get(o..o + 2)?.try_into().ok()?)), |o: usize| Some(u32::from_le_bytes(m.get(o..o + 4)?.try_into().ok()?)));
        let pe = u4(0x3c)? as usize;
        let base = u64::from_le_bytes(m.get(pe + 48..pe + 56)?.try_into().ok()?);
        let ini = pe + 24 + u2(pe + 20)? as usize;
        let secs = (0..u2(pe + 6)? as usize).map(|i| { let o = ini + i * 40; Some((u4(o + 12)?, u4(o + 16)?, u4(o + 20)?)) }).collect::<Option<Vec<_>>>()?;
        let t = secs[0];
        Some(Pe { base, texto: (base + t.0 as u64, base + (t.0 + t.1) as u64), secs, m })
    }
    fn onde(&self, v: u64) -> Option<usize> { let r = u32::try_from(v.checked_sub(self.base)?).ok()?; self.secs.iter().find(|s| r >= s.0 && r - s.0 < s.1).map(|s| (r - s.0 + s.2) as usize) }
    fn b(&self, v: u64, n: usize) -> Option<&[u8]> { let o = self.onde(v)?; self.m.get(o..o + n) }
    fn u64(&self, v: u64) -> Option<u64> { Some(u64::from_le_bytes(self.b(v, 8)?.try_into().ok()?)) }
    fn u32(&self, v: u64) -> Option<u32> { Some(u32::from_le_bytes(self.b(v, 4)?.try_into().ok()?)) }
    fn u16(&self, v: u64) -> Option<u16> { Some(u16::from_le_bytes(self.b(v, 2)?.try_into().ok()?)) }
    fn codigo(&self, v: u64) -> bool { v >= self.texto.0 && v < self.texto.1 }
    fn nome(&self, v: u64) -> Option<String> {
        let o = self.onde(v)?; let r = self.m.get(o..(o + 200).min(self.m.len()))?; let n = r.iter().position(|c| *c == 0)?;
        (n > 0 && r[..n].iter().all(|c| (32..127).contains(c))).then(|| String::from_utf8_lossy(&r[..n]).into_owned())
    }
    fn largo(&self, v: u64) -> Option<String> {
        let o = self.onde(v)?; let r = self.m.get(o..(o + 300).min(self.m.len()))?; let n = r.chunks(2).position(|c| c == [0, 0])?;
        (n > 1 && r[..n * 2].chunks(2).all(|c| c[1] == 0 && (32..127).contains(&c[0]))).then(|| r[..n * 2].chunks(2).map(|c| c[0] as char).collect())
    }
    /// A tabela que a função de montagem passa à Unreal: o primeiro `lea rdx, [...]` que cai em algo que `serve` reconhece.
    fn passa(&self, f: u64, serve: impl Fn(u64) -> bool) -> Option<u64> {
        let c = self.b(f, 160)?;
        (0..c.len() - 7).filter(|i| c[*i] == 0x48 && c[i + 1] == 0x8d && c[i + 2] == 0x15).map(|i| (f + i as u64 + 7).wrapping_add_signed(i32::from_le_bytes(c[i + 3..i + 7].try_into().unwrap()) as i64)).find(|t| serve(*t))
    }
}

const FLAGS_OBJETO: u32 = 0x45; // público, transitório e nativo: igual em toda estrutura e enumeração do programa
pub fn ler(f: &Path) -> Result<Moldes, String> {
    let pe = Pe::abrir(f).ok_or("não consegui ler o programa do jogo")?;
    // As tabelas ficam nas duas seções de dados: a constante e a que muda.
    let dados = |v: u64| pe.secs[1..3].iter().any(|s| v >= pe.base + s.0 as u64 && v < pe.base + (s.0 + s.1) as u64);
    let mut structs: HashMap<u64, u64> = HashMap::new(); // tabela -> 0
    let (mut enums, mut classes) = (HashMap::new(), HashMap::new());
    for s in &pe.secs[1..3] {
    let ini = pe.base + s.0 as u64;
    let b = pe.b(ini, s.1 as usize).ok_or("programa cortado")?;
    let q = |o: usize| b.get(o..o + 8).map_or(0, |x| u64::from_le_bytes(x.try_into().unwrap()));
    let d = |o: usize| b.get(o..o + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()));
    for o in (0..b.len() - 64).step_by(8) {
        if !pe.codigo(q(o)) { continue; }
        let opc = |v: u64| v == 0 || pe.codigo(v);
        // Estrutura: dono, mãe, operações, nome, campos, quantos, tamanho, alinhamento, sinais.
        if d(o + 48) == FLAGS_OBJETO && opc(q(o + 8)) && opc(q(o + 16)) && dados(q(o + 24)) && (q(o + 32) == 0 || dados(q(o + 32))) { structs.insert(ini + o as u64, 0); }
        // Enumeração: dono, nome de exibição, nome, tipo em C, valores, sinais, quantos.
        if d(o + 40) == FLAGS_OBJETO && opc(q(o + 8)) && dados(q(o + 16)) && dados(q(o + 24)) && dados(q(o + 32)) { enums.insert(ini + o as u64, ()); }
        // Registro de classe: montagem, StaticClass, nome com o prefixo (AActor, UObject…), registro, tamanho.
        if pe.codigo(q(o + 8)) && dados(q(o + 16)) && q(o + 24) > pe.texto.1 && let Some(n) = pe.largo(q(o + 16)) && n.starts_with(['A', 'U']) { classes.insert(q(o), n[1..].to_string()); }
    }
    }
    let nome_de = |f: u64| -> Option<String> { let t = pe.passa(f, |t| structs.contains_key(&t))?; pe.nome(pe.u64(t + 24)?) };
    let enum_de = |f: u64| -> Option<String> { let t = pe.passa(f, |t| enums.contains_key(&t))?; pe.nome(pe.u64(t + 16)?) };
    let mut m = Moldes::default();
    for t in enums.keys() {
        let Some(n) = pe.nome(pe.u64(t + 16).unwrap_or(0)) else { continue };
        let (l, k) = (pe.u64(t + 32).unwrap_or(0), pe.u16(t + 44).unwrap_or(0) as u64);
        let v: Vec<_> = (0..k).filter_map(|i| { let c = pe.nome(pe.u64(l + i * 16)?)?; Some((c.rsplit("::").next()?.to_string(), pe.u64(l + i * 16 + 8)? as i64)) }).collect();
        if v.len() == k as usize { m.enums.insert(n, v); }
    }
    let campos = |lista: u64, n: usize| -> Option<Vec<Campo>> {
        let p: Vec<u64> = (0..n as u64).map(|i| pe.u64(lista + i * 8)).collect::<Option<_>>()?;
        let mut i = n;
        // Os de dentro (o item da lista, a chave do mapa…) vêm antes do dono, então se lê de trás para a frente.
        fn um(pe: &Pe, p: &[u64], i: &mut usize, st: &dyn Fn(u64) -> Option<String>, en: &dyn Fn(u64) -> Option<String>) -> Option<Campo> {
            *i = i.checked_sub(1)?;
            let e = p[*i];
            let nome = pe.nome(pe.u64(e)?)?;
            let extra = || pe.u64(e + 56);
            let mut dentro = || um(pe, p, i, st, en).map(|c| Box::new(c.tipo));
            let tipo = match pe.u32(e + 24)? & 0x3f {
                0 => match extra()? { 0 => Tipo::U8, f => en(f).map_or(Tipo::U8, |n| Tipo::Enum(n, Box::new(Tipo::U8))) },
                1 => Tipo::I8, 2 => Tipo::I16, 3 => Tipo::I32, 4 => Tipo::I64, 5 => Tipo::U16, 6 => Tipo::U32, 7 => Tipo::U64, 10 => Tipo::F32, 11 | 32 => Tipo::F64, 12 => Tipo::Bool,
                13 | 16 => Tipo::Suave, 14 => Tipo::Fraco, 15 => Tipo::Preguicoso, 17 => Tipo::Classe, 18 => Tipo::Objeto, 19 => Tipo::Interface, 20 => Tipo::Nome, 21 => Tipo::Texto,
                22 => Tipo::Lista(dentro()?), 23 => { let k = dentro()?; Tipo::Mapa(k, dentro()?) } 24 => Tipo::Conjunto(dentro()?),
                25 => Tipo::Struct(st(extra()?).unwrap_or_else(|| "?".into())), 26 => Tipo::Delega, 27 | 28 => Tipo::Multi, 29 => Tipo::Rotulo,
                30 => { let n = en(extra()?).unwrap_or_else(|| "?".into()); Tipo::Enum(n, dentro()?) } 31 => Tipo::Caminho, 33 => Tipo::Opcional(dentro()?),
                _ => return None,
            };
            Some(Campo { nome, tipo, dim: pe.u16(e + 48)? })
        }
        let mut v = vec![];
        while i > 0 { v.push(um(&pe, &p, &mut i, &nome_de, &enum_de)?); }
        v.reverse();
        Some(v)
    };
    for t in structs.keys() {
        let g = |k| pe.u64(t + k).unwrap_or(0);
        let Some(n) = pe.nome(g(24)) else { continue };
        let Some(c) = campos(g(32), pe.u16(t + 40).unwrap_or(0) as usize) else { continue };
        m.structs.insert(n, Molde { mae: Some(g(8)).filter(|f| *f != 0).and_then(nome_de), campos: c });
    }
    for (f, n) in &classes {
        // Classe: StaticClass, config, info, dependências, funções, campos, interfaces e as quantidades num número só.
        let Some(t) = pe.passa(*f, |t| dados(t) && pe.u64(t).is_some_and(|v| pe.codigo(v)) && pe.u64(t + 24).is_some_and(|v| v == 0 || dados(v))) else { continue };
        let k = pe.u32(t + 56).unwrap_or(0);
        let Some(c) = campos(pe.u64(t + 40).unwrap_or(0), (k >> 15 & 0x7ff) as usize) else { continue };
        let mae = if k & 15 > 0 { pe.u64(t + 24).and_then(|l| pe.u64(l)).and_then(|f| classes.get(&f).cloned()) } else { None };
        m.classes.insert(n.clone(), Molde { mae, campos: c });
    }
    if m.structs.len() < 100 || m.classes.len() < 100 { return Err("não achei a descrição dos campos no programa do jogo".into()); }
    Ok(m)
}
