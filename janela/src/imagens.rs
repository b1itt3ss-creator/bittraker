//! As imagens da janela: lidas fora da linha dela, no tamanho em que aparecem, e soltas quando deixam de ser usadas.
use gpui::{App, Global, RenderImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Até quanto guardar, em bytes, além do que está na tela.
const TETO: usize = 72 << 20;
#[derive(Clone, PartialEq, Eq, Hash)]
struct Chave(PathBuf, u32, Trato);
/// Como a imagem é preparada: normal, meio transparente ou só um borrão das cores dela.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trato { Normal, Apagada, Borrao, /** Com um pixel repetido em volta, para a borda não misturar com o vizinho na placa. */ Azulejo }
enum Estado { Lendo, Nada, Pronta(Arc<RenderImage>, usize) }
#[derive(Default)]
pub struct Imagens { tem: HashMap<Chave, (Estado, u64)>, peso: usize, quadro: u64 }
impl Global for Imagens {}

fn le(c: &Chave, url: Option<&str>) -> Option<(RenderImage, usize)> {
    if let Some(u) = url.filter(|_| !c.0.exists()) { baixa(u, &c.0)?; }
    let i = image::ImageReader::open(&c.0).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let i = if c.2 == Trato::Borrao { i.resize_exact(40, 24, image::imageops::FilterType::Triangle).blur(2.6).resize_exact(320, 192, image::imageops::FilterType::CatmullRom) } else if c.1 > 0 && i.width().max(i.height()) > c.1 { i.resize(c.1, c.1, image::imageops::FilterType::Triangle) } else { i };
    if c.2 == Trato::Azulejo {
        let i = i.into_rgba8();
        let (l, a) = i.dimensions();
        return Some(pronta(image::RgbaImage::from_fn(l + 2, a + 2, |x, y| *i.get_pixel(x.saturating_sub(1).min(l - 1), y.saturating_sub(1).min(a - 1))), 1.));
    }
    Some(pronta(i.into_rgba8(), if c.2 == Trato::Apagada { 0.55 } else { 1. }))
}
/// A placa de vídeo quer azul, verde e vermelho, nesta ordem.
fn pronta(mut b: image::RgbaImage, forca: f32) -> (RenderImage, usize) {
    for p in b.chunks_exact_mut(4) { p.swap(0, 2); if forca < 1. { p[3] = (p[3] as f32 * forca) as u8; } }
    let n = b.len();
    (RenderImage::new(vec![image::Frame::new(b)]), n)
}
fn baixa(url: &str, para: &Path) -> Option<()> {
    let meio = para.with_extension("baixando");
    let ok = nucleo::sistema::ferramenta("curl").args(["-fsSL", "--max-time", "20", "--create-dirs", "-o"]).arg(&meio).arg(url).status().is_ok_and(|s| s.success());
    if ok { std::fs::rename(&meio, para).ok() } else { let _ = std::fs::remove_file(&meio); None }
}
impl Imagens {
    /// Começa outro quadro. O que passou do teto e não aparece há um tempo é solto.
    pub fn quadro(cx: &mut App) {
        let s = cx.global_mut::<Imagens>();
        s.quadro += 1;
        if s.peso <= TETO { return }
        let mut l: Vec<(u64, Chave)> = s.tem.iter().filter(|(_, (e, q))| matches!(e, Estado::Pronta(..)) && *q + 2 < s.quadro).map(|(c, (_, q))| (*q, c.clone())).collect();
        l.sort_by_key(|x| x.0);
        let mut fora = vec![];
        for (_, c) in l {
            if s.peso <= TETO * 3 / 4 { break }
            if let Some((Estado::Pronta(i, n), _)) = s.tem.remove(&c) { s.peso -= n; fora.push(i); }
        }
        for i in fora { cx.drop_image(i, None); }
    }
    /// A imagem, se já foi lida; senão, começa a ler. `lado` é o maior tamanho que interessa, em pixels da tela; 0 é o original.
    pub fn pega(cx: &mut App, caminho: &Path, lado: u32, trato: Trato) -> Option<Arc<RenderImage>> { Self::da_rede(cx, caminho, None, lado, trato) }
    /// Como `pega`; se o arquivo não existe, baixa de `url` e guarda.
    pub fn da_rede(cx: &mut App, caminho: &Path, url: Option<String>, lado: u32, trato: Trato) -> Option<Arc<RenderImage>> {
        let c = Chave(caminho.into(), lado, trato);
        Self::guarda(cx, c.clone(), move || le(&c, url.as_deref()))
    }
    /// Um pedaço do mapa montado numa imagem só, para poder ter cantos redondos. `partes`: cada azulejo e onde ele cai no pedaço.
    pub fn recorte(cx: &mut App, nome: PathBuf, (largo, alto): (u32, u32), lado: u32, partes: Vec<(PathBuf, i64, i64)>) -> Option<Arc<RenderImage>> {
        Self::guarda(cx, Chave(nome, 0, Trato::Normal), move || {
            let mut tudo = image::RgbaImage::new(largo, alto);
            let mut tem = false;
            for (p, x, y) in partes { if let Ok(i) = image::open(&p) { tem = true; let i = if i.width() == lado { i } else { i.resize_exact(lado, lado, image::imageops::FilterType::Triangle) }; image::imageops::replace(&mut tudo, &i.into_rgba8(), x, y); } }
            tem.then(|| pronta(tudo, 1.))
        })
    }
    fn guarda(cx: &mut App, c: Chave, faz: impl FnOnce() -> Option<(RenderImage, usize)> + Send + 'static) -> Option<Arc<RenderImage>> {
        let s = cx.global_mut::<Imagens>();
        let q = s.quadro;
        if let Some((e, usada)) = s.tem.get_mut(&c) { *usada = q; return match e { Estado::Pronta(i, _) => Some(i.clone()), _ => None } }
        s.tem.insert(c.clone(), (Estado::Lendo, q));
        let lida = cx.background_executor().spawn(async move { faz() });
        cx.spawn(async move |cx| {
            let r = lida.await;
            cx.update(|cx| {
                let s = cx.global_mut::<Imagens>();
                let Some(e) = s.tem.get_mut(&c) else { return };
                e.0 = match r { Some((i, n)) => { s.peso += n; Estado::Pronta(Arc::new(i), n) } None => Estado::Nada };
                cx.refresh_windows();
            });
        }).detach();
        None
    }
    /// Esquece o que veio de uma pasta: os arquivos dela mudaram.
    pub fn esquece(cx: &mut App, pasta: &Path) {
        let s = cx.global_mut::<Imagens>();
        let l: Vec<Chave> = s.tem.keys().filter(|c| c.0.starts_with(pasta)).cloned().collect();
        let mut fora = vec![];
        for c in l { if let Some((Estado::Pronta(i, n), _)) = s.tem.remove(&c) { s.peso -= n; fora.push(i); } }
        for i in fora { cx.drop_image(i, None); }
    }
}
