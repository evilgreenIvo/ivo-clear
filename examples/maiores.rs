//! Mostra as maiores pastas do disco. Só lê.  cargo run --release --example maiores -- C:\ 3
use std::{collections::VecDeque, fs, os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::Mutex};

fn soma(p: &Path, prof: usize, min: u64, saida: &Mutex<Vec<(u64, u64, PathBuf)>>) -> (u64, u64) {
    let (mut t, mut recente) = (0, 0);
    for e in fs::read_dir(p).into_iter().flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & 0x400 != 0 { continue }
        if m.is_dir() {
            let (a, b) = soma(&e.path(), prof + 1, min, saida);
            t += a; recente = recente.max(b);
        } else { t += m.len(); recente = recente.max(m.last_write_time()); }
    }
    if t >= min && prof <= 5 { saida.lock().unwrap().push((t, recente, p.into())); }
    (t, recente)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let min = (a[2].parse::<f64>().unwrap() * 1e9) as u64;
    let mut fila = VecDeque::new();
    for n1 in fs::read_dir(&a[1]).unwrap().flatten().filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)) {
        let n = n1.file_name();
        if n == "Users" || n.to_string_lossy() == std::env::var("USERNAME").unwrap_or_default() || n == "AppData" { for x in fs::read_dir(n1.path()).unwrap().flatten() { fila.push_back(x.path()); } } else { fila.push_back(n1.path()); }
    }
    let (fila, saida) = (Mutex::new(fila), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..5 { s.spawn(|| loop {
        let Some(p) = fila.lock().unwrap().pop_front() else { break };
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0) { soma(&p, 0, min, &saida); }
    }); });
    let mut v = saida.into_inner().unwrap();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let hoje = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    for (t, r, p) in v { println!("{:7.1} GB  mexido há {:4} dias  {}", t as f64 / 1e9, (hoje - (r as i64 / 10_000_000 - 11_644_473_600)) / 86400, p.display()); }
}
