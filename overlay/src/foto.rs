//! Fotografa o overlay sem abrir o jogo: `FOTO_DADOS=app/dados FOTO_SAIDA=pasta cargo test --release -p overlay foto`.
//! `FOTO_JOGO=baldursgate3` (e `FOTO_PASSO=n`) fotografa outro jogo, com o mapa do passo de perto e de longe.
//! No Abiotic Factor, `FOTO_EU=leste,sul,altura,giro[,sobe]` é a câmera, e `FOTO_NO_PASSO=1` abre o mapa no lugar do passo.
//! `FOTO_PERTO=x,y,escala[,camada]` faz a foto `mapa` do Elden Ring com o mapa do jogo centrado nesse ponto.
//! `FOTO_EU=x,y,camada,olhar` diz onde você está no mapa e para onde a câmera olha (graus): sem o jogo, é o que faz a bússola e a seta aparecerem.
//! O imgui diz os triângulos e isto aqui pinta, em cima de `FOTO_FUNDO` (PNG RGB ou RGBA) ou de um cinza.
use idioma::tr;
use crate::{pinos, tema, Dados, Hud, Modo};
use hudhook::imgui::{Context, DrawCmd, DrawData, TextureId};
use hudhook::{ImguiRenderLoop, RenderContext};
use std::{fs, path::PathBuf, time::Instant};

type Folha = (Vec<u8>, usize, usize);
struct Placa(Vec<Folha>);
type Falha = hudhook::windows::core::Error;
impl RenderContext for Placa {
    fn load_texture(&mut self, d: &[u8], l: u32, a: u32) -> Result<TextureId, Falha> { self.0.push((d.to_vec(), l as usize, a as usize)); Ok(TextureId::new(self.0.len() - 1)) }
    fn replace_texture(&mut self, t: TextureId, d: &[u8], l: u32, a: u32) -> Result<(), Falha> { self.0[t.id()] = (d.to_vec(), l as usize, a as usize); Ok(()) }
}

fn pinta(tela: &mut [u8], (larg, alt): (usize, usize), dd: &DrawData, folhas: &[Folha]) {
    for l in dd.draw_lists() {
        let (vs, is) = (l.vtx_buffer(), l.idx_buffer());
        for c in l.commands() {
            let DrawCmd::Elements { count, cmd_params: p } = c else { continue };
            let (f, fl, fa) = &folhas[p.texture_id.id()];
            for t in is[p.idx_offset..p.idx_offset + count].chunks(3) {
                let v = [0, 1, 2].map(|i| vs[p.vtx_offset + t[i] as usize]);
                let lado = |a: [f32; 2], b: [f32; 2], q: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
                let area = lado(v[0].pos, v[1].pos, v[2].pos);
                if area == 0. { continue; }
                let lim = |k: usize, min: f32, max: f32, fim: usize| { let (a, b) = v.iter().fold((f32::MAX, f32::MIN), |r, v| (r.0.min(v.pos[k]), r.1.max(v.pos[k]))); (a.max(min).max(0.).floor() as usize, (b.min(max).max(0.).ceil() as usize).min(fim)) };
                let ((x0, x1), (y0, y1)) = (lim(0, p.clip_rect[0], p.clip_rect[2], larg), lim(1, p.clip_rect[1], p.clip_rect[3], alt));
                for y in y0..y1 { for x in x0..x1 {
                    let q = [x as f32 + 0.5, y as f32 + 0.5];
                    if q[0] < p.clip_rect[0] || q[0] >= p.clip_rect[2] || q[1] < p.clip_rect[1] || q[1] >= p.clip_rect[3] { continue; }
                    let w = [lado(v[1].pos, v[2].pos, q) / area, lado(v[2].pos, v[0].pos, q) / area, lado(v[0].pos, v[1].pos, q) / area];
                    // Aresta em comum entre dois triângulos: só um deles pinta.
                    if (0..3).any(|i| { let (a, b) = (v[(i + 1) % 3].pos, v[(i + 2) % 3].pos); let (dx, dy) = ((b[0] - a[0]) * area.signum(), (b[1] - a[1]) * area.signum()); w[i] < 0. || w[i] == 0. && !(dy < 0. || dy == 0. && dx > 0.) }) { continue; }
                    let uv = [0, 1].map(|k| (0..3).map(|i| w[i] * v[i].uv[k]).sum::<f32>());
                    let (sx, sy) = ((uv[0] * *fl as f32 - 0.5).clamp(0., *fl as f32 - 1.), (uv[1] * *fa as f32 - 0.5).clamp(0., *fa as f32 - 1.));
                    let cor = [0, 1, 2, 3].map(|k| {
                        let tx = |x: usize, y: usize| f[(y.min(fa - 1) * fl + x.min(fl - 1)) * 4 + k] as f32;
                        let (a, b, m, n) = (sx as usize, sy as usize, sx.fract(), sy.fract());
                        ((tx(a, b) * (1. - m) + tx(a + 1, b) * m) * (1. - n) + (tx(a, b + 1) * (1. - m) + tx(a + 1, b + 1) * m) * n) / 255. * (0..3).map(|i| w[i] * v[i].col[k] as f32).sum::<f32>() / 255.
                    });
                    for k in 0..3 { let o = &mut tela[(y * larg + x) * 3 + k]; *o = (*o as f32 * (1. - cor[3]) + cor[k] * 255. * cor[3]).round() as u8; }
                } }
            }
        }
    }
}

pub fn eu() -> Option<Vec<f32>> { std::env::var("FOTO_EU").ok().map(|t| t.split(',').map(|n| n.parse().unwrap()).collect()) }

/// `FOTO_MAPA=leste,sul,altura,giro,sobe,abre`: a câmera do mapa do próprio jogo, no Cyberpunk 2077.
pub fn mapa() -> Option<crate::abiotic::Olho> { let v: Vec<f32> = std::env::var("FOTO_MAPA").ok()?.split(',').map(|n| n.parse().unwrap()).collect(); Some(crate::abiotic::Olho { p: [v[0], v[1], v[2]], eu: [v[0], v[1], v[2]], mapa: None, giro: v[3], sobe: v[4], abre: v[5] }) }

#[test]
fn foto() {
    let Some((dados, saida)) = std::env::var_os("FOTO_DADOS").zip(std::env::var_os("FOTO_SAIDA")).map(|(a, b)| (PathBuf::from(a), PathBuf::from(b))) else { return };
    let (larg, alt) = (1920usize, 1080usize);
    let fundo = std::env::var_os("FOTO_FUNDO").and_then(|f| { let mut l = png::Decoder::new(std::io::BufReader::new(fs::File::open(f).ok()?)).read_info().ok()?; let mut b = vec![0; l.output_buffer_size()?]; let i = l.next_frame(&mut b).ok()?; let n = i.color_type.samples(); (i.width as usize >= larg && i.height as usize >= alt).then(|| (0..alt).flat_map(|y| { let (b, w) = (&b, i.width as usize); (0..larg).flat_map(move |x| { let o = (y * w + x) * n; [b[o], b[o + 1], b[o + 2]] }) }).collect::<Vec<u8>>()) }).unwrap_or(vec![72; larg * alt * 3]);
    let jogo = std::env::var("FOTO_JOGO").unwrap_or("eldenring".into());
    let er = jogo == "eldenring";
    let mut h = Hud::new(dados.join(format!("overlay-{jogo}.json")));
    h.mini = (jogo == "baldursgate3").then(|| { let mut m = crate::minimapa::Minimapa::novo(dados.join(&jogo)); m.amostra = 1; m.menu.mouse = [868., 114.]; m });
    h.guia = ["abioticfactor", "darksouls3", "darksouls2", "darksouls1", "cyberpunk2077"].contains(&jogo.as_str()).then(|| crate::abiotic::Guia::novo(dados.join(&jogo)));
    h.passo = std::env::var("FOTO_PASSO").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
    h.pinos = er.then(|| pinos::Pinos::novo(&dados, "eldenring"));
    let mut ctx = Context::create();
    let mut placa = Placa(vec![]);
    h.initialize(&mut ctx, &mut placa);
    h.escala = 1.;
    ctx.io_mut().display_size = [larg as f32, alt as f32];
    let t = ctx.fonts().build_rgba32_texture();
    placa.0.push((t.data.to_vec(), t.width as usize, t.height as usize));
    ctx.fonts().tex_id = TextureId::new(0);
    h.before_render(&mut ctx, &mut placa);
    let pinos = h.pinos.take();
    let texto = fs::read_to_string(dados.join(format!("overlay-{jogo}.json"))).unwrap();
    let novo = || serde_json::from_str::<Dados>(&texto).unwrap();
    let so = std::env::var("FOTO_MODO").ok();
    let perto: Option<Vec<f32>> = std::env::var("FOTO_PERTO").ok().map(|t| t.split(',').map(|n| n.parse().unwrap()).collect());
    for id in ["escuro", "claro"].into_iter().filter(|x| so.as_deref().is_none_or(|s| s == *x)) {
        for (nome, modo) in [("curto", Modo::Compacto), ("cheio", Modo::Completo), ("mapa", Modo::Compacto), ("aviso", Modo::Compacto)] {
            h.dados = Dados { claro: id == "claro", ..novo() };
            tema::Tema::usa(id == "claro", crate::cor(&h.dados.cor), &h.dados.cores);
            h.modo = modo;
            if let Some((p, passo)) = pinos.as_ref().zip(h.dados.passos.get(h.passo)) { h.destinos = p.destinos(passo.graca.as_deref().unwrap_or(&[]), passo.ponto, &passo.etapas); }
            if let Some(m) = &mut h.mini { m.amostra = if nome == "mapa" || nome == "aviso" { 2 } else { 1 }; }
            if let Some(g) = &mut h.guia && g.aberto != (nome == "mapa" && jogo != "cyberpunk2077") { let id = h.dados.passos.get(h.passo).map(|p| crate::chave(&p.id)); g.abre(id.as_deref()); if std::env::var_os("FOTO_NO_PASSO").is_some() && g.aberto { g.vai_passo(id.as_deref()); } }
            if let Ok(t) = std::env::var("FOTO_BUSCA") { if let Some(g) = &mut h.guia { g.menu.amostra(&t); } if let Some(m) = &mut h.mini { m.menu.amostra(&t); } }
            h.recado = (nome == "aviso").then(|| (tr("O mapa não abriu agora. Abra quando der: ele vai direto para o lugar.").into(), Instant::now()));
            if nome == "aviso" { let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64; h.dados.eventos = vec![crate::Evento { nome: "Ícone de Radagon".into(), quando: agora }]; } else { h.dados.eventos.clear(); }
            let mut tela = fundo.clone();
            // As janelas acertam o tamanho no segundo quadro.
            for _ in 0..3 {
                h.before_render(&mut ctx, &mut placa);
                (h.vistos, h.lido) = (Some((Instant::now(), h.passo)), Instant::now());
                ctx.io_mut().delta_time = 1. / 60.;
                let ui = ctx.new_frame();
                if er && nome == "mapa" { let _f = h.fontes.map(|f| ui.push_font(f.normal)); let mut p = pinos::Pinos::novo(&dados, "eldenring"); p.carrega(&mut placa); if let Ok(t) = std::env::var("FOTO_BUSCA") { p.busca.escreve(&t); }
                    let rota = std::env::var("FOTO_ROTA").ok().map(|em| { let s = &h.dados.passos[h.passo]; if let Ok(f) = std::env::var("FOTO_FEITO") { p.progresso(&f.split(',').map(String::from).collect::<Vec<_>>(), &[]); } let d = p.destinos(s.graca.as_deref().unwrap_or(&[]), s.ponto, &s.etapas); for x in &d { println!("{} | {} | {:?} {} | graça {}", x.num, x.nome, x.p, x.camada, x.graca); } pinos::Rota { titulo: idioma::tf!("Passo {} de {}", h.passo + 1, h.dados.passos.len()), nome: s.nome.clone(), destinos: d, em: em.parse().unwrap() } });
                    match &perto { Some(l) => p.amostra_perto(ui, h.fontes, crate::mapa::Foto::em([l[0], l[1]], l[2], l.get(3).map_or(0, |c| *c as u8)), rota.as_ref()), None => p.amostra(ui, h.fontes) } } else { h.render(ui); }
                let dd = ctx.render();
                tela.copy_from_slice(&fundo);
                pinta(&mut tela, (larg, alt), dd, &placa.0);
            }
            fs::create_dir_all(&saida).unwrap();
            let mut e = png::Encoder::new(fs::File::create(saida.join(format!("{id}-{nome}.png"))).unwrap(), larg as u32, alt as u32);
            e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight); e.set_compression(png::Compression::Fast);
            e.write_header().unwrap().write_image_data(&tela).unwrap();
        }
    }
}
