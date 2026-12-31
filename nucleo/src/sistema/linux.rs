//! O lado do Linux. Abrir o jogo com o overlay fica em `abrir/linux.rs`.
use super::Pasta;
use idioma::tr;
use std::path::PathBuf;
use std::process::{Child, Command};

pub const PROGRAMA: &str = "bittraker";
pub const EXTRATOR: &str = "extrator";
pub const NADA: &str = "/dev/null";
/// O que vai no nome dos arquivos do lançamento: os do Windows trazem `.exe` e não servem aqui.
pub const SUFIXO: &str = "-linux";
/// Como começa um programa deste sistema, e os que vêm no pacote do Bittraker.
pub const MARCA: &[u8] = b"\x7fELF";
pub const PROGRAMAS: &[&str] = &[PROGRAMA, "overlay.dll", "ajudante.exe"];

pub fn caminho(c: &str) -> String { c.into() }
pub fn portugues() -> bool { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|t| !t.is_empty())).is_some_and(|t| t.starts_with("pt")) }
pub fn avisa(e: &str) { eprintln!("Bittraker: {e}"); let _ = Command::new("notify-send").args(["-u", "critical", "Bittraker", e]).status(); }
/// Uma trava num arquivo da pasta de execução do usuário: some sozinha quando o programa fecha.
pub fn primeiro() -> bool {
    static TRAVA: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    let d = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let Ok(f) = std::fs::File::create(d.join("bittraker.trava")) else { return true };
    let livre = f.try_lock().is_ok();
    let _ = TRAVA.set(f);
    livre
}
pub fn espera_fechar(pid: u32) { let p = PathBuf::from(format!("/proc/{pid}")); for _ in 0..200 { if !p.exists() { return; } std::thread::sleep(std::time::Duration::from_millis(100)); } }

pub fn steam() -> Option<PathBuf> {
    let casa = PathBuf::from(std::env::var_os("HOME")?);
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|c| casa.join(c)).find(|c| c.join("steamapps").is_dir())
}
/// A conta que entrou por último, em `loginusers.vdf`. O número da conta são os 32 bits de baixo do SteamID64.
pub fn conta_da_steam() -> u32 {
    let t = steam().and_then(|s| std::fs::read_to_string(s.join("config/loginusers.vdf")).ok()).unwrap_or_default();
    ultima_conta(&t)
}
fn ultima_conta(vdf: &str) -> u32 {
    let mut id = 0;
    for l in vdf.lines() {
        let q: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
        match q[..] { [n] => if let Ok(n) = n.parse::<u64>() { id = n as u32 }, [k, "1"] if ["MostRecent", "AutoLogin"].iter().any(|q| k.eq_ignore_ascii_case(q)) => return id, _ => {} }
    }
    0
}
#[test]
fn acha_a_ultima_conta() {
    let v = "\"users\"\n{\n\t\"76561197960265729\"\n\t{\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n\t\"76561197960265735\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}";
    assert_eq!((ultima_conta(v), ultima_conta("")), (7, 0));
    // A Steam de dezembro de 2026 só escreve `AutoLogin`.
    assert_eq!(ultima_conta(&v.replace("MostRecent", "AutoLogin")), 7);
}
const BG3: u32 = 1086940;
/// No Proton cada jogo tem um Windows só dele, em `compatdata/<appid>`, na mesma biblioteca do jogo.
pub fn pasta(appid: u32, qual: Pasta) -> Result<PathBuf, String> {
    // O Baldur's Gate 3 tem versão de Linux, que guarda o que seria o AppData\Local na pasta do usuário.
    if let (BG3, Pasta::Local, Some(casa)) = (appid, qual, std::env::var_os("HOME")) {
        let d = PathBuf::from(casa).join(".local/share");
        if d.join("Larian Studios/Baldur's Gate 3/PlayerProfiles").is_dir() { return Ok(d); }
    }
    let raiz = steam().ok_or(tr("Não achei a Steam neste computador."))?;
    let u = crate::steam::bibliotecas(&raiz).into_iter().map(|b| b.join(format!("steamapps/compatdata/{appid}/pfx/drive_c/users/steamuser"))).find(|d| d.is_dir()).ok_or(tr("Este jogo ainda não foi aberto pela Steam neste computador."))?;
    Ok(do_usuario(&u, qual))
}
/// Os Protons antigos davam às pastas os nomes do Windows XP. Os de hoje deixam um atalho com o nome velho, e o que não foi aberto desde então só tem o velho.
fn do_usuario(u: &std::path::Path, qual: Pasta) -> PathBuf {
    let nomes: &[&str] = match qual { Pasta::Local => &["AppData/Local", "Local Settings/Application Data"], Pasta::Roaming => &["AppData/Roaming", "Application Data"], Pasta::Documentos => &["Documents", "My Documents"], Pasta::Salvos => &["Saved Games"] };
    u.join(nomes.iter().find(|n| u.join(n).is_dir()).unwrap_or(&nomes[0]))
}
#[test]
fn nomes_das_pastas_do_proton() {
    let d = std::env::temp_dir().join(format!("bittraker-proton-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Application Data")).unwrap();
    assert_eq!(do_usuario(&d, Pasta::Roaming), d.join("Application Data"));
    assert_eq!(do_usuario(&d, Pasta::Documentos), d.join("Documents"));
    std::fs::create_dir_all(d.join("AppData/Roaming")).unwrap();
    assert_eq!(do_usuario(&d, Pasta::Roaming), d.join("AppData/Roaming"));
    std::fs::remove_dir_all(&d).unwrap();
}

unsafe extern "C" {
    fn prctl(o_que: i32, ...) -> i32;
    fn mmap(onde: *mut u8, tamanho: usize, acesso: i32, como: i32, fd: i32, desde: i64) -> *mut u8;
    fn munmap(onde: *mut u8, tamanho: usize) -> i32;
    #[cfg(target_env = "gnu")]
    fn mallopt(o_que: i32, valor: i32) -> i32;
}
/// Um programa que fecha junto se o Bittraker cair: sozinho, o extrator gravaria na pasta que a próxima abertura vai usar.
/// Vale enquanto existir a linha que o abriu, e quem abre o extrator espera por ele.
pub fn oculto(mut c: Command) -> Command {
    use std::os::unix::process::CommandExt;
    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGKILL: std::ffi::c_ulong = 9;
    // SAFETY: entre o fork e o exec só há esta chamada ao sistema.
    unsafe { c.pre_exec(|| if prctl(PR_SET_PDEATHSIG, SIGKILL) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }); }
    c
}
/// A glibc guarda para si o que é solto. Com as imagens isso dava 480 MB em vez de 130: as grandes passam a voltar para o sistema na hora.
pub fn enxuga() {
    #[cfg(target_env = "gnu")]
    {
        const M_MMAP_THRESHOLD: i32 = -3;
        const M_ARENA_MAX: i32 = -8;
        // SAFETY: chamado no começo, antes de haver outra linha.
        unsafe { mallopt(M_MMAP_THRESHOLD, 256 << 10); mallopt(M_ARENA_MAX, 2); }
    }
}
/// O `tar` do GNU não abre zip; o `bsdtar`, da libarchive, abre.
pub fn ferramenta(nome: &str) -> Command { Command::new(if nome == "tar" { "bsdtar" } else { nome }) }
/// Já feito em `oculto`: aqui é o próprio programa aberto que pede para fechar junto.
pub fn prende(_: &Child) {}
/// A memória que o overlay publica com este nome. No Proton o nome só existe lá dentro, mas cada memória dessas é um arquivo sem nome que o `wineserver` do jogo
/// mantém aberto: a certa é a que tem a marca do overlay no começo. Só leitura. Antes de o overlay escrever a primeira vez não há marca, e quem chama tenta de novo.
pub fn mapeia(nome: &str) -> Option<*const u8> {
    // A marca e quantos bytes o leitor pode chegar a ler: ver `Canal` e `Quadro` em `mundo.rs`.
    let (marca, tamanho) = match nome { "TrackerEldenRing" => (*b"TKE2", 64 + 20000 * 125 + 4 + 6000 * 8), "BittrakerSinais" => (*b"BKTK", 12 + (4 << 20)), _ => return None };
    let servidor = servidor(PREFIXO.lock().unwrap().as_deref()?)?;
    std::fs::read_dir("/proc").ok()?.flatten().filter(|d| std::fs::read_to_string(d.path().join("comm")).is_ok_and(|c| c.trim_end() == "wineserver"))
        .filter(|d| std::fs::read_link(d.path().join("cwd")).is_ok_and(|c| c.file_name().is_some_and(|n| n == servidor.as_str()))).find_map(|d| publicada(&d.path().join("fd"), marca, tamanho))
}
/// O Windows do jogo que o Bittraker abriu (`compatdata/<appid>`): a memória de outro jogo no Proton não serve. Sem nenhum, não há o que ler.
static PREFIXO: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
pub fn do_jogo(dados: Option<PathBuf>) { *PREFIXO.lock().unwrap() = dados; }
/// A pasta em que o `wineserver` de um prefixo trabalha: o nome leva o disco e o número da pasta do prefixo.
fn servidor(dados: &std::path::Path) -> Option<String> { use std::os::unix::fs::MetadataExt; let m = std::fs::metadata(dados.join("pfx")).ok()?; Some(format!("server-{:x}-{:x}", m.dev(), m.ino())) }
fn publicada(fds: &std::path::Path, marca: [u8; 4], tamanho: usize) -> Option<*const u8> {
    use std::os::{fd::AsRawFd, unix::fs::FileExt};
    std::fs::read_dir(fds).ok()?.flatten().find_map(|d| {
        // Só as memórias do Wine: abrir os outros (canos, tomadas) poderia travar. Sem memfd no sistema, ele usa um arquivo `tmpmap-…`.
        let alvo = std::fs::read_link(d.path()).ok()?;
        if !["wine-mapping", "tmpmap-"].iter().any(|n| alvo.to_string_lossy().contains(n)) { return None; }
        let f = std::fs::File::open(d.path()).ok()?;
        let mut m = [0; 4];
        if f.metadata().ok()?.len() < tamanho as u64 || f.read_exact_at(&mut m, 0).is_err() || m != marca { return None; }
        const PROT_READ: i32 = 1;
        const MAP_SHARED: i32 = 1;
        // SAFETY: o arquivo tem pelo menos `tamanho` bytes e o Wine nunca o encolhe; o mapa continua valendo depois de fechar `f`.
        let p = unsafe { mmap(std::ptr::null_mut(), tamanho, PROT_READ, MAP_SHARED, f.as_raw_fd(), 0) };
        if p as isize == -1 { return None; }
        MAPAS.lock().unwrap().push((p as usize, tamanho));
        Some(p.cast_const())
    })
}
/// O que está mapeado e o tamanho de cada um, que o Linux pede para soltar.
static MAPAS: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(vec![]);
pub fn solta(p: *const u8) {
    let mut l = MAPAS.lock().unwrap();
    let Some(i) = l.iter().position(|m| m.0 == p as usize) else { return };
    // SAFETY: veio de `mapeia` e sai da lista aqui, então é solto uma vez só.
    unsafe { munmap(p as *mut u8, l.swap_remove(i).1); }
}
#[test]
fn acha_a_memoria_do_overlay() {
    use std::os::{fd::FromRawFd, unix::fs::FileExt};
    unsafe extern "C" { fn memfd_create(nome: *const std::ffi::c_char, o_que: u32) -> i32; }
    // SAFETY: o número acabou de ser criado e só este arquivo fica com ele.
    let novo = |n: u64| { let f = unsafe { std::fs::File::from_raw_fd(memfd_create(c"wine-mapping".as_ptr(), 0)) }; f.set_len(n).unwrap(); f };
    let fds = std::path::Path::new("/proc/self/fd");
    let (outra, curta, certa) = (novo(8192), novo(100), novo(8192));
    outra.write_all_at(b"nada", 0).unwrap(); curta.write_all_at(b"PRV1", 0).unwrap();
    assert!(publicada(fds, *b"PRV1", 8192).is_none());
    certa.write_all_at(b"PRV1", 0).unwrap();
    let p = publicada(fds, *b"PRV1", 8192).unwrap();
    // O que o jogo escreve depois aparece sem abrir de novo, mesmo com o arquivo já fechado do lado de cá.
    certa.write_all_at(&[7], 5000).unwrap(); drop(certa);
    // SAFETY: 5000 está dentro dos 8192 bytes mapeados.
    assert_eq!(unsafe { std::ptr::read_volatile(p.add(5000)) }, 7);
    solta(p);
    assert!(!MAPAS.lock().unwrap().iter().any(|m| m.0 == p as usize));
}
/// Minutos entre a hora daqui e a universal.
pub fn fuso() -> i64 {
    let t = Command::new("date").arg("+%z").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.trim().parse::<i64>().ok()).unwrap_or(0);
    t / 100 * 60 + t % 100
}
