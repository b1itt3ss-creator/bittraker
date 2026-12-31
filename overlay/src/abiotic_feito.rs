//! Abiotic Factor: o que já foi feito, lido da memória do jogo sem esperar o save. Só leitura.
//! A Unreal guarda o nome e o lugar de cada campo de cada classe: os campos são achados pelo nome, e não por endereço fixo.
//! Sai em texto, uma linha por sinal, com as mesmas letras de `nucleo/src/leitores/abioticfactor.rs`. Os gatilhos, os botões e as conquistas ficam com o save.
use crate::abiotic::copia;
use crate::eldenring::ler;
use std::collections::{BTreeSet, HashMap};

// O formato dos objetos da Unreal 5.4, do PDB que vem com o jogo.
const CLASSE: usize = 0x10;
const NOME: usize = 0x18;
const DONO: usize = 0x20;
const MAE: usize = 0x40;
const CAMPOS: usize = 0x50;
/// Onde o nível guarda os objetos dele.
const ATORES: usize = 0xa0;
/// Mais que isto numa lista é leitura de lixo.
const MUITO: usize = 200_000;

fn n4(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn n8(b: &[u8], o: usize) -> usize { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize }
/// Uma lista do jogo: onde começa, quantos há e quantos cabem.
fn lista(o: usize, passo: usize) -> Option<Vec<u8>> {
    let (de, n, cabe): (usize, i32, i32) = (ler(o)?, ler(o + 8)?, ler(o + 12)?);
    if n == 0 { return Some(vec![]); }
    if n < 0 || n > cabe || n as usize > MUITO { return None; }
    Some(copia(de, n as usize * passo)).filter(|b| !b.is_empty())
}
fn texto(o: usize) -> Option<String> {
    let b = lista(o, 2)?;
    Some(String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()))
}

/// Todos os nomes do jogo, em blocos.
#[derive(Default)]
pub struct Nomes { blocos: usize, ja: HashMap<u32, String> }
impl Nomes {
    /// `b`: a parte de dados do programa, que começa em `base`. O primeiro bloco começa sempre pelos mesmos nomes.
    pub fn achar(b: &[u8], base: usize) -> Option<Nomes> {
        b.chunks_exact(8).enumerate().find(|(_, v)| {
            let p = n8(v, 0);
            p % 8 == 0 && (0x1_0000..0x7fff_ffff_0000).contains(&p) && ler::<[u8; 20]>(p).is_some_and(|t| &t[2..6] == b"None" && &t[8..20] == b"ByteProperty")
        }).map(|(i, _)| Nomes { blocos: base + i * 8, ja: HashMap::new() })
    }
    fn um(&mut self, i: u32) -> Option<&str> {
        if !self.ja.contains_key(&i) {
            let e = ler::<usize>(self.blocos + (i >> 16) as usize * 8)? + (i & 0xffff) as usize * 2;
            let c: u16 = ler(e)?;
            let n = (c >> 6) as usize;
            if n == 0 || n > 1023 { return None; }
            let b = copia(e + 2, if c & 1 == 1 { n * 2 } else { n });
            if b.is_empty() { return None; }
            let t = if c & 1 == 1 { String::from_utf16(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok()? } else { String::from_utf8(b).ok()? };
            self.ja.insert(i, t);
        }
        self.ja.get(&i).map(String::as_str)
    }
    /// `v`: o número do nome e o do final, que é um a mais que o escrito.
    fn nome(&mut self, v: [u32; 2]) -> Option<String> { let t = self.um(v[0])?; Some(if v[1] == 0 { t.into() } else { format!("{t}_{}", v[1] - 1) }) }
    fn de(&mut self, o: usize) -> Option<String> { self.nome(ler(o + NOME)?) }
}

/// Onde um campo fica no objeto. Os de sim ou não dizem também em que byte dali e em que bit.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Campo { em: usize, byte: u8, bit: u8 }
/// O que num objeto do cenário diz que ele já foi mexido.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Marca { Sim(Campo), /** Pode nascer ligado: só conta depois de ter sido visto desligado. */ Virou(Campo), /** Com quem já se falou tudo. */ Conversa(Campo) }
/// Os mesmos campos que o jogo consulta ao gravar o save. `true`: o que pode nascer ligado.
const MARCAS: [(&str, &str, bool); 7] = [("ResourceNode_ParentBP_C", "IsDepleted", false), ("CharacterCorpse_ParentBP_C", "HasBeenLooted", false), ("AbioticDeployed_ParentBP_C", "FoundByPlayer", false), ("Abiotic_NPCSpawn_ParentBP_C", "HasBeenEncounteredOnce", false), ("Abiotic_GenericDestructible_BP_C", "Broken", false), ("SecurityDoor_C", "IsDoorOpen", true), ("BP_Teleporter_ParentBP_C", "IsTeleporterActive", true)];
/// `ReturnMessagesOnly`, o mesmo estado que o leitor do save procura.
const FALOU: u8 = 3;
/// As listas de nomes do progresso de quem joga e a letra de cada uma.
const LISTAS: [(&str, char); 10] = [("ItemsPickedUpArray", 'i'), ("CraftedItems", 'i'), ("RecipesUnlockedArray", 'r'), ("CurrentMaps", 'm'), ("EmailsRead", 'e'), ("JournalEntries", 'j'), ("FishCaughtArray", 'f'), ("Compendium_EmailSections", 'c'), ("Compendium_ExplorationSections", 'c'), ("Compendium_NarrativeNPCSections", 'c')];

pub struct Leitura { nomes: Nomes, campos: HashMap<(usize, &'static str), Option<Campo>>, marcas: HashMap<usize, Option<Marca>>, /** De que mundo salvo é o que está em `vistos`. */ mundo: String, /** Se cada objeto já foi mexido, da última vez que esteve carregado. */ vistos: HashMap<String, bool> }
impl Leitura {
    pub fn nova(nomes: Nomes) -> Self { Leitura { nomes, campos: HashMap::new(), marcas: HashMap::new(), mundo: String::new(), vistos: HashMap::new() } }
    /// Procura um campo na classe e nas de que ela vem.
    fn campo(&mut self, classe: usize, qual: &'static str) -> Option<Campo> {
        if let Some(v) = self.campos.get(&(classe, qual)) { return *v; }
        let (mut k, mut v) = (classe, None);
        for _ in 0..64 {
            if k == 0 || v.is_some() { break; }
            let mut p: usize = ler(k + CAMPOS)?;
            for _ in 0..4000 {
                if p == 0 { break; }
                let b: [u8; 0x78] = ler(p)?;
                if self.nomes.nome([n4(&b, 0x20), n4(&b, 0x24)]).as_deref() == Some(qual) { v = Some(Campo { em: n4(&b, 0x44) as usize, byte: b[0x71], bit: b[0x72] }); break; }
                p = n8(&b, 0x18);
            }
            k = ler(k + MAE)?;
        }
        self.campos.insert((classe, qual), v);
        v
    }
    /// O endereço de um campo de um objeto.
    fn em(&mut self, o: usize, qual: &'static str) -> Option<usize> { Some(o + self.campo(ler(o + CLASSE)?, qual)?.em) }
    fn objeto(&mut self, o: usize, qual: &'static str) -> Option<usize> { ler(self.em(o, qual)?).filter(|p| *p != 0) }
    /// Os nomes de uma lista em que cada elemento tem `passo` bytes e o nome em `em`. O jogo trata vazio e `None` como nada.
    fn linhas(&mut self, l: usize, passo: usize, em: usize) -> Option<Vec<String>> {
        lista(l, passo)?.chunks_exact(passo).map(|x| self.nomes.nome([n4(x, em), n4(x, em + 4)])).collect::<Option<Vec<_>>>().map(|v| v.into_iter().filter(|n| n != "None").collect())
    }
    fn marca(&mut self, classe: usize) -> Option<Marca> {
        if let Some(m) = self.marcas.get(&classe) { return *m; }
        let (mut k, mut m) = (classe, None);
        for _ in 0..64 {
            if k == 0 { break; }
            let n = self.nomes.de(k)?;
            if n == "NarrativeNPC_ParentBP_C" { m = Some(Marca::Conversa(self.campo(classe, "NarrativeState")?)); break; }
            if let Some(q) = MARCAS.iter().find(|q| q.0 == n) { let c = self.campo(classe, q.1).filter(|c| c.bit != 0)?; m = Some(if q.2 { Marca::Virou(c) } else { Marca::Sim(c) }); break; }
            k = ler(k + MAE)?;
        }
        self.marcas.insert(classe, m);
        m
    }
    /// Olha os objetos dos níveis carregados. O que está longe fica como foi visto por último.
    fn cenario(&mut self, mundo: usize) -> Option<()> {
        let niveis = lista(self.em(mundo, "Levels")?, 8)?;
        for n in niveis.chunks_exact(8).map(|x| n8(x, 0)).filter(|n| *n != 0) {
            // `Mapa.PersistentLevel.Objeto`: o save chama o objeto de `Mapa.Objeto`.
            let Some(mapa) = ler::<usize>(n + DONO).and_then(|m| self.nomes.de(m)) else { continue };
            let Some(l) = lista(n + ATORES, 8) else { continue };
            for a in l.chunks_exact(8).map(|x| n8(x, 0)).filter(|a| *a != 0) {
                let Some(b) = ler::<[u8; 0x28]>(a).filter(|b| n8(b, DONO) == n) else { continue };
                let Some(m) = self.marca(n8(&b, CLASSE)) else { continue };
                let (Marca::Sim(c) | Marca::Virou(c) | Marca::Conversa(c)) = m;
                let feito = match m { Marca::Conversa(_) => ler::<u8>(a + c.em).map(|v| v == FALOU), _ => ler::<u8>(a + c.em + c.byte as usize).map(|v| v & c.bit != 0) };
                let (Some(feito), Some(nome)) = (feito, self.nomes.nome([n4(&b, NOME), n4(&b, NOME + 4)])) else { continue };
                let k = format!("{mapa}.{nome}");
                if feito && matches!(m, Marca::Virou(_)) && !self.vistos.contains_key(&k) { continue; }
                self.vistos.insert(k, feito);
            }
        }
        Some(())
    }
    /// Tudo junto, em ordem. `mundo`: a partida aberta; `corpo`: o personagem. `None` se a parte de quem joga não pôde ser lida inteira.
    pub fn agora(&mut self, mundo: usize, corpo: usize) -> Option<Vec<u8>> {
        let partida = self.objeto(mundo, "GameState")?;
        let nome = texto(self.em(partida, "WorldSaveName")?).filter(|n| !n.is_empty() && !n.contains('\n'))?;
        if nome != self.mundo { self.vistos.clear(); self.mundo = nome.clone(); }
        let eu = self.objeto(corpo, "CharacterProgressionComponent")?;
        let mut v = BTreeSet::new();
        for (q, l) in LISTAS { let o = self.em(eu, q)?; v.extend(self.linhas(o, 8, 0)?.into_iter().map(|n| format!("{l}:{n}"))); }
        // Antes de o save ser posto no personagem, tudo está vazio.
        if v.is_empty() { return None; }
        for q in ["CharacterEquipSlotInventory", "CharacterHotbarInventory", "InventoryReference"] {
            if let Some(l) = self.objeto(corpo, q).and_then(|i| self.em(i, "CurrentInventory")) { v.extend(self.linhas(l, 0x98, 8)?.into_iter().map(|n| format!("i:{n}"))); }
        }
        let mortes = lista(self.em(eu, "Compendium_KillCount")?, 0x18)?;
        for x in mortes.chunks_exact(0x18) { v.insert(format!("k:{}/{}", self.nomes.nome([n4(x, 8), n4(x, 12)])?, n4(x, 16))); }
        let marcos = self.em(partida, "WorldFlags")?;
        v.extend(self.linhas(marcos, 0x10, 8)?.into_iter().map(|n| format!("w:{n}")));
        let _ = self.cenario(mundo);
        v.extend(self.vistos.iter().filter(|x| *x.1).map(|x| format!("a:{}", x.0)));
        Some(std::iter::once(nome).chain(v).collect::<Vec<_>>().join("\n").into_bytes())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn fixo(v: Vec<u8>) -> usize { let mut x: Vec<u64> = v.chunks(8).map(|c| { let mut b = [0; 8]; b[..c.len()].copy_from_slice(c); u64::from_le_bytes(b) }).collect(); x.extend([0; 32]); Box::leak(x.into_boxed_slice()).as_ptr() as usize }
    fn poe(o: usize, v: u64) { unsafe { (o as *mut u64).write(v) } }
    /// Um jogo de mentira, com os nomes, as classes e os objetos no mesmo formato.
    struct Falso { nomes: Vec<u8>, bloco: usize }
    impl Falso {
        fn novo() -> Self { let bloco = fixo(vec![0; 8000]); let mut f = Falso { nomes: vec![], bloco }; f.nome("None"); f.nome("ByteProperty"); f }
        fn nome(&mut self, n: &str) -> u64 {
            let mut e = ((n.len() as u16) << 6).to_le_bytes().to_vec(); e.extend(n.as_bytes()); if e.len() % 2 == 1 { e.push(0); }
            // O segundo nome fica a 6 bytes do primeiro.
            let i = self.nomes.len() / 2; self.nomes.extend(e);
            unsafe { std::ptr::copy_nonoverlapping(self.nomes.as_ptr(), self.bloco as *mut u8, self.nomes.len()); }
            i as u64
        }
        fn objeto(&mut self, classe: usize, nome: &str, dono: usize) -> usize { let o = fixo(vec![0; 0x400]); poe(o + CLASSE, classe as u64); let n = self.nome(nome); poe(o + NOME, n); poe(o + DONO, dono as u64); o }
        /// Nome, lugar e bit de cada campo.
        fn classe(&mut self, nome: &str, mae: usize, campos: &[(&str, u32, u8)]) -> usize {
            let c = self.objeto(0, nome, 0); poe(c + MAE, mae as u64);
            let mut antes = 0;
            for (n, em, bit) in campos { let p = fixo(vec![0; 0x80]); poe(p + 0x18, antes as u64); let n = self.nome(n); poe(p + 0x20, n); poe(p + 0x40, (*em as u64) << 32); poe(p + 0x70, (*bit as u64) << 16); antes = p; }
            poe(c + CAMPOS, antes as u64); c
        }
        fn lista(o: usize, b: Vec<u8>, passo: usize) { let n = (b.len() / passo) as u64; poe(o, fixo(b) as u64); poe(o + 8, n | n << 32); }
        fn ligado(&mut self) -> Leitura { let b = (self.bloco as u64).to_le_bytes(); Leitura::nova(Nomes::achar(&[[0; 8], b].concat(), fixo([[0; 8], b].concat())).unwrap()) }
    }
    #[test]
    fn partida() {
        let mut f = Falso::novo();
        let q8 = |v: &[u64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let campos: Vec<(&str, u32, u8)> = LISTAS.iter().enumerate().map(|(i, l)| (l.0, 0x40 + i as u32 * 16, 0)).chain([("Compendium_KillCount", 0x200, 0)]).collect();
        let (c_mundo, c_estado, c_eu, c_corpo) = (f.classe("World", 0, &[("Levels", 0x40, 0), ("GameState", 0x50, 0)]), f.classe("Estado", 0, &[("WorldFlags", 0x40, 0), ("WorldSaveName", 0x50, 0)]), f.classe("Progresso", 0, &campos), f.classe("Corpo", 0, &[("CharacterProgressionComponent", 0x40, 0)]));
        let mae = f.classe("ResourceNode_ParentBP_C", 0, &[("IsDepleted", 0x81, 4)]);
        let (no, porta) = (f.classe("No_C", mae, &[]), f.classe("SecurityDoor_C", 0, &[("IsDoorOpen", 0x80, 1)]));
        let (mundo, estado, eu, corpo) = (f.objeto(c_mundo, "Facility_Pens", 0), f.objeto(c_estado, "E", 0), f.objeto(c_eu, "P", 0), f.objeto(c_corpo, "C", 0));
        let nivel = f.objeto(0, "PersistentLevel", mundo);
        let atores: Vec<usize> = [(no, "No_A"), (no, "No_B"), (porta, "Porta_A"), (porta, "Porta_B")].iter().map(|x| f.objeto(x.0, x.1, nivel)).collect();
        poe(atores[0] + 0x80, 4 << 8); poe(atores[2] + 0x80, 1);
        Falso::lista(nivel + ATORES, q8(&[atores[0] as u64, 0, atores[1] as u64, atores[2] as u64, atores[3] as u64]), 8);
        Falso::lista(mundo + 0x40, q8(&[nivel as u64]), 8); poe(mundo + 0x50, estado as u64); poe(corpo + 0x40, eu as u64);
        Falso::lista(estado + 0x50, "Meu\0".encode_utf16().flat_map(u16::to_le_bytes).collect(), 2);
        let (item, marco, bicho) = (f.nome("scrap"), f.nome("Office_Done"), f.nome("Pest"));
        let mut le = f.ligado();
        assert!(le.agora(mundo, corpo).is_none(), "vazio: o save ainda não foi posto");
        // O final do nome vem à parte, um a mais que o escrito.
        Falso::lista(eu + 0x40, q8(&[item, item | 3 << 32, 0]), 8); Falso::lista(estado + 0x40, q8(&[0, marco]), 16); Falso::lista(eu + 0x200, q8(&[0, bicho, 61]), 24);
        let t = |l: &mut Leitura| l.agora(mundo, corpo).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(t(&mut le).unwrap(), "Meu\na:Facility_Pens.No_A\ni:scrap\ni:scrap_2\nk:Pest/61\nw:Office_Done");
        // A porta que se abriu à vista conta; a que já nasceu aberta, não. O nó que voltou deixa de contar, e o nível que saiu fica.
        poe(atores[3] + 0x80, 1); poe(atores[0] + 0x80, 0); poe(atores[1] + 0x80, 4 << 8);
        assert!(t(&mut le).unwrap().starts_with("Meu\na:Facility_Pens.No_B\na:Facility_Pens.Porta_B\ni:"));
        poe(mundo + 0x48, 0);
        assert!(t(&mut le).unwrap().contains("No_B"));
        // Contagem impossível: nada é publicado, e vale o save.
        poe(eu + 0x48, 9);
        assert!(t(&mut le).is_none());
    }
}
