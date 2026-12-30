//! A biblioteca: os jogos com suporte. Cada um se instala e se remove; em cinza, os que não estão aqui, a não ser que nenhum esteja.
use crate::imagens::{Imagens, Trato};
use crate::mundo::norm;
use crate::pecas::*;
use crate::perfil::cor;
use crate::tema::{Tema, h, tema};
use crate::Janela;
use gpui::{prelude::*, *};
use idioma::{tf, tr};
use serde_json::{Value, json};

fn mb(b: u64) -> String { if b >= 1_000_000 { format!("{} MB", (b as f64 / 1048576.).round()) } else { tr("menos de 1 MB").into() } }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// O que está acontecendo com o jogo.
struct Vai { pondo: bool, lendo: bool, mapa: Option<f32>, rodando: bool }

impl Janela {
    fn como_vai(&self, j: &Value) -> Vai {
        let (id, aqui) = (s(j, "id"), j["aqui"] == true);
        Vai { pondo: s(j, "estado") == "instalando", lendo: aqui && self.preparo(id) == "preparando", mapa: self.app.mapas.get(id).filter(|m| aqui && m.0 == "compilando").map(|m| m.1 as f32), rodando: self.app.rodando.as_ref().is_some_and(|r| r.jogo == id && ["abrindo", "aberto"].contains(&r.estado)) }
    }
    fn retrato(&self, j: &Value, lado: f32, w: &Window, cx: &mut App) -> Option<std::sync::Arc<RenderImage>> {
        let a = j["appid"].as_u64()? as u32;
        // Sem a capa que a Steam guarda, a da loja.
        let (p, u) = match self.app.arte(a, nucleo::steam::RETRATO) { Some(p) => (p, None), None => (self.app.base.join(format!("dados/imagens/capa-{a}.jpg")), Some(format!("https://cdn.steamstatic.com/steam/apps/{a}/library_600x900.jpg"))) };
        Imagens::da_rede(cx, &p, u, (lado * w.scale_factor()) as u32, Trato::Normal)
    }
    fn pergunta(&self, j: &Value, t: &Tema, cx: &mut Context<Self>) -> Div {
        let id = s(j, "id").to_string();
        let livre = self.pesos.get(&id).filter(|b| **b > 0).map_or(String::new(), |b| tf!("Libera {}. ", mb(*b)));
        div().flex().flex_col().gap_3().child(div().font_weight(FontWeight::BOLD).text_size(px(17.)).child(tf!("Desinstalar {}?", s(j, "nome")))).child(div().text_size(px(14.)).child(livre + tr("Sai só o que o Bittraker baixou. O jogo, o save e suas marcações ficam.")))
            .child(div().flex().flex_wrap().gap_2().child(botao("apaga", tr("Desinstalar"), true, t).on_click(cx.listener(move |e, _, _, cx| { e.apagando = None; e.pede(&json!({ "c": "remover", "jogo": id }), cx) }))).child(botao("fica", tr("Cancelar"), false, t).on_click(cx.listener(|e, _, _, cx| { e.apagando = None; cx.notify() }))))
    }
    fn livro(&self, j: &Value, largo: f32, t: &Tema, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (id, aqui, vai) = (s(j, "id").to_string(), j["aqui"] == true, self.como_vai(j));
        let aceso = aqui || self.jogo.is_empty();
        let selo = if s(j, "estado") == "erro" { if aqui { "Não atualizou" } else { "Não baixou" } } else if vai.pondo { if aqui { "Atualizando…" } else { "Baixando…" } } else if vai.lendo { "Lendo o jogo…" } else if vai.mapa.is_some() { "Compilando o mapa" } else if aqui && j["velho"] == true { "Versão nova" } else { "" };
        let (alto, forte, c) = (largo * 1.5, t.forte, cor(s(j, "cor")));
        let grupo = SharedString::from(format!("livro-{id}"));
        let foto = self.retrato(j, alto, w, cx);
        let (abre, tira) = (id.clone(), id.clone());
        let mut q = div().group(grupo.clone()).relative().w(px(largo)).h(px(alto)).rounded(px(22.)).overflow_hidden().bg(h(0x1f1f23ff)).border_3().border_color(h(0)).hover(move |x| x.border_color(forte))
            .child(div().id(SharedString::from(format!("capa-{id}"))).when(s(j, "estado") == "erro", |d| d.tooltip(dica(s(j, "texto").to_string()))).size_full().cursor_pointer().flex().items_center().justify_center().map(|d| match foto { Some(i) => d.child(img(i).size_full().object_fit(ObjectFit::Cover).rounded(px(19.)).grayscale(!aceso).opacity(if aceso { 1. } else { 0.55 })), None => d.p_4().text_color(h(0xf3f4f7ff)).child(s(j, "nome").to_string()) }).on_click(cx.listener(move |e, _, _, cx| { e.livro = Some(abre.clone()); e.apagando = None; cx.notify() })));
        if !selo.is_empty() { q = q.child(div().absolute().left_3().top_3().px_3().py(px(5.)).rounded(px(20.)).bg(h(0x000000b8)).text_color(h(0xffffffff)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(tr(selo))); }
        if let Some(f) = vai.mapa.or((vai.pondo || vai.lendo).then_some(0.4)) { q = q.child(div().absolute().left_3().right_3().bottom_3().child(barra(f, &Tema { cor: c.into(), ..*t }))); }
        if self.apagando.as_ref() == Some(&id) && self.livro.is_none() { q = q.child(div().id("certeza").occlude().absolute().inset_0().rounded(px(19.)).p_4().flex().flex_col().justify_end().bg(h(0x08080ae8)).text_color(h(0xf3f4f7ff)).child(self.pergunta(j, t, cx))); }
        else if aqui && j["ocupado"] != true { q = q.child(div().id(SharedString::from(format!("lixo-{id}"))).absolute().right_2().top_2().size(px(40.)).rounded_full().flex().items_center().justify_center().bg(h(0x000000b8)).cursor_pointer().invisible().group_hover(grupo, |x| x.visible()).hover(|x| x.bg(h(0xc42b1cff))).child(ic(LIXO, 20., h(0xffffffff))).on_click(cx.listener(move |e, _, _, cx| { e.apagando = Some(tira.clone()); cx.notify() }))); }
        div().w(px(largo)).child(q).child(div().mt_3().text_center().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(if aceso { t.texto } else { t.suave }).child(s(j, "nome").to_string()))
    }
    fn detalhes(&self, j: &Value, t: &Tema, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (id, aqui, vai) = (s(j, "id").to_string(), j["aqui"] == true, self.como_vai(j));
        let c: Hsla = cor(s(j, "cor")).into();
        let espera = j["ocupado"] == true;
        let mut peso = vec![];
        if !s(j, "versao").is_empty() { peso.push(tf!("Versão {}", s(j, "versao"))); }
        if !aqui { peso.push(tf!("Vai ocupar cerca de {} MB", j["espaco"].as_u64().unwrap_or(0))); } else if let Some(b) = self.pesos.get(&id) { peso.push(tf!("Ocupa {}", mb(*b))); }
        if vai.rodando { peso.push(tr("aberto agora").into()); }
        let nota = if s(j, "estado") == "erro" { s(j, "texto") } else if vai.pondo { tr(if aqui { "Atualizando…" } else { "Baixando…" }) } else if vai.mapa.is_some() { tr("Compilando o mapa. É só uma vez.") } else if vai.lendo { tr("Lendo o mapa e os itens do jogo. Leva um ou dois minutos.") } else if j["naSteam"] != true { tr("O jogo não está instalado na Steam. O mapa e os itens saem dele.") } else if j["velho"] == true { tr(if vai.rodando { "Há uma versão nova. Ela entra quando você fechar o jogo." } else { "Há uma versão nova." }) } else { "" }.to_string();
        let foto = self.retrato(j, 510., w, cx);
        let mut d = div().flex_1().min_w_0().max_w(px(560.)).flex().flex_col().gap_3().child(div().text_size(px(40.)).line_height(relative(1.1)).font_weight(FontWeight::BOLD).child(s(j, "nome").to_string())).child(div().text_size(px(14.)).text_color(t.suave).child(peso.join(" · "))).child(tr(s(j, "resumo")).to_string())
            .children(j["traz"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(|x| div().flex().gap(px(10.)).child(ic(VISTO, 18., if t.claro { t.texto } else { c })).child(div().flex_1().min_w_0().child(tr(x).to_string()))));
        if !nota.is_empty() { d = d.child(div().text_color(t.suave).child(nota)); }
        if let Some(f) = vai.mapa.or((vai.pondo || vai.lendo).then_some(0.4)) { d = d.child(barra(f, &Tema { cor: c, ..*t })); }
        if self.apagando.as_ref() == Some(&id) { d = d.child(self.pergunta(j, t, cx)); } else {
            let mut pes = div().flex().flex_wrap().gap_2().mt_3();
            let instala = |rotulo: &'static str, forte, cx: &mut Context<Self>| { let id = id.clone(); botao("instala", tr(rotulo), forte, t).when(espera, |b| b.opacity(0.5)).when(!espera, |b| b.on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "instalar", "jogo": id }), cx)))) };
            if aqui {
                let (a, r) = (id.clone(), id.clone());
                pes = pes.child(botao("abre", tr("Abrir"), true, t).on_click(cx.listener(move |e, _, _, cx| { e.biblioteca = false; e.escolhe(&a, cx) })));
                if j["velho"] == true { pes = pes.child(instala("Atualizar", false, cx)); }
                if !espera { pes = pes.child(botao("tira", tr("Desinstalar"), false, t).on_click(cx.listener(move |e, _, _, cx| { e.apagando = Some(r.clone()); cx.notify() }))); }
            } else { pes = pes.child(instala(if s(j, "estado") == "erro" { "Tentar de novo" } else if vai.pondo { "Baixando…" } else { "Baixar" }, true, cx)); }
            d = d.child(pes);
        }
        div().flex().flex_wrap().items_center().gap(px(56.)).px(px(56.)).py_5().children(foto.map(|i| img(i).flex_none().w(px(320.)).h(px(480.)).rounded(px(24.)).object_fit(ObjectFit::Cover).grayscale(!aqui && !self.jogo.is_empty()))).child(d)
    }
    /// Um passo para trás: a confirmação, os detalhes e, por fim, a biblioteca.
    pub fn volta_biblioteca(&mut self, cx: &mut Context<Self>) { if self.apagando.take().is_none() && self.livro.take().is_none() { self.biblioteca = self.jogo.is_empty(); } cx.notify(); }
    pub fn tela_biblioteca(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = tema(cx);
        let mut l: Vec<Value> = self.livros.as_array().cloned().unwrap_or_default();
        l.sort_by_key(|j| j["aqui"] != true);
        let largo = (w.viewport_size().width.as_f32() - 112.).max(200.);
        let n = ((largo + 20.) / 230.).floor().max(1.);
        let cada = (largo - 20. * (n - 1.)) / n;
        let primeiro = self.jogo.is_empty();
        let aberto = self.livro.as_ref().and_then(|id| l.iter().find(|j| j["id"] == id.as_str())).cloned();
        let corpo = match &aberto { Some(j) => self.detalhes(j, &t, w, cx).into_any_element(), None => { let q = norm(self.busca_livro.read(cx).texto.trim()); l.retain(|j| norm(s(j, "nome")).contains(&q)); if l.is_empty() { div().px(px(56.)).py_5().text_color(t.suave).child(tr("Nenhum jogo com esse nome.")).into_any_element() } else { div().flex().flex_wrap().gap_x(px(20.)).gap_y(px(26.)).px(px(56.)).pt_3().pb(px(40.)).children(l.iter().map(|j| self.livro(j, cada.min(300.), &t, w, cx).into_any_element()).collect::<Vec<_>>()).into_any_element() } } };
        let (estado, versao, texto) = &self.app.atualiza;
        let jogando = self.app.playing();
        let conta = match *estado { "procurando" => tr("Procurando versão nova…").into(), "baixando" => tf!("Baixando a {}…", versao), "pronta" if jogando => tf!("A {} está pronta. Feche o jogo para atualizar.", versao), "pronta" => tf!("A {} está pronta e entra na próxima vez que você abrir.", versao), "em-dia" => tr("Está na última versão.").into(), "feita" => tr("Acabou de ser atualizado.").into(), "erro" => texto.clone(), _ => String::new() };
        let pe = div().flex().flex_wrap().items_center().gap_4().px(px(56.)).pb_8().text_size(px(14.)).text_color(t.suave).child(format!("Bittraker {}", nucleo::modulos::VERSAO)).child(conta)
            .when(*estado == "pronta" && !jogando, |d| d.child(botao("atualizar", tr("Atualizar agora"), false, &t).on_click(cx.listener(|e, _, _, cx| if e.app.atualizar() { cx.quit() }))))
            .when(!["procurando", "baixando", "pronta"].contains(estado), |d| d.child(botao("procurar", tr("Procurar atualização"), false, &t).on_click(cx.listener(|e, _, _, cx| e.pede(&json!({ "c": "procurar" }), cx)))));
        div().id("biblioteca").occlude().absolute().inset_0().flex().flex_col().bg(t.fundo)
            .child(div().flex().flex_none().items_start().gap_3().pt(px(36.)).pb_4().pl(px(46.)).pr(px(crate::LARGURA_BOTOES + 14.)).window_control_area(WindowControlArea::Drag).when(primeiro && aberto.is_none(), |d| d.pl(px(56.))).when(!primeiro || aberto.is_some(), |d| d.child(redondo("volta", VOLTA, 40., &t).on_click(cx.listener(|e, _, _, cx| e.volta_biblioteca(cx))))).child(div().flex_1().child(div().text_size(px(34.)).line_height(relative(1.2)).font_weight(FontWeight::BOLD).child(tr(if primeiro { "Escolha seu primeiro jogo" } else { "Biblioteca" }))).when(aberto.is_none(), |d| d.child(div().text_color(t.suave).child(tr("Os jogos que o Bittraker acompanha. Baixe só os que você joga."))))))
            .when(aberto.is_none(), |d| d.child(div().flex_none().px(px(56.)).pt_1().pb_4().child(div().w(px(360.)).max_w_full().child(self.busca_livro.clone()))))
            .child(div().id("rola").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(div().flex_1().child(corpo)).child(pe))
    }
    pub fn abre_biblioteca(&mut self, cx: &mut Context<Self>) { self.biblioteca = !self.biblioteca || self.jogo.is_empty(); self.livro = None; self.apagando = None; self.busca_livro.update(cx, |b, cx| { b.dica = tr("Buscar jogo").into(); b.poe("", cx) }); self.pesa(cx); cx.notify(); }
    /// Quanto cada jogo ocupa: lê milhares de arquivos, então vai fora da linha da janela.
    pub fn pesa(&mut self, cx: &mut Context<Self>) {
        let (base, ids): (_, Vec<String>) = (self.app.base.clone(), self.app.jogos.iter().map(|j| j.id.clone()).collect());
        let conta = cx.background_executor().spawn(async move { ids.into_iter().map(|id| { let b = nucleo::app::App::ocupa(&base, &id); (id, b) }).collect() });
        cx.spawn(async move |e, cx| { let r = conta.await; let _ = e.update(cx, |e, cx| { e.pesos = r; cx.notify() }); }).detach();
    }
}
