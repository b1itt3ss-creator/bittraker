//! Saves da Unreal (.sav, GVAS): propriedades com nome e tipo, no formato da 5.4.
use crate::{Le, Res};
use serde_json::{Map, Value, json};

/// Nome completo do tipo: `ArrayProperty(StructProperty(X))`.
#[derive(Debug)]
struct Tipo { nome: String, dentro: Vec<Tipo> }
fn tipo(r: &mut Le, fundo: u8) -> Res<Tipo> {
    if fundo > 16 { return Err("tipo fundo demais".into()); }
    let nome = r.texto()?;
    let n = r.conta()?;
    Ok(Tipo { nome, dentro: (0..n).map(|_| tipo(r, fundo + 1)).collect::<Res<_>>()? })
}

/// O save inteiro como JSON, sem o cabeçalho.
pub fn ler(b: &[u8]) -> Res<Map<String, Value>> {
    let mut r = Le::novo(b);
    if r.pega(4)? != b"GVAS" { return Err("não é um save da Unreal".into()); }
    let v = r.i32()?;
    r.i32()?;
    let v5 = if v >= 3 { r.i32()? } else { 0 };
    if v5 < 1012 { return Err("save de uma versão antiga do jogo".into()); }
    r.pega(10)?; r.texto()?; r.i32()?;
    let n = r.conta()?; r.pega(n * 20)?;
    r.texto()?;
    // O Abiotic Factor põe aqui a versão do mundo e, em alguns saves, o tamanho do que vem.
    if r.b.get(r.i + 4..r.i + 7) == Some(b"ABF") { r.texto()?; r.i32()?; }
    let mut q = r.clone();
    if q.i32()? == 1 && (q.i32()? as usize).abs_diff(q.sobra()) < 16 { r = q; }
    r.u8()?;
    campos(&mut r)
}
fn campos(r: &mut Le) -> Res<Map<String, Value>> {
    let mut m = Map::new();
    loop {
        let nome = r.texto()?;
        if nome == "None" { return Ok(m); }
        let t = tipo(r, 0)?;
        let tam = r.i32()? as usize;
        let f = r.u8()?;
        let vez = if f & 1 != 0 { r.i32()? } else { 0 };
        if f & 2 != 0 { r.pega(16)?; }
        if f & 4 != 0 { let e = r.u8()?; if e & 2 != 0 { r.pega(2)?; } }
        // O tamanho vem escrito: um valor que não se sabe ler não estraga o resto.
        let mut d = Le::novo(r.pega(tam)?);
        let x = if t.nome == "BoolProperty" { json!(f & 0x10 != 0) } else { valor(&mut d, &t, f & 8 != 0).unwrap_or(Value::Null) };
        let nome = crate::props::limpo(&nome);
        m.insert(if vez > 0 { format!("{nome}[{vez}]") } else { nome }, x);
    }
}
fn valor(r: &mut Le, t: &Tipo, nativo: bool) -> Res<Value> {
    let d = |i: usize| t.dentro.get(i).ok_or_else(|| "tipo incompleto".to_string());
    Ok(match t.nome.as_str() {
        "BoolProperty" => json!(r.u8()? != 0), "Int8Property" => json!(r.i8()?), "Int16Property" => json!(r.i16()?), "IntProperty" => json!(r.i32()?), "Int64Property" => json!(r.i64()?), "UInt16Property" => json!(r.u16()?), "UInt32Property" => json!(r.u32()?), "UInt64Property" => json!(r.u64()?),
        "FloatProperty" => json!(r.f32()?), "DoubleProperty" => json!(r.f64()?), "StrProperty" | "NameProperty" | "ObjectProperty" => json!(r.texto()?),
        "EnumProperty" => curto(r)?, "ByteProperty" => if t.dentro.is_empty() { json!(r.u8()?) } else { curto(r)? },
        "SoftObjectProperty" => suave(r)?,
        "TextProperty" => { r.u32()?; match r.i8()? { -1 => if r.u32()? != 0 { json!(r.texto()?) } else { json!("") }, 0 => { r.texto()?; r.texto()?; json!(r.texto()?) } _ => Value::Null } }
        "ArrayProperty" => { let n = r.conta()?; let i = d(0)?; json!((0..n).map(|_| valor(r, i, nativo)).collect::<Res<Vec<_>>>()?) }
        "SetProperty" => { r.i32()?; let n = r.conta()?; let i = d(0)?; json!((0..n).map(|_| valor(r, i, nativo)).collect::<Res<Vec<_>>>()?) }
        "MapProperty" => { r.i32()?; let n = r.conta()?; let (k, v) = (d(0)?, d(1)?); json!((0..n).map(|_| Ok(json!([valor(r, k, nativo)?, valor(r, v, nativo)?]))).collect::<Res<Vec<_>>>()?) }
        "StructProperty" => {
            let s = d(0)?.nome.as_str();
            let mut f = |n: usize| (0..n).map(|_| r.f64()).collect::<Res<Vec<_>>>();
            match s {
                "Vector" | "Rotator" => json!(f(3)?), "Quat" | "Vector4" => json!(f(4)?), "Vector2D" => json!(f(2)?), "DateTime" | "Timespan" => json!(r.i64()?), "Guid" => json!(r.pega(16)?.iter().map(|b| format!("{b:02X}")).collect::<String>()),
                "LinearColor" => json!([r.f32()?, r.f32()?, r.f32()?, r.f32()?]), "Color" => json!(r.pega(4)?), "SoftObjectPath" | "SoftClassPath" => suave(r)?,
                "GameplayTagContainer" => { let n = r.conta()?; json!((0..n).map(|_| r.texto()).collect::<Res<Vec<_>>>()?) }
                _ => Value::Object(campos(r)?),
            }
        }
        x => return Err(format!("propriedade desconhecida: {x}")),
    })
}
fn curto(r: &mut Le) -> Res<Value> { let t = r.texto()?; Ok(json!(t.rsplit("::").next())) }
fn suave(r: &mut Le) -> Res<Value> { let (a, b, c) = (r.texto()?, r.texto()?, r.texto()?); Ok(json!(if c.is_empty() { format!("{a}.{b}") } else { format!("{a}.{b}:{c}") })) }
