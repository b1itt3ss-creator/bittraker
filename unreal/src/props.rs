//! Os valores dos campos, no formato sem nomes: um cabeçalho diz quais campos vêm, na ordem do molde, e o resto fica no padrão.
use crate::exe::{Campo, Tipo};
use crate::pacote::{Jogo, Pacote};
use crate::{Le, Res};
use serde_json::{Map, Value, json};

/// As propriedades de um objeto da classe dada.
pub fn objeto(j: &Jogo, p: &Pacote, r: &mut Le, classe: &str) -> Res<Map<String, Value>> { campos(j, p, r, classe) }

pub fn campos(j: &Jogo, p: &Pacote, r: &mut Le, molde: &str) -> Res<Map<String, Value>> {
    let mut v = Map::new();
    // Trechos: quantos pular, quantos vêm e se algum deles é zero (e então não ocupa lugar nos dados).
    let (mut trechos, mut zeros) = (vec![], 0usize);
    loop {
        let t = r.u16()?;
        let (pula, tem, n) = ((t & 0x7f) as usize, t & 0x80 != 0, (t >> 9) as usize);
        trechos.push((pula, tem, n));
        if tem { zeros += n; }
        if t & 0x100 != 0 { break; }
    }
    let masc: Vec<u8> = if zeros == 0 { vec![] } else { r.pega(if zeros <= 8 { 1 } else if zeros <= 16 { 2 } else { zeros.div_ceil(32) * 4 })?.to_vec() };
    if trechos.iter().all(|t| t.2 == 0) { return Ok(v); }
    // A ordem é a da classe para a mãe dela.
    let mut lista: Vec<(Campo, u16)> = vec![];
    let mut nome = Some(molde.to_string());
    while let Some(n) = nome { let m = j.molde(&n).ok_or_else(|| format!("molde desconhecido: {n}"))?; for c in &m.campos { for k in 0..c.dim { lista.push((c.clone(), k)); } } nome = m.mae.clone(); }
    let (mut i, mut z) = (0, 0);
    for (pula, tem, n) in trechos {
        i += pula;
        for _ in 0..n {
            let (c, k) = lista.get(i).ok_or_else(|| format!("campo {i} fora do molde {molde}"))?;
            let zero = tem && { let b = masc[z / 8] >> (z % 8) & 1 == 1; z += 1; b };
            let x = if zero { vazio(&c.tipo) } else { valor(j, p, r, &c.tipo).map_err(|e| format!("{}: {e}", c.nome))? };
            // Campos feitos no editor têm um sufixo com número e código; só o nome interessa.
            let nome = limpo(&c.nome);
            if c.dim > 1 { v.entry(nome).or_insert_with(|| json!({}))[k.to_string()] = x; } else { v.insert(nome, x); }
            i += 1;
        }
    }
    Ok(v)
}
/// `Nome_12_8F3A…` (estrutura feita no editor) vira `Nome`.
pub fn limpo(n: &str) -> String {
    let p: Vec<&str> = n.rsplitn(3, '_').collect();
    if p.len() == 3 && p[0].len() == 32 && p[0].bytes().all(|b| b.is_ascii_hexdigit()) && p[1].bytes().all(|b| b.is_ascii_digit()) { p[2].into() } else { n.into() }
}
fn vazio(t: &Tipo) -> Value {
    match t { Tipo::Bool => json!(false), Tipo::Nome | Tipo::Texto | Tipo::Rotulo | Tipo::Objeto | Tipo::Classe | Tipo::Suave => json!(""), Tipo::Lista(_) | Tipo::Conjunto(_) | Tipo::Mapa(..) => json!([]), Tipo::Struct(_) => json!({}), Tipo::Enum(..) => json!(0), Tipo::F32 | Tipo::F64 => json!(0.0), _ => json!(0) }
}
fn alvo(j: &Jogo, p: &Pacote, i: i32) -> Res<Value> {
    if let crate::pacote::Alvo::Aqui(k) = p.alvo(i) && k >= p.objetos.len() { return Err("objeto que não existe".into()); }
    // Um objeto deste pacote vira `@número`, para se chegar nele direto.
    Ok(match p.alvo(i) { crate::pacote::Alvo::Aqui(k) if matches!(&p.objetos[k].classe, crate::pacote::Alvo::Nativo(c) if !c.ends_with("Class") && !c.ends_with("Struct") && !c.ends_with("Enum")) || matches!(p.objetos[k].classe, crate::pacote::Alvo::Fora(..) | crate::pacote::Alvo::Aqui(_)) => json!(format!("@{k}")), a => json!(j.nome(p, &a)) })
}
fn suave(p: &Pacote, r: &mut Le) -> Res<Value> { let (a, b, c) = (p.fname(r)?, p.fname(r)?, r.texto()?); Ok(json!(if a == "None" { String::new() } else if c.is_empty() { format!("{a}.{b}") } else { format!("{a}.{b}:{c}") })) }

/// Dentro de lista, conjunto ou mapa, a enumeração é gravada pelo nome.
fn item(j: &Jogo, p: &Pacote, r: &mut Le, t: &Tipo) -> Res<Value> { if matches!(t, Tipo::Enum(..)) { let n = p.fname(r)?; return Ok(json!(n.rsplit("::").next())); } valor(j, p, r, t) }
fn valor(j: &Jogo, p: &Pacote, r: &mut Le, t: &Tipo) -> Res<Value> {
    Ok(match t {
        Tipo::Bool => json!(r.u8()? != 0), Tipo::I8 => json!(r.i8()?), Tipo::I16 => json!(r.i16()?), Tipo::I32 => json!(r.i32()?), Tipo::I64 => json!(r.i64()?), Tipo::U8 => json!(r.u8()?), Tipo::U16 => json!(r.u16()?), Tipo::U32 => json!(r.u32()?), Tipo::U64 => json!(r.u64()?),
        Tipo::F32 => json!(r.f32()?), Tipo::F64 => json!(r.f64()?), Tipo::Nome => json!(p.fname(r)?), Tipo::Texto => json!(r.texto()?), Tipo::Rotulo => rotulo(p, r)?,
        Tipo::Objeto | Tipo::Classe | Tipo::Fraco | Tipo::Interface => alvo(j, p, r.i32()?)?, Tipo::Preguicoso => { r.pega(16)?; json!("") } Tipo::Suave => suave(p, r)?,
        Tipo::Delega => { r.i32()?; p.fname(r)?; json!("") } Tipo::Multi => { let n = r.conta()?; r.pega(n * 12)?; json!("") } Tipo::Caminho => { let n = r.conta()?; r.pega(n * 8 + 4)?; json!("") }
        Tipo::Enum(n, base) => { let v = valor(j, p, r, base)?; let i = v.as_i64().unwrap_or(0); json!(j.moldes.enums.get(n).and_then(|e| e.iter().find(|x| x.1 == i)).map_or(v, |x| json!(x.0))) }
        Tipo::Lista(d) => { let n = r.conta()?; json!((0..n).map(|_| item(j, p, r, d)).collect::<Res<Vec<_>>>()?) }
        Tipo::Conjunto(d) => { let k = r.conta()?; for _ in 0..k { item(j, p, r, d)?; } let n = r.conta()?; json!((0..n).map(|_| item(j, p, r, d)).collect::<Res<Vec<_>>>()?) }
        Tipo::Mapa(a, b) => { let k = r.conta()?; for _ in 0..k { item(j, p, r, a)?; } let n = r.conta()?; json!((0..n).map(|_| Ok(json!([item(j, p, r, a)?, item(j, p, r, b)?]))).collect::<Res<Vec<_>>>()?) }
        Tipo::Opcional(d) => if r.u32()? != 0 { valor(j, p, r, d)? } else { Value::Null },
        Tipo::Struct(s) => estrutura(j, p, r, s)?,
    })
}
/// As estruturas que a Unreal grava do seu próprio jeito; as outras seguem o molde.
fn estrutura(j: &Jogo, p: &Pacote, r: &mut Le, s: &str) -> Res<Value> {
    let mut f = |n: usize| (0..n).map(|_| r.f64()).collect::<Res<Vec<_>>>();
    Ok(match s {
        "Vector" | "Vector_NetQuantize" | "Vector_NetQuantize10" | "Vector_NetQuantize100" | "Vector_NetQuantizeNormal" | "Rotator" => json!(f(3)?), "Vector2D" => json!(f(2)?), "Vector4" | "Quat" | "Plane" => json!(f(4)?), "Matrix" => json!(f(16)?), "TwoVectors" => json!(f(6)?),
        "Vector3f" | "Rotator3f" => json!((0..3).map(|_| r.f32()).collect::<Res<Vec<_>>>()?), "Vector2f" => json!([r.f32()?, r.f32()?]), "Vector4f" | "Quat4f" | "LinearColor" => json!((0..4).map(|_| r.f32()).collect::<Res<Vec<_>>>()?),
        "Box" => { let v = f(6)?; r.u8()?; json!(v) } "Box2D" => { let v = f(4)?; r.u8()?; json!(v) } "Sphere" => json!(f(4)?),
        "Color" => json!(r.pega(4)?), "IntPoint" | "Int32Point" => json!([r.i32()?, r.i32()?]), "IntVector" => json!([r.i32()?, r.i32()?, r.i32()?]), "DateTime" | "Timespan" => json!(r.i64()?), "FrameNumber" => json!(r.i32()?),
        "Guid" => json!(r.pega(16)?.chunks(4).map(|c| format!("{:08X}", u32::from_le_bytes(c.try_into().unwrap()))).collect::<String>()),
        "SoftObjectPath" | "SoftClassPath" => suave(p, r)?, "TopLevelAssetPath" => json!(format!("{}.{}", p.fname(r)?, p.fname(r)?)),
        "GameplayTagContainer" => { let n = r.conta()?; json!((0..n).map(|_| p.fname(r)).collect::<Res<Vec<_>>>()?) }
        "PerPlatformFloat" => { r.u32()?; json!(r.f32()?) } "PerPlatformInt" | "PerPlatformBool" | "PerPlatformFrameRate" | "PerQualityLevelInt" | "PerQualityLevelFloat" => { r.u32()?; let v = r.i32()?; if s.starts_with("PerQ") { let n = r.conta()?; r.pega(n * 8)?; } json!(v) }
        "InstancedStruct" => { let s = j.nome(p, &p.alvo(r.i32()?)); let n = r.conta()?; let b = r.pega(n)?; let mut v = if s.is_empty() { Map::new() } else { campos(j, p, &mut Le::novo(b), &s)? }; v.insert("_".into(), json!(s)); json!(v) }
        "DeprecateSlateVector2D" => json!([r.f32()?, r.f32()?]), "RichCurveKey" => { r.pega(27)?; Value::Null } "SimpleCurveKey" => json!([r.f32()?, r.f32()?]), "MaterialAttributesInput" | "ExpressionInput" => return Err(format!("estrutura não lida: {s}")),
        "MovieSceneFloatValue" | "MovieSceneFrameRange" | "NiagaraVariable" | "NiagaraVariableBase" | "NiagaraVariableWithOffset" | "SkeletalMeshSamplingLODBuiltData" | "FontData" | "MovieSceneEvaluationKey" => return Err(format!("estrutura não lida: {s}")),
        _ => Value::Object(campos(j, p, r, s)?),
    })
}
/// Texto que se traduz: guardado como `grupo␟chave␟original`, para trocar pelo do idioma depois.
fn rotulo(p: &Pacote, r: &mut Le) -> Res<Value> {
    r.u32()?;
    Ok(match r.i8()? {
        -1 => if r.u32()? != 0 { json!(r.texto()?) } else { json!("") },
        0 => { let (g, k, t) = (r.texto()?, r.texto()?, r.texto()?); json!(format!("{g}\u{1f}{k}\u{1f}{t}")) }
        11 => { let t = p.fname(r)?; let k = r.texto()?; json!(format!("{t}\u{1f}{k}\u{1f}")) }
        // Um texto com lacunas ("Usar {0}") e o que entra nelas.
        h @ 1..=3 => {
            let v = rotulo(p, r)?;
            for _ in 0..r.conta()? {
                if h != 2 { r.texto()?; }
                match r.u8()? { 0 | 1 | 3 => { r.u64()?; } 2 => { r.u32()?; } 4 => { rotulo(p, r)?; } 5 => { r.u8()?; } k => return Err(format!("lacuna do tipo {k} não é lida")) }
            }
            v
        }
        h => return Err(format!("texto do tipo {h} não é lido")),
    })
}
