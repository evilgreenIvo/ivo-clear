//! A janela: em cima como o PC está, embaixo o que dá para limpar.
use crate::pc::{Leitura, Medidor};
use crate::regras::{self, REGRAS, Raizes};
use eframe::egui::{self, Align, Color32, CornerRadius, FontFamily, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FUNDO: Color32 = Color32::from_rgb(10, 9, 9);
const CARTAO: Color32 = Color32::from_rgb(24, 21, 21);
const LINHA: Color32 = Color32::from_rgb(58, 50, 48);
const CREME: Color32 = Color32::from_rgb(243, 233, 214);
const APAGADO: Color32 = Color32::from_rgb(178, 167, 152);
const VERMELHO: Color32 = Color32::from_rgb(212, 32, 38);

#[derive(Clone, Copy, PartialEq)]
enum Fase {
    Medindo,
    Pronto,
    Confirmar,
    Limpando,
}

struct Item {
    marcado: bool,
    medida: Option<(u64, u64)>,
    impedido: Option<&'static str>,
}

struct Estado {
    fase: Fase,
    itens: Vec<Item>,
    pc: Leitura,
    aviso: String,
}

struct App {
    e: Arc<Mutex<Estado>>,
}

pub fn tamanho(b: u64) -> String {
    let (v, u, casas) = match b as f64 {
        b if b >= 1073741824.0 => (b / 1073741824.0, "GB", 1),
        b if b >= 1048576.0 => (b / 1048576.0, "MB", 0),
        b => (b / 1024.0, "KB", 0),
    };
    format!("{v:.casas$} {u}").replace('.', ",")
}

pub fn relatorio() -> String {
    let (r, mut m) = (Raizes::do_pc(), Medidor::novo());
    let a = m.agora();
    let mut s = String::new();
    for x in REGRAS {
        let (b, n) = regras::medir(x.id, &r, &a);
        let _ = writeln!(s, "{:>9} {n:>7} arquivos  {}  {}", tamanho(b), x.nome, regras::impedido(x.id, &a).unwrap_or(""));
    }
    s
}

fn historico() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("ultima-limpeza.txt"))).unwrap_or_else(|| "ultima-limpeza.txt".into())
}

fn medir_tudo(e: &Mutex<Estado>, ctx: &egui::Context) {
    let r = Raizes::do_pc();
    let a = Medidor::novo().agora();
    for (i, x) in REGRAS.iter().enumerate() {
        let medida = regras::medir(x.id, &r, &a);
        let mut g = e.lock().unwrap();
        g.itens[i].medida = Some(medida);
        g.itens[i].impedido = regras::impedido(x.id, &a);
        drop(g);
        ctx.request_repaint();
    }
    e.lock().unwrap().fase = Fase::Pronto;
    ctx.request_repaint();
}

fn limpar_tudo(e: &Mutex<Estado>, ctx: &egui::Context) {
    let r = Raizes::do_pc();
    let mut m = Medidor::novo();
    let marcados: Vec<bool> = e.lock().unwrap().itens.iter().map(|i| i.marcado && i.impedido.is_none()).collect();
    let texto = Mutex::new(String::from("O que o IVO CLEAR apagou na última limpeza\r\n"));
    let (mut bytes, mut presos) = (0, 0);
    for (x, _) in REGRAS.iter().zip(&marcados).filter(|(_, m)| **m) {
        e.lock().unwrap().aviso = format!("Limpando: {}", x.nome);
        ctx.request_repaint();
        let _ = write!(texto.lock().unwrap(), "\r\n{}\r\n", x.nome);
        // Os programas abertos são conferidos de novo a cada item.
        let f = regras::limpar(x.id, &r, &m.agora(), &|p, b| {
            let _ = write!(texto.lock().unwrap(), "  {:>9}  {}\r\n", tamanho(b), p.display());
        });
        bytes += f.bytes;
        presos += f.presos;
    }
    let _ = std::fs::write(historico(), texto.into_inner().unwrap());
    let mut g = e.lock().unwrap();
    g.aviso = format!("Pronto, saíram {}.", tamanho(bytes));
    if presos > 0 {
        let _ = write!(g.aviso, " {presos} arquivos em uso ficaram.");
    }
    g.fase = Fase::Medindo;
    g.itens.iter_mut().for_each(|i| i.medida = None);
    drop(g);
    medir_tudo(e, ctx);
}

pub fn abrir() -> eframe::Result {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([860.0, 800.0]).with_min_inner_size([720.0, 520.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("IVO CLEAR", opcoes, Box::new(|cc| Ok(Box::new(App::novo(&cc.egui_ctx)))))
}

fn forte(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("forte".into()))
}

fn estilo(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let mut padrao = f.families[&FontFamily::Proportional].clone();
    for (nome, arquivo) in [("texto", "segoeui.ttf"), ("negrito", "segoeuib.ttf")] {
        if let Ok(b) = std::fs::read(format!(r"C:\Windows\Fonts\{arquivo}")) {
            f.font_data.insert(nome.into(), Arc::new(egui::FontData::from_owned(b)));
            let mut lista = vec![nome.to_string()];
            lista.append(&mut padrao.clone());
            let familia = if nome == "texto" { FontFamily::Proportional } else { FontFamily::Name("forte".into()) };
            f.families.insert(familia, lista);
        }
    }
    f.families.entry(FontFamily::Name("forte".into())).or_insert_with(|| std::mem::take(&mut padrao));
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals.panel_fill = FUNDO;
        s.visuals.override_text_color = Some(CREME);
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = vec2(10.0, 8.0);
    });
}

impl App {
    fn novo(ctx: &egui::Context) -> Self {
        estilo(ctx);
        let itens = REGRAS.iter().map(|r| Item { marcado: r.marcado, medida: None, impedido: None }).collect();
        let e = Arc::new(Mutex::new(Estado { fase: Fase::Medindo, itens, pc: Leitura::default(), aviso: String::new() }));
        let (e1, c1) = (e.clone(), ctx.clone());
        std::thread::spawn(move || medir_tudo(&e1, &c1));
        let (e2, c2) = (e.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut m = Medidor::novo();
            m.ler(); // a primeira leitura de processador é sempre zero
            std::thread::sleep(Duration::from_millis(500));
            let mut primeira = true;
            loop {
                // Atrás de outra janela não mede nada, para não pesar.
                if primeira || c2.input(|i| i.focused) {
                    let l = m.ler();
                    primeira = false;
                    e2.lock().unwrap().pc = l;
                    c2.request_repaint();
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
        Self { e }
    }

    fn em_fundo(&self, ctx: &egui::Context, f: fn(&Mutex<Estado>, &egui::Context)) {
        let (e, c) = (self.e.clone(), ctx.clone());
        std::thread::spawn(move || f(&e, &c));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut acao: Option<fn(&Mutex<Estado>, &egui::Context)> = None;
        let mut g = self.e.lock().unwrap();
        egui::Panel::bottom("rodape").frame(egui::Frame::new().fill(FUNDO).inner_margin(18.0)).show(ui, |ui| rodape(ui, &mut g, &mut acao));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(FUNDO).inner_margin(18.0)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 14.0); // espaço da barra de rolagem
                ui.spacing_mut().item_spacing.y = 12.0;
                topo(ui, &g.pc);
                pesados(ui, &g.pc);
                ui.label(RichText::new("O que dá para limpar").font(forte(19.0)));
                ui.spacing_mut().item_spacing.y = 6.0;
                let livre = g.fase == Fase::Pronto;
                for (r, i) in REGRAS.iter().zip(&mut g.itens) {
                    linha(ui, r, i, livre);
                }
            });
        });
        drop(g);
        if let Some(f) = acao {
            self.em_fundo(&ctx, f);
        }
    }
}

fn topo(ui: &mut Ui, l: &Leitura) {
    let largura = (ui.available_width() - 24.0) / 3.0;
    let parte = |a: u64, b: u64| if b == 0 { 0.0 } else { a as f32 / b as f32 };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        medidor(ui, largura, "Disco C:", &format!("{} livres", tamanho(l.livre)), parte(l.disco.saturating_sub(l.livre), l.disco), 0.9);
        medidor(ui, largura, "Memória", &format!("{} de {}", tamanho(l.mem_usada), tamanho(l.mem_total)), parte(l.mem_usada, l.mem_total), 0.85);
        medidor(ui, largura, "Processador", &format!("{:.0}%", l.cpu), l.cpu / 100.0, 0.85);
    });
}

fn medidor(ui: &mut Ui, largura: f32, nome: &str, valor: &str, parte: f32, alerta: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(largura, 92.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 16, CARTAO);
    p.text(r.min + vec2(16.0, 14.0), egui::Align2::LEFT_TOP, nome, FontId::proportional(14.0), APAGADO);
    p.text(r.min + vec2(16.0, 33.0), egui::Align2::LEFT_TOP, valor, forte(21.0), CREME);
    let b = Rect::from_min_size(Pos2::new(r.left() + 16.0, r.bottom() - 18.0), vec2(largura - 32.0, 6.0));
    p.rect_filled(b, 3, LINHA);
    let cheio = Rect::from_min_size(b.min, vec2(b.width() * parte.clamp(0.0, 1.0), 6.0));
    p.rect_filled(cheio, 3, if parte > alerta { VERMELHO } else { CREME });
}

fn pesados(ui: &mut Ui, l: &Leitura) {
    egui::Frame::new().fill(CARTAO).corner_radius(16).inner_margin(16.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new("Mais pesados agora").color(APAGADO).size(14.0));
        for p in l.programas.iter().take(5) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&p.nome).size(15.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cor = if p.cpu > 25.0 { VERMELHO } else { APAGADO };
                    ui.add_sized([150.0, 18.0], egui::Label::new(RichText::new(format!("{:.0}% do processador", p.cpu)).color(cor)));
                    ui.add_sized([90.0, 18.0], egui::Label::new(RichText::new(tamanho(p.memoria)).font(forte(15.0))));
                });
            });
        }
    });
}

fn linha(ui: &mut Ui, r: &regras::Regra, i: &mut Item, livre: bool) {
    let vazio = i.medida.is_some_and(|m| m.0 == 0);
    let pode = i.impedido.is_none() && !vazio;
    let (q, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), if livre && pode { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        i.marcado = !i.marcado;
    }
    let p = ui.painter();
    let ligado = i.marcado && pode;
    p.rect_filled(q, 14, if resp.hovered() && livre && pode { Color32::from_rgb(34, 29, 29) } else { CARTAO });
    let caixa = Rect::from_center_size(Pos2::new(q.left() + 27.0, q.center().y), Vec2::splat(20.0));
    p.rect(caixa, 6, if ligado { VERMELHO } else { Color32::TRANSPARENT }, Stroke::new(1.5, if ligado { VERMELHO } else { LINHA }), StrokeKind::Inside);
    if ligado {
        let c = caixa.center();
        p.line(vec![c + vec2(-4.5, 0.0), c + vec2(-1.2, 3.6), c + vec2(4.8, -3.8)], Stroke::new(2.2, CREME));
    }
    p.text(q.min + vec2(52.0, 9.0), egui::Align2::LEFT_TOP, r.nome, forte(16.0), if pode { CREME } else { APAGADO });
    p.text(q.min + vec2(52.0, 32.0), egui::Align2::LEFT_TOP, i.impedido.unwrap_or(r.explica), FontId::proportional(13.0), APAGADO);
    let valor = match i.medida {
        None => "medindo…".into(),
        Some((0, _)) => "limpo".into(),
        Some((b, _)) => tamanho(b),
    };
    p.text(Pos2::new(q.right() - 18.0, q.center().y), egui::Align2::RIGHT_CENTER, valor, forte(17.0), if pode && i.medida.is_some() { CREME } else { APAGADO });
}

fn capsula(ui: &mut Ui, texto: &str, cheia: bool, ativo: bool) -> bool {
    let largura = ui.painter().layout_no_wrap(texto.into(), forte(16.0), CREME).size().x + 52.0;
    let (r, resp) = ui.allocate_exact_size(vec2(largura, 46.0), if ativo { Sense::click() } else { Sense::hover() });
    let cor = match (cheia, ativo, resp.hovered()) {
        (_, false, _) => LINHA,
        (true, _, false) => VERMELHO,
        (true, _, true) => Color32::from_rgb(232, 52, 56),
        (false, _, false) => CARTAO,
        (false, _, true) => Color32::from_rgb(40, 34, 34),
    };
    let p = ui.painter();
    p.rect(r, CornerRadius::same(23), cor, Stroke::new(1.0, if cheia { cor } else { LINHA }), StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, texto, forte(16.0), if ativo { CREME } else { APAGADO });
    resp.clicked()
}

fn rodape(ui: &mut Ui, g: &mut Estado, acao: &mut Option<fn(&Mutex<Estado>, &egui::Context)>) {
    let (mut soma, mut quantos) = (0, 0);
    for i in g.itens.iter().filter(|i| i.marcado && i.impedido.is_none()) {
        let b = i.medida.map_or(0, |m| m.0);
        soma += b;
        quantos += (b > 0) as u32;
    }
    let texto = match g.fase {
        Fase::Medindo if g.aviso.is_empty() => "Medindo o que dá para limpar…".into(),
        Fase::Confirmar => format!("Apagar {} de {quantos} itens? Não vai para a Lixeira.", tamanho(soma)),
        Fase::Pronto if g.aviso.is_empty() => format!("{quantos} itens marcados"),
        _ => g.aviso.clone(),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(texto).size(15.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match g.fase {
            Fase::Confirmar => {
                if capsula(ui, "Apagar", true, true) {
                    g.fase = Fase::Limpando;
                    *acao = Some(limpar_tudo);
                }
                if capsula(ui, "Voltar", false, true) {
                    g.fase = Fase::Pronto;
                }
            }
            f => {
                let pronto = f == Fase::Pronto;
                if capsula(ui, &format!("Limpar {}", tamanho(soma)), true, pronto && soma > 0) {
                    g.fase = Fase::Confirmar;
                }
                if capsula(ui, "Medir de novo", false, pronto) {
                    g.fase = Fase::Medindo;
                    g.aviso.clear();
                    g.itens.iter_mut().for_each(|i| i.medida = None);
                    *acao = Some(medir_tudo);
                }
            }
        });
    });
}
