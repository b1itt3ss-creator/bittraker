//! A rede fechada do jogo no Linux. No Windows basta o gancho do overlay na `ws2_32.dll`; no Proton a Steam roda como programa do Linux e não passa por ela.
//! Então o jogo offline nasce numa rede vazia, dada pelo próprio sistema, com uma passagem só: a porta deste PC por onde ele fala com a Steam.
//! O programa se chama de novo com `--cerca` porque o Linux só deixa trocar de rede quem ainda tem uma linha só.
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, thread};

pub const ARGUMENTO: &str = "--cerca";
const PONTE: &str = "--ponte";
/// Onde a Steam do Linux atende os jogos.
pub const PORTA: u16 = 57343;

unsafe extern "C" {
    fn unshare(o_que: i32) -> i32;
    fn ioctl(fd: i32, pedido: std::ffi::c_ulong, ...) -> i32;
    fn getuid() -> u32;
    fn getgid() -> u32;
}

/// Se o programa foi chamado como cerca ou ponte, faz isso e não volta. Tem de ser a primeira coisa do `main`.
pub fn se_chamada() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some(ARGUMENTO) if a.len() > 3 => std::process::exit(cerca(a[2] != "aberta", &a[3..])),
        Some(PONTE) if a.len() == 3 => { let _ = ponte(Path::new(&a[2])); std::process::exit(1) }
        _ => {}
    }
}
fn cerca(fechada: bool, a: &[String]) -> i32 {
    let _passagem = if fechada { match fecha() { Ok(p) => Some(p), Err(e) => { eprintln!("Bittraker: a rede não fechou: {e}"); super::sem_cerca(a); return 97; } } } else { None };
    match Command::new(&a[0]).args(&a[1..]).status() { Ok(s) => s.code().unwrap_or(1), Err(e) => { eprintln!("Bittraker: {e}"); 98 } }
}

struct Passagem { ponte: std::process::Child, arquivo: PathBuf }
impl Drop for Passagem { fn drop(&mut self) { let _ = self.ponte.kill(); let _ = self.ponte.wait(); let _ = fs::remove_file(&self.arquivo); } }

fn fecha() -> io::Result<Passagem> {
    let pasta = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()).ok_or_else(|| io::Error::other("sem XDG_RUNTIME_DIR"))?;
    let arquivo = pasta.join(format!("bittraker-{}.steam", std::process::id()));
    let _ = fs::remove_file(&arquivo);
    // A ponte nasce antes, na rede de fora, e fecha junto com a cerca.
    let ponte = crate::sistema::oculto(Command::new(std::env::current_exe()?)).arg(PONTE).arg(&arquivo).spawn()?;
    let p = Passagem { ponte, arquivo };
    for _ in 0..100 { if p.arquivo.exists() { break; } thread::sleep(Duration::from_millis(20)); }
    if !p.arquivo.exists() { return Err(io::Error::other("a ponte não abriu")); }

    const USUARIO: i32 = 0x1000_0000;
    const REDE: i32 = 0x4000_0000;
    // SAFETY: chamadas sem ponteiro.
    let (u, g) = unsafe { (getuid(), getgid()) };
    if unsafe { unshare(USUARIO | REDE) } != 0 { return Err(io::Error::last_os_error()); }
    fs::write("/proc/self/setgroups", "deny")?;
    fs::write("/proc/self/uid_map", format!("{u} {u} 1"))?;
    fs::write("/proc/self/gid_map", format!("{g} {g} 1"))?;
    liga_o_proprio_pc()?;
    if !vazia()? { return Err(io::Error::other("sobrou uma rede")); }
    let l = TcpListener::bind(("127.0.0.1", PORTA))?;
    let caminho = p.arquivo.clone();
    thread::spawn(move || for c in l.incoming().flatten() { let caminho = caminho.clone(); thread::spawn(move || if let Ok(s) = UnixStream::connect(caminho) { let _ = troca(&c, &s, |c, m| c.shutdown(m), |s, m| s.shutdown(m), TcpStream::try_clone, UnixStream::try_clone); }); });
    Ok(p)
}
fn liga_o_proprio_pc() -> io::Result<()> {
    const SIOCSIFFLAGS: std::ffi::c_ulong = 0x8914;
    const LIGADA: i16 = 0x1 | 0x40;
    // O `struct ifreq`: o nome em 16 bytes e, aqui, as marcas.
    #[repr(C)]
    struct Pedido { nome: [u8; 16], marcas: i16, resto: [u8; 22] }
    let mut r = Pedido { nome: [0; 16], marcas: LIGADA, resto: [0; 22] };
    r.nome[..2].copy_from_slice(b"lo");
    let s = std::net::UdpSocket::bind("0.0.0.0:0")?;
    // SAFETY: `r` tem o tamanho do `ifreq` e vive até o fim da chamada.
    if unsafe { ioctl(s.as_raw_fd(), SIOCSIFFLAGS, &mut r as *mut Pedido) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
/// Nenhuma saída: sem rota, nada chega a outro PC.
fn vazia() -> io::Result<bool> { Ok(fs::read_to_string("/proc/net/route")?.lines().skip(1).count() == 0 && fs::read_to_string("/proc/net/ipv6_route").unwrap_or_default().lines().all(|l| l.ends_with("lo"))) }

fn ponte(arquivo: &Path) -> io::Result<()> {
    let l = UnixListener::bind(arquivo)?;
    fs::set_permissions(arquivo, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    for s in l.incoming().flatten() {
        thread::spawn(move || if let Ok(c) = TcpStream::connect(("127.0.0.1", PORTA)) { let _ = troca(&c, &s, |c, m| c.shutdown(m), |s, m| s.shutdown(m), TcpStream::try_clone, UnixStream::try_clone); });
    }
    Ok(())
}
/// Leva o que chega de um lado para o outro, nos dois sentidos, até os dois acabarem.
fn troca<A: Read + Write + Send, B: Read + Write + Send>(a: &A, b: &B, fa: fn(&A, Shutdown) -> io::Result<()>, fb: fn(&B, Shutdown) -> io::Result<()>, ca: fn(&A) -> io::Result<A>, cb: fn(&B) -> io::Result<B>) -> io::Result<()> {
    let (mut a1, mut a2, mut b1, mut b2) = (ca(a)?, ca(a)?, cb(b)?, cb(b)?);
    thread::scope(|s| {
        s.spawn(move || { let _ = io::copy(&mut a1, &mut b1); let _ = fb(&b1, Shutdown::Write); });
        let _ = io::copy(&mut b2, &mut a2);
        let _ = fa(&a2, Shutdown::Write);
    });
    Ok(())
}
