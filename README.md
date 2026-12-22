# VirgoPro Hub

[![CI](https://github.com/eltonjr13/virgopro-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/eltonjr13/virgopro-hub/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Aplicativo desktop nativo em Rust (`egui` / `eframe` + `hidapi` + Windows Core Audio/WASAPI) que unifica o controle avançado de múltiplos periféricos em um único Hub:

- **Teclado:** Pichau Virgo Pro Magnetic (`VID 0x28E9` / `PID 0x31CB`)
- **Mouse:** AJAZZ AJ139 V2 MC (`VID 0xA8A5` 2.4 GHz / `0xA8A4` USB, `PID 0x2255`)
- **Fone & Áudio:** Fone sem fio **L80** 2.4 GHz (`VID 0x4C4A` / `PID 0x4155`), microfone **Noisy Cube 01** e todos os dispositivos/sessões WASAPI do Windows

## Recursos

### Teclado Magnético (Pichau Virgo Pro)
- **Comunicação HID direta e nativa** (`MI_01`, `UsagePage 0xFF87 / Usage 0x0020`, telemetria em `0xFF88 / 0x0021`).
- **Layout 65% estilizado** com seleção múltipla (clique + arrasto de caixa, `Ctrl`/`Shift`, presets) e visualizador animado em corte do switch Hall.
- **Switches Magnéticos (Hall Effect):** atuação (`Press`), liberação (`Release`), deadzone inferior, **Rapid Trigger contínuo (RT)** e calibração guiada tecla por tecla (`0x37`).
- **Teclas Avançadas:** **DKS** (4 estágios dinâmicos), **Mod Tap (MT)**, **Toggle (TGL)**, **SOCD (Snappy Tappy)** e **Rapid Shift (RS)**.
- **Input Lab:** osciloscópio Hall ao vivo (`0x36`) e **Counter-Strafe Trainer (`A ↔ D`)**.
- **Iluminação RGB:** 19 modos onboard, brilho, velocidade, direção, arco-íris e pintura **RGB por tecla**.

### Mouse Sem Fio (AJAZZ AJ139 V2 MC)
- **Comunicação HID direta** via `MI_02` (`UsagePage 0xFF01 / Usage 0x0010`), compatível com 2.4 GHz e cabo USB.
- **Telemetria de bateria em tempo real** (porcentagem + status de carregamento) e versão do firmware.
- **DPI & Polling Rate:** até **6 estágios independentes** (`50` a `26.000 DPI`), Polling Rate (`125 / 250 / 500 / 1000 Hz`) e presets competitivos.
- **Motor Avançado do Sensor:** **Lift-Off Distance (LOD 1mm / 2mm)**, **Motion Sync**, **Ripple Control**, **Angle Snapping**, **Click Debounce (`0–30 ms`)**, scroll invertido, **hibernação (`1–60 min`)** e modo de despertar.
- **Remapeamento dos 8 botões físicos** com restauração de fábrica.

### Fone Sem Fio L80 & Central de Áudio (Windows Core Audio / WASAPI)
- **Controle mestre de saídas e microfones** (`Alto-falantes (L80)`, `Microphone (L80)`, `Noisy Cube 01`, `FxSound`, etc.) com medidores **VU Peak ao vivo**.
- **Balanço estéreo L/R** e toggle de **Hardware AGC** (`IDeviceTopology` / `IAudioAutoGainControl`) exposto pelo dongle USB do L80.
- **Mixer por Aplicativo** em tempo real (volume e mute independentes para jogos, Discord, navegador e música).
- **Automação de Áudio por Perfil:** aplique volumes/balanço/mute automaticamente ao trocar de jogo.

### Perfis Unificados & Auto-Switch
- **Perfis ilimitados em JSON** (`%APPDATA%\virgopro\virgopro-hub\config.json`) armazenando **Teclado + Mouse + Áudio** juntos.
- **Auto-Switch por janela ativa (`.exe`)** rodando na **Bandeja do Sistema (System Tray)**.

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
├── docs/
│   ├── protocol.md            # Especificação USB HID do teclado Pichau Virgo Pro
│   └── mouse_protocol.md      # Especificação USB HID do mouse AJAZZ AJ139 V2 MC
├── src/
│   ├── main.rs                # Entry point (GUI e modo CLI --probe multi-dispositivo)
│   ├── protocol.rs            # Protocolo HID do teclado (Hall, DKS/MT/TGL/SOCD/RS, telemetria)
│   ├── hid_driver.rs          # Driver USB HID do teclado via hidapi
│   ├── mouse_protocol.rs      # Protocolo HID do mouse AJAZZ AJ139 V2 MC (DPI, Sensor, Botões)
│   ├── mouse_driver.rs        # Driver USB HID do mouse via hidapi
│   ├── audio_engine.rs        # Motor Windows Core Audio / WASAPI (L80, AGC, VU, Mixer por App)
│   ├── input_lab.rs           # Osciloscópio Hall e Counter-Strafe Trainer
│   ├── layout.rs              # Mapa físico 65% ANSI do Virgo Pro
│   ├── profiles.rs            # Perfis unificados JSON (Teclado + Mouse + Áudio) e Auto-Switch
│   ├── tray.rs                # Ícone e menu na bandeja do sistema
│   ├── window_monitor.rs      # Monitoramento da janela ativa (Win32)
│   └── app/
│       ├── mod.rs             # Estado principal, barra lateral multi-dispositivo e loop eframe
│       ├── theme.rs           # Design tokens e componentes UI
│       ├── worker.rs          # Thread dedicada de I/O HID (Teclado+Mouse), WASAPI e Auto-Switch
│       ├── keyboard.rs        # Canvas 3D interativo do teclado 65%
│       ├── switch_viz.rs      # Visualizador animado em corte do switch magnético Hall
│       └── tabs/              # Abas (magnetic, socd, input_lab, lighting, mouse, audio, profiles, system)
├── Cargo.toml
└── LICENSE
```

## Documentação do Protocolo

Veja a especificação completa do protocolo USB HID decodificado em [`docs/protocol.md`](docs/protocol.md).

## Aviso

Este é um projeto comunitário independente, sem afiliação oficial com a Pichau. Comandos de bootloader/DFU (`0xB0`–`0xB7`) são intencionalmente omitidos dos caminhos de escrita para evitar risco de danos ao firmware.

## Licença

Distribuído sob a licença [MIT](LICENSE).
