//! O início de um jogo: a arte, o próximo passo, o botão de jogar e as estantes com a rota, as coleções e as conquistas.
use crate::frases;
use crate::imagens::{Imagens, Trato};
use crate::mapa::{Figura, Mapa};
use crate::mundo::Alvo;
use crate::pecas::*;
use crate::tema::{Tema, h};
use crate::Janela;
use gpui::{prelude::*, *};
use idioma::{tf, tr};
use serde_json::{Value, json};

pub const CASA: &str = "M4 11l8-7 8 7v9h-5v-6H9v6H4z";
pub const MAPA: &str = "M9 4 3 6.5v13.5l6-2.5 6 2.5 6-2.5V4l-6 2.5zM9 4v13.5M15 6.5V20";
pub const CAIXA: &str = "M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8";
pub const TROFEU: &str = "M7 4h10v5a5 5 0 0 1-10 0zM7 6H4v1a3 3 0 0 0 3 3M17 6h3v1a3 3 0 0 1-3 3M12 14v3M8 20h8M9.5 17h5";
/// Um menu aberto sobre a página.
#[derive(Clone, Copy, PartialEq)]
pub enum Menu { Opcoes, Personagem }
/// Os quatro jeitos de arrumar a página inicial.
#[derive(Clone, Copy, PartialEq)]
pub enum Layout { Palco, Moldura, Mural, Lateral }
/// As medidas do layout da vez, para o tamanho da janela.
#[derive(Clone, Copy)]
pub struct Medidas { layout: Layout, /** Folga de dentro das estantes. */ lado: f32, /** Largura das estantes. */ util: f32, /** Largura da arte, no lateral. */ arte: f32, carta: (f32, f32), /** Tamanho e altura da figura numa carta. */ fig: (f32, f32), pino: (f32, f32), /** Entre um grupo e outro. */ vao: f32, estreita: bool }
/// Uma fileira que corre de lado.
#[derive(Default, Clone)]
pub struct Trilho { pub rola: ScrollHandle, vai: Option<f32> }
/// O que a página inicial lembra enquanto está aberta.
#[derive(Default)]
pub struct Inicio { pub menu: Option<Menu>, solto: Solto<Menu>, pub filtro: u8, pub ficha: Option<String>, pub trilhos: [Trilho; 3], pub rola: ScrollHandle, /** A estante até onde rolar. */ pub rumo: Option<usize>, /** Onde cada grade do mural começa, e quanto a página tinha rolado então. */ grades: std::rc::Rc<std::cell::Cell<[(f32, f32); 3]>> }

pub fn lista(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
fn t_de<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
/// O que ainda falta, depois o que ficou para trás e, no fim, o que está feito.
fn em_ordem(l: &[Value]) -> Vec<&Value> { let mut l: Vec<&Value> = l.iter().collect(); l.sort_by_key(|p| if p["feito"] == true { 1 } else if !p["perdido"].is_null() && p["perdido"] != false { 2 } else { 0 }); l }
pub fn perdido(p: &Value) -> bool { !p["perdido"].is_null() && p["perdido"] != false }
fn titulo(d: Div) -> Div { d.font_family(if cfg!(windows) { "Segoe UI Variable Display" } else { ".SystemUIFont" }).font_weight(FontWeight::BOLD) }
fn certo(t: &Tema) -> Div { div().flex().flex_none().items_center().justify_center().size(px(24.)).rounded_full().bg(t.cor).child(ic(VISTO, 14., t.escuro)) }

impl Janela {
    pub fn mapa_de(&self, id: &str) -> Option<&Entity<Mapa>> { self.mapas.get(id).and_then(|m| m.as_ref()) }
    /// A figura do que se vai buscar, e se ela é o símbolo de um lugar.
    pub fn fig_passo(&self, p: &Value, cx: &App) -> Option<(Figura, bool)> {
        let m = self.mapa_de(&self.jogo)?.read(cx);
        Some(match m.m.alvo(p)? { Alvo::Item(i) => (m.fig_item(i), false), Alvo::Ponto(k) => (m.fig_ponto(k), m.m.marcas[k].i.is_empty()) })
    }
    pub fn foto_conquista(&self, c: &Value, lado: f32, w: &Window, cx: &mut App) -> Option<std::sync::Arc<RenderImage>> {
        let (n, a) = (c["icone"].as_str().filter(|n| !n.is_empty() && !n.contains(['/', '\\']))?, self.app.jogos.iter().find(|j| j.id == self.jogo)?.appid);
        Imagens::da_rede(cx, &self.app.base.join(format!("dados/imagens/{a}/{n}")), Some(format!("https://cdn.steamstatic.com/steamcommunity/public/images/apps/{a}/{n}")), (lado * w.scale_factor()) as u32, Trato::Normal)
    }
    /// Um pedaço do mapa do jogo em volta do ponto, com os mesmos azulejos da tela Mapa.
    pub fn chao(&self, p: &Value, z: i32, (largo, alto): (f32, f32), raio: f32, forca: f32, cx: &mut App) -> Option<Img> {
        let m = self.mapa_de(&self.jogo)?.read(cx);
        let onde = m.m.marcas[m.m.ponto_do(m.m.alvo(p)?)?].p?;
        let camada = m.m.perfil.cam.get(onde.camada)?;
        // Nos mapas compilados mais finos, o mesmo tamanho na tela vem de um nível mais grosso.
        let q = m.fino.log2().floor() as i32;
        let (t, b, lado) = ((z as f32).exp2(), camada.b, 256. * (q as f32).exp2() / m.fino);
        let folha = match onde.andar { Some(a) if m.m.perfil.inteiro && a != 0 => format!("{}a{a}", camada.pasta), _ => camada.pasta.clone() };
        let pasta = m.pasta.join(format!("mapa/{folha}/{}", z + q));
        let (dx, dy) = ((onde.x / t - largo / 2.).round(), (onde.y / t - alto / 2.).round());
        let faixa = |c: f32, tam: f32, a: f32, b: f32| (c / lado).floor().max((a * 256. / t / lado).floor()) as i32..=((c + tam) / lado).floor().min(((b + 1.) * 256. / t / lado - 1e-3).floor()) as i32;
        let nome = m.pasta.join(format!("recorte/{folha}/{z}/{dx}_{dy}_{largo}_{alto}_{}", m.fino));
        let partes = faixa(dx, largo, b[0], b[2]).flat_map(|a| faixa(dy, alto, b[1], b[3]).map(move |c| (a, c))).map(|(a, c)| (pasta.join(format!("{a}_{c}.jpg")), (a as f32 * lado - dx).round() as i64, (c as f32 * lado - dy).round() as i64)).collect();
        let i = Imagens::recorte(cx, nome, (largo as u32, alto as u32), lado.ceil() as u32, partes)?;
        Some(img(i).absolute().inset_0().size_full().rounded(px(raio)).object_fit(ObjectFit::Cover).opacity(forca))
    }
    fn medidas(&self, w: &Window) -> Medidas {
        let largo = w.viewport_size().width.as_f32();
        let estreita = largo < 760.;
        let lado = |x: f32| if estreita { 18. } else { x };
        match self.app.visual.layout.as_str() {
            "moldura" => Medidas { layout: Layout::Moldura, lado: lado(32.), util: largo - if estreita { 24. } else { 56. }, arte: 0., carta: (236., 250.), fig: (108., 18.), pino: (76., 34.), vao: 44., estreita },
            "mural" => Medidas { layout: Layout::Mural, lado: lado(56.), util: largo, arte: 0., carta: (184., 240.), fig: (104., 16.), pino: (72., 32.), vao: 14., estreita },
            "lateral" if largo > 1000. => { let arte = (largo * 0.37).max(420.); Medidas { layout: Layout::Lateral, lado: 36., util: largo - arte, arte, carta: (212., 256.), fig: (112., 22.), pino: (78., 42.), vao: 34., estreita } }
            _ => Medidas { layout: Layout::Palco, lado: lado(56.), util: largo, arte: 0., carta: (236., 280.), fig: (124., 22.), pino: (84., 42.), vao: 44., estreita },
        }
    }
    fn carta(&self, p: &Value, k: usize, m: &Medidas, largo: f32, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (feito, foi, forte) = (p["feito"] == true, perdido(p), t.forte);
        let nevoa = t.nevoa;
        let id = format!("p:{}", texto(&p["id"]));
        let forca = if feito { 0.35 } else { 1. };
        let fig = match self.fig_passo(p, cx) {
            Some((f, pino)) => { let (l, y) = if pino { m.pino } else { m.fig }; div().absolute().left(px((largo - l) / 2.)).top(px(y)).opacity(forca).child(Mapa::figura(&f, l, false, &Tema { texto: h(if t.claro { 0x16171bff } else { 0xffffffff }), ..*t }, cx)) }
            None => div().absolute().left(px(largo / 2. - 30.)).top(px(m.pino.1 + 8.)).child(ic(TROFEU, 60., t.tinta)),
        };
        div().id(("carta", k)).relative().flex_none().w(px(largo)).h(px(m.carta.1)).rounded(px(22.)).overflow_hidden().cursor_pointer().bg(linear_gradient(150., linear_color_stop(t.carta.0, 0.), linear_color_stop(t.carta.1, 1.))).when(t.claro, |d| d.shadow(sombra(t)))
            .children(self.chao(p, 1, ((largo / 40.).ceil() * 40., m.carta.1), 22., forca, cx))
            .child(div().absolute().inset_0().rounded(px(22.)).bg(linear_gradient(0., linear_color_stop(nevoa.opacity(0.95), 0.36), linear_color_stop(nevoa.opacity(0.), 0.95))))
            .child(fig).child(div().absolute().left(px(18.)).right(px(18.)).bottom(px(16.)).child(div().text_size(px(12.5)).line_height(relative(1.35)).text_color(if t.claro { t.suave } else { t.meio }).line_clamp(2).child(if foi { tr("Já passou").to_string() } else { t_de(p, "local").to_string() })).child(titulo(div()).text_size(px(if m.layout == Layout::Mural { 16. } else { 17. })).line_height(relative(1.25)).child(t_de(p, "nome").to_string())))
            .when(feito, |d| d.child(certo(t).absolute().right(px(14.)).top(px(14.))))
            // O contorno vai por cima: a imagem cobriria a borda.
            .child(div().absolute().inset_0().rounded(px(22.)).border_3().border_color(h(0)).hover(move |x| x.border_color(forte)))
            .on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = Some(id.clone()); cx.notify() }))
    }
    fn peca(&self, i: &Value, k: usize, largo: f32, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (feito, forte, id) = (i["feito"] == true, t.forte, format!("i:{}", t_de(i, "chave")));
        let fig = self.fig_passo(i, cx).map(|(f, _)| div().when(!feito, |d| d.opacity(0.6)).child(Mapa::figura(&f, 104., !feito, t, cx)));
        div().id(("peca", k)).flex_none().w(px(largo)).h(px(196.)).pt(px(13.)).px(px(8.)).rounded(px(22.)).border_3().border_color(h(0)).bg(t.peca).cursor_pointer().hover(move |x| x.border_color(forte)).flex().flex_col().items_center().gap(px(10.)).children(fig)
            .child(div().text_center().text_size(px(14.)).line_height(relative(1.3)).font_weight(FontWeight::SEMIBOLD).line_clamp(3).text_color(if feito { t.texto } else { t.suave }).child(t_de(i, "nome").to_string())).on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = Some(id.clone()); cx.notify() }))
    }
    fn trofeu(&self, c: &Value, k: usize, largo: f32, t: &Tema, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (feita, s3, id) = (c["done"] == true, t.s3, format!("c:{}", t_de(c, "id")));
        let sub = if feita { c["when"].as_i64().map_or_else(|| tr("Feita").to_string(), frases::dia) } else if c["camp"] == true { tr("Cumprida na campanha").into() } else if c["perdida"] == true { tr("Perdida nesta campanha").into() } else if c["prog"].is_array() { tf!("{} de {}", c["prog"][0], c["prog"][1]) } else { t_de(c, "dica").to_string() };
        div().id(("trofeu", k)).flex().items_center().gap(px(14.)).w(px(largo)).h(px(80.)).p(px(10.)).rounded(px(18.)).bg(t.peca).cursor_pointer().hover(move |x| x.bg(s3))
            .child(div().flex_none().size(px(60.)).rounded(px(12.)).bg(t.s3).children(self.foto_conquista(c, 60., w, cx).map(|i| img(i).size_full().rounded(px(12.)).grayscale(!feita).when(!feita, |i| i.opacity(0.7)))))
            .child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).line_height(relative(1.3)).truncate().child(t_de(c, "pt").to_string())).child(div().text_size(px(13.)).line_height(relative(1.35)).text_color(t.suave).line_clamp(2).child(sub)))
            .on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = Some(id.clone()); cx.notify() }))
    }
    /// Uma estante: o nome, as setas e a fileira. `total` é o comprimento dela.
    fn estante(&mut self, n: usize, nome: &'static str, extra: Option<AnyElement>, fila: AnyElement, m: &Medidas, t: &Tema, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tr_ = &mut self.inicio.trilhos[n];
        if let Some(v) = tr_.vai {
            let o = tr_.rola.offset();
            let x = o.x.as_f32() + (v - o.x.as_f32()) * 0.22;
            if (v - x).abs() < 1. { tr_.vai = None; } else { w.request_animation_frame(); }
            tr_.rola.set_offset(point(px(if tr_.vai.is_none() { v } else { x }), o.y));
        }
        let toque = t.s3;
        let seta = |k: f32, d: &'static str, cx: &mut Context<Self>| redondo(SharedString::from(format!("seta{n}{k}")), d, 44., t).bg(t.s1).hover(move |x| x.bg(toque)).on_click(cx.listener(move |e, _, _, cx| { let r = &mut e.inicio.trilhos[n]; let (o, l, m) = (r.vai.unwrap_or(r.rola.offset().x.as_f32()), r.rola.bounds().size.width.as_f32(), r.rola.max_offset().x.as_f32()); r.vai = Some((o - k * l * 0.8).clamp(-m, 0.)); cx.notify() }));
        let mural = m.layout == Layout::Mural;
        let alto = div().flex().flex_wrap().items_center().gap(px(14.)).px(px(m.lado)).mb(px(10.)).min_h(px(44.)).child(titulo(div()).text_size(px(if mural { 32. } else { 25. })).child(tr(nome))).children(extra).child(div().flex_1()).when(!mural && !m.estreita, |d| d.child(seta(-1., VOLTA, cx)).child(seta(1., VAI, cx)));
        self.quadro(m, t).child(alto).map(|d| if mural { d.child(fila) } else { d.child(div().id(("trilho", n)).overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&self.inicio.trilhos[n].rola).child(fila)) })
    }
    /// O lugar de uma estante na página: um painel na moldura, solto nos outros.
    fn quadro(&self, m: &Medidas, t: &Tema) -> Div {
        match m.layout {
            Layout::Moldura => div().relative().mx(px(if m.estreita { 12. } else { 28. })).mt(px(20.)).pt(px(18.)).pb_3().rounded(px(36.)).bg(t.moldura).border_1().border_color(t.risco).overflow_hidden(),
            Layout::Mural => div().relative().pt(px(44.)),
            _ => div().relative().pt(px(30.)),
        }
    }
    /// Uma grade em que nada corre para o lado. `n` diz de qual delas é o começo. Só as linhas à vista são montadas.
    fn grade(&self, n: usize, total: usize, (minimo, alto, vao): (f32, f32, f32), m: &Medidas, w: &Window, cx: &mut Context<Self>, mut faz: impl FnMut(&Self, usize, f32, &mut Context<Self>) -> AnyElement) -> AnyElement {
        let util = m.util - m.lado * 2.;
        let cols = (((util + vao) / (minimo + vao)).floor() as usize).max(1);
        let cada = (util - vao * (cols - 1) as f32) / cols as f32;
        let (rolado, grades, rola) = (self.inicio.rola.offset().y.as_f32(), self.inicio.grades.clone(), self.inicio.rola.clone());
        let (topo, antes) = grades.get()[n];
        let (de, ate) = (-(topo + rolado - antes) - 500., -(topo + rolado - antes) + w.viewport_size().height.as_f32() + 500.);
        let linhas = total.div_ceil(cols);
        let mut d = div().relative().mx(px(m.lado)).h(px(linhas as f32 * (alto + vao))).child(canvas(move |b, w, _| { let mut g = grades.get(); let novo = (b.top().as_f32(), rola.offset().y.as_f32()); if (novo.0 - novo.1 - g[n].0 + g[n].1).abs() > 100. { w.request_animation_frame(); } g[n] = novo; grades.set(g); }, |_, _, _, _| ()).absolute().size_full());
        for k in 0..total { let y = (k / cols) as f32 * (alto + vao); if y + alto > de && y < ate { d = d.child(div().absolute().left(px((k % cols) as f32 * (cada + vao))).top(px(y)).child(faz(self, k, cada, cx))); } }
        d.into_any_element()
    }
    /// Os grupos do mural seguem um atrás do outro, cada um com o nome no lugar da primeira peça.
    fn mural<'a>(&self, n: usize, grupos: Vec<(String, String, Vec<&'a Value>)>, alto: f32, m: &Medidas, t: &Tema, w: &Window, cx: &mut Context<Self>, mut faz: impl FnMut(&Self, &'a Value, usize, f32, &mut Context<Self>) -> AnyElement) -> AnyElement {
        let l: Vec<Result<&(String, String, Vec<&'a Value>), &'a Value>> = grupos.iter().flat_map(|g| std::iter::once(Ok(g)).chain(g.2.iter().map(|p| Err(*p)))).collect();
        self.grade(n, l.len(), (184., alto, 14.), m, w, cx, |e, k, cada, cx| match l[k] {
            Ok(g) => div().w(px(cada)).h(px(alto)).flex().flex_col().justify_between().gap_3().px_4().py(px(18.)).rounded(px(22.)).bg(t.veu).border_1().border_color(t.risco).child(titulo(div()).text_size(px(20.)).line_height(relative(1.2)).child(g.0.clone())).child(div().text_color(t.tinta).child(g.1.clone())).into_any_element(),
            Err(p) => faz(e, p, k, cada, cx),
        })
    }
    /// As peças de uma fileira em grupos. Só o que está à vista é montado: o resto é espaço vazio.
    fn montes<'a>(&self, n: usize, grupos: Vec<(String, String, Vec<&'a Value>)>, (largo, alto, vao): (f32, f32, f32), m: &Medidas, t: &Tema, w: &Window, cx: &mut Context<Self>, mut faz: impl FnMut(&Self, &'a Value, usize, f32, &mut Context<Self>) -> AnyElement) -> AnyElement {
        if m.layout == Layout::Mural { return self.mural(n, grupos, alto, m, t, w, cx, faz) }
        let de = -self.inicio.trilhos[n].rola.offset().x.as_f32() - 300.;
        let ate = de + w.viewport_size().width.as_f32() + 600.;
        let (mut fila, mut x, mut k) = (div().flex().gap(px(m.vao)).px(px(m.lado)).pt(px(6.)).pb(px(14.)).w_auto(), m.lado, 0);
        for (nome, conta, l) in grupos {
            let total = l.len() as f32 * (largo + vao) - vao;
            let mut g = div().relative().flex_none().w(px(total)).h(px(alto + 34.)).child(div().absolute().left_0().top_0().flex().gap_2().whitespace_nowrap().text_color(t.suave).child(div().font_weight(FontWeight::SEMIBOLD).text_color(t.texto).child(nome)).child(conta));
            for (i, p) in l.into_iter().enumerate() {
                let a = i as f32 * (largo + vao);
                if x + a + largo > de && x + a < ate { g = g.child(div().absolute().left(px(a)).top(px(34.)).child(faz(self, p, k, largo, cx))); }
                k += 1;
            }
            fila = fila.child(g);
            x += total + m.vao;
        }
        fila.into_any_element()
    }
    fn agora(&self, p: &Value, cx: &mut Context<Self>, t: &Tema) -> impl IntoElement + use<> {
        let id = format!("p:{}", texto(&p["id"]));
        let fig = self.fig_passo(p, cx).map(|(f, _)| Mapa::figura(&f, 64., false, t, cx));
        div().id("agora").flex().items_center().gap_4().max_w_full().py_3().pl_3().pr(px(18.)).rounded(px(22.)).bg(t.s1).border_1().border_color(t.risco).cursor_pointer().hover({ let c = t.toque; move |x| x.bg(c) }).children(fig)
            .child(div().flex_1().min_w_0().child(div().text_size(px(13.)).text_color(t.meio).child(tr("Próximo passo"))).child(titulo(div()).text_size(px(20.)).line_height(relative(1.25)).child(t_de(p, "nome").to_string())).child(div().text_size(px(13.)).text_color(t.meio).child(t_de(p, "local").to_string())))
            .child(ic(VAI, 20., t.texto)).on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = Some(id.clone()); cx.notify() }))
    }
    /// O menu da seta ao lado de Jogar: o que o Bittraker liga neste jogo.
    fn opcoes(&self, t: &Tema, cx: &mut Context<Self>) -> Option<Vec<AnyElement>> {
        let j = self.app.jogos.iter().find(|j| j.id == self.jogo)?;
        let a = &j.view["abrir"];
        let (overlay, proprio) = (a["overlay"] == true || a["overlay"].is_string(), a["teclas"][0] == "M");
        let falta = self.sem_mapa() && nucleo::mundo::nitidez(&self.app.base.join("dados").join(&self.jogo)) == 0;
        let mut l = vec![];
        if overlay { l.push(("mapa", "Mapa interativo", if falta { "Ainda não foi compilado." } else if proprio { "Aperte M no jogo para abrir o mapa, com os itens e a rota." } else { "Itens, chefes e outros pontos no mapa do próprio jogo." })); l.push(("passos", "Passos", "O próximo passo fica na tela, com uma marca no lugar dele.")); }
        if let Some(b) = a["bordas"].as_str() { l.push(("bordas", "Janela sem bordas", if b == "cheia" { "Põe essa opção nas configurações de vídeo do jogo, em Tela cheia." } else { "Põe essa opção nos gráficos do jogo, em Modo de tela." })); }
        if l.is_empty() { return None }
        let s2 = t.s2;
        let (sem, antes) = (&j.state.sem, &self.app.sem_ao_abrir);
        let tem = |l: &[String], k: &str| l.iter().any(|x| x == k);
        let aberto = self.app.rodando.as_ref().is_some_and(|r| r.jogo == j.id && r.estado == "aberto");
        let depois = aberto && (a["bordas"].is_string() && tem(sem, "bordas") != tem(antes, "bordas") || tem(antes, "mapa") && tem(antes, "passos") && !(tem(sem, "mapa") && tem(sem, "passos")));
        let nota = depois.then(|| div().px_3().pt_1().pb(px(10.)).text_size(px(14.)).text_color(t.tinta).child(tr("Vale na próxima vez que você abrir o jogo.")).into_any_element());
        Some(l.into_iter().flat_map(|(k, n, d)| {
            let (on, jogo) = (!j.state.sem.iter().any(|s| s == k), self.jogo.clone());
            let linha = div().id(k).flex().items_center().justify_between().gap(px(18.)).px_3().py(px(11.)).rounded(px(15.)).cursor_pointer().hover(move |x| x.bg(s2)).child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).child(tr(n))).child(div().text_size(px(13.)).line_height(relative(1.4)).text_color(t.suave).child(tr(d)))).child(interruptor(on, t))
                .on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "recurso", "jogo": jogo, "qual": k, "ligado": !on }), cx))).into_any_element();
            std::iter::once(linha).chain((k == "mapa").then(|| self.abre_nitidez(t, cx)).flatten()).collect::<Vec<_>>()
        }).chain(nota).collect())
    }
    /// Uma lista que abre junto do botão dela.
    fn suspenso(&self, l: Vec<AnyElement>, largo: f32, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        deferred(anchored().snap_to_window_with_margin(px(12.)).child(div().id("suspenso").occlude().mt_2().w(px(largo)).max_h(px(420.)).overflow_y_scroll().p_2().rounded(px(22.)).bg(t.papel).text_color(t.texto).border_1().border_color(t.risco).shadow(sombra(t)).children(l).on_mouse_down_out(cx.listener(|e, _, _, cx| { e.inicio.solto.fecha(&mut e.inicio.menu); cx.notify() })))).with_priority(2)
    }
    /// O texto do botão de jogar, e se dá para apertar.
    pub fn rotulo_jogar(&self) -> (&'static str, bool) {
        let Some(j) = self.app.jogos.iter().find(|j| j.id == self.jogo) else { return ("Jogar", false) };
        let a = &j.view["abrir"];
        let meu = self.app.rodando.as_ref().filter(|r| r.jogo == j.id).map(|r| r.estado);
        let direto = a["modo"] == "direto";
        (match meu { Some("aberto") => "Jogo aberto", Some("abrindo") => "Abrindo…", _ if direto && (a["offline"] == true || !lista(&a["bloqueia"]).is_empty()) => "Jogar offline", _ if direto => "Jogar", _ => "Jogar pela Steam" }, !(self.app.playing() && direto))
    }
    pub fn tela_inicio(&mut self, w: &mut Window, t: &Tema, cx: &mut Context<Self>) -> AnyElement {
        let Some(j) = self.app.jogos.iter().find(|j| j.id == self.jogo) else { return div().into_any_element() };
        let (v, escala, appid) = (j.view.clone(), w.scale_factor(), j.appid);
        let (largo, alto) = (w.viewport_size().width.as_f32(), w.viewport_size().height.as_f32());
        let fundo = self.app.arte(appid, nucleo::steam::FUNDO).or_else(|| self.app.arte(appid, nucleo::steam::CAPA));
        let arte = fundo.as_ref().and_then(|p| Imagens::pega(cx, p, (1920. * escala) as u32, Trato::Normal));
        let logo = self.app.arte(appid, nucleo::steam::LOGO).and_then(|p| Imagens::pega(cx, &p, (440. * escala) as u32, Trato::Normal));
                // Em cima da arte as cores são sempre as do escuro.
        let te = self.tema_da_arte();
        let m = self.medidas(w);
        let m = &m;
        let (branco, claro) = (te.texto, te.meio);
        let conq = lista(&v["conquistas"]);
        let feitas = conq.iter().filter(|c| c["done"] == true).count();
        let meu = self.app.rodando.as_ref().filter(|r| r.jogo == self.jogo);
        let nota = meu.map(|r| r.texto.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| t_de(&v["abrir"], "nota").into());
        let (rotulo, pode) = self.rotulo_jogar();
        let ops = self.opcoes(t, cx);
        let (bg, fg) = if pode { (te.forte, te.sobre) } else { (te.s3, branco) };
        let jogo = self.jogo.clone();
        let tem_ops = ops.is_some();
        let partido = div().flex().child(div().id("jogar").flex().items_center().gap(px(10.)).pl(px(26.)).pr(px(if tem_ops { 24. } else { 32. })).h(px(54.)).rounded_l(px(30.)).when(!tem_ops, |d| d.rounded_r(px(30.))).bg(bg).text_color(fg).text_size(px(17.)).font_weight(FontWeight::BOLD).when(pode, |d| d.cursor_pointer().hover(|x| x.opacity(0.92)).on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "jogar", "jogo": jogo }), cx))))
                .child(svg().data(br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M7 4.500v15a1 1 0 0 0 1.500.86l12.500-7.500a1 1 0 0 0 0-1.720L8.500 3.640A1 1 0 0 0 7 4.500z"/></svg>"##).size(px(20.)).text_color(fg)).child(tr(rotulo)))
            .when(tem_ops, |d| d.child(div().id("abre-opcoes").relative().h(px(54.)).pl(px(15.)).pr(px(18.)).flex().items_center().rounded_r(px(30.)).bg(bg).cursor_pointer().hover(move |x| x.opacity(0.92)).child(div().absolute().left_0().top(px(14.)).bottom(px(14.)).w(px(1.5)).bg(fg.opacity(0.28))).child(ic(BAIXO, 20., fg)).on_click(cx.listener(|e, _, _, cx| { e.inicio.solto.abre(&mut e.inicio.menu, Menu::Opcoes); cx.notify() }))));
        let opcoes = ops.filter(|_| self.inicio.menu == Some(Menu::Opcoes)).map(|l| self.suspenso(l, 440., t, cx));
        let p = &v["personagem"];
        let unidade = if self.jogo == "abioticfactor" { "{}, dia {}" } else { "{}, nível {}" };
        let perfil = (v["automatico"] == true && p.is_object()).then(|| {
            let info = [p["ng"].as_i64().filter(|n| *n > 0).map(|n| format!("NG+{n}")).or_else(|| (self.jogo == "eldenring").then(|| tr("Primeira jornada").into())), p["segundos"].as_f64().map(|s| format!("{} h", (s / 3600.).floor())), p["lugar"].as_str().filter(|x| !x.is_empty()).map(Into::into)].into_iter().flatten().collect::<Vec<String>>().join(" · ");
            let nome = |c: &Value| idioma::preenche(unidade, &[&t_de(c, "nome"), &c["nivel"].as_i64().unwrap_or(0)]);
            let s2 = t.s2;
            let l = (self.inicio.menu == Some(Menu::Personagem)).then(|| { let l = lista(&v["personagens"]).iter().enumerate().map(|(k, c)| { let (jogo, chave, on) = (self.jogo.clone(), t_de(c, "chave").to_string(), c["chave"] == p["chave"]); div().id(("pers", k)).px_3().py_2().rounded(px(14.)).cursor_pointer().when(on, |d| d.bg(s2)).hover(move |x| x.bg(s2)).child(nome(c)).on_click(cx.listener(move |e, _, _, cx| { e.inicio.menu = None; e.pede(&json!({ "c": "personagem", "jogo": jogo, "chave": chave }), cx) })).into_any_element() }).collect(); self.suspenso(l, 300., t, cx) });
            div().flex().flex_wrap().items_center().gap_x(px(18.)).gap_y_2().text_color(claro)
                .child(div().child(div().id("personagem").flex().items_center().gap_2().h(px(40.)).pl(px(17.)).pr_3().rounded(px(20.)).bg(te.s1).text_color(branco).font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(move |x| x.bg(te.toque)).child(nome(p)).child(ic(BAIXO, 15., branco)).on_click(cx.listener(|e, _, _, cx| { e.inicio.solto.abre(&mut e.inicio.menu, Menu::Personagem); cx.notify() }))).children(l))
                .child(info).children(v["salvoEm"].as_i64().map(|s| format!("{}{}", tr("Salvo "), frases::quando(s))))
        });
        let passos: Vec<&Value> = lista(&v["fases"]).iter().flat_map(|f| lista(&f["passos"])).collect();
        let proximo = passos.iter().find(|p| p["feito"] != true && !perdido(p)).map(|p| self.agora(p, cx, &te));
        let lateral = m.layout == Layout::Lateral;
        // Onde a arte acaba: num quadro, numa borda redonda ou sumindo no fundo da página.
        let some = !t.claro && m.layout != Layout::Moldura;
        let r = match m.layout { Layout::Moldura => Corners::all(px(if m.estreita { 30. } else { 40. })), _ if some => Corners::default(), Layout::Lateral => Corners { top_right: px(44.), bottom_right: px(44.), ..Default::default() }, _ => Corners { bottom_left: px(44.), bottom_right: px(44.), ..Default::default() } };
        let canto = |d: Div| d.rounded_tl(r.top_left).rounded_tr(r.top_right).rounded_bl(r.bottom_left).rounded_br(r.bottom_right);
        let sombreado = |g: Background| canto(div().absolute().inset_0()).bg(g);
        let foco = if lateral { (0.62, 0.3) } else { (0.6, 0.2) };
        let arte = div().absolute().inset_0().when(some && !lateral, |d| d.bottom(px(-140.)))
            .children(arte.map(|i| canvas(|_, _, _| (), move |b, _, w, _| {
                let z = i.size(0);
                let k = (b.size.width.as_f32() / z.width.0 as f32).max(b.size.height.as_f32() / z.height.0 as f32);
                let (l, a) = (px(z.width.0 as f32 * k), px(z.height.0 as f32 * k));
                let _ = w.paint_image(b, Bounds::new(point(b.left() - (l - b.size.width) * foco.0, b.top() - (a - b.size.height) * foco.1), size(l, a)), r, i.clone(), 0, false);
            }).absolute().size_full()))
            .map(|d| if lateral { d.child(sombreado(linear_gradient(180., linear_color_stop(h(0x090a0e80), 0.), linear_color_stop(h(0x090a0e00), 0.18)))).child(sombreado(linear_gradient(180., linear_color_stop(h(0x090a0e00), 0.22), linear_color_stop(h(0x090a0ee6), 0.72)))) }
                else { d.child(sombreado(linear_gradient(55., linear_color_stop(h(0x090a0ed8), 0.05), linear_color_stop(h(0x090a0e00), 0.62)))).child(sombreado(linear_gradient(180., linear_color_stop(h(0x090a0e80), 0.), linear_color_stop(h(0x090a0e00), 0.22)))) })
            .when(some, |d| d.child(sombreado(if lateral { linear_gradient(90., linear_color_stop(t.fundo.opacity(0.), 0.78), linear_color_stop(t.fundo, 1.)) } else { linear_gradient(180., linear_color_stop(t.fundo.opacity(0.), 0.62), linear_color_stop(t.fundo, 1.)) })));
        let maior_logo = if lateral { (m.arte - 80.).min(440.) } else { 440f32.min(largo * 0.8) };
        let dentro = div().flex().flex_col().items_start().gap(px(18.)).min_w_0().max_w(px(620.)).map(|d| match logo { Some(i) => { let z = i.size(0); let k = (maior_logo / z.width.0 as f32).min(170. / z.height.0 as f32); d.child(img(i).w(px(z.width.0 as f32 * k)).h(px(z.height.0 as f32 * k))) } None => d.child(titulo(div()).text_size(px(56.)).line_height(relative(1.1)).child(t_de(&v, "jogo").to_string())) })
            .children(proximo).child(div().child(partido).children(opcoes)).when(!nota.is_empty(), |d| d.child(div().child(nota))).children(perfil);
        let em_pe = lateral || m.estreita;
        let placar = (!conq.is_empty()).then(|| div().flex_none().when(!em_pe, |d| d.text_right()).child(titulo(div()).text_size(px(if m.estreita { 64. } else if lateral { 88. } else { 112. })).line_height(relative(0.95)).font_weight(FontWeight::EXTRA_LIGHT).child(feitas.to_string())).child(div().text_color(claro).child(tf!("de {} conquistas", conq.len()))));
        let minimo = match m.layout { Layout::Palco if t.claro => (alto * 0.68).min(740.), Layout::Palco => (alto * 0.78).min(820.), Layout::Moldura => (alto * 0.6).min(620.), Layout::Mural => if t.claro { 400. } else { 430. }, Layout::Lateral => 0. };
        let folga = match m.layout { _ if m.estreita => (100., 18., 24.), Layout::Moldura => (56., 48., 40.), Layout::Lateral => (100., 40., 44.), _ => (130., 56., 40.) };
        let palco = div().relative().flex_none().text_color(branco).map(|d| match m.layout {
                Layout::Moldura => d.mx(px(if m.estreita { 12. } else { 28. })).rounded(r.top_left).bg(h(0x141418ff)).shadow(vec![BoxShadow { color: t.sombra, offset: point(px(0.), px(24.)), blur_radius: px(60.), spread_radius: px(0.), inset: false }]),
                Layout::Lateral => d.w(px(m.arte)).h_full(), _ => d,
            }).child(arte)
            .child(div().relative().flex().map(|d| if lateral { d.h_full() } else { d.min_h(px(minimo)) }).map(|d| if em_pe { d.flex_col().items_start().justify_end().gap(px(18.)) } else { d.items_end().justify_between().gap_8() }).pt(px(folga.0)).px(px(folga.1)).pb(px(folga.2)).child(dentro).children(placar));
        // As estantes.
        let mut pagina = div().id("tela").size_full().overflow_y_scroll().track_scroll(&self.inicio.rola).pt(px(match m.layout { Layout::Moldura => if m.estreita { 100. } else { 84. }, Layout::Lateral => 64., _ => 0. })).pb(px(110.));
        let avisos: Vec<String> = self.app.avisos.iter().chain(&self.estranhos).cloned().chain(v["erro"].as_str().map(|e| if conq.is_empty() { e.to_string() } else { tf!("Leitura pausada: {}. Mostrando o último estado bom.", e) })).collect();
        if !avisos.is_empty() { let avisos = &avisos; pagina = pagina.child(div().mx(px(m.lado.min(28.))).mt(px(if matches!(m.layout, Layout::Palco | Layout::Mural) { 90. } else { 0. })).mb_4().child(aviso(avisos.join(" "), t))); }
        let palco = if lateral { Some(palco) } else { pagina = pagina.child(palco); None };
        let acabou = |f: &Value, a: &str, b: &str| f[a].as_u64().unwrap_or(0) >= f[b].as_u64().unwrap_or_else(|| lista(&f["passos"]).len() as u64);
        if !passos.is_empty() {
            let mut fs: Vec<&Value> = lista(&v["fases"]).iter().collect();
            fs.sort_by_key(|f| lista(&f["passos"]).iter().all(|p| p["feito"] == true || perdido(p)));
            let g = fs.into_iter().map(|f| (t_de(f, "nome").to_string(), tf!("{} de {}", f["feitos"], lista(&f["passos"]).len()), em_ordem(lista(&f["passos"])))).collect();
            let fila = self.montes(0, g, (m.carta.0, m.carta.1, 16.), m, t, w, cx, |e, p, k, l, cx| e.carta(p, k, m, l, t, cx).into_any_element());
            let faltam = passos.iter().filter(|p| p["feito"] != true && !perdido(p)).count();
            pagina = pagina.child(self.estante(0, "Rota", Some(div().text_color(t.suave).child(format!("{faltam} {}", tr("passos pela frente"))).into_any_element()), fila, m, t, w, cx));
        }
        if !lista(&v["lendarios"]).is_empty() {
            let mut gs: Vec<&Value> = lista(&v["lendarios"]).iter().collect();
            gs.sort_by_key(|g| acabou(g, "feitos", "total"));
            let g = gs.into_iter().map(|g| (t_de(g, "nome").to_string(), tf!("{} de {}", g["feitos"], g["total"]), em_ordem(lista(&g["itens"])))).collect();
            let fila = self.montes(1, g, (148., 196., 16.), m, t, w, cx, |e, p, k, l, cx| e.peca(p, k, l, t, cx).into_any_element());
            pagina = pagina.child(self.estante(1, "Coleções", None, fila, m, t, w, cx));
        }
        if !conq.is_empty() {
            let q = crate::mundo::norm(self.busca.read(cx).texto.trim());
            let f = self.inicio.filtro;
            let mut l: Vec<&Value> = conq.iter().filter(|c| (f == 2 || (c["done"] == true) == (f == 1)) && (q.is_empty() || crate::mundo::norm(&format!("{} {}", t_de(c, "pt"), t_de(c, "dica"))).contains(&q))).collect();
            l.sort_by_key(|c| std::cmp::Reverse(c["when"].as_i64().unwrap_or(0)));
            let fila = if l.is_empty() { div().px(px(m.lado)).pb_4().whitespace_nowrap().text_color(t.suave).child(tr("Nenhuma conquista aqui.")).into_any_element() }
                else if m.layout == Layout::Mural { self.grade(2, l.len(), (290., 80., 12.), m, w, cx, |e, k, cada, cx| e.trofeu(l[k], k, cada, t, w, cx).into_any_element()) }
                else {
                    let de = -self.inicio.trilhos[2].rola.offset().x.as_f32();
                    let cada = if m.estreita { 270. } else { 320. };
                    let mut fila = div().relative().h(px(278.)).w(px(m.lado * 2. + l.len().div_ceil(3) as f32 * (cada + 12.)));
                    for (k, c) in l.iter().enumerate() { let x = m.lado + (k / 3) as f32 * (cada + 12.); if x + 620. > de && x < de + largo + 300. { fila = fila.child(div().absolute().left(px(x)).top(px((k % 3) as f32 * 92.)).child(self.trofeu(c, k, cada, t, w, cx))); } }
                    fila.into_any_element()
                };
            let abas = div().flex().flex_wrap().items_center().gap(px(10.)).child(div().flex().gap_1().p_1().rounded(px(20.)).bg(t.s2).children(["Faltam", "Feitas", "Todas"].into_iter().enumerate().map(|(k, n)| aba(("filtro", k), tr(n), f as usize == k, t).rounded(px(16.)).on_click(cx.listener(move |e, _, _, cx| { e.inicio.filtro = k as u8; e.inicio.trilhos[2] = Trilho::default(); cx.notify() }))))).child(div().w(px(230.)).child(self.busca.clone()));
            pagina = pagina.child(self.estante(2, "Conquistas", Some(abas.into_any_element()), fila, m, t, w, cx));
        }
        if !lista(&v["historico"]).is_empty() {
            let solto = m.layout != Layout::Moldura;
            pagina = pagina.child(self.quadro(m, t).child(titulo(div()).px(px(m.lado)).text_size(px(if m.layout == Layout::Mural { 32. } else { 25. })).mb(px(10.)).child(tr("Histórico"))).child(div().mx(px(m.lado)).when(solto, |d| d.px_5().py(px(10.)).rounded(px(18.)).bg(t.s1)).children(lista(&v["historico"]).iter().map(|x| div().flex().items_center().gap_3().py_2().child(certo(t)).child(div().flex_1().min_w_0().child(t_de(x, "nome").to_string())).child(div().text_color(t.suave).children(x["quando"].as_i64().map(frases::quando)))))));
        }
        if let Some(k) = self.inicio.rumo.take() {
            // As estantes vêm depois dos avisos e da arte, na ordem delas, e só as que têm o que mostrar.
            let tem = |c: &str| if c == "fases" { !passos.is_empty() } else { !lista(&v[c]).is_empty() };
            let i = !avisos.is_empty() as usize + !lateral as usize + crate::geral::ESTANTES[..k].iter().filter(|e| tem(e.0)).count();
            self.inicio.rola.scroll_to_top_of_item(i);
        }
        let topo = ((-self.inicio.rola.offset().y.as_f32() - 60.) / 130.).clamp(0., 1.);
        let cor = fundo.filter(|_| m.layout == Layout::Moldura).and_then(|p| Imagens::pega(cx, &p, 0, Trato::Borrao));
        let rola = self.inicio.rola.clone();
        div().relative().size_full().overflow_hidden().children(cor.map(|i| img(i).absolute().left(px(-90.)).top(px(-90.)).w(px(largo + 180.)).h(px(alto + 180.)).object_fit(ObjectFit::Cover).opacity(if t.claro { 0.42 } else { 0.6 })))
            .map(|d| match palco { None => d.child(pagina), // A arte fica e as estantes passam, também com a roda em cima dela.
                Some(p) => d.flex().child(p.id("arte").on_scroll(cx.listener(move |_, e: &ScrollEvent, w, cx| { let o = rola.offset(); let y = (o.y + e.delta.pixel_delta(w.line_height()).y).clamp(-rola.max_offset().y, px(0.)); rola.set_offset(point(o.x, y)); cx.notify() }))).child(div().flex_1().min_w_0().h_full().child(pagina)) })
            // Ao rolar, o alto escurece para a barra dos jogos continuar legível.
            .when(topo > 0., |d| d.child(div().absolute().top_0().left(px(m.arte)).right_0().h(px(110.)).bg(linear_gradient(180., linear_color_stop(t.fundo.opacity(0.94 * topo), 0.4), linear_color_stop(t.fundo.opacity(0.), 1.))))).into_any_element()
    }
}
/// Um id que pode ser número ou texto.
pub fn texto(v: &Value) -> String { v.as_str().map_or_else(|| v.to_string(), str::to_string) }
