//! Malhas fixas: vértices, triângulos e o material de cada trecho.
use crate::pacote::{Alvo, Jogo, Pacote};
use crate::{Le, Res};

#[derive(Default)]
pub struct Malha { pub v: Vec<[f32; 3]>, /** Coordenada da textura de cada vértice. */ pub uv: Vec<[f32; 2]>, /** Índice do material e os triângulos dele. */ pub partes: Vec<(usize, Vec<[u32; 3]>)>, pub materiais: Vec<String> }

/// Uma lista gravada de uma vez: tamanho de cada item, quantos e os dados.
fn lista<'a>(r: &mut Le<'a>) -> Res<(usize, &'a [u8])> { let (t, n) = (r.i32()? as usize, r.i32()? as usize); Ok((t, r.pega(t.saturating_mul(n))?)) }
fn f(b: &[u8]) -> f32 { f32::from_le_bytes(b.try_into().unwrap()) }
fn meio(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = match e { 0 => m / 1024.0 * 2f32.powi(-14), 31 => 0.0, _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 { -v } else { v }
}

/// A malha com até `max` triângulos, se houver uma versão assim; senão, a menor.
pub fn ler(j: &Jogo, nome: &str, max: usize) -> Res<Malha> {
    let p = j.pacote(nome).ok_or_else(|| format!("malha {nome} não existe"))?;
    let i = p.objetos.iter().position(|o| matches!(&o.classe, Alvo::Nativo(c) if c == "StaticMesh")).ok_or("não é uma malha fixa")?;
    let (v, mut r) = j.valores(&p, i)?;
    let materiais = v.get("StaticMaterials").and_then(|m| m.as_array()).map(|m| m.iter().map(|m| m["MaterialInterface"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    if r.u32()? != 0 { r.pega(16)?; }
    r.pega(2)?;
    if r.u32()? == 0 { return Err("malha sem os dados prontos".into()); }
    r.pega(4 + 4 + 16)?;
    let n = r.conta()?; r.pega(n * 4)?;
    let mut fica = None;
    // Uma versão que não se lê não estraga as que já foram lidas.
    for _ in 0..r.conta()? { match nivel(j, &p, &mut r) { Ok(None) => {} Ok(Some((m, t))) => { fica = Some(m); if t <= max { break; } } Err(e) => if fica.is_some() { break } else { return Err(e) } } }
    let mut m = fica.ok_or("malha sem triângulos")?;
    m.materiais = materiais;
    Ok(m)
}
fn nivel(j: &Jogo, p: &Pacote, r: &mut Le) -> Res<Option<(Malha, usize)>> {
    {
        r.pega(2)?;
        let s: Vec<[u32; 3]> = (0..r.conta()?).map(|_| { let v = [r.u32()?, r.u32()?, r.u32()?]; r.pega(28)?; Ok(v) }).collect::<Res<_>>()?;
        r.f32()?;
        let (fora, junto) = (r.u32()? != 0, r.u32()? != 0);
        if fora { return Ok(None); }
        let tris = s.iter().map(|s| s[2] as usize).sum::<usize>();
        let m = if junto { corpo(r, &s)? } else {
            let b = j.grande(p, r)?;
            // O resumo dos dados que ficaram de fora.
            r.pega(8 + 4 * 4 + 2 * 4 + 2 * 4 + 5 * 2 * 4)?;
            corpo(&mut Le::novo(&b), &s)?
        };
        Ok(Some((m, tris)))
    }
}
fn corpo(r: &mut Le, s: &[[u32; 3]]) -> Res<Malha> {
    r.pega(2)?;
    r.pega(8)?;
    let (t, b) = lista(r)?;
    if t != 12 { return Err("vértices de outro tamanho".into()); }
    let v: Vec<[f32; 3]> = b.chunks_exact(12).map(|c| [f(&c[..4]), f(&c[4..8]), f(&c[8..])]).collect();
    r.pega(2)?;
    let (canais, _, larga, _) = (r.u32()? as usize, r.u32()?, r.u32()? != 0, r.u32()?);
    lista(r)?;
    let (_, b) = lista(r)?;
    let passo = canais * if larga { 8 } else { 4 };
    let uv = if passo == 0 { vec![] } else { b.chunks_exact(passo).map(|c| if larga { [f(&c[..4]), f(&c[4..8])] } else { [meio(u16::from_le_bytes([c[0], c[1]])), meio(u16::from_le_bytes([c[2], c[3]]))] }).collect() };
    r.pega(2)?;
    let (_, n) = (r.u32()?, r.u32()?);
    if n > 0 { lista(r)?; }
    let largo = r.u32()? != 0;
    let (_, b) = lista(r)?;
    r.u32()?;
    let ix: Vec<u32> = if largo { b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() } else { b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect() };
    // Os outros índices (sombra, linhas, traçado de raios) não interessam, mas estão no caminho dos níveis seguintes.
    for k in 0..5 { let _ = k; if r.sobra() < 12 { break; } let a = r.clone(); let ok = r.u32().is_ok_and(|x| x < 2) && lista(r).is_ok_and(|(t, _)| t == 1) && r.u32().is_ok_and(|x| x < 2); if !ok { *r = a; break; } }
    let partes = s.iter().map(|s| (s[0] as usize, ix.get(s[1] as usize..s[1] as usize + s[2] as usize * 3).unwrap_or(&[]).chunks_exact(3).map(|c| [c[0], c[1], c[2]]).filter(|t| t.iter().all(|i| (*i as usize) < v.len())).collect())).collect();
    Ok(Malha { v, uv, partes, materiais: vec![] })
}

/// As cópias de um componente de malhas repetidas: uma matriz 4×4 por cópia, depois das propriedades.
pub fn copias(p: &Pacote, r: &mut Le) -> Res<Vec<[f32; 16]>> {
    let _ = p;
    if r.u32()? != 0 { r.pega(16)?; }
    // Os dados de luz de cada nível de detalhe vêm antes; a lista de matrizes é a única com itens de 64 ou 128 bytes.
    while r.sobra() >= 8 {
        let a = r.clone();
        if let Ok((t @ (64 | 128), b)) = lista(r) && !b.is_empty() && f(&b[t - 4..t]).is_finite() {
            let m: Vec<[f32; 16]> = b.chunks_exact(t).map(|c| if t == 64 { std::array::from_fn(|i| f(&c[i * 4..i * 4 + 4])) } else { std::array::from_fn(|i| f64::from_le_bytes(c[i * 8..i * 8 + 8].try_into().unwrap()) as f32) }).collect();
            if m.iter().all(|m| (m[15] - 1.0).abs() < 1e-3) { return Ok(m); }
        }
        *r = a; r.pega(1)?;
    }
    Ok(vec![])
}
