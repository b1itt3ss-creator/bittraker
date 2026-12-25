//! Textos traduzidos (`.loca`): código do texto → texto.
use crate::{u16_, u32_};
use std::collections::HashMap;
pub fn ler(b: &[u8]) -> Option<HashMap<String, String>> {
    if b.get(..4)? != b"LOCA" { return None; }
    let (n, mut t) = (u32_(b, 4)? as usize, u32_(b, 8)? as usize);
    let mut h = HashMap::with_capacity(n.min(1_000_000));
    for i in 0..n {
        let e = b.get(12 + i * 70..82 + i * 70)?;
        let _versao = u16_(e, 64)?;
        let l = u32_(e, 66)? as usize;
        let c = &e[..e[..64].iter().position(|c| *c == 0).unwrap_or(64)];
        h.insert(String::from_utf8_lossy(c).into_owned(), String::from_utf8_lossy(b.get(t..t + l.saturating_sub(1))?).into_owned());
        t += l;
    }
    Some(h)
}
