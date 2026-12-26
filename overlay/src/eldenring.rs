//! Elden Ring: publica para o tracker o que está acontecendo agora (flags e posição) numa memória compartilhada.
//! As estruturas são achadas pelos nomes que o próprio jogo registra, sem endereço fixo: vale para outras versões.
//! Toda leitura passa por ReadProcessMemory: um ponteiro velho vira falha de leitura, nunca queda do jogo.
use eldenring::cs::{CSEventFlagMan, EquipGameData, EquipInventoryData, EquipInventoryDataListEntry, InventoryItemsData, PlayerGameData, PlayerIns, WorldChrMan};
use fromsoftware_shared::FromStatic;
use std::mem::{offset_of, size_of, MaybeUninit};
use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;
use std::time::Duration;
use std::{fs, ptr, thread};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Cabeçalho (64 bytes), os blocos de flags, 125 bytes cada, na mesma ordem do save, e o inventário: quantos e (item, quantidade).
#[repr(C)]
pub struct Cab { pub magica: u32, pub vez: u32, pub blocos: u32, pub mapa: u32, pub pos: [f32; 4], pub nome: [u16; 16] }
pub const MAGICA: u32 = 0x32_45_4b_54; // "TKE2"
const MAX: usize = 20000 * 125;
const MAX_ITENS: usize = 6000;

pub fn copia(de: usize, para: *mut u8, n: usize) -> bool { let mut l = 0; de > 0xffff && unsafe { ReadProcessMemory(GetCurrentProcess(), de as _, para.cast(), n, &mut l) } != 0 && l == n }
pub fn ler<T: Copy>(de: usize) -> Option<T> { let mut v = MaybeUninit::<T>::uninit(); copia(de, v.as_mut_ptr().cast(), size_of::<T>()).then(|| unsafe { v.assume_init() }) }

/// A memória que o tracker lê.
pub struct Canal { mem: *mut u8, n: u32 }
impl Canal {
    pub fn novo() -> Option<Canal> {
        let nome: Vec<u16> = "Local\\TrackerEldenRing\0".encode_utf16().collect();
        let mem = unsafe { let h = CreateFileMappingW(INVALID_HANDLE_VALUE, ptr::null(), PAGE_READWRITE, 0, (size_of::<Cab>() + MAX + 4 + MAX_ITENS * 8) as u32, nome.as_ptr()); MapViewOfFile(h, FILE_MAP_WRITE, 0, 0, 0).Value.cast::<u8>() };
        (!mem.is_null()).then_some(Canal { mem, n: 0 })
    }
    /// Publica o agora. `flags`: onde começam e quantos bytes; vão a cada duas vezes, em blocos de `bloco` bytes. Devolve as flags quando elas foram.
    pub fn manda(&mut self, c: Cab, flags: Option<(usize, usize)>, bloco: usize, itens: &[[u32; 2]]) -> Option<&[u8]> {
        unsafe {
            let cab = &mut *self.mem.cast::<Cab>();
            (cab.pos, cab.mapa, cab.nome) = (c.pos, c.mapa, c.nome);
            let mut foram = None;
            if self.n % 2 == 0 && let Some((de, n)) = flags {
                let n = n.min(MAX);
                let ok = copia(de, self.mem.add(size_of::<Cab>()), n);
                cab.blocos = if ok { (n / bloco) as u32 } else { 0 };
                if ok { foram = Some(std::slice::from_raw_parts(self.mem.add(size_of::<Cab>()), n)); }
            }
            let (onde, l) = (self.mem.add(size_of::<Cab>() + MAX), itens.len().min(MAX_ITENS));
            ptr::copy_nonoverlapping(itens.as_ptr().cast::<u8>(), onde.add(4), l * 8);
            ptr::write_volatile(onde.cast::<u32>(), l as u32);
            self.n = self.n.wrapping_add(1); cab.vez = self.n; cab.magica = MAGICA;
            foram
        }
    }
}

/// (blocos, onde começam)
fn flags() -> Option<(usize, usize)> {
    let v = CSEventFlagMan::instance_ptr().ok().filter(|p| !p.is_null())? as usize + offset_of!(CSEventFlagMan, virtual_memory_flag);
    // event_flag_divisor, holder_size, holder_count, flag_blocks: ver CSFD4VirtualMemoryFlag.
    let [divisor, tamanho, n, _] = ler::<[u32; 4]>(v + 0x1c)?;
    let base: usize = ler(v + 0x28)?;
    (divisor == 1000 && tamanho == 125 && (1000..=20000).contains(&n) && base != 0).then_some((n as usize, base))
}
pub fn jogador() -> Option<([f32; 4], u32, [u16; 16])> {
    let w = WorldChrMan::instance_ptr().ok().filter(|p| !p.is_null())? as usize;
    let p: usize = ler(w + offset_of!(WorldChrMan, main_player))?;
    let g: usize = ler(p + offset_of!(PlayerIns, player_game_data))?;
    // O nome (17 letras) vem logo antes do gênero.
    Some((ler(p + offset_of!(PlayerIns, block_position))?, ler(p + offset_of!(PlayerIns, current_block_id))?, ler(g + offset_of!(PlayerGameData, gender) - 34)?))
}
/// Tudo o que você tem agora: bolsa, itens-chave e baú, como (item com a categoria no topo, quantidade).
fn itens() -> Option<Vec<[u32; 2]>> {
    let w = WorldChrMan::instance_ptr().ok().filter(|p| !p.is_null())? as usize;
    let p: usize = ler(w + offset_of!(WorldChrMan, main_player))?;
    let g: usize = ler(p + offset_of!(PlayerIns, player_game_data))?;
    let bolsa = g + offset_of!(PlayerGameData, equipment) + offset_of!(EquipGameData, equip_inventory_data);
    let bau: usize = ler(g + offset_of!(PlayerGameData, storage))?;
    let mut v = vec![];
    for (i, inv) in [bolsa, bau].into_iter().enumerate().filter(|x| x.1 != 0) {
        let d = inv + offset_of!(EquipInventoryData, items_data);
        for (lista, quantos) in [(offset_of!(InventoryItemsData, normal_items_head), offset_of!(InventoryItemsData, normal_items_capacity)), (offset_of!(InventoryItemsData, key_items_head), offset_of!(InventoryItemsData, key_items_capacity))] {
            let (l, n): (usize, u32) = (ler(d + lista)?, ler(d + quantos)?);
            // O jogo guarda quantos itens há, não a última posição usada: a lista tem buracos, então vai inteira.
            if n > 0xa80 { return None; }
            if n == 0 || l == 0 { if i == 0 && l == 0 { return None; } continue; }
            const T: usize = size_of::<EquipInventoryDataListEntry>();
            let mut b = vec![0u8; n as usize * T];
            if !copia(l, b.as_mut_ptr(), b.len()) { return None; }
            let u = |c: &[u8], o: usize| u32::from_le_bytes(c[o..o + 4].try_into().unwrap());
            v.extend(b.chunks_exact(T).filter(|c| u(c, offset_of!(EquipInventoryDataListEntry, gaitem_handle)) != 0).map(|c| [u(c, offset_of!(EquipInventoryDataListEntry, item_id)), u(c, offset_of!(EquipInventoryDataListEntry, quantity))]).filter(|x| x[0] != u32::MAX && x[0] != 0 && x[1] > 0));
        }
    }
    v.truncate(MAX_ITENS);
    Some(v)
}
/// As flags de agora, para o mapa: (grupo → bloco, blocos, quantas vezes mudou).
#[derive(Default)]
pub struct Flags { onde: HashMap<u32, u32>, bits: Vec<u8>, pub vez: u32 }
impl Flags { pub fn tem(&self, f: u32) -> bool { self.onde.get(&(f / 1000)).and_then(|b| self.bits.get(*b as usize * 125 + (f % 1000 / 8) as usize)).is_some_and(|b| b >> (7 - f % 8) & 1 == 1) } }
pub static FLAGS: RwLock<Option<Flags>> = RwLock::new(None);

/// Em que bloco mora cada grupo de mil flags: "grupo,bloco" por linha. É a mesma ordem usada no save.
fn tabela(arq: &Path) -> bool {
    let Ok(m) = (unsafe { CSEventFlagMan::instance() }) else { return false };
    let mut onde = HashMap::new();
    let v = &m.virtual_memory_flag;
    let mut t = String::new();
    for p in v.flag_block_descriptors.iter() {
        let (g, d) = (p.first, &p.second);
        if d.location_mode == 1 { if let Some(b) = ler::<u32>(d as *const _ as usize + 8) { t += &format!("{g},{b}\n"); onde.insert(g, b); } }
    }
    let tmp = arq.with_extension("tmp");
    if onde.len() > 1000 && let Ok(mut f) = FLAGS.write() { *f = Some(Flags { onde, bits: vec![], vez: 0 }); }
    t.lines().count() > 1000 && fs::write(&tmp, t).and_then(|_| fs::rename(tmp, arq)).is_ok()
}

/// O jogo em que esta DLL entrou é o Elden Ring?
pub fn aqui() -> bool { std::env::current_exe().ok().and_then(|e| Some(e.file_name()?.to_string_lossy().to_lowercase())).as_deref() == Some("eldenring.exe") }

pub fn iniciar(dados: std::path::PathBuf) {
    if !aqui() { return; }
    let d = dados.join("eldenring-mapa.log");
    thread::spawn(move || for vez in 1..=20 {
        thread::sleep(Duration::from_secs(1));
        let r = crate::mapa::ligar();
        let _ = fs::write(&d, format!("tentativa {vez}: {}\n", r.err().unwrap_or("mapa ligado")));
        if r.is_ok() { break; }
    });
    let d = dados.join("eldenring-controle.log");
    thread::spawn(move || for vez in 1..=60 {
        thread::sleep(Duration::from_secs(1));
        let r = crate::controle::ligar();
        let _ = fs::write(&d, format!("tentativa {vez}: {}\n", r.err().unwrap_or("controle ligado")));
        if r.is_ok() { break; }
    });
    thread::spawn(move || {
        let Some(mut canal) = Canal::novo() else { return };
        let mut escrita = false;
        // Posição e inventário quatro vezes por segundo; as flags, duas.
        loop {
            let (pos, mapa, nome) = jogador().unwrap_or(([0.; 4], 0, [0; 16]));
            let f = flags();
            let b = canal.manda(Cab { magica: 0, vez: 0, blocos: 0, mapa, pos, nome }, f.map(|(q, base)| (base, q * 125)), 125, &itens().unwrap_or_default());
            if f.is_some() && !escrita { escrita = tabela(&dados.join("eldenring-blocos.csv")); }
            if let Some(b) = b && let Ok(mut f) = FLAGS.write() && let Some(f) = f.as_mut() && f.bits != b { f.bits = b.to_vec(); f.vez += 1; }
            thread::sleep(Duration::from_millis(250));
        }
    });
}
