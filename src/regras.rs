//! O que o IVO CLEAR pode limpar. Só entra o que está escrito aqui.
use crate::disco::{self, Apagado, Filtro};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

const HORA: u64 = 3600;
const DOIS_DIAS: Duration = Duration::from_secs(48 * HORA);

pub struct Raizes {
    pub perfil: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub windows: PathBuf,
    pub programdata: PathBuf,
    pub steam: PathBuf,
}

impl Raizes {
    pub fn do_pc() -> Self {
        // Para testar a janela numa pasta de mentira, sem tocar no PC.
        if let Ok(b) = std::env::var("IVO_CLEAR_TESTE") {
            let b = PathBuf::from(b);
            let j = |n: &str| b.join(n);
            return Self { perfil: j("perfil"), local: j("local"), roaming: j("roaming"), windows: j("win"), programdata: j("pd"), steam: j("steam") };
        }
        let v = |n: &str, padrao: &str| PathBuf::from(std::env::var(n).unwrap_or_else(|_| padrao.into()));
        Self {
            perfil: v("USERPROFILE", r"C:\nao-existe"),
            local: v("LOCALAPPDATA", r"C:\nao-existe"),
            roaming: v("APPDATA", r"C:\nao-existe"),
            windows: v("SystemRoot", r"C:\Windows"),
            programdata: v("ProgramData", r"C:\ProgramData"),
            steam: PathBuf::from(r"C:\Program Files (x86)\Steam"),
        }
    }
}

/// O que está acontecendo no PC agora e muda o que dá para limpar.
pub struct Agora {
    pub hora: SystemTime,
    pub ligou: SystemTime,
    /// Nomes dos programas abertos, em minúsculas e sem ".exe".
    pub abertos: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Montagens,
    Sessoes,
    MidiaSessoes,
    Temp,
    CapturasJogo,
    Instaladores,
    Chrome,
    VsCode,
    Steam,
    Travamentos,
    WindowsUpdate,
    CacheJogos,
    Lixeira,
}

pub struct Regra {
    pub id: Id,
    pub nome: &'static str,
    pub explica: &'static str,
    pub marcado: bool,
}

pub const REGRAS: &[Regra] = &[
    Regra { id: Id::Montagens, nome: "Montagens de vídeo", explica: "Pastas que cada render deixa para trás. Só as paradas há mais de 12 horas.", marcado: true },
    Regra { id: Id::Sessoes, nome: "Rascunhos do Claude", explica: "Conversas paradas há mais de 2 dias. Scripts, modelos 3D e projetos ficam.", marcado: true },
    Regra { id: Id::MidiaSessoes, nome: "Prints e vídeos de teste", explica: "Das conversas ainda em uso, só os de mais de 2 dias.", marcado: true },
    Regra { id: Id::CapturasJogo, nome: "Capturas de teste do IVO RISING", explica: "Quadros dos testes com mais de 2 dias. Scripts, modelos 3D e chaves ficam.", marcado: true },
    Regra { id: Id::Temp, nome: "Temporários do Windows", explica: "Sobras de programas, paradas há mais de 2 dias.", marcado: true },
    Regra { id: Id::Instaladores, nome: "Cache do npm e do pip", explica: "Cópias de pacotes já instalados. Se precisar, baixam de novo.", marcado: true },
    Regra { id: Id::Travamentos, nome: "Relatórios de travamento", explica: "Arquivos que o Windows guarda quando um programa fecha sozinho.", marcado: true },
    Regra { id: Id::Chrome, nome: "Cache do Chrome", explica: "Só o cache. Senhas, favoritos, histórico e logins não são tocados.", marcado: false },
    Regra { id: Id::VsCode, nome: "Cache do VS Code", explica: "Suas configurações, extensões e conversas ficam.", marcado: false },
    Regra { id: Id::Steam, nome: "Cache da Steam", explica: "Páginas da loja guardadas. Os jogos ficam.", marcado: false },
    Regra { id: Id::WindowsUpdate, nome: "Sobras do Windows Update", explica: "Atualizações baixadas há mais de 7 dias.", marcado: false },
    Regra { id: Id::CacheJogos, nome: "Cache de vídeo dos jogos", explica: "Os jogos podem dar umas travadinhas na primeira partida depois.", marcado: false },
    Regra { id: Id::Lixeira, nome: "Lixeira", explica: "Olhe o que tem nela antes de marcar. Não tem volta.", marcado: false },
];

/// Um pedaço que é apagado ou não por inteiro.
struct Alvo {
    caminho: PathBuf,
    filtro: Filtro,
    limite: Option<SystemTime>,
    manter_raiz: bool,
}

const PREFIXO_MONTAGEM: &[&str] = &["remotion-", "react-motion-", "puppeteer_dev_chrome_profile", "playwright"];

fn nome(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Motivo para não limpar agora, se houver.
pub fn impedido(id: Id, a: &Agora) -> Option<&'static str> {
    let aberto = |n: &str| a.abertos.contains(n);
    match id {
        Id::Montagens if a.abertos.iter().any(|n| n.starts_with("remotion") || n.starts_with("chrome-headless-shell")) => {
            Some("Tem um render rodando agora. Espere terminar.")
        }
        Id::Chrome if aberto("chrome") => Some("Feche o Chrome para limpar."),
        Id::VsCode if aberto("code") => Some("Feche o VS Code para limpar."),
        Id::Steam if aberto("steam") => Some("Feche a Steam para limpar."),
        _ => None,
    }
}

fn alvos(id: Id, r: &Raizes, a: &Agora) -> Vec<Alvo> {
    let velho = |d: Duration| Some(a.hora - d);
    // Nada mexido desde que o PC ligou: nenhum programa aberto criou isso.
    let parado = Some((a.hora - DOIS_DIAS).min(a.ligou));
    let temp = r.local.join("Temp");
    let entradas = |raiz: PathBuf, filtro, limite, aceita: &dyn Fn(&str) -> bool| -> Vec<Alvo> {
        disco::filhos(&raiz)
            .into_iter()
            .filter(|p| aceita(&nome(p)))
            .map(|caminho| Alvo { caminho, filtro, limite, manter_raiz: false })
            .collect()
    };
    let caches = |lista: Vec<PathBuf>| -> Vec<Alvo> {
        lista.into_iter().map(|caminho| Alvo { caminho, filtro: Filtro::Tudo, limite: None, manter_raiz: true }).collect()
    };
    let montagem = |n: &str| PREFIXO_MONTAGEM.iter().any(|x| n.starts_with(x));
    let sessoes = |filtro, limite| -> Vec<Alvo> {
        disco::filhos(&temp.join("claude"))
            .into_iter()
            .filter(|p| p.is_dir())
            .flat_map(|p| entradas(p, filtro, limite, &|_| true))
            .collect()
    };
    match id {
        Id::Montagens => entradas(temp, Filtro::Tudo, velho(Duration::from_secs(12 * HORA)), &montagem),
        Id::Sessoes => sessoes(Filtro::MenosTrabalho, velho(DOIS_DIAS)),
        Id::MidiaSessoes => sessoes(Filtro::SoMidiaVelha, None),
        Id::Temp => {
            let mut v = entradas(temp, Filtro::MenosTrabalho, parado, &|n| n != "claude" && !montagem(n));
            v.extend(entradas(r.windows.join("Temp"), Filtro::MenosTrabalho, parado, &|_| true));
            v
        }
        Id::CapturasJogo => {
            let mut v = entradas(r.perfil.join(r"mimicide\godot\testes\saida"), Filtro::MenosTrabalho, velho(DOIS_DIAS), &|_| true);
            // "fios" são as fotos que tools/logos usa para montar a logo; "som" é som baixado.
            let original = |n: &str| n.starts_with("fios") || n.starts_with("som");
            v.extend(entradas(r.local.join("ivo_testes"), Filtro::MenosTrabalho, velho(DOIS_DIAS), &|n| !original(n)));
            v
        }
        Id::Instaladores => caches(vec![r.local.join(r"npm-cache\_cacache"), r.local.join(r"pip\cache")]),
        Id::Travamentos => {
            let mut v = entradas(r.local.join("CrashDumps"), Filtro::Tudo, velho(DOIS_DIAS), &|_| true);
            for p in ["ReportArchive", "ReportQueue", "Temp"] {
                v.extend(entradas(r.programdata.join(r"Microsoft\Windows\WER").join(p), Filtro::Tudo, velho(DOIS_DIAS), &|_| true));
            }
            v
        }
        Id::Chrome => {
            let base = r.local.join(r"Google\Chrome\User Data");
            let mut v = vec![base.join("ShaderCache"), base.join("GPUPersistentCache")];
            for p in disco::filhos(&base) {
                let n = nome(&p);
                if n == "default" || n.starts_with("profile ") {
                    v.extend(["Cache", "Code Cache", "GPUCache"].map(|c| p.join(c)));
                }
            }
            caches(v)
        }
        Id::VsCode => caches(["Cache", "CachedData", "Code Cache", "GPUCache"].map(|c| r.roaming.join("Code").join(c)).into()),
        Id::Steam => caches(vec![r.steam.join(r"appcache\httpcache"), r.local.join(r"Steam\htmlcache")]),
        Id::WindowsUpdate => entradas(r.windows.join(r"SoftwareDistribution\Download"), Filtro::Tudo, velho(Duration::from_secs(7 * 24 * HORA)), &|_| true),
        Id::CacheJogos => {
            let mut v: Vec<_> = ["DxCache", "DxcCache", "OglCache", "VkCache"].map(|c| r.local.join("AMD").join(c)).into();
            v.push(r.local.join("D3DSCache"));
            caches(v)
        }
        Id::Lixeira => vec![],
    }
}

/// Mede um alvo. `None` = está em uso ou é novo demais.
fn medir_alvo(id: Id, t: &Alvo, a: &Agora) -> Option<disco::Soma> {
    let corte = a.hora - DOIS_DIAS;
    let s = disco::medir(&t.caminho, t.filtro, t.limite.unwrap_or(corte));
    // Conversa parada já conta inteira em "Rascunhos"; não somar duas vezes.
    let pode = if id == Id::MidiaSessoes { s.novo >= corte } else { t.limite.is_none_or(|l| s.novo < l) };
    (pode && s.arquivos > 0).then_some(s)
}

fn em_paralelo<T: Sync>(lista: &[T], f: impl Fn(&T) + Sync) {
    let i = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(x) = lista.get(i.fetch_add(1, Ordering::Relaxed)) {
                    f(x);
                }
            });
        }
    });
}

pub fn medir(id: Id, r: &Raizes, a: &Agora) -> (u64, u64) {
    if id == Id::Lixeira {
        return crate::pc::lixeira();
    }
    let total = Mutex::new((0, 0));
    em_paralelo(&alvos(id, r, a), |t| {
        if let Some(s) = medir_alvo(id, t, a) {
            let mut x = total.lock().unwrap();
            x.0 += s.bytes;
            x.1 += s.arquivos;
        }
    });
    total.into_inner().unwrap()
}

/// Mede de novo na hora de apagar: o que voltou a ser usado fica.
/// `anotar` recebe cada pasta apagada, para o histórico.
pub fn limpar(id: Id, r: &Raizes, a: &Agora, anotar: &(dyn Fn(&Path, u64) + Sync)) -> Apagado {
    if impedido(id, a).is_some() {
        return Apagado::default();
    }
    if id == Id::Lixeira {
        return crate::pc::esvaziar_lixeira();
    }
    let total = Mutex::new(Apagado::default());
    em_paralelo(&alvos(id, r, a), |t| {
        if medir_alvo(id, t, a).is_none() {
            return;
        }
        let mut x = Apagado::default();
        let manter = t.manter_raiz || id == Id::MidiaSessoes;
        disco::apagar(&t.caminho, t.filtro, t.limite.unwrap_or(a.hora - DOIS_DIAS), manter, &mut x);
        anotar(&t.caminho, x.bytes);
        let mut y = total.lock().unwrap();
        y.bytes += x.bytes;
        y.arquivos += x.arquivos;
        y.presos += x.presos;
    });
    total.into_inner().unwrap()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs::{self, File};

    struct Mundo {
        base: PathBuf,
        r: Raizes,
        a: Agora,
    }

    fn mundo(n: &str) -> Mundo {
        let base = std::env::temp_dir().join(format!("ivo-clear-teste-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let r = Raizes {
            perfil: base.join("perfil"),
            local: base.join("local"),
            roaming: base.join("roaming"),
            windows: base.join("win"),
            programdata: base.join("pd"),
            steam: base.join("steam"),
        };
        // A data de criação dos arquivos do teste é agora; "daqui a 10 dias" os deixa velhos.
        let hora = SystemTime::now() + Duration::from_secs(10 * 24 * HORA);
        Mundo { base, r, a: Agora { hora, ligou: hora, abertos: HashSet::new() } }
    }

    impl Mundo {
        fn por(&self, p: &str, novo: bool) -> PathBuf {
            let c = self.base.join(p);
            fs::create_dir_all(c.parent().unwrap()).unwrap();
            fs::write(&c, [7u8; 100]).unwrap();
            if novo {
                File::options().write(true).open(&c).unwrap().set_modified(self.a.hora).unwrap();
            }
            c
        }
        fn limpar(&self, id: Id) -> Apagado {
            let (b, n) = medir(id, &self.r, &self.a);
            let x = limpar(id, &self.r, &self.a, &|_, _| {});
            assert_eq!((b, n), (x.bytes, x.arquivos), "o medido tem que ser igual ao apagado");
            x
        }
    }
    impl Drop for Mundo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn sessao_velha_sai_mas_script_e_git_ficam() {
        let m = mundo("sessao");
        let t = r"local\Temp\claude\s\1\scratchpad";
        let print = m.por(&format!(r"{t}\a.png"), false);
        let script = m.por(&format!(r"{t}\ferramenta.py"), false);
        let modulo = m.por(&format!(r"{t}\node_modules\x\i.js"), false);
        m.por(&format!(r"{t}\projeto\.git\HEAD"), false);
        let no_git = m.por(&format!(r"{t}\projeto\src\foto.png"), false);
        m.limpar(Id::Sessoes);
        assert!(!print.exists() && !modulo.exists());
        assert!(script.exists() && no_git.exists());
    }

    #[test]
    fn sessao_em_uso_perde_so_midia_velha() {
        let m = mundo("uso");
        let velho = m.por(r"local\Temp\claude\s\2\a.png", false);
        let dado = m.por(r"local\Temp\claude\s\2\dado.bin", false);
        let novo = m.por(r"local\Temp\claude\s\2\b.png", true);
        assert_eq!(m.limpar(Id::Sessoes).arquivos, 0);
        assert_eq!(m.limpar(Id::MidiaSessoes).arquivos, 1);
        assert!(!velho.exists() && dado.exists() && novo.exists());
    }

    #[test]
    fn temp_nao_toca_no_claude_nem_no_recente() {
        let m = mundo("temp");
        let sobra = m.por(r"local\Temp\abc\x.tmp", false);
        let claude = m.por(r"local\Temp\claude\s\3\x.tmp", false);
        let uso = m.por(r"local\Temp\prog\velho.dll", false);
        m.por(r"local\Temp\prog\novo.dat", true);
        m.limpar(Id::Temp);
        assert!(!sobra.exists() && claude.exists() && uso.exists());
    }

    #[test]
    fn temp_criado_depois_de_ligar_fica() {
        let mut m = mundo("ligou");
        m.a.ligou = SystemTime::now() - Duration::from_secs(60);
        let x = m.por(r"local\Temp\_MEI1\python.dll", false);
        m.limpar(Id::Temp);
        assert!(x.exists());
    }

    #[test]
    fn chrome_so_cache_e_so_fechado() {
        let mut m = mundo("chrome");
        let u = r"local\Google\Chrome\User Data\Default";
        let cache = m.por(&format!(r"{u}\Cache\Cache_Data\f_1"), false);
        let pessoais: Vec<_> = ["Login Data", "History", "Bookmarks", "Preferences", r"Network\Cookies", r"Sessions\s"]
            .iter().map(|n| m.por(&format!(r"{u}\{n}"), false)).collect();
        m.a.abertos.insert("chrome".into());
        limpar(Id::Chrome, &m.r, &m.a, &|_, _| {});
        assert!(cache.exists(), "aberto: não mexe");
        m.a.abertos.clear();
        m.limpar(Id::Chrome);
        assert!(!cache.exists() && pessoais.iter().all(|p| p.exists()));
    }

    #[test]
    fn montagem_com_render_rodando_fica() {
        let mut m = mundo("render");
        let x = m.por(r"local\Temp\remotion-webpack-bundle-1\a.mp4", false);
        m.a.abertos.insert("chrome-headless-shell".into());
        limpar(Id::Montagens, &m.r, &m.a, &|_, _| {});
        assert!(x.exists());
        m.a.abertos.clear();
        m.limpar(Id::Montagens);
        assert!(!x.exists());
    }

    #[test]
    fn capturas_saem_e_script_de_teste_fica() {
        let m = mundo("jogo");
        let q = m.por(r"perfil\mimicide\godot\testes\saida\a1\0001.png", false);
        let s = m.por(r"perfil\mimicide\godot\testes\saida\analisa.gd", false);
        let codigo = m.por(r"perfil\mimicide\godot\jogador.png", false);
        let quadro = m.por(r"local\ivo_testes\mira\0001.png", false);
        let chave = m.por(r"local\ivo_testes\ap\debug.keystore", false);
        let logo = m.por(r"local\ivo_testes\fios7\i\q0060.png", false);
        let modelo = m.por(r"local\ivo_testes\ap\rosa.glb", false);
        m.limpar(Id::CapturasJogo);
        assert!(!quadro.exists() && chave.exists() && modelo.exists() && logo.exists());
        assert!(!q.exists() && s.exists() && codigo.exists());
    }

    #[test]
    fn atalho_de_pasta_nunca_e_seguido() {
        let m = mundo("atalho");
        let fora = m.por(r"perfil\importante\foto.png", false);
        m.por(r"local\Temp\remotion-1\lixo.mp4", false);
        for onde in [r"local\Temp\remotion-1\link", r"local\Temp\remotion-link"] {
            let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"])
                .arg(m.base.join(onde)).arg(fora.parent().unwrap()).output().unwrap();
            assert!(ok.status.success());
        }
        m.limpar(Id::Montagens);
        assert!(fora.exists());
    }

    #[test]
    fn arquivo_preso_nao_derruba_a_limpeza() {
        use std::os::windows::fs::OpenOptionsExt;
        let m = mundo("preso");
        let a = m.por(r"local\npm-cache\_cacache\a", false);
        let b = m.por(r"local\npm-cache\_cacache\b", false);
        let npx = m.por(r"local\npm-cache\_npx\c.js", false);
        let trava = File::options().read(true).share_mode(1).open(&a).unwrap();
        let x = limpar(Id::Instaladores, &m.r, &m.a, &|_, _| {});
        assert_eq!((x.arquivos, x.presos), (1, 1));
        assert!(a.exists() && !b.exists() && npx.exists());
        drop(trava);
    }
}
