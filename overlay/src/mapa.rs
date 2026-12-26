//! O mapa do próprio jogo (tecla M): descobre onde ele está olhando, para o tracker desenhar por cima.
//! O jogo chama `WorldMapDialog::update` a cada quadro com o mapa aberto. Troco esse endereço na tabela da classe, só na memória
//! deste processo: a minha função chama a dele, anota posição e zoom e, enquanto a pessoa mexe no painel, segura o mapa parado.
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use crate::eldenring::{copia, ler};
use std::collections::VecDeque;
use std::mem::transmute;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};

/// Posições em metros do mapa, as mesmas do mundo.json. A tela do jogo tem sempre 1920 × 1080 unidades.
#[derive(Clone, Copy)]
pub struct Foto { pan: [f32; 2], canto: [f32; 2], pub escala: f32, /** 0 superfície, 1 subterrâneo, 2 Terra das Sombras */ pub camada: u8, pub cursor: [f32; 2], pub eu: [f32; 2], /** Há um menu do jogo na frente do mapa. */ pub menu: bool, pub quando: Instant }
impl Foto {
    /// Do mapa para a tela de 1920 × 1080.
    pub fn tela(&self, p: [f32; 2]) -> [f32; 2] { [p[0] * self.escala - self.pan[0] - self.canto[0], p[1] * self.escala - self.pan[1] - self.canto[1]] }
}

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static CURSOR: AtomicUsize = AtomicUsize::new(0);
/// O painel do tracker está em uso: o mapa do jogo não anda nem recebe cliques.
pub static SEGURA: AtomicBool = AtomicBool::new(false);
/// Para onde levar o mapa: posição, camada, desde quando e quantos quadros já tentou.
struct Ida { p: [f32; 2], camada: u8, desde: Instant, quadros: u32, /** De onde e quando o deslize começou. */ sai: Option<([f32; 2], Instant)>, fim: u8 }
static IDA: Mutex<Option<Ida>> = Mutex::new(None);
static TROCA: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static FOTOS: Mutex<VecDeque<Foto>> = Mutex::new(VecDeque::new());

// Onde ficam as coisas dentro do WorldMapDialog (executável 2.7.2.0).
const MENUS: usize = 0x98;
const AREA: usize = 0x27d8;
const CANTO: usize = AREA + 0x340;
const PAN: usize = AREA + 0x378;
const ESCALA: usize = AREA + 0x380;
const MODELO: usize = AREA + 0x360;
const CONTROLE: usize = 0x2db0;
const CAMADA: usize = 0x30dc;
/// Começo das funções do jogo que trocam o mapa: superfície e subterrâneo, Terras Intermédias e Terra das Sombras.
const SUBSOLO: [u8; 28] = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x83, 0xec, 0x40, 0x0f, 0xb6, 0xfa, 0x41, 0x0f, 0xb6, 0xf0, 0x8b, 0x91, 0x88, 0x0a, 0, 0];
const TERRAS: [u8; 28] = [0x48, 0x8b, 0xc4, 0x56, 0x57, 0x48, 0x81, 0xec, 0x88, 0, 0, 0, 0x8b, 0xf2, 0x48, 0x8b, 0xf9, 0x8b, 0x91, 0x88, 0x0a, 0, 0, 0x3b, 0xd6, 0x0f, 0x84, 0x81];

fn fotografa(d: usize) -> Option<Foto> {
    // Se uma atualização mudar a classe de lugar, melhor não desenhar nada do que desenhar errado.
    if ler::<usize>(d + CONTROLE)? != CURSOR.load(Relaxed) || ler::<usize>(d + CONTROLE + 0xf0)? != d + AREA { return None; }
    let escala: f32 = ler(d + ESCALA)?;
    let camada = match ler::<i32>(d + CAMADA)? { 0 => 0, 1 => 1, 10 => 2, _ => return None };
    let modelo: usize = ler(d + MODELO)?;
    (0.01..100.).contains(&escala).then_some(Foto { pan: ler(d + PAN)?, canto: ler(d + CANTO)?, escala, camada, cursor: ler(d + CONTROLE + 0xfc)?, eu: ler(modelo + 0x28)?, menu: ler::<i32>(d + MENUS)? > 1, quando: Instant::now() })
}
/// Leva o mapa até um ponto, agora ou assim que ele abrir.
pub fn ir(p: [f32; 2], camada: u8) { if let Ok(mut i) = IDA.lock() { *i = Some(Ida { p, camada, desde: Instant::now(), quadros: 0, sai: None, fim: 0 }); } }
/// Um passo da ida, dentro da atualização do mapa: primeiro a camada certa, depois um deslize curto.
fn leva(d: usize) {
    let Ok(mut l) = IDA.lock() else { return };
    let Some(i) = l.as_mut() else { return };
    if i.desde.elapsed().as_secs() > 20 { *l = None; return; }
    let Some(f) = fotografa(d) else { return };
    // Acabou de abrir: o jogo ainda está pondo o mapa em cima de você.
    let abriu = FOTOS.lock().is_ok_and(|l| l.len() < 4 || l[3].quando.elapsed().as_millis() > 400);
    if f.menu || abriu { return; }
    i.quadros += 1;
    if f.camada != i.camada {
        let (t, s) = (TROCA[1].load(Relaxed), TROCA[0].load(Relaxed));
        if i.quadros > 90 || t == 0 || s == 0 { *l = None; return; }
        if i.quadros % 15 != 1 { return; }
        unsafe {
            if (f.camada == 2) != (i.camada == 2) { transmute::<usize, unsafe extern "system" fn(usize, i32)>(t)(d, if i.camada == 2 { 10 } else { 0 }); }
            else { transmute::<usize, unsafe extern "system" fn(usize, u8, u8)>(s)(d, (i.camada == 1) as u8, 0); }
        }
        return;
    }
    let (de, q) = *i.sai.get_or_insert((f.cursor, Instant::now()));
    let k = (q.elapsed().as_secs_f32() / 0.35).min(1.);
    let s = 1. - (1. - k).powi(3);
    let p = if k < 1. { [de[0] + (i.p[0] - de[0]) * s, de[1] + (i.p[1] - de[1]) * s] } else { i.p };
    let c = d + CONTROLE;
    unsafe {
        // O cursor e os dois centros da vista (com o mouse eles se separam); o ímã e o deslize do jogo ficam soltos até chegar.
        for o in [0xfc, 0x104, 0x10c] { ptr::write_unaligned((c + o) as *mut [f32; 2], p); }
        for o in [0x114, 0x128, 0x150] { ptr::write((c + o) as *mut u8, 0); }
        for o in [0x118, 0x140] { ptr::write((c + o) as *mut usize, 0); }
    }
    if k >= 1. { i.fim += 1; if i.fim > 3 { *l = None; } }
}
/// A mira está num ponto que leva a outro lugar: o próximo toque (botão esquerdo ou A) é nosso.
pub static CLICA: AtomicBool = AtomicBool::new(false);
/// Houve um toque desses.
pub static CLICOU: AtomicBool = AtomicBool::new(false);
/// O botão do mouse quadro a quadro. Enquanto o clique é nosso, e um pouco depois de soltar, o jogo não o vê.
struct Clique { antes: bool, preso: bool, sobra: u8 }
impl Clique {
    /// Devolve (segurar o mapa, houve clique).
    fn passo(&mut self, baixo: bool, clica: bool) -> (bool, bool) {
        let (desceu, subiu) = (baixo && !self.antes, !baixo && self.antes);
        self.antes = baixo;
        if desceu && clica { self.preso = true; }
        if self.preso { if subiu { (self.preso, self.sobra) = (false, 3); } return (true, subiu); }
        let resta = self.sobra > 0;
        self.sobra = self.sobra.saturating_sub(1);
        (resta, false)
    }
}
static CLIQUE: Mutex<Clique> = Mutex::new(Clique { antes: false, preso: false, sobra: 0 });
fn clique() -> bool {
    let Ok(mut c) = CLIQUE.lock() else { return false };
    let (segura, foi) = c.passo(unsafe { GetAsyncKeyState(1) } < 0, CLICA.load(Relaxed));
    if foi { CLICOU.store(true, Relaxed); }
    segura
}
unsafe extern "system" fn atualiza(d: usize, dt: f32, entrada: usize, resto: usize) -> usize {
    leva(d);
    let clique = clique();
    let r = if SEGURA.load(Relaxed) || clique { 0 } else { unsafe { transmute::<usize, unsafe extern "system" fn(usize, f32, usize, usize) -> usize>(ORIGINAL.load(Relaxed))(d, dt, entrada, resto) } };
    if let (Some(f), Ok(mut l)) = (fotografa(d), FOTOS.lock()) { l.push_front(f); l.truncate(4); }
    r
}
/// O mapa como aparece no quadro que está saindo agora; `None` com o mapa fechado.
pub fn agora() -> Option<Foto> {
    let l = FOTOS.lock().ok()?;
    // O desenho do jogo sai um quadro depois da conta.
    let f = *l.get(1).or(l.front())?;
    (l.front()?.quando.elapsed().as_millis() < 250).then_some(f)
}

/// Procura no código do jogo o único lugar que começa assim.
pub fn funcao(assinatura: &[u8]) -> Option<usize> {
    let b = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let pe = b + ler::<u32>(b + 0x3c)? as usize;
    let (n, opt) = (ler::<u16>(pe + 6)? as usize, ler::<u16>(pe + 20)? as usize);
    let mut achei = vec![];
    for s in 0..n {
        let h = pe + 24 + opt + s * 40;
        let (tam, ini, car) = (ler::<u32>(h + 8)? as usize, ler::<u32>(h + 12)? as usize, ler::<u32>(h + 36)?);
        if car & 0x2000_0000 == 0 { continue; }
        let mut v = vec![0u8; 0x10_0000 + assinatura.len()];
        for o in (0..tam).step_by(0x10_0000) {
            let k = v.len().min(tam - o);
            // Uma página ilegível não esconde as outras.
            for (q, c) in v[..k].chunks_mut(0x1000).enumerate() { if !copia(b + ini + o + q * 0x1000, c.as_mut_ptr(), c.len()) { c.fill(0); } }
            achei.extend((0..k.saturating_sub(assinatura.len())).filter(|&q| v[q] == assinatura[0] && v[q..].starts_with(assinatura)).map(|q| b + ini + o + q));
        }
    }
    (achei.len() == 1).then(|| achei[0])
}

/// Endereço da tabela de funções de cada classe, pelo nome que o compilador deixa no executável.
fn tabelas(nomes: &[&str]) -> Option<Vec<usize>> {
    let b = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let pe = b + ler::<u32>(b + 0x3c)? as usize;
    let (n, opt) = (ler::<u16>(pe + 6)? as usize, ler::<u16>(pe + 20)? as usize);
    let mut partes = vec![];
    for s in 0..n {
        let h = pe + 24 + opt + s * 40;
        let (tam, ini, car) = (ler::<u32>(h + 8)? as usize, ler::<u32>(h + 12)? as usize, ler::<u32>(h + 36)?);
        if car & 0x2000_0000 != 0 || tam > 0x400_0000 { continue; }
        let mut v = vec![0u8; tam & !7];
        for (k, c) in v.chunks_mut(0x10000).enumerate() { copia(b + ini + k * 0x10000, c.as_mut_ptr(), c.len()); }
        partes.push((ini, v));
    }
    let u32s = |v: &[u8], o: usize| v.get(o..o + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()));
    nomes.iter().map(|nome| {
        let agulha = format!(".?AV{nome}@CS@@\0").into_bytes();
        // Descritor do tipo → localizador do objeto → a posição logo antes da tabela.
        let tipo = partes.iter().find_map(|(ini, v)| v.windows(agulha.len()).position(|w| w == agulha).map(|o| ini + o - 16))? as u32;
        let loc = partes.iter().find_map(|(ini, v)| (0..v.len().saturating_sub(24)).step_by(4).find(|&o| u32s(v, o + 12) == tipo && u32s(v, o) == 1 && u32s(v, o + 4) == 0 && u32s(v, o + 20) as usize == ini + o).map(|o| b + ini + o))?;
        partes.iter().find_map(|(ini, v)| v.chunks_exact(8).position(|c| c == loc.to_le_bytes()).map(|k| b + ini + k * 8 + 8))
    }).collect()
}
/// Liga a observação do mapa. Devolve o que aconteceu, para o registro.
pub fn ligar() -> Result<(), &'static str> {
    let t = tabelas(&["WorldMapDialog", "WorldMapCursorControl"]).ok_or("não achei as classes do mapa")?;
    let vaga = t[0] + 2 * 8;
    ORIGINAL.store(ler(vaga).ok_or("tabela ilegível")?, Relaxed);
    CURSOR.store(t[1], Relaxed);
    for (v, a) in TROCA.iter().zip([&SUBSOLO, &TERRAS]) { v.store(funcao(a).unwrap_or(0), Relaxed); }
    let mut antes = 0;
    unsafe {
        if VirtualProtect(vaga as _, 8, PAGE_READWRITE, &mut antes) == 0 { return Err("tabela protegida"); }
        ptr::write_volatile(vaga as *mut usize, atualiza as *const () as usize);
        VirtualProtect(vaga as _, 8, antes, &mut antes);
    }
    Ok(())
}

#[cfg(test)]
impl Default for Foto {
    fn default() -> Self { Foto { pan: [0.; 2], canto: [0.; 2], escala: 1., camada: 0, cursor: [0.; 2], eu: [0.; 2], menu: false, quando: Instant::now() } }
}
#[cfg(test)]
impl Foto {
    pub fn em(p: [f32; 2], escala: f32, camada: u8) -> Self { Foto { pan: [p[0] * escala - 960., p[1] * escala - 540.], escala, camada, cursor: p, eu: p, ..Default::default() } }
}
#[test]
fn clique_no_ponto() {
    let mut c = Clique { antes: false, preso: false, sobra: 0 };
    // Fora de um ponto o jogo vê tudo, mesmo arrastando para cima de um.
    assert_eq!([(true, false), (true, true), (false, true)].map(|(b, k)| c.passo(b, k)), [(false, false); 3]);
    // Num ponto: segura do toque até três quadros depois de soltar, e conta um clique só.
    let l = [(true, true), (true, false), (false, false), (false, false), (false, false), (false, false), (false, false)].map(|(b, k)| c.passo(b, k));
    assert_eq!(l, [(true, false), (true, false), (true, true), (true, false), (true, false), (true, false), (false, false)]);
}
