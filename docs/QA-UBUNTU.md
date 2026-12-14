# FaultQuill — Ubuntu QA

Status: **QA manual pendente pelo fundador**. Registrar evidências reais abaixo; não substituir medições ausentes por estimativas. Usar dados sintéticos, diretório de saída fora do repositório e build de release. Fazer backup de sessões e dados reais antes de instalar. Não commitar capturas com informações pessoais.

## Ambiente

Registrar: versão Ubuntu (`lsb_release -ds`), arquitetura (`uname -m`), desktop (`XDG_CURRENT_DESKTOP`), servidor de display (`echo "$XDG_SESSION_TYPE"`), contagem/resolução/escala de monitores, versão Rust/Node/pnpm, versão e SHA-256 do pacote, espaço em disco. Registrar X11 e Wayland separadamente; se apenas um disponível, marcar o outro NOT TESTED. No Wayland, o comportamento de foco e permissão de captura depende do compositor.

**Nota:** FaultQuill usa captura nativa Rust/XCap — Flameshot não é usado nem necessário.

## Instalação

1. Executar os gates obrigatórios e construir o `.deb`. Inspecionar com `dpkg-deb --info` e `dpkg-deb --contents`. Instalar com `sudo apt install ./FaultQuill_0.1.0_amd64.deb`. Não usar sudo para lançar o aplicativo.
2. Abrir FaultQuill pelo menu de aplicativos. Confirmar botão flutuante na lateral direita. Sem janela adicional.
3. Para abrir durante desenvolvimento: `pnpm tauri dev` (não usa build de release).

## Checklist manual FQM-002-D (registrar PASS/FAIL/NOT TESTED e evidência)

- [ ] Botão aparece na lateral direita, sem janela adicional; relativo ativo restaurado ao reabrir.
- [ ] Abrir/fechar menu 10 vezes; botão permanece no lugar; não abre por hover; clique fora e Esc fecham.
- [ ] Menu inativo: somente Iniciar relatório e Sair. Menu ativo: somente Print, Escrever, Finalizar — sem Descartar.
- [ ] Escrever: digitar título com acentos, Enter no título submete; Enter no textarea insere quebra de linha; Cancelar não salva; Salvar mostra aviso de sucesso e retorna automaticamente em 2500 ms.
- [ ] Print em aplicativo externo: tela inteira, seleção, retângulos, desfazer, confirmar; prévia inteira no formulário; Salvar e confirmar contagem. Widget não aparece no PNG salvo.
- [ ] Print: cancelar com Esc e botão Cancelar; testar Alt+F4 no overlay; repetir 5 vezes. Nenhum overlay órfão ou widget invisível.
- [ ] Formulário preenchido: clicar em outro aplicativo e voltar; conteúdo permanece. Blur não fecha formulário.
- [ ] Finalizar com destino cancelado: relatório continua. Finalizar com destino novo: verificar Markdown e PNGs. ZIP não esperado (FQM-003).
- [ ] Testar resolução/escala do ambiente do fundador. Marcar NOT TESTED se indisponível. Verificar sem clipping de mensagem longa, botões, foco, bordas e contador.
- [ ] Fechar e reabrir com relatório ativo: contagem reaparece.
- [ ] Erro de inicialização (simular com ambiente de teste): aviso visível, Tentar novamente funcional, Iniciar relatório não disponível até recuperar.
- [ ] Notificação de erro: não se oculta automaticamente; botão Dispensar visível; texto não cortado.

## Resultado (completar na máquina do fundador)

| Verificação | Resultado real | Evidência / notas |
| --- | --- | --- |
| Ubuntu, display server, monitores | NOT TESTED | |
| Instalação/desinstalação .deb | NOT TESTED | |
| Fluxo completo FQM-002-D | NOT TESTED | |
| Captura nativa (XCap) em aplicativo externo | NOT TESTED | |
| Overlay sem Flameshot | NOT TESTED | |
| Ancoragem X11/XWayland | NOT TESTED | |
| Ancoragem Wayland puro | NOT TESTED | |
| Aceitação FQM-002-D | PENDENTE | QA manual obrigatório antes de avançar |

## Measurements

Run the installed release app, with the UI idle for 30 seconds first. Get the PID (`pgrep -a -x faultquill`; select the long-running GUI, not a shortcut invocation). Build the QA binary first (`cargo build --manifest-path tools/qa/Cargo.toml --release --locked`) then run `tools/qa/target/release/fq-qa measure-idle PID --seconds 30 --interval 1 > /tmp/fq-idle-visible.json`. Repeat minimized and during a representative active session idle. The tool measures aggregate RSS and one-core CPU percentage for the process tree; shared pages can be double-counted and an independent Flameshot daemon is excluded. Check `all_process_sets_stable`; repeat if false. Record independent daemon consumption separately if relevant. Do not treat summed RSS as unique memory. No idle polling was added; the shortcut worker blocks in recv.

For a session with up to 50 representative findings and approximately 1080p evidence, collect at least 20 comparable capture/save trials. Capture latency: from confirming the annotated capture in Flameshot to seeing the enabled finding form. Save latency: from clicking Save & stay to the committed finding count updating in the UI (the response includes the report write attempt). Verify separately, after each trial, that the report is current; record a report failure as a failed trial, not a successful latency measurement. Use the same timing method consistently. Use a high-frame-rate local recording of a synthetic screen or a monotonic timing method; if using manual stopwatch, record its uncertainty. Do not include time spent selecting or annotating the screenshot. Record rejected/failed trials separately; never silently remove them. Create a CSV outside the repo with header `capture_to_form_ms,save_to_report_ms`, one row per trial, and run `tools/qa/target/release/fq-qa summarize-latency /tmp/fq-latency.csv`. Record median and nearest-rank p95. Existing design goals: negligible idle CPU, capture-to-form and save/report p95 under 500 ms for the representative workload. These are targets, not guarantees. The existing 300 ms pre-capture compositor delay is excluded from capture-to-form timing (it precedes the user's confirmation); note it separately in total experience.

Measure review/reload with 1, 10 and 50 findings and note time and memory. Recovery deliberately validates all canonical sessions and does not skip integrity checks to speed up startup. Only optimize that path if measured problematic; never disable validation to pass a benchmark. Compare before/after preview memory and latency using comparable evidence; there is no claimed benchmark improvement until measured.

## Results (complete on the target workstation)

| Check | Actual result | Evidence / notes |
| --- | --- | --- |
| Ubuntu, display server and monitors | NOT TESTED | |
| Package install/reinstall/remove | NOT TESTED | |
| Global shortcut on X11 | NOT TESTED | |
| Global shortcut on Wayland | NOT TESTED | |
| Real Flameshot cancellation | NOT TESTED | |
| Idle visible/minimized CPU and RSS | NOT MEASURED | |
| Capture-to-form median/p95 | NOT MEASURED | |
| Save-to-report median/p95 | NOT MEASURED | |
| Recovery/review 1/10/50 findings | NOT MEASURED | |
| FQ-008 acceptance | PENDING | All blockers must be resolved before FQ-009 |
