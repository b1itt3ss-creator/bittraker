//! Acesso aos arquivos do Dark Souls Remastered instalado: vêm soltos na pasta, só leitura.
use fromsoft_formats::fmg::Fmg;
use souls::pacote::dec;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;

pub use souls::R;
pub struct Jogo { pasta: PathBuf, /** O que há em cada pasta já vista: nome em minúsculas e o do disco. */ nomes: std::sync::Mutex<HashMap<PathBuf, HashMap<String, std::ffi::OsString>>> }
pub fn u32a(b: &[u8], o: usize) -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("arquivo cortado")?.try_into()?) as usize) }
pub fn texto(b: &[u8], o: usize) -> String { b.get(o..).unwrap_or_default().iter().take_while(|c| **c != 0).map(|c| *c as char).collect() }
/// Os arquivos de um pacote antigo (`BND3`) ou do par `BHF3` e dados: nome, sem a pasta, onde está e o tamanho.
fn lista(h: &[u8]) -> R<Vec<(String, usize, usize)>> {
    if !matches!(h.get(..4), Some(b"BND3" | b"BHF3")) { return Err("não é um pacote".into()); }
    // 0x74 e 0x54: número, nome e o tamanho sem compressão, que só o primeiro tem.
    let tam = match h[12] { 0x74 => 24, 0x54 | 0x70 => 20, f => return Err(format!("pacote do tipo {f:x}").into()) };
    (0..u32a(h, 16)?).map(|i| { let o = 32 + i * tam; let n = texto(h, u32a(h, o + 16)?); Ok((n.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase(), u32a(h, o + 8)?, u32a(h, o + 4)?)) }).collect()
}
fn tira(d: &[u8], l: Vec<(String, usize, usize)>, quer: impl Fn(&str) -> bool) -> R<Vec<(String, Vec<u8>)>> {
    l.into_iter().filter(|x| quer(&x.0)).map(|(n, o, t)| Ok((n, dec().decode_if_dcx(d.get(o..o + t).ok_or("pacote cortado")?)?))).collect()
}
impl Jogo {
    pub fn abrir(pasta: &Path) -> Self { Jogo { pasta: pasta.into(), nomes: Default::default() } }
    /// O jogo mistura maiúsculas e minúsculas nos nomes. O Windows não liga; nos outros sistemas é preciso achar o nome do disco.
    fn onde(&self, p: &str) -> PathBuf {
        if cfg!(windows) { return self.pasta.join(p); }
        let mut nomes = self.nomes.lock().unwrap();
        p.split('/').fold(self.pasta.clone(), |d, n| {
            let l = nomes.entry(d.clone()).or_insert_with(|| fs::read_dir(&d).into_iter().flatten().flatten().map(|f| (f.file_name().to_string_lossy().to_lowercase(), f.file_name())).collect());
            d.join(l.get(&n.to_lowercase()).map_or(n.as_ref(), |n| n.as_os_str()))
        })
    }
    pub fn tem(&self, p: &str) -> bool { self.onde(p).exists() }
    pub fn cru(&self, p: &str) -> R<Vec<u8>> { fs::read(self.onde(p)).map_err(|e| format!("{p}: {e}").into()) }
    pub fn ler(&self, p: &str) -> R<Vec<u8>> { dec().decode_if_dcx(&self.cru(p)?).map_err(|e| format!("{p}: {e}").into()) }
    pub fn bnd(&self, p: &str) -> R<Vec<(String, Vec<u8>)>> { let b = self.ler(p)?; (|| tira(&b, lista(&b)?, |_| true))().map_err(|e| format!("{p}: {e}").into()) }
    /// Um par `…bhd`/`…bdt`: só os arquivos que interessam.
    pub fn par(&self, p: &str, quer: impl Fn(&str) -> bool) -> R<Vec<(String, Vec<u8>)>> { let h = self.ler(p)?; let d = self.cru(&p.replace("bhd", "bdt"))?; (|| tira(&d, lista(&h)?, quer))().map_err(|e| format!("{p}: {e}").into()) }
    /// Os parâmetros, em linhas: o número e os dados.
    pub fn params(&self) -> R<HashMap<String, Vec<(i32, Vec<u8>)>>> {
        self.bnd("param/GameParam/GameParam.parambnd.dcx")?.into_iter().map(|(n, b)| {
            let q = u16::from_le_bytes([b[10], b[11]]) as usize;
            let l = (0..q).map(|i| Ok((u32a(&b, 0x30 + i * 12)? as i32, u32a(&b, 0x34 + i * 12)?))).collect::<R<Vec<_>>>()?;
            // Os nomes vêm logo depois da última linha.
            let tam = if q > 1 { l[1].1 - l[0].1 } else { l.first().map_or(0, |x| (u32a(&b, 0).unwrap_or(0)).saturating_sub(x.1)) };
            Ok((n.trim_end_matches(".param").to_string(), l.into_iter().map(|(i, o)| Ok((i, b.get(o..o + tam).ok_or("parâmetro cortado")?.to_vec()))).collect::<R<_>>()?))
        }).collect()
    }
    /// Os textos de um pacote, por número de tabela: o mesmo em todos os idiomas.
    pub fn textos(&self, idioma: &str, a: &str) -> R<Vec<(String, HashMap<i32, String>)>> {
        let l = if idioma == "engus" { "ENGLISH" } else { "PORTUGUESE" };
        self.bnd(&format!("msg/{l}/{a}.msgbnd.dcx"))?.into_iter().map(|(n, b)| Ok((n, Fmg::read(&b)?.entries.into_iter().map(|(i, t)| (i, t.split_whitespace().collect::<Vec<_>>().join(" "))).filter(|e| !e.1.is_empty()).collect()))).collect()
    }
}
