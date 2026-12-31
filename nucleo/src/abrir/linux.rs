//! Abre o jogo no Proton dele. Quem cria o processo do jogo e põe o overlay é o `ajudante.exe` (pasta `ajudante`), que roda no mesmo prefixo.
//! Aqui ficam o que é do Linux: achar o Proton e o contêiner, conferir o disco e a Steam, fechar a rede e contar à janela o que aconteceu.
use super::{Pedido, Status, cerca};
use crate::steam;
use idioma::{tf, tr};
use serde_json::json;
use std::ffi::{CString, c_char};
use std::os::unix::{ffi::OsStrExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

pub fn shell(alvo: &str) { let _ = Command::new("xdg-open").arg(alvo).spawn(); }

/// Os programas abertos: número e linha de comando, com os argumentos separados por `\n`.
fn abertos() -> Vec<(u32, String)> {
    fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|d| {
        let pid = d.file_name().to_str()?.parse().ok()?;
        let c = fs::read(d.path().join("cmdline")).ok()?;
        (!c.is_empty()).then(|| (pid, String::from_utf8_lossy(&c).replace('\0', "\n")))
    }).collect()
}
/// O nome do programa do Windows numa linha de comando do Wine. Só o primeiro argumento conta: um editor com o jogo aberto não é o jogo.
fn programa(linha: &str) -> String { linha.lines().next().unwrap_or("").rsplit(['/', '\\']).next().unwrap_or("").to_lowercase() }
/// O caminho de um arquivo daqui, visto de dentro do Proton.
fn no_windows(p: &Path) -> String { format!("Z:{}", p.to_string_lossy().replace('/', "\\")) }
fn grava(p: &Path) -> bool {
    unsafe extern "C" { fn access(p: *const c_char, modo: i32) -> i32; }
    const W_OK: i32 = 2;
    // SAFETY: o texto termina em zero e vive até o fim da chamada.
    CString::new(p.as_os_str().as_bytes()).is_ok_and(|c| unsafe { access(c.as_ptr(), W_OK) } == 0)
}

struct Proton { programa: PathBuf, conteiner: PathBuf, dados: PathBuf, biblioteca: PathBuf }
/// O Proton que a Steam usou da última vez neste jogo: outro poderia refazer o Windows dele.
fn proton(p: &Pedido) -> Result<Proton, String> {
    let steamapps = p.exe.ancestors().find(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("steamapps"))).ok_or(tr("Não achei o jogo instalado."))?;
    let dados = steamapps.join(format!("compatdata/{}", p.appid));
    let info = fs::read_to_string(dados.join("config_info")).ok().filter(|_| dados.join("version").exists() && dados.join("pfx").is_dir())
        .ok_or(tr("Este jogo ainda não foi aberto com o Proton. Abra ele uma vez pela Steam, com o Proton ligado nas propriedades do jogo, e depois volte aqui."))?;
    let pasta = info.lines().skip(1).map(Path::new).filter(|l| l.is_absolute()).find_map(|l| l.ancestors().find(|d| d.join("proton").is_file()))
        .ok_or(tr("Não achei o Proton que este jogo usa. Abra o jogo uma vez pela Steam e tente de novo."))?;
    let pede = fs::read_to_string(pasta.join("toolmanifest.vdf")).unwrap_or_default().lines().find_map(|l| { let q: Vec<&str> = l.split('"').collect(); (q.len() > 3 && q[1] == "require_tool_appid").then(|| q[3].parse::<u32>().ok())? });
    let conteiner = pede.and_then(|id| steam::installed(&p.root).into_iter().find(|i| i.appid == id)).map(|i| i.dir.join("_v2-entry-point")).filter(|f| f.is_file())
        .ok_or(tr("Falta o Steam Linux Runtime, que o Proton usa. Abra o jogo uma vez pela Steam, que ela baixa, e tente de novo."))?;
    Ok(Proton { programa: pasta.join("proton"), conteiner, dados, biblioteca: steamapps.parent().unwrap_or(steamapps).into() })
}

fn steam_aberta() -> bool {
    let casa = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    fs::read_to_string(casa.join(".steam/steam.pid")).ok().and_then(|p| fs::read_to_string(format!("/proc/{}/comm", p.trim())).ok()).is_some_and(|c| c.trim() == "steam")
        && std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], cerca::PORTA).into(), Duration::from_secs(1)).is_ok()
}

fn estado(p: &Pedido) -> PathBuf { p.dados_overlay.with_extension("estado") }
fn pedido(p: &Pedido) -> PathBuf { p.dados_overlay.with_extension("pedido") }
/// De qual prefixo é um processo aberto daqui.
fn prefixo(pid: u32) -> Option<PathBuf> {
    let a = fs::read(format!("/proc/{pid}/environ")).ok()?;
    a.split(|b| *b == 0).find_map(|v| v.strip_prefix(b"STEAM_COMPAT_DATA_PATH=")).map(|v| PathBuf::from(std::ffi::OsStr::from_bytes(v)))
}
fn nosso(p: &Pedido) -> Option<u32> {
    let f = no_windows(&pedido(p));
    abertos().into_iter().filter(|(_, l)| l.lines().any(|a| a == f)).map(|x| x.0).min()
}
/// O jogo que o Bittraker abriu e que continuou rodando depois que o programa fechou: o ajudante dele ainda está lá.
pub fn ja_aberto(p: &Pedido) -> Option<u32> { nosso(p) }
/// Volta a acompanhar esse jogo até ele fechar. Quem cuida dele é o ajudante, que nunca parou.
pub fn retomar(p: Pedido, pid: u32, diz: impl Fn(Status)) {
    let st = |estado, texto: &str| diz(Status { jogo: p.id.clone(), estado, texto: texto.into() });
    if let Err(e) = acompanha(&p, prefixo(pid), &st, || Path::new(&format!("/proc/{pid}")).exists()) { st("erro", &e); }
}
pub fn jogar(p: Pedido, diz: impl Fn(Status)) {
    let st = |estado, texto: &str| diz(Status { jogo: p.id.clone(), estado, texto: texto.into() });
    if let Err(e) = tentar(&p, &st) { st("erro", &e); }
}

fn tentar(p: &Pedido, st: &dyn Fn(&'static str, &str)) -> Result<(), String> {
    if !p.exe.exists() { return Err(tr("Não achei o jogo instalado.").into()); }
    let ajudante = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("ajudante.exe"))).filter(|f| f.is_file()).ok_or(tr("Falta o ajudante.exe, que abre o jogo no Proton. Baixe o Bittraker de novo."))?;
    if p.offline && p.overlay.is_none() { return Err(tr("Falta o overlay.dll, que mantém o jogo fora da rede. Baixe o Bittraker de novo.").into()); }
    let exe = p.exe.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let agora: Vec<String> = abertos().iter().map(|x| programa(&x.1)).collect();
    if p.offline && agora.iter().any(|n| n.starts_with("easyanticheat")) { return Err(tr("Há um anti-cheat de outro jogo rodando. Feche o outro jogo e tente de novo.").into()); }
    if agora.iter().any(|n| *n == exe || p.bloqueia.iter().any(|b| b.eq_ignore_ascii_case(n))) { return Err(tr("O jogo já está aberto fora do Bittraker. Feche ele e clique em Jogar de novo.").into()); }
    let pr = proton(p)?;
    if !grava(&pr.dados) || !grava(p.exe.parent().unwrap_or(&p.exe)) { return Err(tr("O disco do jogo está montado só para leitura, e o jogo não conseguiria salvar. Monte o disco com escrita e tente de novo.").into()); }

    st("abrindo", tr("Esperando a Steam"));
    if !steam_aberta() { Command::new("steam").arg("-silent").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().map_err(|e| tf!("Não consegui abrir a Steam: {}", e))?; }
    let t = Instant::now();
    while steam::active_user() == 0 || !steam_aberta() {
        if t.elapsed() > Duration::from_secs(90) { return Err(tr("A Steam não ficou pronta. Entre na sua conta e tente de novo.").into()); }
        thread::sleep(Duration::from_secs(1));
    }
    abre(p, &pr, &ajudante, st)
}

fn abre(p: &Pedido, pr: &Proton, ajudante: &Path, st: &dyn Fn(&'static str, &str)) -> Result<(), String> {
    let _ = fs::remove_file(estado(p));
    let id = p.appid.to_string();
    let texto = json!({ "exe": no_windows(&p.exe), "overlay": p.overlay.as_deref().map(no_windows).unwrap_or_default(), "dados": no_windows(&p.dados_overlay), "api": p.api, "appid": id, "estado": no_windows(&estado(p)), "offline": p.offline, "bloqueia": p.bloqueia });
    fs::write(pedido(p), texto.to_string()).map_err(|e| e.to_string())?;
    let registro = fs::File::create(p.dados_overlay.with_extension("log")).map_err(|e| e.to_string())?;
    // A cerca é este mesmo programa: fecha a rede, se for o caso, e só então chama o contêiner da Steam.
    let mut c = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg(cerca::ARGUMENTO).arg(if p.offline { "fechada" } else { "aberta" }).arg(&pr.conteiner).args(["--verb=waitforexitandrun", "--"]).arg(&pr.programa).arg("waitforexitandrun").arg(ajudante).arg(no_windows(&pedido(p)));
    c.current_dir(p.exe.parent().unwrap_or(&p.exe)).process_group(0).stdin(Stdio::null()).stdout(registro.try_clone().map_err(|e| e.to_string())?).stderr(registro);
    let ferramentas = [pr.programa.parent(), pr.conteiner.parent()].into_iter().flatten().map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>().join(":");
    let jogo = p.exe.ancestors().find(|d| d.parent().and_then(Path::file_name).is_some_and(|n| n == "common")).unwrap_or(&p.exe);
    c.env("STEAM_COMPAT_DATA_PATH", &pr.dados).env("STEAM_COMPAT_CLIENT_INSTALL_PATH", &p.root).env("STEAM_COMPAT_APP_ID", &id).env("STEAM_COMPAT_INSTALL_PATH", jogo)
        .env("STEAM_COMPAT_LIBRARY_PATHS", pr.biblioteca.join("steamapps")).env("STEAM_COMPAT_TOOL_PATHS", ferramentas).env("STEAM_COMPAT_MOUNTS", ajudante.parent().unwrap_or(ajudante))
        .env("SteamAppId", &id).env("SteamGameId", &id);
    st("abrindo", tr("Abrindo o jogo"));
    let mut filho = c.spawn().map_err(|e| tf!("O jogo não abriu: {}", e))?;
    acompanha(p, Some(pr.dados.clone()), st, || matches!(filho.try_wait(), Ok(None)))
}

/// Lê o que o ajudante escreve até ele acabar. Enquanto isso, o que o overlay publica nesse prefixo é deste jogo.
fn acompanha(p: &Pedido, dados: Option<PathBuf>, st: &dyn Fn(&'static str, &str), mut vivo: impl FnMut() -> bool) -> Result<(), String> {
    struct Fim;
    impl Drop for Fim { fn drop(&mut self) { crate::sistema::do_jogo(None); } }
    crate::sistema::do_jogo(dados);
    let _fim = Fim;
    let (mut lidas, mut abriu) = (0, false);
    loop {
        // Olhar antes de ler: a última linha pode chegar junto com o fim.
        let rodando = vivo();
        let t = fs::read_to_string(estado(p)).unwrap_or_default();
        for l in t.split_inclusive('\n').skip(lidas).filter(|l| l.ends_with('\n')).map(str::trim) {
            lidas += 1;
            let (que, por) = l.split_once(':').unwrap_or((l, ""));
            match que {
                "aberto" => { abriu = true; st("aberto", &p.aberto) }
                "pronto" if !p.dica.is_empty() => st("aberto", &format!("{}. {}", p.aberto, p.dica)),
                "sem" if por == "anticheat" => st("aberto", &tf!("{}, sem overlay: há um anti-cheat de outro jogo rodando", p.aberto)),
                "sem" => st("aberto", &tf!("{}, sem overlay: {}", p.aberto, motivo(por))),
                "erro" => return Err(match por.strip_prefix("offline-") { Some(m) => tf!("Fechei o jogo antes de ele começar: não consegui deixar ele offline ({}).", motivo(m)), None => motivo(por) }),
                "parado" => { st("parado", ""); return Ok(()); }
                _ => {}
            }
        }
        if !rodando {
            if abriu { st("parado", ""); return Ok(()); }
            return Err(tf!("O Proton fechou antes de abrir o jogo. O registro está em {}.", p.dados_overlay.with_extension("log").display()));
        }
        thread::sleep(Duration::from_millis(400));
    }
}
fn motivo(m: &str) -> String {
    tr(match m {
        "acesso" => "sem acesso ao processo do jogo", "escrita" => "não consegui escrever no processo do jogo", "inicio" => "não consegui iniciar o overlay", "resposta" => "o overlay não respondeu",
        "recusa" => "o Proton recusou a DLL do overlay", "rede" => "o bloqueio da rede não respondeu", "parado" => "o jogo ficou parado",
        "falta" => "Falta o overlay.dll, que mantém o jogo fora da rede. Baixe o Bittraker de novo.",
        "anticheat-antes" => "Há um anti-cheat de outro jogo rodando. Feche o outro jogo e tente de novo.",
        "aberto-fora" => "O jogo já está aberto fora do Bittraker. Feche ele e clique em Jogar de novo.",
        "anticheat" => "O anti-cheat (modo online) apareceu, então fechei o jogo.",
        "cerca" => "Não consegui fechar a rede do jogo neste sistema, então não abri ele.",
        _ => "O jogo não abriu.",
    }).into()
}
/// A cerca avisa por aqui quando não consegue fechar a rede: o jogo nem chegou a ser chamado.
pub fn sem_cerca(argumentos: &[String]) {
    let Some(p) = argumentos.last().and_then(|a| a.strip_prefix("Z:")).map(|a| PathBuf::from(a.replace('\\', "/"))) else { return };
    let _ = fs::write(p.with_extension("estado"), "erro:cerca\n");
}
