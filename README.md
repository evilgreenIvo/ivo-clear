# IVO CLEAR

Programa para Windows, feito em Rust, que limpa o lixo que se acumula no PC de quem programa e edita vídeo.

Ele mostra como estão o disco, a memória e o processador, mede cada tipo de lixo e só apaga o que você marcar, depois de confirmar. **O que ele apaga não vai para a Lixeira.**

## O que ele não apaga

- Senhas, favoritos, histórico e logins do Chrome.
- Nas pastas temporárias: scripts, código, modelos 3D, chaves de assinatura e pastas que são projetos do git.
- Arquivos em uso. Ele pula e avisa quantos ficaram.
- O destino de atalhos de pasta.

Depois de cada limpeza, a lista do que saiu fica em `ultima-limpeza.txt`, ao lado do programa.

## Compilar

Precisa do [Rust](https://rustup.rs) 1.95 ou mais novo.

```
cargo build --release
```

O programa sai em `target/release/ivo-clear.exe`. Para limpar as pastas do Windows, abra como administrador.

## Testar sem risco

```
cargo test
```

Os testes criam uma pasta de mentira e conferem o que sai e o que fica. Para abrir a janela numa pasta assim, defina a variável `IVO_CLEAR_TESTE` com o caminho dela. A Lixeira é a exceção: ela é sempre a de verdade.

Para só medir, sem abrir a janela:

```
ivo-clear.exe --medir resultado.txt
```

Para ver as maiores pastas do disco (aqui, as de 4 GB ou mais):

```
cargo run --release --example maiores -- C:\ 4
```

## Licença

[GPL-3.0](LICENSE)
