//! Para quem programa: olhar os arquivos do jogo. `extrator-ds3 <pasta do jogo> <saída> cru|lista|param|textos <o quê>`.
use crate::itens;
use crate::jogo::{Jogo, R};
use std::path::Path;

pub fn roda(j: &Jogo, saida: &Path, modo: &str, q: &str) -> R<()> {
    match modo {
        "cru" => std::fs::write(saida.join(q.rsplit('/').next().unwrap()), j.ler(q)?)?,
        "lista" => for f in j.binder(q)?.files { println!("{:?} {:?} {}", f.id, f.name, f.bytes.len()); },
        "param" => for (n, b) in itens::parametros(j)? { if n == q { for r in fromsoft_formats::param::Param::read(&b)?.rows { println!("{} {:?}", r.id, r.data.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>()); } } else if q == "?" { println!("{n}"); } },
        "textos" => for (k, f) in itens::textos(j, "porbr", q)? { for (i, t) in f { println!("{k} {i} {}", t.replace('\n', " ")); } },
        _ => return Err(format!("não conheço {modo}").into()),
    }
    Ok(())
}
