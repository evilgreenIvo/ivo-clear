//! Leitura do PC: memória, processador, disco, programas abertos e Lixeira.
use crate::disco::Apagado;
use crate::regras::Agora;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};

#[derive(Clone, Default)]
pub struct Programa {
    pub nome: String,
    pub memoria: u64,
    pub cpu: f32,
}

#[derive(Clone, Default)]
pub struct Leitura {
    pub mem_usada: u64,
    pub mem_total: u64,
    pub cpu: f32,
    pub livre: u64,
    pub disco: u64,
    pub programas: Vec<Programa>,
}

pub struct Medidor {
    s: System,
    discos: Disks,
    /// Tempo de processador (ms) de cada programa na leitura anterior.
    antes: HashMap<Pid, u64>,
    quando: Instant,
}

fn limpo(n: &str) -> String {
    n.strip_suffix(".exe").or_else(|| n.strip_suffix(".EXE")).unwrap_or(n).to_string()
}

impl Medidor {
    pub fn novo() -> Self {
        Self { s: System::new().expect("ler programas"), discos: Disks::new_with_refreshed_list().expect("ler discos"), antes: HashMap::new(), quando: Instant::now() }
    }

    pub fn ler(&mut self) -> Leitura {
        self.s.refresh_memory();
        self.s.refresh_cpu_usage();
        self.s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu().with_exe(UpdateKind::Never));
        self.discos.refresh_specifics(true, sysinfo::DiskRefreshKind::nothing().with_storage());
        let nucleos = self.s.cpus().len().max(1) as f32;
        let passou = self.quando.elapsed().as_millis().max(1) as f32;
        self.quando = Instant::now();
        let mut gasto = HashMap::new();
        let mut grupos: HashMap<String, Programa> = HashMap::new();
        for (pid, p) in self.s.processes() {
            // A conta da biblioteca dá a média desde que o programa abriu nas primeiras leituras.
            let total = p.accumulated_cpu_time();
            let usou = self.antes.get(pid).map_or(0, |a| total.saturating_sub(*a));
            gasto.insert(*pid, total);
            let n = limpo(&p.name().to_string_lossy());
            if n.is_empty() || n.eq_ignore_ascii_case("idle") || n == "System Idle Process" {
                continue;
            }
            let g = grupos.entry(n.clone()).or_insert(Programa { nome: n, ..Default::default() });
            g.memoria += p.memory();
            g.cpu += usou as f32 / passou / nucleos * 100.0;
        }
        self.antes = gasto;
        let mut programas: Vec<_> = grupos.into_values().collect();
        programas.sort_by_key(|p| std::cmp::Reverse(p.memoria));
        let c = self.discos.iter().find(|d| d.mount_point().to_string_lossy().starts_with("C:"));
        Leitura {
            mem_usada: self.s.used_memory(),
            mem_total: self.s.total_memory(),
            cpu: self.s.global_cpu_usage(),
            livre: c.map_or(0, |d| d.available_space()),
            disco: c.map_or(0, |d| d.total_space()),
            programas,
        }
    }

    pub fn agora(&mut self) -> Agora {
        self.s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        Agora {
            hora: SystemTime::now(),
            ligou: SystemTime::UNIX_EPOCH + Duration::from_secs(System::boot_time().unwrap_or(0)),
            abertos: self.s.processes().values().map(|p| limpo(&p.name().to_string_lossy()).to_lowercase()).collect(),
        }
    }
}

pub fn lixeira() -> (u64, u64) {
    let mut i: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    if unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut i) } != 0 {
        return (0, 0);
    }
    // A estrutura pode ser compactada; copiar antes de usar.
    let (b, n) = (i.i64Size, i.i64NumItems);
    (b.max(0) as u64, n.max(0) as u64)
}

pub fn esvaziar_lixeira() -> Apagado {
    let (antes, n) = lixeira();
    // 7 = sem confirmação, sem janela de progresso, sem som. A confirmação é do app.
    unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), 7) };
    let (depois, resto) = lixeira();
    Apagado { bytes: antes.saturating_sub(depois), arquivos: n.saturating_sub(resto), presos: resto }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn programa_que_gasta_processador_aparece_gastando() {
        let mut m = Medidor::novo();
        m.ler();
        let fim = std::time::Instant::now() + Duration::from_millis(1500);
        while std::time::Instant::now() < fim {
            std::hint::black_box(0);
        }
        let l = m.ler();
        let eu = l.programas.iter().find(|p| p.nome.starts_with("ivo_clear") || p.nome.starts_with("ivo-clear")).unwrap();
        // Um núcleo inteiro de 12 dá uns 8%.
        assert!(eu.cpu > 4.0 && eu.cpu < 13.0, "leu {}%", eu.cpu);
    }
}
