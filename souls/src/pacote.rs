//! Os pacotes do Dark Souls II e do III: um índice cifrado em RSA (`bhd`) e os arquivos (`bdt`). Só leitura.
use crate::R;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use fromsoft_formats::bhd::{path_hash, unwrap_rsa_with};
use fromsoft_formats::{Binder, Game, Keys, dcx::Decoder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io, thread};

/// Ler numa posição, e abrir sem passar pela cópia que o sistema guarda na memória: cada sistema tem o seu jeito.
trait Le { fn le_em(&self, b: &mut [u8], onde: u64) -> io::Result<usize>; }
#[cfg(windows)]
impl Le for fs::File { fn le_em(&self, b: &mut [u8], onde: u64) -> io::Result<usize> { std::os::windows::fs::FileExt::seek_read(self, b, onde) } }
#[cfg(unix)]
impl Le for fs::File { fn le_em(&self, b: &mut [u8], onde: u64) -> io::Result<usize> { std::os::unix::fs::FileExt::read_at(self, b, onde) } }
/// FILE_FLAG_NO_BUFFERING: posição, tamanho e memória têm de ser múltiplos do setor.
#[cfg(windows)]
fn sem_copia(p: &Path) -> io::Result<fs::File> { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).custom_flags(0x2000_0000).open(p) }
/// O_DIRECT, com as mesmas exigências. Nem todo sistema de arquivos aceita: aí vale a leitura comum.
#[cfg(unix)]
fn sem_copia(p: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    const O_DIRECT: i32 = if cfg!(target_arch = "aarch64") { 0o200000 } else { 0o40000 };
    fs::OpenOptions::new().read(true).custom_flags(O_DIRECT).open(p).or_else(|_| fs::File::open(p))
}

struct Entrada { tam: usize, /** Sem o enchimento; 0 quando o índice não diz. */ util: usize, onde: u64, /** Chave e trechos cifrados. */ aes: Option<([u8; 16], Vec<(usize, usize)>)> }
#[derive(Default)]
pub struct Pacotes { bdt: Vec<(PathBuf, fs::File)>, onde: HashMap<u32, (usize, Entrada)> }

fn u32a(b: &[u8], o: usize) -> R<u32> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("índice cortado")?.try_into()?)) }
fn u64a(b: &[u8], o: usize) -> R<u64> { Ok(u64::from_le_bytes(b.get(o..o + 8).ok_or("índice cortado")?.try_into()?)) }
/// O índice, já sem o RSA. No III cada registro termina com o tamanho sem enchimento; no II, não.
fn indice(b: &[u8], com_util: bool) -> R<Vec<(u32, Entrada)>> {
    if b.get(..5) != Some(b"BHD5\xff") { return Err("não é um índice".into()); }
    let (n, t) = (u32a(b, 16)? as usize, u32a(b, 20)? as usize);
    let mut r = vec![];
    for k in 0..n { let (q, o) = (u32a(b, t + k * 8)? as usize, u32a(b, t + k * 8 + 4)? as usize); for i in 0..q {
        let e = o + i * if com_util { 40 } else { 32 };
        let a = u64a(b, e + 24)? as usize;
        let aes = if a == 0 { None } else {
            let l = (0..u32a(b, a + 16)? as usize).map(|i| Ok((u64a(b, a + 20 + i * 16)?, u64a(b, a + 28 + i * 16)?))).collect::<R<Vec<_>>>()?;
            Some((b[a..a + 16].try_into()?, l.into_iter().filter(|x| x.0 != u64::MAX && x.1 > x.0).map(|x| (x.0 as usize, x.1 as usize)).collect()))
        };
        r.push((u32a(b, e)?, Entrada { tam: u32a(b, e + 4)? as usize, util: if com_util { u64a(b, e + 32)? as usize } else { 0 }, onde: u64a(b, e + 8)?, aes }));
    } }
    Ok(r)
}
pub fn dec() -> Decoder<'static> { Decoder { oodle: None, max_output: 1 << 30 } }
impl Pacotes {
    /// Acrescenta um pacote. `pem` é a chave pública do índice dele.
    pub fn poe(&mut self, bhd: &Path, bdt: PathBuf, pem: &str, com_util: bool) -> R<()> {
        // A biblioteca só lê chaves de uma pasta, com os nomes do Sekiro: cada uma passa por ela como se fosse o Data1 dele. Uma pasta por processo: dois extratores rodam juntos.
        let temp = &std::env::temp_dir().join(format!("bittraker-souls-{}", std::process::id()));
        fs::create_dir_all(temp)?;
        fs::write(temp.join("Data1.pem"), pem)?;
        let k = Keys::from_folder(temp, Game::Sekiro, None); let _ = fs::remove_dir_all(temp);
        let k = k?; let (m, e) = k.get("Data1").ok_or("chave não lida")?;
        for (h, e) in indice(&unwrap_rsa_with(thread::available_parallelism()?, &fs::read(bhd)?, m, e)?, com_util).map_err(|e| format!("{}: {e}", bhd.display()))? { self.onde.insert(h, (self.bdt.len(), e)); }
        self.bdt.push((bdt.clone(), fs::File::open(bdt)?));
        Ok(())
    }
    pub fn tem(&self, p: &str) -> bool { self.onde.contains_key(&path_hash(p)) }
    fn acha(&self, p: &str) -> R<&(usize, Entrada)> { self.onde.get(&path_hash(p)).ok_or_else(|| format!("{p}: não existe").into()) }
    fn pronto(e: &Entrada, mut b: Vec<u8>) -> R<Vec<u8>> {
        if let Some((k, l)) = &e.aes {
            let c = aes::Aes128::new(k.into());
            for (i, f) in l { for q in b.get_mut(*i..*f).ok_or("trecho cifrado fora do arquivo")?.chunks_exact_mut(16) { c.decrypt_block(GenericArray::from_mut_slice(q)); } }
        }
        if e.util > 0 { b.truncate(e.util); }
        Ok(b)
    }
    /// O arquivo como está guardado, já decifrado.
    pub fn cru(&self, p: &str) -> R<Vec<u8>> {
        let (i, e) = self.acha(p)?;
        let mut b = vec![0; e.tam];
        let mut n = 0;
        while n < b.len() { match self.bdt[*i].1.le_em(&mut b[n..], e.onde + n as u64)? { 0 => break, k => n += k } }
        Self::pronto(e, b)
    }
    /// Lê um arquivo e o abre com `f`. Se não abrir, lê de novo direto do disco: em PC com memória ruim, a cópia que o Windows guarda dele pode
    /// estar estragada, e ela seria devolvida igual em toda tentativa.
    pub fn abre<T>(&self, p: &str, f: impl Fn(&[u8]) -> R<T>) -> R<T> {
        match f(&self.cru(p)?) { Ok(r) => Ok(r), Err(_) => f(&self.do_disco(p)?).map_err(|e| format!("{p}: {e}").into()) }
    }
    pub fn do_disco(&self, p: &str) -> R<Vec<u8>> {
        const SETOR: usize = 4096;
        let (i, e) = self.acha(p)?;
        let a = sem_copia(&self.bdt[*i].0)?;
        let sobra = e.onde as usize % SETOR;
        let quer = sobra + e.tam;
        let l = quer.next_multiple_of(SETOR);
        let mut m = vec![0u8; l + SETOR];
        let d = m.as_ptr().align_offset(SETOR);
        let mut n = 0;
        while n < quer { match a.le_em(&mut m[d + n..d + l], e.onde - sobra as u64 + n as u64)? { 0 => break, k => n += k } }
        Self::pronto(e, m[d + sobra..d + quer].to_vec())
    }
    pub fn ler(&self, p: &str) -> R<Vec<u8>> { self.abre(p, |b| Ok(dec().decode_if_dcx(b)?)) }
    pub fn binder(&self, p: &str) -> R<Binder> { self.abre(p, |b| Ok(Binder::read(&dec().decode_if_dcx(b)?, &dec())?)) }
}
