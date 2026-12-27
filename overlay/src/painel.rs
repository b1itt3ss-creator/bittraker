//! O painel aberto: só o que importa agora. A etapa atual em destaque, com uma seta que gira com a câmera; as outras viram uma barra.
use crate::{bussola, controle, minimapa, pinos::{metros, rumo}, tema, Hud, FLAGS};
use hudhook::imgui::{Condition, FontId, StyleColor, StyleVar, Ui};
use idioma::{tf, tr};

/// Largura do que está escrito, na tela de 1080.
const LARG: f32 = 350.;
const ALERTA: [f32; 4] = [1.0, 0.62, 0.5, 1.0];

/// Uma seta de navegação virada `graus` à direita de para cima.
fn seta(ui: &Ui, c: [f32; 2], r: f32, graus: f32, cor: [f32; 4]) {
    let (s, k) = graus.to_radians().sin_cos();
    let p = |x: f32, y: f32| [c[0] + (x * k - y * s) * r, c[1] + (x * s + y * k) * r];
    let (ponta, esq, meio, dir) = (p(0., -0.62), p(-0.46, 0.46), p(0., 0.2), p(0.46, 0.46));
    let l = ui.get_window_draw_list();
    l.add_triangle(ponta, meio, esq, cor).filled(true).build();
    l.add_triangle(ponta, dir, meio, cor).filled(true).build();
}

impl Hud {
    pub(crate) fn painel(&self, ui: &Ui, y: f32) {
        let (e, tm, d, f) = (self.escala, tema::agora(), &self.dados, self.fontes);
        let Some(p) = d.passos.get(self.passo) else { return };
        let (w, larg) = (LARG * e, ui.io().display_size[0]);
        let verde = if tm.claro { [0.07, 0.5, 0.2, 1.] } else { bussola::VERDE };
        let na = |id: Option<FontId>, c: [f32; 4], t: &str| { let _f = id.map(|x| ui.push_font(x)); let _c = ui.push_style_color(StyleColor::Text, c); ui.text_wrapped(t); };
        let (pequena, forte, titulo) = (f.map(|f| f.pequena), f.map(|f| f.forte), f.map(|f| f.titulo));
        let ar = |h: f32| ui.dummy([0., h * e]);

        let alvo = self.destinos.iter().find(|x| !x.graca).or(self.destinos.first());
        let eu = self.eu();
        let perto = alvo.zip(eu).filter(|(o, (_, c))| *c == o.camada).map(|(o, (q, _))| (o.p[0] - q[0], o.p[1] - q[1]));
        let id = crate::chave(&p.id);
        let guia = self.guia.as_ref();
        let perto = perto.or_else(|| guia?.perto(&id));
        let olhar = bussola::olhar().or_else(|| guia?.olhar());
        let n = p.como.as_ref().map_or(0, Vec::len);
        // O que ainda falta: as etapas que têm lugar dizem quais são; sem elas, vale a etapa em que você está.
        let falta = |i: usize| if p.etapas.is_empty() { p.atual.is_none_or(|a| i >= a) } else { p.etapas.iter().any(|x| x.k.contains(&(i + 1))) };
        let agora = |i: usize| p.antes.is_empty() && p.etapas.iter().find(|x| !x.k.is_empty()).is_some_and(|x| x.k.contains(&(i + 1)));

        let _s = (ui.push_style_var(StyleVar::WindowPadding([20. * e, 15. * e])), ui.push_style_var(StyleVar::ItemSpacing([8. * e, 3. * e])), ui.push_style_var(StyleVar::WindowRounding((tm.raio * 0.8) * e)));
        ui.window("##painel").position([larg - 18. * e, y], Condition::Always).position_pivot([1., 0.]).bg_alpha(tm.alfa.max(0.86)).flags(FLAGS).build(|| {
            let x0 = ui.cursor_screen_pos()[0];
            let _w = ui.push_text_wrap_pos_with_pos(20. * e + w);

            // Onde você está na lista e se ainda dá; as conquistas ficam na outra ponta.
            {
                let _f = pequena.map(|f| ui.push_font(f));
                ui.text_colored(tm.cinza, tf!("Passo {} de {}", self.passo + 1, d.passos.len()));
                if p.da_pra == Some(true) && p.perdido.is_none() { ui.same_line_with_spacing(0., 12. * e); ui.text_colored(verde, tr("Ainda dá")); }
                let t = tf!("{} de {} conquistas", d.feitas, d.total);
                ui.same_line_with_pos(20. * e + w - ui.calc_text_size(&t)[0]);
                ui.text_colored(tm.cinza, t);
            }
            na(titulo, tm.texto, &p.nome);
            if n > 1 && (!p.etapas.is_empty() || p.atual.is_some()) {
                ar(3.);
                let (y, vao) = (ui.cursor_screen_pos()[1], 4. * e);
                let c = (w - vao * (n - 1) as f32) / n as f32;
                let l = ui.get_window_draw_list();
                for i in 0..n {
                    let x = x0 + (c + vao) * i as f32;
                    let cor = if agora(i) { verde } else if falta(i) { tm.veu(0.17) } else { tm.cor };
                    l.add_rect([x, y], [x + c, y + 4. * e], cor).filled(true).rounding(2. * e).build();
                }
                drop(l);
                ar(4.);
            }

            if let Some(t) = &p.perdido { ar(4.); na(None, tm.legivel(ALERTA), &tf!("Não dá mais neste ciclo: {}", t)); }
            else if let Some(t) = &p.duvida { ar(4.); na(pequena, tm.tinta, t); }

            // Para onde ir: a seta vale para a câmera; sem a bússola na tela, fica só o ponto.
            let mini = self.mini.as_ref().and_then(|m| Some((m.lugar(&id)?, m.distancia(&id)))).or_else(|| guia.and_then(|g| Some((g.lugar(&id)?, g.distancia(&id)))));
            let nome = alvo.map(|o| o.nome.as_str()).or(mini.as_ref().map(|m| m.0.0)).or(p.local.as_deref());
            if let Some(nome) = nome {
                ar(7.);
                let [_, y] = ui.cursor_screen_pos();
                let (r, c) = (19. * e, [x0 + 19. * e, y + 20. * e]);
                { let l = ui.get_window_draw_list(); l.add_circle(c, r, [verde[0], verde[1], verde[2], 0.15]).filled(true).num_segments(40).build(); l.add_circle(c, r, [verde[0], verde[1], verde[2], 0.5]).thickness(1.3 * e).num_segments(40).build(); }
                match perto.zip(olhar) {
                    Some(((x, y), o)) if x.hypot(y) > 3. => seta(ui, c, r, x.atan2(-y).to_degrees() - o, verde),
                    _ => { ui.get_window_draw_list().add_circle(c, 5. * e, verde).filled(true).num_segments(20).build(); }
                }
                let onde = match (alvo, eu) {
                    (Some(o), Some((_, c))) if c != o.camada => Some([tr("na superfície"), tr("no subterrâneo"), tr("na Terra das Sombras")][o.camada.min(2) as usize].to_string()),
                    (Some(_), Some(_)) => perto.map(|(x, y)| format!("{}, {}", metros(x.hypot(y)), rumo(x, y))),
                    _ => mini.as_ref().and_then(|m| m.1.clone()),
                };
                let etapa = alvo.filter(|o| !o.t.is_empty() && !o.num.is_empty()).map(|o| if o.t.len() > 1 { tf!("Etapas {} de {}", o.num, n) } else { tf!("Etapa {} de {}", o.num, n) });
                let antes = alvo.is_some_and(|o| o.num.is_empty() && !o.t.is_empty()) && !p.antes.is_empty();
                ui.set_cursor_screen_pos([x0 + 50. * e, y]);
                ui.group(|| {
                    na(forte, tm.texto, nome);
                    let _f = pequena.map(|f| ui.push_font(f));
                    if let Some(t) = &onde { ui.text_colored(verde, t); }
                    if let Some(t) = &etapa { if onde.is_some() { ui.same_line_with_spacing(0., 12. * e); } ui.text_colored(tm.cinza, t); }
                    if antes { if onde.is_some() { ui.same_line_with_spacing(0., 12. * e); } ui.text_colored(tm.tinta, tr("Vem antes deste passo")); }
                    else if onde.is_none() && etapa.is_none() && let Some(l) = p.local.as_deref().filter(|l| *l != nome) { na(pequena, tm.cinza, l); }
                });
                let falta = y + 40. * e - ui.cursor_screen_pos()[1];
                if falta > 0. { ui.dummy([0., falta]); }
            }

            // O que fazer aqui.
            ar(4.);
            match alvo.filter(|o| !o.t.is_empty()) {
                // "Vela do chão: volte…" embaixo do nome Vela do chão: o nome não se repete.
                Some(o) => for t in &o.t { let c = t.strip_prefix(&o.nome).and_then(|r| r.strip_prefix(": ")).and_then(|r| { let mut l = r.chars(); Some(l.next()?.to_uppercase().chain(l).collect::<String>()) }); na(None, tm.texto, c.as_deref().unwrap_or(t)); },
                None => for (i, t) in p.como.iter().flatten().enumerate() { na(None, if falta(i) { tm.texto } else { tm.cinza }, &if n > 1 { format!("{}. {t}", i + 1) } else { t.clone() }); },
            }
            // De onde sair, só quando a viagem encurta o caminho.
            if let Some((g, m)) = alvo.and_then(|o| o.via.as_ref()) {
                if perto.is_none_or(|(x, y)| x.hypot(y) > m * 1.3 + 60.) && eu.is_some() { ar(1.); na(pequena, tm.cinza, &tf!("Viaje até a graça {}", g)); }
            } else if let Some(g) = self.destinos.iter().find(|x| x.graca) {
                ar(1.); na(pequena, tm.cinza, &tf!("Graça: {}", g.nome));
                if !g.achada && eu.is_some() { na(pequena, tm.cinza, tr("Ainda não encontrada")); }
            }
            if let Some(v) = mini.as_ref().and_then(|m| m.0.1).filter(|_| guia.is_none()) { na(pequena, tm.cinza, &tf!("Viagem: {}", v)); }
            if let Some((i, q, tem)) = &p.leve { na(pequena, if tem >= q { tm.cinza } else { tm.legivel(ALERTA) }, &tf!("Leve {}: {} (você tem {})", i, q, tem)); }

            if let Some(a) = &p.aviso {
                ar(4.);
                let y = ui.cursor_screen_pos()[1];
                ui.set_cursor_screen_pos([x0 + 12. * e, y]);
                ui.group(|| na(pequena, tm.tinta, a));
                ui.get_window_draw_list().add_rect([x0, y + 2. * e], [x0 + 3. * e, ui.item_rect_max()[1]], tm.tinta).filled(true).rounding(1.5 * e).build();
            }

            // O que vem depois e o que falta juntar.
            let seguinte = p.etapas.iter().skip(1).map(|x| x.n.as_str()).find(|x| Some(*x) != nome).or(d.passos.get(self.passo + 1).map(|x| x.nome.as_str()));
            let juntar: Vec<String> = d.contadores.iter().filter(|x| x.1 < x.2).map(|(n, a, b)| format!("{n} {a}/{b}")).collect();
            if seguinte.is_some() || !juntar.is_empty() {
                ar(5.);
                let y = ui.cursor_screen_pos()[1];
                ui.get_window_draw_list().add_line([x0, y], [x0 + w, y], tm.veu(0.12)).thickness(e.max(1.)).build();
                ar(4.);
            }
            if let Some(t) = seguinte { na(pequena, tm.cinza, &tf!("Depois: {}", t)); }
            if !juntar.is_empty() { na(pequena, tm.cinza, &juntar.join("   ")); }
            ui.dummy([w, 0.]);
        });
    }
    /// O painel aberto cabe aqui? No mapa grande do Baldur's Gate 3 fica só a linha curta.
    pub(crate) fn aberto(&self) -> bool { self.modo == crate::Modo::Completo && !self.mini.as_ref().is_some_and(|m| m.tela == minimapa::Tela::Grande) && !self.dados.passos.is_empty() }
    /// As teclas, por um instante depois de mudar o tamanho.
    pub(crate) fn teclas(&self) -> String {
        if let Some(t) = self.dados.teclas.as_ref().filter(|t| t[0].is_empty()) { tf!("{} tamanho   {} e {} passo", t[1], t[2], t[3]) }
        else if let Some(t) = &self.dados.teclas { tf!("{} mapa   {} tamanho   {} e {} passo", t[0], t[1], t[2], t[3]) }
        else if self.pinos.is_none() && self.guia.is_none() { tr("F8 tamanho   F9 F10 passo").into() }
        else if controle::em_uso() { tr("R3 com   ↓ mapa   ← → passo   ↑ tamanho").into() } else { tr("F7 mapa   F8 tamanho   F9 F10 passo").into() }
    }
}
