//! Um pacote (.uasset ou .umap) no formato dos contêineres: nomes, o que ele usa de fora e os objetos de dentro.
use crate::exe::{Campo, Molde, Moldes, Tipo};
use crate::loja::Loja;
use crate::{Le, Res, props};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Para onde um objeto aponta.
#[derive(Clone, Debug, PartialEq)]
pub enum Alvo { Nada, /** Um objeto deste pacote. */ Aqui(usize), /** Classe ou objeto do programa. */ Nativo(String), /** Outro pacote e o código do objeto nele. */ Fora(String, u64) }
#[derive(Clone, Debug)]
pub struct Objeto { pub nome: String, pub dono: Alvo, pub classe: Alvo, pub mae: Alvo, pub molde: Alvo, pub publico: u64, pub sinais: u32, de: usize, tam: usize }
pub struct Pacote { pub nome: String, pub b: Vec<u8>, pub nomes: Vec<String>, pub fora: Vec<Alvo>, pub objetos: Vec<Objeto>, /** Dados soltos: lugar, tamanho e sinais. */ pub soltos: Vec<(usize, usize, u32)>, /** Onde os dados dos objetos começam. */ pub cab: usize }

fn nomes(r: &mut Le) -> Res<Vec<String>> {
    let n = r.conta()?;
    if n == 0 { return Ok(vec![]); }
    r.pega(12 + n * 8)?;
    let t: Vec<(bool, usize)> = r.pega(n * 2)?.chunks(2).map(|c| (c[0] & 0x80 != 0, ((c[0] & 0x7f) as usize) << 8 | c[1] as usize)).collect();
    t.into_iter().map(|(largo, n)| Ok(if largo { if r.i % 2 == 1 { r.pega(1)?; } String::from_utf16_lossy(&r.pega(n * 2)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(r.pega(n)?).into_owned() })).collect()
}
/// Só a lista de nomes de um pacote.
pub fn nomes_de(b: &[u8]) -> Res<Vec<String>> { nomes(&mut Le::em(b, 52)) }
fn com_numero(nomes: &[String], i: u32, n: u32) -> Res<String> { let s = nomes.get((i & 0x3fff_ffff) as usize).ok_or("nome inexistente")?; Ok(if n == 0 { s.clone() } else { format!("{s}_{}", n - 1) }) }

impl Pacote {
    fn abrir(nome: &str, b: Vec<u8>, nativos: &HashMap<u64, String>) -> Res<Pacote> {
        let mut r = Le::novo(&b);
        if r.u32()? != 0 { return Err("pacote de outra versão".into()); }
        let cab = r.u32()? as usize;
        r.pega(16)?;
        let o = (0..7).map(|_| r.u32().map(|v| v as usize)).collect::<Res<Vec<_>>>()?;
        let (codigos, importa, exporta, fim, pacotes) = (o[0], o[1], o[2], o[3], o[6]);
        let ns = nomes(&mut r)?;
        let p = r.u64()? as usize; r.pega(p)?;
        let n = r.u64()? as usize / 32;
        let soltos = (0..n).map(|_| { let (o, _, t, f, _) = (r.u64()?, r.u64()?, r.u64()?, r.u32()?, r.u32()?); Ok((o as usize, t as usize, f)) }).collect::<Res<_>>()?;
        let mut r = Le::em(&b, pacotes);
        let mut pk = nomes(&mut r)?;
        for p in &mut pk { let k = r.i32()?; if k > 0 { *p = format!("{p}_{}", k - 1); } }
        let cod: Vec<u64> = b[codigos..importa].chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
        let alvo = |v: u64| match v >> 62 {
            0 => Alvo::Aqui(v as usize),
            1 => Alvo::Nativo(nativos.get(&v).cloned().unwrap_or_default()),
            2 => { let v = v & (1 << 62) - 1; Alvo::Fora(pk.get((v >> 32) as usize).cloned().unwrap_or_default(), cod.get(v as u32 as usize).copied().unwrap_or(0)) }
            _ => Alvo::Nada,
        };
        let fora = b[importa..exporta].chunks_exact(8).map(|c| alvo(u64::from_le_bytes(c.try_into().unwrap()))).collect();
        let mut r = Le::em(&b, exporta);
        let objetos = (0..(fim - exporta) / 72).map(|_| {
            let (de, tam, i, k) = (r.u64()? as usize, r.u64()? as usize, r.u32()?, r.u32()?);
            let nome = com_numero(&ns, i, k)?;
            let (dono, classe, mae, molde) = (alvo(r.u64()?), alvo(r.u64()?), alvo(r.u64()?), alvo(r.u64()?));
            let (publico, sinais) = (r.u64()?, r.u32()?); r.u32()?;
            Ok(Objeto { nome, dono, classe, mae, molde, publico, sinais, de, tam })
        }).collect::<Res<Vec<_>>>()?;
        Ok(Pacote { nome: nome.into(), nomes: ns, fora, objetos, soltos, cab, b })
    }
    pub fn dados(&self, i: usize) -> Res<Le<'_>> { let o = &self.objetos[i]; self.b.get(self.cab + o.de..self.cab + o.de + o.tam).map(Le::novo).ok_or_else(|| "objeto cortado".into()) }
    pub fn fname(&self, r: &mut Le) -> Res<String> { let (i, n) = (r.u32()?, r.u32()?); com_numero(&self.nomes, i, n) }
    /// O alvo de um índice gravado nos dados: positivo é daqui, negativo é de fora.
    pub fn alvo(&self, i: i32) -> Alvo { match i { 0 => Alvo::Nada, 1.. => Alvo::Aqui(i as usize - 1), _ => self.fora.get((-(i as i64) - 1) as usize).cloned().unwrap_or(Alvo::Nada) } }
}

/// O jogo aberto: contêiner, nomes dos campos e os moldes das classes feitas no editor, lidos conforme aparecem.
pub struct Jogo { pub loja: Loja, pub moldes: Moldes, nativos: HashMap<u64, String>, /** Pasta do conteúdo do projeto. */ raiz: String, pacotes: RefCell<HashMap<String, Option<Rc<Pacote>>>>, feitos: RefCell<HashMap<String, Option<Rc<Molde>>>> }
impl Jogo {
    /// `pasta`: a do projeto, com `Content` e `Binaries`.
    pub fn abrir(pasta: &std::path::Path, exe: &std::path::Path) -> Res<Jogo> {
        let paks = pasta.join("Content/Paks");
        let loja = Loja::abrir(&paks.join("pakchunk0-Windows.utoc"))?;
        let g = Loja::abrir(&paks.join("global.utoc"))?.chunk(0)?;
        let mut r = Le::novo(&g);
        let ns = nomes(&mut r)?;
        let n = r.conta()?;
        let mut l = HashMap::new();
        for _ in 0..n { let (i, k, id, dono, _) = (r.u32()?, r.u32()?, r.u64()?, r.u64()?, r.u64()?); l.insert(id, (com_numero(&ns, i, k)?, dono)); }
        Ok(Jogo { loja, moldes: crate::exe::ler(exe)?, nativos: l.into_iter().map(|(k, v)| (k, v.0)).collect(), raiz: pasta.file_name().unwrap_or_default().to_string_lossy().into_owned(), pacotes: Default::default(), feitos: Default::default() })
    }
    /// O caminho no contêiner de um nome como `/Game/Maps/Facility`.
    pub fn caminho(&self, nome: &str) -> String {
        let n = nome.split('.').next().unwrap_or("");
        let c = if let Some(r) = n.strip_prefix("/Game/") { format!("{}/Content/{r}", self.raiz) } else if let Some(r) = n.strip_prefix("/Engine/") { format!("Engine/Content/{r}") } else { n.trim_start_matches('/').to_string() };
        c.to_lowercase()
    }
    pub fn pacote(&self, nome: &str) -> Option<Rc<Pacote>> {
        let c = self.caminho(nome);
        if let Some(p) = self.pacotes.borrow().get(&c) { return p.clone(); }
        let p = self.loja.nomes.get(&c).filter(|l| l.0 != u32::MAX).and_then(|l| self.loja.chunk(l.0).ok()).and_then(|b| Pacote::abrir(nome.split('.').next().unwrap_or(""), b, &self.nativos).ok()).map(Rc::new);
        self.pacotes.borrow_mut().insert(c, p.clone()); p
    }
    /// Larga os pacotes grandes já usados.
    pub fn esquece(&self, nome: &str) { self.pacotes.borrow_mut().remove(&self.caminho(nome)); }
    /// Larga todos os pacotes guardados; os moldes ficam.
    pub fn limpa(&self) { self.pacotes.borrow_mut().clear(); }
    pub fn soltos(&self, nome: &str) -> Option<Vec<u8>> { self.loja.chunk(self.loja.nomes.get(&self.caminho(nome))?.1?).ok() }
    /// O nome de um alvo: o do programa, ou `pacote.objeto` dos feitos no editor.
    pub fn nome(&self, p: &Pacote, a: &Alvo) -> String {
        match a {
            Alvo::Nada => String::new(), Alvo::Nativo(n) => n.clone(), Alvo::Aqui(i) => format!("{}.{}", p.nome, p.objetos.get(*i).map_or("", |o| &o.nome)),
            Alvo::Fora(q, h) => match self.pacote(q).and_then(|x| x.objetos.iter().find(|o| o.publico == *h).map(|o| o.nome.clone())) { Some(n) => format!("{q}.{n}"), None => q.clone() },
        }
    }
    /// O molde de uma classe ou estrutura, pelo nome que `nome` devolve.
    pub fn molde(&self, nome: &str) -> Option<Rc<Molde>> {
        if let Some(m) = self.feitos.borrow().get(nome) { return m.clone(); }
        let m = if nome.contains('/') { self.molde_feito(nome) } else { self.moldes.structs.get(nome).or_else(|| self.moldes.classes.get(nome)).cloned() }.map(Rc::new);
        self.feitos.borrow_mut().insert(nome.into(), m.clone()); m
    }
    fn molde_feito(&self, nome: &str) -> Option<Molde> {
        let (pk, ob) = nome.split_once('.')?;
        let p = self.pacote(pk)?;
        let i = p.objetos.iter().position(|o| o.nome == ob)?;
        let mut r = p.dados(i).ok()?;
        // Uma classe também é um objeto: primeiro as propriedades dela, depois a mãe, as funções e os campos.
        props::objeto(self, &p, &mut r, &self.nome(&p, &p.objetos[i].classe)).ok()?;
        self.campos(&p, &mut r).ok()
    }
    fn campos(&self, p: &Pacote, r: &mut Le) -> Res<Molde> {
        if r.u32()? != 0 { r.pega(16)?; }
        let mae = Some(self.nome(p, &p.alvo(r.i32()?))).filter(|n| !n.is_empty());
        let n = r.conta()?; r.pega(n * 4)?;
        let n = r.conta()?;
        let campos = (0..n).map(|_| self.campo(p, r)).collect::<Res<_>>()?;
        Ok(Molde { mae, campos })
    }
    fn campo(&self, p: &Pacote, r: &mut Le) -> Res<Campo> {
        let t = p.fname(r)?;
        let nome = p.fname(r)?;
        r.u32()?;
        let dim = r.i32()? as u16;
        r.pega(4 + 8 + 2 + 8 + 1)?;
        let dentro = |r: &mut Le| self.campo(p, r).map(|c| Box::new(c.tipo));
        let tipo = match t.trim_end_matches("Property") {
            "Bool" => { r.pega(6)?; Tipo::Bool } "Int8" => Tipo::I8, "Int16" => Tipo::I16, "Int" => Tipo::I32, "Int64" => Tipo::I64, "UInt16" => Tipo::U16, "UInt32" => Tipo::U32, "UInt64" => Tipo::U64, "Float" => Tipo::F32, "Double" => Tipo::F64,
            "Name" => Tipo::Nome, "Str" => Tipo::Texto, "Text" => Tipo::Rotulo,
            "Object" => { r.i32()?; Tipo::Objeto } "WeakObject" => { r.i32()?; Tipo::Fraco } "LazyObject" => { r.i32()?; Tipo::Preguicoso } "SoftObject" => { r.i32()?; Tipo::Suave } "Class" => { r.pega(8)?; Tipo::Classe } "SoftClass" => { r.pega(8)?; Tipo::Suave } "Interface" => { r.i32()?; Tipo::Interface }
            "Delegate" => { r.i32()?; Tipo::Delega } "MulticastDelegate" | "MulticastInlineDelegate" | "MulticastSparseDelegate" => { r.i32()?; Tipo::Multi } "FieldPath" => { p.fname(r)?; Tipo::Caminho }
            "Byte" => { let e = p.alvo(r.i32()?); if e == Alvo::Nada { Tipo::U8 } else { Tipo::Enum(self.nome(p, &e), Box::new(Tipo::U8)) } }
            "Enum" => { let e = self.nome(p, &p.alvo(r.i32()?)); Tipo::Enum(e, dentro(r)?) }
            "Struct" => Tipo::Struct(self.nome(p, &p.alvo(r.i32()?))),
            "Array" => Tipo::Lista(dentro(r)?), "Set" => Tipo::Conjunto(dentro(r)?), "Map" => { let k = dentro(r)?; Tipo::Mapa(k, dentro(r)?) } "Optional" => Tipo::Opcional(dentro(r)?),
            t => return Err(format!("campo de tipo desconhecido: {t}")),
        };
        Ok(Campo { nome, tipo, dim })
    }
    /// Os valores de um objeto e o que sobra depois deles (cada classe guarda o seu ali).
    pub fn valores<'a>(&self, p: &'a Pacote, i: usize) -> Res<(Map<String, Value>, Le<'a>)> {
        let mut r = p.dados(i)?;
        let v = props::objeto(self, p, &mut r, &self.nome(p, &p.objetos[i].classe))?;
        Ok((v, r))
    }
    /// Os valores de um objeto somados aos do modelo dele: o que o objeto não muda não vem gravado nele.
    pub fn completo(&self, p: &Pacote, i: usize) -> Map<String, Value> {
        let mut v = match &p.objetos[i].molde {
            Alvo::Aqui(k) if *k != i => self.completo(p, *k),
            Alvo::Fora(q, h) => self.pacote(q).and_then(|x| { let k = x.objetos.iter().position(|o| o.publico == *h)?; Some(self.fora_daqui(&x, self.completo(&x, k))) }).unwrap_or_default(),
            _ => Map::new(),
        };
        if let Ok((m, _)) = self.valores(p, i) { v.extend(m); }
        v
    }
    /// `@número` só vale dentro do pacote: ao sair dele, leva o nome do pacote junto.
    fn fora_daqui(&self, p: &Pacote, m: Map<String, Value>) -> Map<String, Value> { m.into_iter().map(|(k, v)| (k, match v { Value::String(s) if s.starts_with('@') => Value::String(format!("{}{s}", p.nome)), v => v })).collect() }
    /// Dados grandes de um objeto (imagem, malha): vêm junto dele ou no arquivo de dados soltos.
    pub fn grande<'a>(&self, p: &Pacote, r: &mut Le<'a>) -> Res<std::borrow::Cow<'a, [u8]>> {
        let i = r.i32()?;
        let (de, tam, f) = *p.soltos.get(i as usize).ok_or("dados soltos que não existem")?;
        if f & 0x40 != 0 || tam == 0 { return Ok(r.pega(tam)?.into()); }
        let b = self.soltos(&p.nome).ok_or("sem o arquivo de dados soltos")?;
        Ok(b.get(de..de + tam).ok_or("dados soltos cortados")?.to_vec().into())
    }
    /// As linhas de uma tabela de dados.
    pub fn tabela(&self, nome: &str) -> Res<Vec<(String, Value)>> {
        let p = self.pacote(nome).ok_or_else(|| format!("tabela {nome} não existe"))?;
        let i = p.objetos.iter().position(|o| matches!(&o.classe, Alvo::Nativo(c) if c == "DataTable" || c == "CompositeDataTable")).ok_or("não é uma tabela")?;
        let (v, mut r) = self.valores(&p, i)?;
        if r.u32()? != 0 { r.pega(16)?; }
        let st = v.get("RowStruct").and_then(|s| s.as_str()).ok_or("tabela sem estrutura")?.trim_start_matches('@').to_string();
        let n = r.conta()?;
        (0..n).map(|k| { let c = p.fname(&mut r)?; props::campos(self, &p, &mut r, &st).map(|v| (c.clone(), Value::Object(v))).map_err(|e| format!("{nome}, linha {k} ({c}): {e}")) }).collect()
    }
}
