# Zap Sender

App desktop (Rust + egui) para enviar uma mensagem personalizada do WhatsApp para listas pequenas de números, com fila espaçada, histórico e opt-out.

> Desenvolvido por Bruno de Oliveira Lira com suporte de IA (OpenCode), em 27/11/2026.

> Aviso: usa o motor não oficial `whatsapp-rust`. Pode violar os termos do WhatsApp e levar ao banimento do número. Use um chip secundário, mensagens curtas e intervalos longos.

## Requisitos

- Rust 1.100+ (`rustup` em `~/.cargo`).
- Linux com desktop (testado em Pop!_OS 24.04, COSMIC/Wayland).

## Rodar

```bash
cd "/home/brunodeoliveiralira/Documentos/Projects/Apps/Zap sender app"
export PATH="$HOME/.cargo/bin:$PATH"
cargo test
cargo run
```

Na primeira abertura, use **Conexão** para vincular o WhatsApp por código. Nas aberturas seguintes a sessão salva reconecta sozinha.

## Como usar

1. **Contatos** — cole um número por linha (`Nome, 5561999999999`) ou importe `.csv`/`.txt`. Use **Validar no WhatsApp** para descartar números sem conta. Cadastre em **Opt-out** quem pediu para sair.
2. **Configurações** — ajuste intervalo mínimo/máximo (padrão 30–90 s) e limite diário (padrão 30, máximo 50). O limite considera os envios do próprio dia, mesmo após fechar o app.
3. **Mensagem** — em **Disparo**, escreva o texto com `{{nome}}` ou `{{primeiro_nome}}` e confira a prévia.
4. **Disparo** — clique em **Revisar e disparar**, confirme e acompanhe **Fila de envio**. Dá para pausar, retomar e cancelar; o teste rápido fica bloqueado enquanto a fila roda.
5. **Histórico** — veja campanhas e o resultado por contato, com detalhe no hover. **Exportar CSV** gera um arquivo com todos os registros.

O motor resolve cada número para o JID real antes de enviar (no Brasil, `5561982891277` → `556182891277@s.whatsapp.net`); enviar para o número digitado pode retornar um id sem entregar a mensagem.

## Dados

Tudo fica local em `~/.local/share/zap-sender/`, com permissão `700`:

| Arquivo | Conteúdo |
| --- | --- |
| `whatsapp.db` | sessão do WhatsApp (credenciais) |
| `zap.db` | campanhas, mensagens e opt-outs |

Os bancos e o `target/` estão fora do Git (ver `.gitignore`).

## Empacotamento

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release
./packaging/install.sh
```

O script instala o binário em `~/.local/bin/zap-sender`, o ícone em `~/.local/share/icons/hicolor/256x256/apps/` e o launcher `zap-sender.desktop` em `~/.local/share/applications/`. Para remover, apague esses três arquivos.

## Limitações

- Envios em lote pequenos (até 50 por dia); sem agendamento nem respostas automáticas.
- Sem confirmação de leitura: o `id` devolvido pelo servidor é aceite, não prova de entrega.
- O cancelamento pause entre envios; uma mensagem já enviada não é desfeita.
