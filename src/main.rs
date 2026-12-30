#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod disco;
mod janela;
mod pc;
mod regras;

fn main() -> eframe::Result {
    // `--medir arquivo.txt` só mede e escreve o resultado: serve para conferir sem abrir a janela.
    let args: Vec<String> = std::env::args().collect();
    if let [_, op, saida] = args.as_slice()
        && op == "--medir"
    {
        let _ = std::fs::write(saida, janela::relatorio());
        return Ok(());
    }
    janela::abrir()
}
