//! Pacote `.pak` e save `.lsv` (LSPK, versão 18).
use crate::{abre, u16_, u32_, u64_};
use memmap2::Mmap;
use std::{collections::BTreeMap, fs::File, path::{Path, PathBuf}, sync::OnceLock};

struct Item { onde: u64, parte: u8, metodo: u8, disco: u32, cheio: u32 }
pub struct Pak { caminho: PathBuf, itens: BTreeMap<String, Item>, partes: Vec<OnceLock<Option<Mmap>>> }

fn mapa(p: &Path) -> Option<Mmap> { unsafe { Mmap::map(&File::open(p).ok()?).ok() } }

impl Pak {
    pub fn abrir(p: &Path) -> Option<Pak> {
        let m = mapa(p)?;
        if m.get(..4)? != b"LSPK" || u32_(&m, 4)? != 18 { return None; }
        let (lista, partes) = (u64_(&m, 8)? as usize, u16_(&m, 38)?.max(1));
        let (n, disco) = (u32_(&m, lista)? as usize, u32_(&m, lista + 4)? as usize);
        let t = abre(m.get(lista + 8..lista + 8 + disco)?, n * 272, 2, false)?;
        let itens = t.chunks_exact(272).filter_map(|e| {
            let nome = &e[..e[..256].iter().position(|c| *c == 0).unwrap_or(256)];
            let i = Item { onde: u32_(e, 256)? as u64 | (u16_(e, 260)? as u64) << 32, parte: e[262], metodo: e[263] & 15, disco: u32_(e, 264)?, cheio: u32_(e, 268)? };
            Some((String::from_utf8_lossy(nome).into_owned(), i))
        }).collect();
        let v: Vec<_> = (0..partes).map(|_| OnceLock::new()).collect();
        let _ = v[0].set(Some(m));
        Some(Pak { caminho: p.into(), itens, partes: v })
    }
    pub fn nomes(&self) -> impl Iterator<Item = &str> { self.itens.keys().map(String::as_str) }
    pub fn tamanho(&self, nome: &str) -> Option<u32> { self.itens.get(nome).map(|i| if i.metodo == 0 { i.disco } else { i.cheio }) }
    pub fn ler(&self, nome: &str) -> Option<Vec<u8>> {
        let i = self.itens.get(nome)?;
        let m = self.partes.get(i.parte as usize)?.get_or_init(|| {
            let n = self.caminho.file_stem()?.to_string_lossy();
            mapa(&self.caminho.with_file_name(format!("{n}_{}.pak", i.parte)))
        }).as_ref()?;
        abre(m.get(i.onde as usize..i.onde as usize + i.disco as usize)?, i.cheio as usize, i.metodo, false)
    }
}
