//! Medir e apagar pastas. Nunca segue atalhos de pasta (junction/symlink).
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const ATALHO: u32 = 0x400; // FILE_ATTRIBUTE_REPARSE_POINT

/// Scripts e fontes: refazer custa trabalho, então ficam.
const GUARDAR: &[&str] = &[
    "py", "sh", "ps1", "bat", "js", "mjs", "cjs", "ts", "tsx", "jsx", "rs", "gd", "uid", "tscn", "tres", "gdshader", "godot",
    "md", "blend", "html", "css", "toml", "kt", "java", "c", "cpp", "h", "hlsl", "glsl", "sql",
    // Modelos 3D e chaves de assinatura podem ser a única cópia.
    "glb", "gltf", "fbx", "vrm", "obj", "keystore", "jks", "pem", "key",
];
/// Dentro destas pastas nada é trabalho nosso: tudo se baixa ou se monta de novo.
const DESCARTAVEIS: &[&str] = &["node_modules", "__pycache__", "target", ".venv", "venv"];
const MIDIA: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "gif", "mp4", "mov", "mkv", "webm", "avi", "wav", "raw", "exr", "ppm"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Filtro {
    Tudo,
    /// Deixa scripts, fontes e qualquer pasta que seja projeto do git.
    MenosTrabalho,
    /// Só imagem, vídeo e som parados desde antes do limite.
    SoMidiaVelha,
}

#[derive(Clone, Copy)]
pub struct Soma {
    pub bytes: u64,
    pub arquivos: u64,
    pub novo: SystemTime,
}

fn extensao(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn data(m: &fs::Metadata) -> SystemTime {
    let a = m.modified().unwrap_or_else(|_| SystemTime::now());
    a.max(m.created().unwrap_or(a))
}

fn apagavel(p: &Path, m: &fs::Metadata, filtro: Filtro, solto: bool, limite: SystemTime) -> bool {
    match filtro {
        Filtro::Tudo => true,
        Filtro::MenosTrabalho => solto || !GUARDAR.contains(&extensao(p).as_str()),
        Filtro::SoMidiaVelha => MIDIA.contains(&extensao(p).as_str()) && data(m) < limite,
    }
}

fn descartavel(p: &Path) -> bool {
    p.file_name().is_some_and(|n| DESCARTAVEIS.contains(&n.to_string_lossy().as_ref()))
}

/// Soma o que seria apagado e acha a data mais nova de TODOS os arquivos.
pub fn medir(p: &Path, filtro: Filtro, limite: SystemTime) -> Soma {
    let mut s = Soma { bytes: 0, arquivos: 0, novo: SystemTime::UNIX_EPOCH };
    let Ok(m) = fs::symlink_metadata(p) else { return s };
    let atalho = m.file_attributes() & ATALHO != 0;
    if m.is_dir() && !atalho {
        medir_pasta(p, filtro, false, false, limite, &mut s);
        if s.novo == SystemTime::UNIX_EPOCH {
            s.novo = data(&m); // pasta vazia: vale a data dela
        }
    } else {
        s.novo = data(&m);
        if !atalho && apagavel(p, &m, filtro, false, limite) {
            s.bytes = m.len();
            s.arquivos = 1;
        }
    }
    s
}

fn medir_pasta(p: &Path, filtro: Filtro, solto: bool, protegido: bool, limite: SystemTime, s: &mut Soma) {
    let protegido = protegido || (filtro != Filtro::Tudo && !solto && p.join(".git").exists());
    let Ok(lista) = fs::read_dir(p) else { return };
    for e in lista.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & ATALHO != 0 {
            continue;
        }
        let c = e.path();
        if m.is_dir() {
            medir_pasta(&c, filtro, solto || descartavel(&c), protegido, limite, s);
        } else {
            s.novo = s.novo.max(data(&m));
            if !protegido && apagavel(&c, &m, filtro, solto, limite) {
                s.bytes += m.len();
                s.arquivos += 1;
            }
        }
    }
}

#[derive(Default)]
pub struct Apagado {
    pub bytes: u64,
    pub arquivos: u64,
    pub presos: u64,
}

fn apagar_arquivo(p: &Path) -> io::Result<()> {
    fs::remove_file(p).or_else(|erro| {
        let mut perm = fs::metadata(p)?.permissions();
        if !perm.readonly() {
            return Err(erro);
        }
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
        fs::remove_file(p)
    })
}

/// Apaga o que `medir` contou. Arquivo em uso fica e entra em `presos`.
pub fn apagar(p: &Path, filtro: Filtro, limite: SystemTime, manter_raiz: bool, r: &mut Apagado) {
    let Ok(m) = fs::symlink_metadata(p) else { return };
    if m.file_attributes() & ATALHO != 0 {
        return;
    }
    if m.is_dir() {
        apagar_pasta(p, filtro, false, limite, r);
        if !manter_raiz {
            let _ = fs::remove_dir(p); // só sai se ficou vazia
        }
    } else if apagavel(p, &m, filtro, false, limite) {
        contar(p, &m, r);
    }
}

fn contar(p: &Path, m: &fs::Metadata, r: &mut Apagado) {
    match apagar_arquivo(p) {
        Ok(()) => {
            r.bytes += m.len();
            r.arquivos += 1;
        }
        Err(_) => r.presos += 1,
    }
}

fn apagar_pasta(p: &Path, filtro: Filtro, solto: bool, limite: SystemTime, r: &mut Apagado) {
    if filtro != Filtro::Tudo && !solto && p.join(".git").exists() {
        return;
    }
    let Ok(lista) = fs::read_dir(p) else { return };
    for e in lista.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let c = e.path();
        if m.file_attributes() & ATALHO != 0 {
            // Tira só o atalho; o destino dele não é tocado.
            if filtro == Filtro::Tudo || solto {
                let _ = if m.file_attributes() & 0x10 != 0 { fs::remove_dir(&c) } else { fs::remove_file(&c) };
            }
        } else if m.is_dir() {
            apagar_pasta(&c, filtro, solto || descartavel(&c), limite, r);
            if filtro != Filtro::SoMidiaVelha {
                let _ = fs::remove_dir(&c);
            }
        } else if apagavel(&c, &m, filtro, solto, limite) {
            contar(&c, &m, r);
        }
    }
}

pub fn filhos(p: &Path) -> Vec<PathBuf> {
    fs::read_dir(p).map(|l| l.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}
