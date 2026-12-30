//! A barra de pesquisa dos menus de categorias, a mesma em todos os jogos: o campo, o que se digita nele e o que foi achado.
//! Quem segura o teclado é `hudhook::typing`, na entrada das mensagens da janela: nada é escrito na memória do jogo.
use crate::{tema, Fontes};
use hudhook::imgui::{DrawListMut, Ui};
use hudhook::typing::{self, Wants};
use idioma::tr;

/// Altura da barra, com a folga.
pub const BARRA: f32 = 44.;

#[derive(Default)]
pub struct Busca {
    /// Vazio: o menu de sempre.
    texto: String,
    /// O teclado é do campo.
    pub foco: bool,
    /// Ctrl+A: o próximo toque troca tudo.
    toda: bool,
    /// Categorias achadas e por quê. Sem motivo, foi pelo nome dela.
    achadas: Vec<(usize, String)>,
    /// Foi desenhada neste quadro.
    viva: bool,
}
/// Minúsculas e sem acento, para comparar.
pub fn simples(t: &str) -> String {
    t.chars().flat_map(char::to_lowercase).map(|c| match c { 'à'..='å' => 'a', 'ç' => 'c', 'è'..='ë' => 'e', 'ì'..='ï' => 'i', 'ñ' => 'n', 'ò'..='ö' => 'o', 'ù'..='ü' => 'u', 'ý' | 'ÿ' => 'y', '’' => '\'', c => c }).collect()
}
/// O texto na letra de agora, com reticências se passar da largura.
pub fn cabe(ui: &Ui, t: &str, larg: f32) -> String {
    if ui.calc_text_size(t)[0] <= larg { return t.into(); }
    let mut l: Vec<char> = t.chars().collect();
    while l.pop().is_some() { let c = format!("{}…", l.iter().collect::<String>().trim_end()); if ui.calc_text_size(&c)[0] <= larg { return c; } }
    String::new()
}
impl Busca {
    pub fn ligada(&self) -> bool { !self.texto.trim().is_empty() }
    pub fn achadas(&self) -> impl Iterator<Item = usize> + '_ { self.achadas.iter().map(|a| a.0) }
    /// Por que a categoria apareceu, se não foi pelo nome dela.
    pub fn motivo(&self, c: usize) -> Option<&str> { if !self.ligada() { return None; } self.achadas.iter().find(|a| a.0 == c).map(|a| a.1.as_str()).filter(|t| !t.is_empty()) }
    /// Refaz a lista: primeiro o que bate no nome da categoria, depois no do grupo, depois no de um ponto dela.
    /// `cats`: número, nome e grupo de cada uma que tem algo aqui. `nomes`: categoria, nome para comparar e nome de cada ponto, sem repetir.
    pub fn acha<'a>(&mut self, cats: impl Iterator<Item = (usize, &'a str, &'a str)>, nomes: &[(usize, String, String)]) {
        self.achadas.clear();
        let q = simples(&self.texto);
        let q: Vec<&str> = q.split_whitespace().collect();
        if q.is_empty() { return; }
        let tem = |t: &str| q.iter().all(|p| t.contains(p));
        let mut l: Vec<(u8, usize, String)> = vec![];
        for (c, cat, grupo) in cats {
            let nome = simples(cat);
            if tem(&nome) { l.push((0, c, String::new())); continue; }
            let base = format!("{nome} {}", simples(grupo));
            if tem(&base) { l.push((1, c, grupo.into())); continue; }
            // Uma palavra pode ser do ponto e a outra, da categoria.
            let ps: Vec<_> = nomes.iter().filter(|n| n.0 == c && q.iter().all(|p| n.1.contains(p) || base.contains(p))).collect();
            let Some(p) = ps.iter().min_by_key(|n| (!tem(&n.1), !n.1.starts_with(q[0]), n.1.len(), &n.1)) else { continue };
            l.push((2, c, if ps.len() > 1 { format!("{} (+{})", p.2, ps.len() - 1) } else { p.2.clone() }));
        }
        l.sort_by_key(|x| x.0);
        self.achadas = l.into_iter().map(|x| (x.1, x.2)).collect();
    }
    /// Uma tecla no campo; diz se o texto mudou. O Windows manda Esc, Enter, Backspace e Ctrl+letra como caracteres de controle.
    fn digita(&mut self, c: char) -> bool {
        if c == '\u{1b}' { self.fecha(); return true; }
        if !self.foco { return false; }
        match c {
            '\r' => { self.foco = false; return false; }
            '\u{1}' => { self.toda = !self.texto.is_empty(); return false; }
            '\u{8}' | '\u{7f}' if self.toda => self.texto.clear(),
            '\u{8}' => { self.texto.pop(); }
            // Ctrl+Backspace: a última palavra.
            '\u{7f}' => { let t = self.texto.trim_end(); self.texto.truncate(t.rfind(' ').map_or(0, |i| i + 1)); }
            c if c.is_control() => return false,
            c => { if self.toda { self.texto.clear(); } if self.texto.chars().count() < 40 { self.texto.push(c); } }
        }
        self.toda = false;
        true
    }
    /// O mapa ou o menu fechou: a pesquisa acaba e o teclado volta ao jogo.
    pub fn fecha(&mut self) { self.texto.clear(); self.achadas.clear(); (self.foco, self.toda) = (false, false); }
    /// O que o campo quer do teclado agora. Se não foi desenhado no quadro anterior, nada.
    pub fn teclado(&mut self) -> Wants {
        if !std::mem::take(&mut self.viva) { self.foco = false; return Wants::default(); }
        Wants { text: self.foco, esc: !self.texto.is_empty() }
    }
    /// Lê o que foi digitado e desenha a barra. Um clique nela pega o teclado; em qualquer outro lugar, devolve. Diz se o texto mudou.
    #[allow(clippy::too_many_arguments)]
    pub fn campo(&mut self, ui: &Ui, d: &DrawListMut, fontes: Option<Fontes>, o: [f32; 2], t: [f32; 2], mouse: Option<[f32; 2]>, clique: bool, e: f32) -> bool {
        self.viva = true;
        let mut mudou = false;
        for c in typing::take() { mudou |= self.digita(c); }
        let tm = tema::agora();
        let dentro = mouse.is_some_and(|m| m[0] >= o[0] && m[0] < o[0] + t[0] && m[1] >= o[1] && m[1] < o[1] + t[1]);
        if clique && dentro {
            if !self.texto.is_empty() && mouse.is_some_and(|m| m[0] > o[0] + t[0] - 34. * e) { self.fecha(); mudou = true; }
            (self.foco, self.toda) = (true, false);
        } else if clique { (self.foco, self.toda) = (false, false); }
        let (raio, meio, com) = (tm.raio.min(9.) * e, o[1] + t[1] / 2., |c: [f32; 4], a: f32| [c[0], c[1], c[2], c[3] * a]);
        d.add_rect(o, [o[0] + t[0], o[1] + t[1]], tm.veu(if self.foco || dentro { 0.16 } else { 0.1 })).filled(true).rounding(raio).build();
        if self.foco { d.add_rect(o, [o[0] + t[0], o[1] + t[1]], tm.cor).rounding(raio).thickness(1.5 * e).build(); }
        // A lupa.
        d.add_circle([o[0] + 16. * e, meio - 1.5 * e], 5. * e, tm.cinza).thickness(1.6 * e).build();
        d.add_line([o[0] + 19.7 * e, meio + 2.2 * e], [o[0] + 23.5 * e, meio + 6. * e], tm.cinza).thickness(1.8 * e).build();
        let _f = fontes.map(|f| ui.push_font(f.normal));
        let (x, cabe, vazio) = (o[0] + 32. * e, t[0] - 68. * e, self.texto.is_empty());
        let texto = if vazio { tr("Pesquisar categoria ou item") } else { &self.texto };
        let [l, a] = ui.calc_text_size(texto);
        // Não coube: mostra o fim, onde se escreve.
        let ini = if vazio { x + if self.foco { 4. * e } else { 0. } } else { x - (l - cabe).max(0.) };
        d.with_clip_rect_intersect([x - 1., o[1]], [x + cabe + 3. * e, o[1] + t[1]], || {
            if self.toda { d.add_rect([ini, meio - a / 2.], [ini + l, meio + a / 2.], com(tm.cor, 0.35)).filled(true).build(); }
            d.add_text([ini, meio - a / 2.], if vazio { tm.cinza } else { tm.texto }, texto);
            if self.foco && !self.toda && ui.time() % 1.06 < 0.53 { let c = if vazio { x } else { ini + l + 1. * e }; d.add_line([c, meio - 9. * e], [c, meio + 9. * e], tm.texto).thickness(1.4 * e).build(); }
        });
        if !vazio { let (c, r) = ([o[0] + t[0] - 18. * e, meio], 4.5 * e); for s in [-1., 1.] { d.add_line([c[0] - r, c[1] - r * s], [c[0] + r, c[1] + r * s], tm.cinza).thickness(1.8 * e).build(); } }
        mudou
    }
    #[cfg(test)]
    pub fn escreve(&mut self, t: &str) { self.fecha(); self.foco = true; for c in t.chars() { self.digita(c); } }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn busca(t: &str) -> Vec<(usize, String)> {
        let nomes: Vec<_> = [(0, "Caixa de armas"), (0, "Arma solta"), (1, "Cofre"), (2, "Kit médico"), (4, "Praça da Armação"), (4, "Armazém velho")].map(|(c, n)| (c, simples(n), n.to_string())).into();
        let mut b = Busca::default();
        b.escreve(t);
        b.acha([(0, "Caixas de armas", "Recipientes"), (1, "Cofres", "Recipientes"), (2, "Remédios", "Recipientes"), (4, "Lugares", "Viagem")].into_iter(), &nomes);
        b.achadas
    }
    #[test]
    fn acha_pelo_nome_pelo_grupo_e_pelo_ponto() {
        // Foi por "Arma solta" que a pessoa procurou.
        assert_eq!(busca("arma solta"), [(0, "Arma solta".to_string())]);
        // Sem acento e em maiúsculas; o que é da categoria vem antes do que é de um ponto.
        assert_eq!(busca("REMEDIO"), [(2, String::new())]);
        assert_eq!(busca("MÉDIC"), [(2, "Kit médico".to_string())]);
        assert_eq!(busca("arma"), [(0, String::new()), (4, "Armazém velho (+1)".to_string())]);
        assert_eq!(busca("recip").iter().map(|a| a.0).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(busca("cofre recipientes"), [(1, "Recipientes".to_string())]);
        assert!(busca("xyz").is_empty() && busca("  ").is_empty());
    }
    #[test]
    fn teclas_do_campo() {
        let mut b = Busca::default();
        let quer = |b: &mut Busca| { b.viva = true; b.teclado() };
        b.escreve("remédio kit"); assert_eq!(b.texto, "remédio kit");
        b.digita('\u{8}'); assert_eq!(b.texto, "remédio ki");
        b.digita('\u{7f}'); assert_eq!(b.texto, "remédio ");
        b.digita('\u{1}'); b.digita('m'); assert_eq!(b.texto, "m");
        b.digita('\u{1}'); b.digita('\u{8}'); assert_eq!((b.texto.as_str(), b.foco), ("", true));
        // Campo vazio: o Esc é do jogo.
        assert_eq!(quer(&mut b), Wants { text: true, esc: false });
        b.escreve("cofre"); assert_eq!(quer(&mut b), Wants { text: true, esc: true });
        // Enter larga o teclado e deixa o resultado; o Esc ainda é da pesquisa.
        b.digita('\r'); b.digita('x');
        assert_eq!(quer(&mut b), Wants { text: false, esc: true }); assert_eq!(b.texto, "cofre");
        assert!(b.digita('\u{1b}')); assert_eq!(quer(&mut b), Wants::default()); assert_eq!(b.texto, "");
        // Menu que sumiu da tela: tudo é do jogo.
        b.escreve("cofre"); b.viva = false; assert_eq!((b.teclado(), b.foco), (Wants::default(), false));
        b.escreve(&"a".repeat(90)); assert_eq!(b.texto.len(), 40);
    }
}

/// A trava do teclado mora em `vendor/hudhook`, que não roda testes daqui.
#[cfg(test)]
mod teclado {
    use hudhook::typing::*;
    use hudhook::windows::Win32::Foundation::{LPARAM, WPARAM};
    use hudhook::windows::Win32::UI::WindowsAndMessaging::*;
    const ESC: usize = 1;
    const ALL: Wants = Wants { text: true, esc: true };
    const NONE: Wants = Wants { text: false, esc: false };

    #[test]
    fn nada_chega_ao_jogo_e_nada_fica_preso() {
        let mut g = Gate::new();
        // Digitou M: aperto, repetição e soltura ficam aqui.
        assert!(g.key(50, true, ALL) && g.key(50, true, ALL) && g.key(50, false, ALL));
        // Apertada no campo e ainda apertada depois que ele fechou: só o próximo toque é do jogo.
        assert!(g.key(ESC, true, ALL) && g.key(ESC, true, NONE) && g.key(ESC, false, NONE));
        assert!(!g.key(ESC, true, NONE) && !g.key(ESC, false, NONE));
        // Andando quando o campo abriu: a soltura chega ao jogo, as repetições não.
        assert!(!g.key(17, true, NONE) && g.key(17, true, ALL) && !g.key(17, false, ALL));
        assert!(g.key(17, true, ALL) && g.key(17, false, ALL));
        // Só o Esc: o resto é do jogo.
        let esc = Wants { text: false, esc: true };
        assert!(g.key(ESC, true, esc) && !g.key(50, true, esc));
        // Campo vazio: o Esc é do jogo.
        assert!(!Gate::new().key(ESC, true, Wants { text: true, esc: false }));
    }

    #[test]
    fn mensagens_viram_texto() {
        let send = |m: u32, w: usize, scan: isize| blocks(m, WPARAM(w), LPARAM(scan << 16), None);
        set(NONE);
        assert!(!send(WM_KEYDOWN, 0x4d, 50) && !send(WM_CHAR, 'm' as usize, 50) && !send(WM_KEYUP, 0x4d, 50));
        set(ALL);
        assert!(send(WM_KEYDOWN, 0x4d, 50) && send(WM_CHAR, 'm' as usize, 50) && send(WM_KEYUP, 0x4d, 50));
        // O acento e depois a letra com ele. Meio emoji não conta.
        assert!(send(WM_KEYDOWN, 0xde, 40) && send(WM_DEADCHAR, '´' as usize, 40) && send(WM_KEYUP, 0xde, 40));
        assert!(send(WM_KEYDOWN, 0x41, 30) && send(WM_CHAR, 'á' as usize, 30) && send(WM_CHAR, 0xd83d, 30));
        // Alt+F4 ainda fecha o jogo, e o mouse passa.
        assert!(!send(WM_SYSKEYDOWN, 0x73, 62) && !send(WM_MOUSEMOVE, 0, 0));
        assert_eq!(take(), ['m', 'á']);
        // Outra janela: recomeça.
        assert!(!send(WM_KILLFOCUS, 0, 0));
        set(NONE);
        assert!(!send(WM_KEYDOWN, 0x41, 30));
        // DirectInput: escondida até soltar; o toque seguinte é do jogo.
        set(ALL);
        let mut b = [0u8; 256];
        b[50] = 0x80;
        mask(&mut b);
        assert_eq!(b[50], 0);
        b[50] = 0x80;
        set(NONE);
        mask(&mut b);
        assert_eq!(b[50], 0);
        b[50] = 0;
        mask(&mut b);
        b[50] = 0x80;
        mask(&mut b);
        assert_eq!(b[50], 0x80);
        // O mapa do tracker cobre o jogo: nada passa, nada é digitado e o que já estava apertado parece solto.
        assert!(!polled(0x57, true) && !polled(1, true));
        assert!(!send(WM_KEYDOWN, 0x57, 17));
        cover(true);
        assert!(polled(0x57, true) && polled(1, true) && polled(0x1b, true));
        assert!(send(WM_KEYDOWN, 0x57, 17) && send(WM_CHAR, 'w' as usize, 17));
        assert!(take().is_empty());
        cover(false);
        // Uma tecla que fecha o mapa antes de o jogo olhar também não chega a ele.
        assert!(polled(0x4d, true) && queued(1, true));
        std::thread::sleep(std::time::Duration::from_millis(120));
        assert!(polled(0x4d, true) && queued(1, true) && !polled(0x41, true));
        // Fechou com o Esc ainda apertado: só o próximo toque é do jogo.
        assert!(polled(0x1b, true) && polled(0x1b, false) && !polled(0x1b, true));
        // A letra do mapa é do tracker mesmo com o mapa fechado; as outras não, e ela volta ao jogo quando não vale.
        polled(0x4d, false);
        queued(50, false);
        own(0x4d);
        assert!(polled(0x4d, true) && queued(50, true) && send(WM_KEYDOWN, 0x4d, 50) && !polled(0x4e, true) && !queued(49, true));
        polled(0x4d, false);
        own(0);
        assert!(!polled(0x4d, true));
    }
}
