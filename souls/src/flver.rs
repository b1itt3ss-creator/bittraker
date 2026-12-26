//! Os modelos do Dark Souls I e do II (FLVER2 até a versão 0x20010). A biblioteca que lê os do III não os aceita.
use crate::R;
use crate::cena::{Malha, haste};

fn u32a(b: &[u8], o: usize) -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("modelo cortado")?.try_into()?) as usize) }
fn f32a(b: &[u8], o: usize) -> R<f32> { Ok(f32::from_bits(u32a(b, o)? as u32)) }
fn i16a(b: &[u8], o: usize) -> R<i16> { Ok(i16::from_le_bytes(b.get(o..o + 2).ok_or("modelo cortado")?.try_into()?)) }
fn texto(b: &[u8], o: usize, largo: bool) -> String {
    let b = b.get(o..).unwrap_or_default();
    if largo { String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()) } else { b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect() }
}
/// As malhas na qualidade mais alta. `cor` diz se um tipo de textura é a cor do material.
pub fn ler(b: &[u8], cor: impl Fn(&str) -> bool) -> R<Vec<Malha>> {
    if b.get(..8) != Some(b"FLVER\0L\0") { return Err("não é um modelo".into()); }
    let u = |o: usize| u32a(b, o);
    let versao = u(8)?;
    if !(0x20009..=0x20010).contains(&versao) { return Err(format!("modelo da versão {versao:x}").into()); }
    let (dados, pontos, mats, ossos, malhas, bufs, faces, formas) = (u(0xc)?, u(0x14)?, u(0x18)?, u(0x1c)?, u(0x20)?, u(0x24)?, u(0x50)?, u(0x54)?);
    let (bits, largo) = (b[0x48] as usize, b[0x49] != 0);
    let uv = if versao >= 0x2000f { 2048. } else { 1024. };
    // As tabelas vêm uma atrás da outra.
    let t_mat = 0x80 + pontos * 64;
    let t_malha = t_mat + mats * 32 + ossos * 128;
    let t_face = t_malha + malhas * 48;
    let t_buf = t_face + faces * 32;
    let t_forma = t_buf + bufs * 32;
    let t_tex = t_forma + formas * 16;
    let mut r = vec![];
    for i in 0..malhas {
        let o = t_malha + i * 48;
        let m = t_mat + u(o + 4)? * 32;
        let mat = haste(&texto(b, u(m + 4)?, largo));
        // Cada textura diz quantas vezes se repete.
        let (mut tex, mut vezes) = (None, [1.; 2]);
        for k in 0..u(m + 8)? { let t = t_tex + (u(m + 12)? + k) * 32; let n = texto(b, u(t)?, largo); if tex.is_none() && !n.is_empty() && cor(&texto(b, u(t + 4)?, largo)) { tex = Some(haste(&n)); vezes = [f32a(b, t + 8)?, f32a(b, t + 12)?]; } }
        let mut q = Malha { v: vec![], uv: vec![], t: vec![], opaca: !["alp", "edge", "grass", "leaf"].iter().any(|k| mat.contains(k)), mat, tex };
        for k in 0..u(o + 0x28)? {
            let f = t_buf + u(u(o + 0x2c)? + k * 4)? * 32;
            let (forma, tam, n, ini) = (t_forma + u(f + 4)? * 16, u(f + 8)?, u(f + 12)?, dados + u(f + 28)?);
            if b.len() < ini + tam * n { return Err("vértices cortados".into()); }
            let (mut p, mut onde_uv) = (None, None);
            for c in 0..u(forma)? { let c = u(forma + 12)? + c * 20; let (d, tipo) = (u(c + 4)?, u(c + 8)?); match u(c + 12)? { 0 if tipo == 2 || tipo == 3 => p = Some(d), 5 if onde_uv.is_none() => onde_uv = Some((d, tipo)), _ => {} } }
            if let Some(d) = p { q.v = (0..n).map(|i| { let o = ini + i * tam + d; Ok([f32a(b, o)?, f32a(b, o + 4)?, f32a(b, o + 8)?]) }).collect::<R<_>>()?; }
            if let Some((d, tipo)) = onde_uv { q.uv = (0..n).map(|i| { let o = ini + i * tam + d; Ok(if (1..=3).contains(&tipo) { [f32a(b, o)?, f32a(b, o + 4)?] } else { [i16a(b, o)? as f32 / uv, i16a(b, o + 2)? as f32 / uv] }) }).collect::<R<_>>()?; }
        }
        q.uv.resize(q.v.len(), [0.; 2]);
        for p in &mut q.uv { p[0] *= vezes[0]; p[1] *= vezes[1]; }
        for k in 0..u(o + 0x20)? {
            let f = t_face + u(u(o + 0x24)? + k * 4)? * 32;
            // As marcas dizem a que distância a malha é usada: sem nenhuma, é a de perto.
            if u(f)? != 0 { continue; }
            let (n, ini) = (u(f + 8)?, dados + u(f + 12)?);
            let l = match if bits == 0 { u(f + 24)? } else { bits } {
                32 => (0..n).map(|i| Ok(u(ini + i * 4)? as u32)).collect::<R<Vec<_>>>()?,
                _ => (0..n).map(|i| Ok(i16a(b, ini + i * 2)? as u16)).map(|x: R<u16>| x.map(|x| if x == 0xffff { u32::MAX } else { x as u32 })).collect::<R<Vec<_>>>()?,
            };
            let mut poe = |a: [u32; 3]| if a[0] != a[1] && a[1] != a[2] && a[0] != a[2] && a.iter().all(|i| (*i as usize) < q.v.len()) { q.t.push(a) };
            if b[f + 4] == 0 { for c in l.chunks_exact(3) { poe([c[0], c[1], c[2]]); } } else {
                // Na tira, o sentido alterna; o número mais alto recomeça a conta.
                let mut par = false;
                for c in l.windows(3) { if c.contains(&u32::MAX) { par = false; continue; } poe(if par { [c[2], c[1], c[0]] } else { [c[0], c[1], c[2]] }); par = !par; }
            }
            break;
        }
        if !q.t.is_empty() { r.push(q); }
    }
    Ok(r)
}
