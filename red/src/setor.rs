//! Setores do mundo: o que existe em cada pedaço do mapa e onde.
use crate::{Loja, Recurso, V, f32le, fnv, u16le, u32le, u64le};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};

pub const BLOCOS: [&str; 2] = ["base\\worlds\\03_night_city\\_compiled\\default\\blocks\\all.streamingblock", "base\\worlds\\03_night_city\\_compiled\\default\\ep1\\blocks\\all.streamingblock"];
/// Um nó posto no mundo. `no` é o objeto do arquivo que o descreve e `id` é o hash do endereço dele.
pub struct Posto { pub no: usize, pub id: u64, pub p: [f32; 3], pub q: [f32; 4] }
pub fn ler(r: &Recurso) -> Option<Vec<Posto>> {
    let z = r.resto(0);
    if z.len() < 17 { return None; }
    let d = r.blocos.get(((u32le(z, 8) & 0x7fff_ffff) as usize).checked_sub(1)?)?.ler()?;
    let mut p = 12;
    let n = crate::save::conta(z, &mut p)?;
    if p + n * 4 > z.len() { return None; }
    Some(d.chunks_exact(144).filter_map(|c| { let i = u16le(c, 112) as usize; if i >= n { return None; } Some(Posto { no: (u32le(z, p + i * 4) as usize).checked_sub(1)?, id: u64le(c, 88), p: [f32le(c, 0), f32le(c, 4), f32le(c, 8)], q: [f32le(c, 16), f32le(c, 20), f32le(c, 24), f32le(c, 28)] }) }).collect())
}
/// Passa por todos os setores com todos os núcleos. `f` recebe o caminho, o recurso e os nós.
pub fn todos<T: Send>(l: &Loja, f: impl Fn(&str, &Recurso, &[Posto], &mut Vec<T>) + Sync) -> Vec<T> {
    let s: Vec<String> = BLOCOS.iter().filter_map(|b| l.recurso(b).ok()).flat_map(|r| r.importa().iter().map(|x| x.to_string()).collect::<Vec<_>>()).collect();
    let (i, m) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|e| for _ in 0..n { e.spawn(|| {
        let mut v = vec![];
        loop { let k = i.fetch_add(1, Relaxed); let Some(c) = s.get(k) else { break }; if let Some(r) = l.por_hash(fnv(c)) { if let Some(p) = ler(&r) { let mut w = vec![]; f(c, &r, &p, &mut w); if !w.is_empty() { v.push((k, w)); } } } }
        m.lock().unwrap().extend(v);
    }); });
    // A ordem não pode depender de qual núcleo acabou antes.
    let mut v = m.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().flat_map(|x| x.1).collect()
}
/// Os valores próprios de uma entidade posta no mundo.
pub fn proprios(r: &Recurso, no: &V) -> Vec<V> {
    let i = r.segue(no.g("instanceData"));
    let Some(b) = r.bloco(i.g("buffer")) else { return vec![] };
    let Some(p) = crate::pacote::Pacote::ler(&b) else { return vec![] };
    (0..p.quantos()).map(|k| p.obj(k)).collect()
}
