//! Os pacotes `.archive`: um índice de arquivos pelo hash do caminho, cada um em pedaços comprimidos com Oodle.
use crate::{fnv, u32le, u64le};
use memmap2::Mmap;
use std::collections::HashMap;
use std::path::Path;

#[cfg(windows)]
type Descomprime = unsafe extern "C" fn(*const u8, isize, *mut u8, isize, i32, i32, i32, *mut u8, isize, *mut u8, *mut u8, *mut u8, isize, i32) -> isize;
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" { fn LoadLibraryW(n: *const u16) -> *mut std::ffi::c_void; fn GetProcAddress(m: *mut std::ffi::c_void, n: *const u8) -> *mut std::ffi::c_void; }

/// A Oodle vem com o jogo.
#[cfg(windows)]
fn descompressor(jogo: &Path) -> Result<Descomprime, String> {
    use std::os::windows::ffi::OsStrExt;
    let dll: Vec<u16> = jogo.join("bin/x64/oo2ext_7_win64.dll").as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a DLL é a do próprio jogo e a assinatura é a pública da Oodle.
    unsafe {
        let m = LoadLibraryW(dll.as_ptr());
        let f = if m.is_null() { std::ptr::null_mut() } else { GetProcAddress(m, c"OodleLZ_Decompress".as_ptr().cast()) };
        if f.is_null() { return Err("não achei a biblioteca de descompressão do jogo".into()); }
        Ok(std::mem::transmute(f))
    }
}
/// Abre os dados de um bloco em `v` e diz quantos bytes saíram.
#[cfg(windows)]
fn descomprime(f: Descomprime, b: &[u8], v: &mut [u8]) -> Option<usize> {
    // SAFETY: os tamanhos são os dos próprios blocos, e a Oodle confere os limites.
    let n = unsafe { f(b.as_ptr(), b.len() as isize, v.as_mut_ptr(), v.len() as isize, 1, 0, 0, std::ptr::null_mut(), 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0, 3) };
    (n > 0).then_some(n as usize)
}
/// Fora do Windows a DLL do jogo não carrega: quem abre é o oozextract, em Rust.
#[cfg(not(windows))]
type Descomprime = ();
#[cfg(not(windows))]
fn descompressor(_: &Path) -> Result<Descomprime, String> { Ok(()) }
#[cfg(not(windows))]
fn descomprime(_: Descomprime, b: &[u8], v: &mut [u8]) -> Option<usize> { oozextract::Extractor::new().read_from_slice(b, v).ok().filter(|n| *n > 0) }

struct Pacote { m: Mmap, tab: usize, arquivos: usize, segmentos: usize }
#[derive(Clone, Copy)]
struct Onde { pacote: u16, item: u32 }
/// Todos os pacotes abertos. O último vence: a expansão troca arquivos do jogo base.
pub struct Loja { pacotes: Vec<Pacote>, onde: HashMap<u64, Onde>, oodle: Descomprime }

impl Loja {
    /// `quais` diz, pelo nome, que pacotes abrir.
    pub fn abrir(jogo: &Path, quais: impl Fn(&str) -> bool) -> Result<Loja, String> {
        let oodle = descompressor(jogo)?;
        let mut l = Loja { pacotes: vec![], onde: HashMap::new(), oodle };
        for pasta in ["archive/pc/content", "archive/pc/ep1"] {
            let mut v: Vec<_> = std::fs::read_dir(jogo.join(pasta)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "archive")).collect();
            v.sort();
            for p in v { if quais(&p.file_stem().unwrap_or_default().to_string_lossy()) { l.junta(&p)?; } }
        }
        if l.pacotes.is_empty() { return Err("não achei os arquivos do jogo".into()); }
        Ok(l)
    }
    fn junta(&mut self, p: &Path) -> Result<(), String> {
        let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
        // SAFETY: só leitura; o jogo não troca os pacotes enquanto o extrator roda.
        let m = unsafe { Mmap::map(&f) }.map_err(|e| e.to_string())?;
        if m.get(..4) != Some(b"RDAR") { return Err(format!("{} não é um pacote do jogo", p.display())); }
        let i = u64le(&m, 8) as usize;
        let (tab, arquivos, segmentos) = (i + 28, u32le(&m, i + 16) as usize, u32le(&m, i + 20) as usize);
        if m.len() < tab + arquivos * 56 + segmentos * 16 { return Err(format!("{} está incompleto", p.display())); }
        for k in 0..arquivos { self.onde.insert(u64le(&m, tab + k * 56), Onde { pacote: self.pacotes.len() as u16, item: k as u32 }); }
        self.pacotes.push(Pacote { m, tab, arquivos, segmentos });
        Ok(())
    }
    pub fn tem(&self, caminho: &str) -> bool { self.onde.contains_key(&fnv(caminho)) }
    pub fn hashes(&self) -> impl Iterator<Item = u64> + '_ { self.onde.keys().copied() }
    /// Tamanho do primeiro pedaço, já aberto.
    pub fn tamanho(&self, h: u64) -> Option<usize> { let (p, a, _) = self.faixa(h)?; Some(u32le(&p.m, p.tab + p.arquivos * 56 + a * 16 + 12) as usize) }
    fn faixa(&self, h: u64) -> Option<(&Pacote, usize, usize)> {
        let o = self.onde.get(&h)?;
        let p = &self.pacotes[o.pacote as usize];
        let e = p.tab + o.item as usize * 56;
        let (a, b) = (u32le(&p.m, e + 20) as usize, u32le(&p.m, e + 24) as usize);
        (a < b && b <= p.segmentos).then_some((p, a, b))
    }
    fn pedaco(&self, p: &Pacote, i: usize) -> Option<Vec<u8>> {
        let s = p.tab + p.arquivos * 56 + i * 16;
        let (o, z, t) = (u64le(&p.m, s) as usize, u32le(&p.m, s + 8) as usize, u32le(&p.m, s + 12) as usize);
        self.abre(p.m.get(o..o + z)?, t)
    }
    /// Abre um bloco `KARK`; o que não tem essa marca já está aberto.
    pub fn abre(&self, b: &[u8], tamanho: usize) -> Option<Vec<u8>> {
        if b.get(..4) != Some(b"KARK") { return Some(b.to_vec()); }
        let t = (u32le(b, 4) as usize).max(tamanho.min(1 << 30));
        let mut v = vec![0u8; t];
        let n = descomprime(self.oodle, &b[8..], &mut v)?;
        v.truncate(n);
        Some(v)
    }
    /// O arquivo pelo hash: o corpo e os blocos de dados que vêm depois dele.
    pub fn bruto(&self, h: u64) -> Option<(Vec<u8>, Vec<Bloco<'_>>)> {
        let (p, a, b) = self.faixa(h)?;
        Some((self.pedaco(p, a)?, (a + 1..b).map(|i| Bloco { l: self, p, i }).collect()))
    }
    pub fn recurso(&self, caminho: &str) -> Result<crate::Recurso<'_>, String> { self.por_hash(fnv(caminho)).ok_or_else(|| format!("não achei {caminho} no jogo")) }
    pub fn por_hash(&self, h: u64) -> Option<crate::Recurso<'_>> { let (c, b) = self.bruto(h)?; crate::Recurso::ler(c, b) }
}
/// Um bloco de dados, aberto só quando alguém pede.
pub struct Bloco<'a> { l: &'a Loja, p: &'a Pacote, i: usize }
impl Bloco<'_> { pub fn ler(&self) -> Option<Vec<u8>> { self.l.pedaco(self.p, self.i) } }
