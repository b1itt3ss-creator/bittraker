//! Dark Souls III: aberto pelo tracker, o jogo fica fora da rede, conta onde você está e o que já tem, e o menu de vídeo ganha a janela sem bordas.
//! O código do jogo não é mudado. A opção do menu entra trocando três ponteiros de uma tabela dele, só na memória; a rede é barrada nas funções do Windows.
use crate::abiotic::Olho;
use crate::eldenring::{copia, ler, Cab, Canal};
use crate::souls;
use hudhook::mh::{MhHook, MH_ApplyQueued, MH_Initialize};
use hudhook::windows::Win32::Foundation::{HWND, RECT};
use hudhook::windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use hudhook::windows::Win32::UI::WindowsAndMessaging::{AdjustWindowRect, GetWindowLongW, GetWindowRect, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, WINDOW_STYLE, WS_OVERLAPPEDWINDOW, WS_POPUP};
use std::ffi::{c_char, c_void, CStr};
use std::mem::transmute;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Duration;
use std::{fs, ptr, thread};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};

pub fn aqui() -> bool { souls::qual() == Some(souls::Qual::Tres) }
pub fn base() -> usize { static B: OnceLock<usize> = OnceLock::new(); *B.get_or_init(|| unsafe { GetModuleHandleW(ptr::null()) } as usize) }
/// Os endereços daqui são da versão 1.15.2, a última do jogo.
fn conhecida() -> bool { static C: OnceLock<bool> = OnceLock::new(); *C.get_or_init(|| souls::versao() == Some(0x639c_4ddd)) }
const MARCAS: usize = 0x475_2f68;
const MUNDO: usize = 0x477_fdb8;
const DADOS: usize = 0x475_72b8;
const LUGAR: usize = 0x475_abd0;
const JANELA: usize = 0x489_f118;

// ---- fora da rede
static CONECTA: AtomicUsize = AtomicUsize::new(0);
static CONECTA_WSA: AtomicUsize = AtomicUsize::new(0);
static ENVIA: AtomicUsize = AtomicUsize::new(0);
static ENVIA_WSA: AtomicUsize = AtomicUsize::new(0);
const SEM_REDE: i32 = 10051;
const SEM_NOME: i32 = 11001;
/// O próprio PC continua valendo: a Steam conversa com o jogo por ele.
unsafe fn daqui(a: *const u8) -> bool {
    if a.is_null() { return true; }
    unsafe { match a.cast::<u16>().read_unaligned() { 1 => true, 2 => *a.add(4) == 127, 23 => (0..15).all(|i| *a.add(8 + i) == 0) && *a.add(23) == 1, _ => false } }
}
fn erro(n: i32) {
    static F: OnceLock<usize> = OnceLock::new();
    let f = *F.get_or_init(|| rede(c"WSASetLastError").unwrap_or(0));
    if f != 0 { unsafe { transmute::<usize, extern "system" fn(i32)>(f)(n) } }
}
unsafe extern "system" fn conecta(s: usize, a: *const u8, n: i32) -> i32 { unsafe { if daqui(a) { return transmute::<usize, unsafe extern "system" fn(usize, *const u8, i32) -> i32>(CONECTA.load(Relaxed))(s, a, n); } } erro(SEM_REDE); -1 }
unsafe extern "system" fn conecta_wsa(s: usize, a: *const u8, n: i32, b: usize, c: usize, d: usize, e: usize) -> i32 { unsafe { if daqui(a) { return transmute::<usize, unsafe extern "system" fn(usize, *const u8, i32, usize, usize, usize, usize) -> i32>(CONECTA_WSA.load(Relaxed))(s, a, n, b, c, d, e); } } erro(SEM_REDE); -1 }
unsafe extern "system" fn envia(s: usize, b: *const u8, n: i32, f: i32, a: *const u8, l: i32) -> i32 { unsafe { if daqui(a) { return transmute::<usize, unsafe extern "system" fn(usize, *const u8, i32, i32, *const u8, i32) -> i32>(ENVIA.load(Relaxed))(s, b, n, f, a, l); } } erro(SEM_REDE); -1 }
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn envia_wsa(s: usize, b: usize, n: u32, e: usize, f: u32, a: *const u8, l: i32, o: usize, c: usize) -> i32 { unsafe { if daqui(a) { return transmute::<usize, unsafe extern "system" fn(usize, usize, u32, usize, u32, *const u8, i32, usize, usize) -> i32>(ENVIA_WSA.load(Relaxed))(s, b, n, e, f, a, l, o, c); } } erro(SEM_REDE); -1 }
/// Todos os pedidos de endereço de um site: não existe. O jogo então segue sozinho no modo offline.
unsafe extern "system" fn sem_nome(_: usize, _: usize, _: usize, _: usize) -> i32 { erro(SEM_NOME); SEM_NOME }
unsafe extern "system" fn sem_dono(_: usize) -> usize { erro(SEM_NOME); 0 }

pub fn funcao(dll: &str, nome: &CStr) -> Option<usize> {
    let d: Vec<u16> = dll.encode_utf16().chain([0]).collect();
    unsafe { GetProcAddress(LoadLibraryW(d.as_ptr()), nome.as_ptr().cast::<c_char>().cast()) }.map(|f| f as usize)
}
fn rede(nome: &CStr) -> Option<usize> { funcao("ws2_32.dll", nome) }
pub fn desvia(de: usize, para: usize, original: Option<&AtomicUsize>) -> Option<()> {
    unsafe {
        let h = MhHook::new(de as _, para as _).ok()?;
        if let Some(o) = original { o.store(h.trampoline() as usize, Relaxed); }
        h.queue_enable().ok()
    }
}
/// Fecha a rede antes de o jogo começar a rodar. Só depois do aviso em `overlay-….rede` o tracker deixa o jogo seguir.
pub fn sem_rede(aviso: PathBuf) {
    let feito = (|| {
        let _ = unsafe { MH_Initialize() };
        for (n, f, o) in [(c"connect", conecta as *const () as usize, Some(&CONECTA)), (c"WSAConnect", conecta_wsa as *const () as usize, Some(&CONECTA_WSA)), (c"sendto", envia as *const () as usize, Some(&ENVIA)), (c"WSASendTo", envia_wsa as *const () as usize, Some(&ENVIA_WSA)),
            (c"getaddrinfo", sem_nome as *const () as usize, None), (c"GetAddrInfoW", sem_nome as *const () as usize, None), (c"GetAddrInfoExW", sem_nome as *const () as usize, None), (c"GetAddrInfoExA", sem_nome as *const () as usize, None), (c"gethostbyname", sem_dono as *const () as usize, None)] {
            // O Proton não tem esta: o jogo também não consegue chamar o que não existe. Qualquer outra que falte cancela tudo.
            let Some(de) = rede(n) else { if n == c"GetAddrInfoExA" { continue } return None };
            desvia(de, f, o)?;
        }
        unsafe { MH_ApplyQueued() }.ok().ok()
    })();
    if feito.is_some() { let _ = fs::write(aviso, "ok"); }
}

// ---- o que está acontecendo, para o tracker
/// Os blocos de marcas em uso: onde começam e quantos bytes têm. É a mesma ordem do save.
fn marcas() -> Option<(usize, usize)> {
    let m: usize = ler(base() + MARCAS)?;
    if m == 0 { return None; }
    let (o, n): (usize, usize) = (ler(m)?, ler(m + 0x10)?);
    (o != 0 && (0x500..=0x10_0000).contains(&n)).then_some((o, n / 128 * 128))
}
fn jogador() -> Option<usize> { ler::<usize>(ler::<usize>(base() + MUNDO)?.checked_add(0x80)?).filter(|p| *p != 0) }
/// Leste, altura e norte.
fn posicao() -> Option<[f32; 3]> {
    let p: [f32; 3] = ler(ler::<usize>(ler::<usize>(jogador()? + 0x1f90)?.checked_add(0x68)?)?.checked_add(0x80)?)?;
    p.iter().all(|x| x.is_finite() && x.abs() < 1e5).then_some(p)
}
/// O mapa onde você está: área no byte de cima, depois o bloco.
fn mapa() -> Option<u32> { ler::<u32>(jogador()? + BLOCO).filter(|m| (30..=54).contains(&(m >> 24))) }
const BLOCO: usize = 0x1fe0;
fn pessoa() -> Option<usize> { ler::<usize>(ler::<usize>(base() + DADOS)?.checked_add(0x10)?).filter(|p| *p != 0) }
/// Tudo o que você tem agora: bolsa, itens-chave e baú, como (item com a categoria no topo, quantidade).
fn itens() -> Option<Vec<[u32; 2]>> {
    let g = pessoa()?;
    let bau = ler::<usize>(g + 0x7b0)?;
    let mut v = vec![];
    for d in [g + 0x3e0, bau.wrapping_add(0x10)].into_iter().take(1 + (bau != 0) as usize) {
        for (quantos, lista) in [(4, 8), (0x14, 0x18)] {
            let (n, l): (u32, usize) = (ler(d + quantos)?, ler(d + lista)?);
            if n > 0x800 { return None; }
            let mut b = vec![[0u32; 4]; n as usize];
            if l == 0 || !copia(l, b.as_mut_ptr().cast(), b.len() * 16) { continue; }
            v.extend(b.iter().filter(|c| c[0] != 0 && c[1] != u32::MAX && c[2] > 0).map(|c| [c[1], c[2]]));
        }
    }
    v.truncate(6000);
    Some(v)
}
/// `bordas`: pôr a janela sem bordas nas opções de vídeo do jogo.
pub fn iniciar(dados: PathBuf, bordas: bool) {
    if !aqui() { return; }
    if !conhecida() { let _ = fs::write(dados.join("darksouls3-overlay.log"), "versão do jogo desconhecida\n"); return; }
    JANELA_SEM_BORDAS.store(bordas && fs::read_to_string(dados.join(ESCOLHA)).is_ok_and(|t| t.trim() == "sem bordas"), Relaxed);
    let _ = ONDE.set(dados.join(ESCOLHA));
    let menu = if bordas { opcao() } else { None };
    let mouse = mouse();
    let _ = fs::write(dados.join("darksouls3-overlay.log"), format!("opção no menu: {}\nmouse do jogo: {}\nteclado do jogo: {}\n", menu.is_some(), mouse.is_some(), crate::controle::ligar_teclado().join(", ")));
    if bordas { thread::spawn(|| { let mut mexi = false; loop { moldura(&mut mexi); thread::sleep(Duration::from_millis(300)); } }); }
    thread::spawn(|| for _ in 0..60 { if crate::controle::ligar().is_ok() { break; } thread::sleep(Duration::from_secs(1)); });
    thread::spawn(move || {
        let Some(mut canal) = Canal::novo() else { return };
        loop {
            let nome: [u16; 16] = pessoa().and_then(|p| ler(p + 0x88)).unwrap_or_default();
            // No menu inicial o jogo já tem um personagem vazio.
            let (p, m) = posicao().zip(mapa()).filter(|_| nome[0] != 0).map_or(([0.; 4], 0), |(p, m)| ([p[0], p[1], p[2], crate::souls::direcao()], m));
            canal.manda(Cab { magica: 0, vez: 0, blocos: 0, mapa: m, pos: p, nome }, marcas(), 128, &itens().unwrap_or_default());
            thread::sleep(Duration::from_millis(250));
        }
    });
}

// ---- a câmera
/// Um objeto de câmera, se for um: matriz (direita, cima, frente, lugar), abertura na vertical e proporção.
pub fn quadro(c: usize) -> Option<([f32; 16], [f32; 2])> {
    let (m, a): ([f32; 16], [f32; 2]) = (ler(c.checked_add(0x10)?)?, ler(c + 0x50)?);
    (matriz(&m) && (0.2..2.5).contains(&a[0]) && (0.8..4.).contains(&a[1])).then_some((m, a))
}
/// Três direções de tamanho um e a quarta linha de um lugar.
pub fn matriz(m: &[f32; 16]) -> bool {
    let e = |i: usize, j: usize| (0..3).map(|k| m[i * 4 + k] * m[j * 4 + k]).sum::<f32>();
    (0..3).all(|i| (e(i, i) - 1.).abs() < 0.01) && e(0, 2).abs() < 0.01 && m[15] == 1.
}
fn camera() -> Option<([f32; 16], [f32; 2])> {
    static ACHADA: AtomicUsize = AtomicUsize::new(0);
    let l: usize = ler(base() + LUGAR)?;
    let caminho = ACHADA.load(Relaxed);
    if caminho != 0 { return quadro(ler::<usize>(ler::<usize>(l + (caminho >> 16))?.checked_add(caminho & 0xffff)?)?); }
    let eu = posicao()?;
    for a in [0x28usize, 0x18] { let Some(o) = ler::<usize>(l + a) else { continue }; for b in (0..0x200usize).step_by(8) {
        if let Some(r) = ler::<usize>(o.wrapping_add(b)).and_then(quadro) && (0..3).map(|k| (r.0[12 + k] - eu[k]).powi(2)).sum::<f32>() < 400. { ACHADA.store(a << 16 | b, Relaxed); return Some(r); }
    } }
    None
}
pub fn olho() -> Option<Olho> {
    let ((m, a), p) = (camera()?, posicao()?);
    Some(souls::olho_de(m, a, p, mapa()))
}

// ---- com o mapa aberto, o mouse é dele
static LE_MOUSE: AtomicUsize = AtomicUsize::new(0);
static DADOS_MOUSE: AtomicUsize = AtomicUsize::new(0);
static LE_TECLADO: AtomicUsize = AtomicUsize::new(0);
static DADOS_TECLADO: AtomicUsize = AtomicUsize::new(0);
static POE_CURSOR: AtomicUsize = AtomicUsize::new(0);
pub static MAPA: AtomicBool = AtomicBool::new(false);
type Estado = unsafe extern "system" fn(usize, u32, *mut u8) -> i32;
type Fila = unsafe extern "system" fn(usize, u32, *mut c_void, *mut u32, u32) -> i32;
/// O teclado tem funções só dele no DirectInput. Com o mapa ou a pesquisa do menu, as teclas não chegam ao jogo.
unsafe extern "system" fn le_teclado(d: usize, n: u32, b: *mut u8) -> i32 {
    let r = unsafe { transmute::<usize, Estado>(LE_TECLADO.load(Relaxed))(d, n, b) };
    #[cfg(feature = "controle-falso")]
    let r = if n == 256 && !b.is_null() { crate::teste::direto(unsafe { std::slice::from_raw_parts_mut(b, 256) }); 0 } else { r };
    if r >= 0 && n == 256 && !b.is_null() { hudhook::typing::mask(unsafe { std::slice::from_raw_parts_mut(b, 256) }); }
    r
}
unsafe extern "system" fn dados_teclado(d: usize, n: u32, b: *mut c_void, q: *mut u32, f: u32) -> i32 {
    let r = unsafe { transmute::<usize, Fila>(DADOS_TECLADO.load(Relaxed))(d, n, b, q, f) };
    // Cada evento começa com a tecla e o valor. Os que são nossos saem da fila. O bit 0 é só uma olhada: não conta.
    if r >= 0 && f & 1 == 0 && n >= 8 && !b.is_null() && !q.is_null() {
        let (b, mut fica) = (b.cast::<u8>(), 0usize);
        for k in 0..unsafe { *q } as usize {
            let de = unsafe { b.add(k * n as usize) };
            let [tecla, valor] = unsafe { ptr::read_unaligned(de.cast::<[u32; 2]>()) };
            if hudhook::typing::queued(tecla as usize, valor & 0x80 != 0) { continue; }
            unsafe { ptr::copy(de, b.add(fica * n as usize), n as usize); }
            fica += 1;
        }
        unsafe { *q = fica as u32; }
    }
    r
}
unsafe extern "system" fn le_mouse(d: usize, n: u32, b: *mut u8) -> i32 {
    let r = unsafe { transmute::<usize, Estado>(LE_MOUSE.load(Relaxed))(d, n, b) };
    // Num Windows em que o teclado divida a função com o mouse: 256 bytes é o teclado; 16 ou 20, o mouse.
    if r >= 0 && n == 256 && !b.is_null() { hudhook::typing::mask(unsafe { std::slice::from_raw_parts_mut(b, 256) }); }
    if r >= 0 && n <= 20 && !b.is_null() && MAPA.load(Relaxed) { unsafe { ptr::write_bytes(b, 0, n as usize); } }
    r
}
unsafe extern "system" fn dados_mouse(d: usize, n: u32, b: *mut c_void, q: *mut u32, f: u32) -> i32 {
    let r = unsafe { transmute::<usize, Fila>(DADOS_MOUSE.load(Relaxed))(d, n, b, q, f) };
    if r >= 0 && !q.is_null() && MAPA.load(Relaxed) { unsafe { *q = 0; } }
    r
}
/// O jogo prende o cursor no meio da tela enquanto se joga. O cursor é o do Windows: com outra janela na frente ele não pode mexer.
unsafe extern "system" fn poe_cursor(x: i32, y: i32) -> i32 { if cfg!(feature = "controle-falso") || MAPA.load(Relaxed) || !crate::controle::na_frente() { return 1; } unsafe { transmute::<usize, unsafe extern "system" fn(i32, i32) -> i32>(POE_CURSOR.load(Relaxed))(x, y) } }
pub fn mouse() -> Option<()> {
    type G = (u32, u16, u16, [u8; 8]);
    const D8W: G = (0xbf79_8031, 0x483a, 0x4da2, [0xaa, 0x99, 0x5d, 0x64, 0xed, 0x36, 0x97, 0x00]);
    const TECLADO: G = (0x6f1d_2b61, 0xd5a0, 0x11cf, [0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0]);
    const RATO: G = (0x6f1d_2b60, 0xd5a0, 0x11cf, [0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0]);
    #[repr(C)] struct Guid(u32, u16, u16, [u8; 8]);
    let g = |g: G| Guid(g.0, g.1, g.2, g.3);
    unsafe {
        // Um mouse e um teclado só para achar as funções: elas são as mesmas que o jogo usa.
        let cria: unsafe extern "system" fn(usize, u32, *const Guid, *mut *mut *mut usize, usize) -> i32 = transmute(funcao("dinput8.dll", c"DirectInput8Create")?);
        let (mut di, mut d) = (ptr::null_mut::<*mut usize>(), ptr::null_mut::<*mut usize>());
        if cria(base(), 0x800, &g(D8W), &mut di, 0) < 0 || di.is_null() { return None; }
        let novo: unsafe extern "system" fn(*mut *mut usize, *const Guid, *mut *mut *mut usize, usize) -> i32 = transmute(*(*di).add(3));
        let solta = |o: *mut *mut usize| { transmute::<usize, unsafe extern "system" fn(*mut *mut usize) -> u32>(*(*o).add(2))(o); };
        if novo(di, &g(RATO), &mut d, 0) < 0 || d.is_null() { solta(di); return None; }
        let (estado, dados) = (*(*d).add(9), *(*d).add(10));
        let mut t = ptr::null_mut::<*mut usize>();
        let teclas = (novo(di, &g(TECLADO), &mut t, 0) >= 0 && !t.is_null()).then(|| { let f = (*(*t).add(9), *(*t).add(10)); solta(t); f });
        solta(d); solta(di);
        if let Some((e, q)) = teclas {
            if e != estado { desvia(e, le_teclado as *const () as usize, Some(&LE_TECLADO))?; }
            if q != dados { desvia(q, dados_teclado as *const () as usize, Some(&DADOS_TECLADO))?; }
        }
        desvia(estado, le_mouse as *const () as usize, Some(&LE_MOUSE))?;
        desvia(dados, dados_mouse as *const () as usize, Some(&DADOS_MOUSE))?;
        desvia(funcao("user32.dll", c"SetCursorPos")?, poe_cursor as *const () as usize, Some(&POE_CURSOR))?;
        MH_ApplyQueued().ok().ok()
    }
}

// ---- a janela sem bordas no menu de vídeo
/// Três funções da linha "Modo de tela": montar a lista, gravar e ler a escolha. (vaga na tabela, a função original)
const LISTA: (usize, usize) = (0x28c_7ab8, 0xab_4af0);
const GRAVA: (usize, usize) = (0x28c_7a78, 0xab_5140);
const LE: (usize, usize) = (0x28c_7a38, 0xab_4ad0);
const ESCOLHA: &str = "darksouls3-janela.txt";
static JANELA_SEM_BORDAS: AtomicBool = AtomicBool::new(false);
static ONDE: OnceLock<PathBuf> = OnceLock::new();

fn opcao() -> Option<()> {
    troca(&[(LISTA, lista as *const () as usize), (GRAVA, grava as *const () as usize), (LE, le as *const () as usize)])
}
/// Troca ponteiros de uma tabela do jogo, só se todos forem os que se espera. ((vaga, a função original), a minha)
pub fn troca(vagas: &[((usize, usize), usize)]) -> Option<()> {
    if !vagas.iter().all(|((v, f), _)| ler::<usize>(base() + v) == Some(base() + f)) { return None; }
    for &((v, _), minha) in vagas {
        let (o, mut antes) = (base() + v, 0);
        unsafe {
            if VirtualProtect(o as _, 8, PAGE_READWRITE, &mut antes) == 0 { return None; }
            ptr::write(o as *mut usize, minha);
            VirtualProtect(o as _, 8, antes, &mut antes);
        }
    }
    Some(())
}
/// 1 é tela cheia e 0 é janela, no jogo; 2 é daqui.
unsafe extern "system" fn lista(eu: usize, saida: *mut u8) -> *mut u8 {
    unsafe {
        let r = transmute::<usize, unsafe extern "system" fn(usize, *mut u8) -> *mut u8>(base() + LISTA.1)(eu, saida);
        const T: usize = 0x78;
        let (n, v) = (r.add(0xf08).cast::<usize>(), r.add(r.align_offset(8)));
        // Textos curtos moram dentro do próprio item: a cópia vale. Os dois vêm vazios, com o texto à parte.
        if *n == 2 && [0x28, 0x60].iter().all(|o| *v.add(T + o).cast::<usize>() == 7) {
            static TEXTO: OnceLock<Vec<u16>> = OnceLock::new();
            let t = TEXTO.get_or_init(|| idioma::tr("Janela sem bordas").encode_utf16().chain([0]).collect());
            ptr::copy_nonoverlapping(v.add(T), v.add(2 * T), T);
            *v.add(2 * T) = 2;
            *v.add(2 * T + 8).cast::<*const u16>() = t.as_ptr();
            *n = 3;
        }
        r
    }
}
unsafe extern "system" fn grava(eu: usize, v: *const u8) {
    let q = unsafe { *v };
    // Voltar para a tela cheia não apaga a escolha: se a pessoa desistir na confirmação, o jogo volta para a janela de antes.
    if q != 1 {
        JANELA_SEM_BORDAS.store(q == 2, Relaxed);
        if let Some(f) = ONDE.get() { let _ = fs::write(f, if q == 2 { "sem bordas" } else { "" }); }
    }
    let q = (q == 1) as u8;
    unsafe { transmute::<usize, unsafe extern "system" fn(usize, *const u8)>(base() + GRAVA.1)(eu, &q) }
}
unsafe extern "system" fn le(eu: usize) -> u8 {
    let r = unsafe { transmute::<usize, unsafe extern "system" fn(usize) -> u8>(base() + LE.1)(eu) };
    if r == 0 && JANELA_SEM_BORDAS.load(Relaxed) { 2 } else { r }
}
/// Com o jogo em janela e a opção escolhida, tira a moldura e ocupa o monitor onde ela está; sem a opção, devolve a moldura que eu tirei.
fn moldura(mexi: &mut bool) {
    let Some(o) = ler::<usize>(base() + JANELA).filter(|o| *o != 0) else { return };
    let (Some(h), Some(modo), Some([larg, alt])) = (ler::<isize>(o + 8), ler::<u32>(o + 0x78), ler::<[i32; 2]>(o + 0x68)) else { return };
    if h == 0 || modo != 0 { return; }
    let (h, quer) = (HWND(h as _), JANELA_SEM_BORDAS.load(Relaxed));
    unsafe {
        let estilo = GetWindowLongW(h, GWL_STYLE) as u32;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if estilo == 0 || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return; }
        let poe = |estilo: u32, r: RECT| { SetWindowLongW(h, GWL_STYLE, estilo as i32); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER); };
        if quer {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            if estilo & WS_OVERLAPPEDWINDOW.0 != 0 || r != m.rcMonitor { *mexi = true; poe(estilo & !WS_OVERLAPPEDWINDOW.0 | WS_POPUP.0, m.rcMonitor); }
        } else if *mexi {
            *mexi = false;
            let estilo = estilo & !WS_POPUP.0 | 0xca_0000;
            let mut r = RECT { left: 0, top: 0, right: larg, bottom: alt };
            let _ = AdjustWindowRect(&mut r, WINDOW_STYLE(estilo), false);
            let (l, a, t) = (r.right - r.left, r.bottom - r.top, m.rcWork);
            let (x, y) = (t.left + ((t.right - t.left - l) / 2).max(0), t.top + ((t.bottom - t.top - a) / 2).max(0));
            poe(estilo, RECT { left: x, top: y, right: x + l, bottom: y + a });
        }
    }
}
