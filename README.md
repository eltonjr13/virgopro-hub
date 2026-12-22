# VirgoPro Hub

[![CI](https://github.com/eltonjr13/virgopro-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/eltonjr13/virgopro-hub/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Aplicativo desktop nativo em Rust (`egui` / `eframe` + `hidapi`) criado via engenharia reversa do protocolo USB HID do teclado mecânico magnético **Pichau Virgo Pro** (`VID 0x28E9` / `PID 0x31CB`).

## Recursos

- **Comunicação HID direta e nativa** (sem navegador / sem WebHID), validada no hardware real (`MI_01`, `UsagePage 0xFF87 / Usage 0x0020`).
- **Layout visual interativo 65% do Pichau Virgo Pro** com seleção individual ou múltipla (`Ctrl`/`Shift` + presets `Todas`, `WASD`, `Setas`).
- **Switches Magnéticos (Hall Effect):**
  - Ponto de atuação (`Press`), ponto de liberação (`Release`) e deadzone inferior por tecla.
  - **Rapid Trigger contínuo (RT)** com sensibilidade independente de pressionamento e soltura.
  - **Monitor de curso ao vivo (`0x36` / Report ID `0x07`)** exibindo a profundidade em milímetros diretamente nas teclas e em barras de telemetria.
  - **Calibração dos sensores Hall (`0x37`)** e seleção de modo de precisão.
- **SOCD (Snappy Tappy) & Rapid Shift (`RS`):** criação e remoção de pares competitivos (incluindo preset rápido `A + D` com *Last Input Priority*).
- **Iluminação RGB completa:** todos os 19 modos onboard, brilho, velocidade, direção, modo arco-íris, cor fixa e pintura **RGB por tecla** (modo custom `#17`).
- **Perfis locais ilimitados (JSON) + Auto-Switch por Jogo/App:**
  - Salve, atualize, exporte e importe perfis em JSON (`%APPDATA%\virgopro\virgopro-hub\config.json`).
  - Vincule executáveis (ex.: `cs2.exe`, `VALORANT-Win64-Shipping.exe`, `code.exe`) a perfis específicos com fallback automático para o perfil padrão.
  - **Bandeja do Sistema (System Tray):** minimize para a bandeja mantendo a troca automática de perfis rodando em segundo plano.

## Requisitos

- Windows 10/11 (detecção de janela ativa para Auto-Switch utiliza Win32 API)
- Toolchain Rust estável (`rustup` / `cargo`)
- Teclado **Pichau Virgo Pro Magnetic** conectado via USB

## Como usar

### Executar o aplicativo (GUI + Bandeja)

```powershell
cargo run --release
```

Ou execute diretamente o binário gerado em `target\release\virgopro-hub.exe`.

### Diagnóstico seguro somente leitura (CLI)

```powershell
cargo run -- --probe
```

### Formatação, lint e testes unitários

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Estrutura do Projeto

```text
.
├── .github/workflows/ci.yml   # CI no GitHub Actions (fmt, clippy, test, release build)
├── docs/protocol.md           # Especificação completa do protocolo USB HID decodificado
├── src/
│   ├── main.rs                # Entry point (GUI e modo CLI --probe)
│   ├── protocol.rs            # Framing HID, checksum, codecs magnéticos, SOCD/RS e telemetria
│   ├── hid_driver.rs          # Comunicação USB HID via hidapi (leitura/escrita em blocos)
│   ├── layout.rs              # Mapa físico 65% ANSI e índices da matriz do Virgo Pro
│   ├── profiles.rs            # Persistência JSON de perfis e motor de regras Auto-Switch
│   ├── tray.rs                # Ícone e menu na bandeja do sistema
│   ├── window_monitor.rs      # Monitoramento da janela ativa (Win32)
│   └── app/
│       ├── mod.rs             # Estado principal da aplicação, barra superior, tema e loop eframe
│       ├── worker.rs          # Thread dedicada de I/O HID, telemetria e Auto-Switch
│       ├── keyboard.rs        # Canvas interativo do teclado 65%
│       └── tabs/              # Abas da interface (magnetic, socd, lighting, profiles, system)
├── Cargo.toml
└── LICENSE
```

## Documentação do Protocolo

Veja a especificação completa do protocolo USB HID decodificado em [`docs/protocol.md`](docs/protocol.md).

## Aviso

Este é um projeto comunitário independente, sem afiliação oficial com a Pichau. Comandos de bootloader/DFU (`0xB0`–`0xB7`) são intencionalmente omitidos dos caminhos de escrita para evitar risco de danos ao firmware.

## Licença

Distribuído sob a licença [MIT](LICENSE).
