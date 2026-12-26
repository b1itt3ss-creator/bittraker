//! Acesso aos arquivos do Dark Souls III instalado: só leitura. O executável esconde as chaves públicas dos índices, então elas vêm em `chaves\`.
use souls::pacote::Pacotes;
use std::path::{Path, PathBuf};

pub use souls::R;
const CHAVES: [(&str, &str); 7] = [("Data1", include_str!("../chaves/Data1.pem")), ("Data2", include_str!("../chaves/Data2.pem")), ("Data3", include_str!("../chaves/Data3.pem")), ("Data4", include_str!("../chaves/Data4.pem")), ("Data5", include_str!("../chaves/Data5.pem")), ("DLC1", include_str!("../chaves/DLC1.pem")), ("DLC2", include_str!("../chaves/DLC2.pem"))];

pub struct Jogo { pub pasta: PathBuf, p: Pacotes }
impl std::ops::Deref for Jogo { type Target = Pacotes; fn deref(&self) -> &Pacotes { &self.p } }
impl Jogo {
    pub fn abrir(pasta: &Path) -> R<Self> {
        let mut p = Pacotes::default();
        for (n, pem) in CHAVES {
            let f = pasta.join(format!("{n}.bhd"));
            // As expansões podem faltar.
            if !f.exists() && n.starts_with("DLC") { continue; }
            p.poe(&f, pasta.join(format!("{n}.bdt")), pem, true)?;
        }
        Ok(Jogo { pasta: pasta.into(), p })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Com o jogo instalado: a leitura direta do disco devolve o mesmo que a comum, e é usada quando a comum não abre.
    #[test]
    #[ignore]
    fn direto_do_disco() {
        let j = Jogo::abrir(Path::new(&std::env::var("JOGO").unwrap())).unwrap();
        for p in ["/map/m39/m39_0003.tpfbdt", "/map/m50/m50_0000.tpfbdt", "/map/mapstudio/m40_00_00_00.msb.dcx"] {
            let certo = j.cru(p).unwrap();
            assert!(!certo.is_empty() && certo == j.do_disco(p).unwrap(), "{p}");
            let vez = std::cell::Cell::new(0);
            assert!(j.abre(p, |b| { vez.set(vez.get() + 1); if vez.get() == 1 { Err("estragado".into()) } else { Ok(b == certo) } }).unwrap());
        }
    }
}
