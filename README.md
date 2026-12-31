# CrOptix Patcher

Aplicativo Windows x64 em Rust com interface [GPUI](https://gpui.rs/) para aplicar ajustes ao Katamari da extensão CrOptix.

## Uso

1. Abra `CrOptix Patcher.exe` e escolha a pasta que contém `katamari.js` e `manifest.json`.
2. Marque os opcionais desejados, clique em **Aplicar patch** e confira o relatório.
3. Recarregue a extensão e atualize a página da Crunchyroll.

As duas opções começam desmarcadas. Desmarcar uma opção não desfaz uma alteração anterior. Cada ajuste é aplicado separadamente após o patch principal.

- **Restaurar Notícias** libera a seção Crunchyroll Notícias em `css/croptix.css`.
- **Restaurar ranking da Crunchyroll** remove as consultas ao AniList e a substituição de Populares em `crunchyroll.js`, preservando Continue Assistindo.

Para aplicar apenas um opcional pelo terminal, use `--news <pasta>` ou `--ranking <pasta>`.

O patch inclui PiP com legendas em navegadores compatíveis, botão de próximo episódio, avanço por teclado sem espera e ajustes de foco e controles. Ao reaplicar o patch em uma extensão que recebeu a versão anterior, o [CC] volta a seguir a seleção do player.

O aplicativo embute o conteúdo de `assets/runtime.js` no arquivo da extensão. O navegador executa esse conteúdo ao carregar o player. A seleção de qualidade do Katamari é preservada.

O patch remove o controle “Block Pre-Roll Ads” e deixa a Crunchyroll decidir a reprodução das promos. Preserva a sincronização de legendas do CrOptix baseada em `contentStart`. Em versões anteriores compatíveis, aplica o ajuste de tempo do patcher.

A aplicação não cria backups. Em caso de falha durante a gravação, o motor tenta restaurar os arquivos que já substituiu usando os dados que manteve em memória. **Restaurar backup antigo** lê snapshots preexistentes em `.croptix-rust-backups` e restaura somente os que correspondem aos arquivos atuais.

## Compilação

Use Rust estável com alvo Windows MSVC, Visual Studio Build Tools com suporte a C++ e Windows SDK. O projeto usa o compilador e o vinculador desse ambiente para gerar o binário Windows.

```text
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

O executável fica em `target/release/croptix-patcher.exe` ou no diretório de compilação definido em `CARGO_TARGET_DIR`.
