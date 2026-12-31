//! Acesso aos arquivos do jogo instalado. As chaves saem do próprio executável: nada do jogo acompanha este programa.
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use fromsoft_formats::{Archive, Binder, Game, Install, Keys, dcx::Decoder, fmg::Fmg, param::Param};
use primase_foundations::compress::oodle::{Oodle, Version};
use std::path::{Path, PathBuf};
use std::{collections::BTreeMap, fs};

pub type R<T> = Result<T, Box<dyn std::error::Error>>;

pub struct Jogo { pub pasta: PathBuf, pub arq: Archive, oodle: Oodle, chaves: Keys }

/// Cada chave RSA vem logo antes ou depois do nome do arquivo que ela abre ("Data1.bhd", em UTF-16).
fn chaves_rsa(exe: &[u8]) -> Vec<String> {
    let (ini, fim) = (b"-----BEGIN RSA PUBLIC KEY-----", b"-----END RSA PUBLIC KEY-----");
    let mut v = vec![];
    let mut p = 0;
    while let Some(i) = memchr(&exe[p..], ini) {
        let a = p + i;
        let Some(f) = memchr(&exe[a..], fim) else { break };
        if f < 1200 { v.push(String::from_utf8_lossy(&exe[a..a + f + fim.len()]).into_owned()); }
        p = a + f;
    }
    v
}
fn memchr(h: &[u8], n: &[u8]) -> Option<usize> {
    let mut p = 0;
    while let Some(i) = h[p..].iter().position(|&b| b == n[0]) {
        if h[p + i..].starts_with(n) { return Some(p + i); }
        p += i + 1;
    }
    None
}

/// A chave do regulation.bin é a sequência de 32 bytes do executável que transforma o começo dele num cabeçalho DCX.
fn chave_regulation(exe: &[u8], reg: &[u8]) -> Option<[u8; 32]> {
    let (iv, bloco) = (reg.get(..16)?, reg.get(16..32)?);
    exe.chunks_exact(8).enumerate().find_map(|(i, _)| {
        let k: [u8; 32] = exe.get(i * 8..i * 8 + 32)?.try_into().ok()?;
        if k.iter().filter(|&&b| b == 0).count() > 6 { return None; }
        let mut b = GenericArray::clone_from_slice(bloco);
        aes::Aes256::new(&k.into()).decrypt_block(&mut b);
        (0..4).all(|j| b[j] ^ iv[j] == b"DCX\0"[j]).then_some(k)
    })
}

impl Jogo {
    pub fn abrir(pasta: &Path, temp: &Path) -> R<Self> {
        let exe = fs::read(pasta.join("eldenring.exe"))?;
        let rsa = chaves_rsa(&exe);
        let reg = chave_regulation(&exe, &fs::read(pasta.join("regulation.bin"))?).ok_or("não achei a chave do regulation.bin")?;
        fs::create_dir_all(temp)?;
        fs::write(temp.join("regulation.key"), reg.iter().map(|b| format!("{b:02x}")).collect::<String>())?;
        // A ordem no executável pode mudar entre versões: vale a chave que abre o índice.
        for bhd in [pasta.to_path_buf(), pasta.join("sd")].iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|d| d.path()).filter(|f| f.extension().is_some_and(|e| e == "bhd")) {
            let (dados, nome) = (fs::read(&bhd)?, bhd.file_stem().unwrap().to_string_lossy().into_owned());
            let abre = |pem: &&String| {
                let k = temp.join("teste"); let _ = fs::create_dir_all(&k); let _ = fs::write(k.join("Data0.pem"), pem);
                Keys::from_folder(&k, Game::EldenRing, None).ok().and_then(|k| k.get("Data0").map(|(n, e)| fromsoft_formats::bhd::unwrap_rsa(&dados[..n.len()], n, e).is_ok_and(|b| b.starts_with(b"BHD5")))) == Some(true)
            };
            fs::write(temp.join(format!("{nome}.pem")), rsa.iter().find(abre).ok_or(format!("não achei a chave de {nome}.bhd"))?)?;
        }
        let chaves = Keys::from_folder(temp, Game::EldenRing, None)?;
        fs::remove_dir_all(temp)?;
        // Fora do Windows a DLL não carrega, e sem caminho vem o descompressor em Rust.
        let dll = pasta.join("oo2core_6_win64.dll");
        // SAFETY: a biblioteca é a que acompanha o jogo.
        let oodle = unsafe { Oodle::open(cfg!(windows).then_some(dll.as_path()), Version::V6) }?;
        let arq = Install::new(pasta, Game::EldenRing, chaves.clone()).open()?;
        Ok(Jogo { pasta: pasta.into(), arq, oodle, chaves })
    }
    pub fn dec(&self) -> Decoder<'_> { Decoder { oodle: Some(&self.oodle), max_output: 1 << 30 } }
    pub fn ler(&self, p: &str) -> R<Vec<u8>> { Ok(self.arq.read(p, &self.dec())?) }
    pub fn binder(&self, p: &str) -> R<Binder> { Ok(Binder::read(&self.ler(p)?, &self.dec())?) }
    pub fn params(&self) -> R<BTreeMap<String, Param>> {
        let inst = Install::new(&self.pasta, Game::EldenRing, self.chaves.clone());
        let b = fromsoft_formats::game_params::param_binder(&inst, &self.arq, &self.dec())?;
        Ok(b.files.iter().filter_map(|f| {
            let n = f.name.as_ref()?.rsplit(['\\', '/']).next()?.strip_suffix(".param")?.to_string();
            Some((n, Param::read(&f.bytes).ok()?))
        }).collect())
    }
    /// Todos os textos de um idioma: arquivo → id → texto. A DLC tem arquivos com sufixo próprio.
    pub fn textos(&self, idioma: &str) -> R<BTreeMap<String, BTreeMap<i32, String>>> {
        let mut out: BTreeMap<String, BTreeMap<i32, String>> = BTreeMap::new();
        for b in ["item", "menu", "item_dlc01", "menu_dlc01", "item_dlc02", "menu_dlc02"] {
            let Ok(b) = self.binder(&format!("/msg/{idioma}/{b}.msgbnd.dcx")) else { continue };
            for f in &b.files {
                let Some(n) = f.name.as_ref().and_then(|n| n.rsplit(['\\', '/']).next()) else { continue };
                let n = n.trim_end_matches(".fmg").trim_end_matches("_dlc01").trim_end_matches("_dlc02");
                out.entry(n.into()).or_default().extend(Fmg::read(&f.bytes)?.entries.into_iter().filter(|(_, t)| !matches!(t.trim(), "" | "DLC dummy" | "[ERROR]" | "%null%")));
            }
        }
        Ok(out)
    }
}
/// Grava num temporário, força a ida ao disco e só então troca: uma queda de luz não deixa arquivo pela metade.
pub fn gravar(p: &Path, b: &[u8]) -> R<()> {
    use std::io::Write;
    let t = p.with_extension("tmp"); let mut f = fs::File::create(&t)?; f.write_all(b)?; f.sync_all()?; drop(f);
    Ok(fs::rename(t, p)?)
}
