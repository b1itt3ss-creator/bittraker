//! Os contêineres do jogo: utoc/ucas (pacotes) e pak (textos e configurações).
use crate::{Le, Res};
use memmap2::Mmap;
use std::collections::HashMap;
use std::path::Path;

fn mapa(f: &Path) -> Res<Mmap> { std::fs::File::open(f).and_then(|a| unsafe { Mmap::map(&a) }).map_err(|e| format!("{}: {e}", f.display())) }

pub struct Loja { toc: Mmap, cas: Mmap, lugares: usize, blocos: usize, bloco: usize, /** Caminho sem extensão, em minúsculas -> (pacote, dados soltos). */ pub nomes: HashMap<String, (u32, Option<u32>)>, /** Caminho sem extensão, como está escrito. */ pub escrito: HashMap<String, String> }
impl Loja {
    pub fn abrir(utoc: &Path) -> Res<Loja> {
        let (toc, cas) = (mapa(utoc)?, mapa(&utoc.with_extension("ucas"))?);
        let u = |o: usize| toc.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) as usize;
        if toc.get(..16) != Some(b"-==--==--==--==-") { return Err("índice de pacotes desconhecido".into()); }
        let (cab, n, nb, metodos, bloco, dir, sem, semente, flags) = (u(20), u(24), u(28), u(36), u(44), u(48), u(96), u(84), toc[80]);
        // Os jogos daqui vêm abertos. Se um dia vierem comprimidos ou cifrados, é melhor dizer do que mostrar lixo.
        if flags & 2 != 0 { return Err("os arquivos do jogo passaram a vir cifrados".into()); }
        let lugares = cab + n * 12;
        let blocos = lugares + n * 10 + semente * 4 + sem * 4;
        let mut o = blocos + nb * 12 + metodos * u(40);
        if flags & 4 != 0 { o += 4 + u(o) * 2 + nb * 20; }
        let mut l = Loja { lugares, blocos, bloco, nomes: HashMap::new(), escrito: HashMap::new(), cas, toc };
        if dir > 0 { l.indice(o)?; }
        Ok(l)
    }
    fn indice(&mut self, o: usize) -> Res<()> {
        let mut r = Le::em(&self.toc, o);
        r.texto()?;
        let tab = |r: &mut Le, k: usize| -> Res<Vec<[u32; 4]>> { let n = r.conta()?; (0..n).map(|_| { let mut v = [0; 4]; for x in &mut v[..k] { *x = r.u32()?; } Ok(v) }).collect() };
        let (pastas, arqs) = (tab(&mut r, 4)?, tab(&mut r, 3)?);
        let n = r.conta()?;
        let nomes = (0..n).map(|_| r.texto()).collect::<Res<Vec<_>>>()?;
        const FIM: u32 = u32::MAX;
        let mut pilha = vec![(0u32, String::new())];
        while let Some((d, pai)) = pilha.pop() {
            let [nome, filha, irma, mut a] = *pastas.get(d as usize).ok_or("índice cortado")?;
            let aqui = if nome == FIM { pai.clone() } else { format!("{pai}{}/", nomes[nome as usize]) };
            while a != FIM {
                let [nome, prox, chunk, _] = *arqs.get(a as usize).ok_or("índice cortado")?;
                let c = format!("{aqui}{}", nomes[nome as usize]);
                if let Some((sem, ext)) = c.rsplit_once('.') {
                    let e = self.nomes.entry(sem.to_lowercase()).or_insert((FIM, None));
                    match ext { "uasset" | "umap" => { e.0 = chunk; self.escrito.insert(sem.to_lowercase(), sem.to_string()); } "ubulk" => e.1 = Some(chunk), _ => {} }
                }
                a = prox;
            }
            if irma != FIM { pilha.push((irma, pai)); }
            if filha != FIM { pilha.push((filha, aqui)); }
        }
        Ok(())
    }
    /// Um pedaço inteiro. Os blocos sem compressão costumam estar em seguida no arquivo, mas isso não é garantido.
    pub fn chunk(&self, i: u32) -> Res<Vec<u8>> {
        let b = self.toc.get(self.lugares + i as usize * 10..self.lugares + i as usize * 10 + 10).ok_or("pedaço inexistente")?;
        let be = |b: &[u8]| b.iter().fold(0usize, |a, x| a << 8 | *x as usize);
        let (de, n) = (be(&b[..5]), be(&b[5..]));
        let mut v = Vec::with_capacity(n);
        if n == 0 { return Ok(v); }
        for k in de / self.bloco..=(de + n - 1) / self.bloco {
            let e = self.toc.get(self.blocos + k * 12..self.blocos + k * 12 + 12).ok_or("bloco inexistente")?;
            let le = |b: &[u8]| b.iter().rev().fold(0usize, |a, x| a << 8 | *x as usize);
            let (o, t) = (le(&e[..5]), le(&e[5..8]));
            if e[11] != 0 { return Err("os arquivos do jogo passaram a vir comprimidos".into()); }
            let x = self.cas.get(o..o + t).ok_or("arquivo de dados cortado")?;
            let (a, f) = ((k * self.bloco).max(de) - k * self.bloco, ((k + 1) * self.bloco).min(de + n) - k * self.bloco);
            v.extend_from_slice(x.get(a..f).ok_or("bloco menor que o esperado")?);
        }
        Ok(v)
    }
}

/// O pak antigo: aqui só guarda textos, configurações e imagens de abertura.
pub struct Pak { m: Mmap, pub arqs: HashMap<String, (usize, usize)> }
impl Pak {
    pub fn abrir(f: &Path) -> Res<Pak> {
        let m = mapa(f)?;
        let p = m.len().checked_sub(221).ok_or("pak curto")?;
        let mut r = Le::em(&m, p + 16);
        let cifra = r.u8()?;
        if r.u32()? != 0x5A6F_12E1 { return Err("pak desconhecido".into()); }
        if cifra != 0 || r.u32()? != 11 { return Err("pak cifrado ou de outra versão".into()); }
        let (o, _) = (r.u64()? as usize, r.u64()?);
        let mut r = Le::em(&m, o);
        let base = r.texto()?.replace("../../../", "");
        r.u32()?; r.u64()?;
        if r.u32()? != 0 { r.pega(36)?; }
        if r.u32()? == 0 { return Err("pak sem índice de pastas".into()); }
        let dir = r.u64()? as usize;
        r.pega(28)?;
        let n = r.conta()?;
        let cod = r.pega(n)?;
        let mut d = Le::em(&m, dir);
        let mut arqs = HashMap::new();
        for _ in 0..d.conta()? {
            let pasta = d.texto()?;
            for _ in 0..d.conta()? {
                let (nome, i) = (d.texto()?, d.i32()?);
                if i < 0 { continue; }
                let mut e = Le::em(cod, i as usize);
                let b = e.u32()?;
                if b & 0x3f == 0x3f { e.u32()?; }
                let um = |e: &mut Le, curto: bool| if curto { e.u32().map(|v| v as usize) } else { e.u64().map(|v| v as usize) };
                let (lugar, tam) = (um(&mut e, b >> 31 & 1 == 1)?, um(&mut e, b >> 30 & 1 == 1)?);
                // Só os guardados sem compressão; o cabeçalho repetido antes dos dados tem 53 bytes.
                if b >> 23 & 0x3f == 0 { arqs.insert(format!("{base}{}{nome}", pasta.trim_start_matches('/')), (lugar + 53, tam)); }
            }
        }
        Ok(Pak { m, arqs })
    }
    pub fn ler(&self, nome: &str) -> Option<&[u8]> { let (o, n) = *self.arqs.get(nome)?; self.m.get(o..o + n) }
}

/// Textos traduzidos (.locres): (grupo, chave) -> texto.
pub fn locres(b: &[u8]) -> Res<HashMap<(String, String), String>> {
    let mut r = Le::novo(b);
    r.pega(16)?;
    let v = r.u8()?;
    if v < 1 { return Err("textos em formato antigo".into()); }
    let o = r.u64()? as usize;
    let mut s = Le::em(b, o);
    let n = s.conta()?;
    let textos = (0..n).map(|_| { let t = s.texto()?; if v >= 2 { s.i32()?; } Ok(t) }).collect::<Res<Vec<_>>>()?;
    if v >= 2 { r.u32()?; }
    let mut m = HashMap::new();
    for _ in 0..r.u32()? {
        if v >= 2 { r.u32()?; }
        let g = r.texto()?;
        for _ in 0..r.u32()? {
            if v >= 2 { r.u32()?; }
            let k = r.texto()?;
            r.u32()?;
            let i = r.i32()? as usize;
            if let Some(t) = textos.get(i) { m.insert((g.clone(), k), t.clone()); }
        }
    }
    Ok(m)
}
