# FaultQuill 1.0.0 — QA Ubuntu

O fundador informou que testou o aplicativo e confirmou seu funcionamento. Os resultados específicos do candidato de distribuição continuam pendentes de registro abaixo. Não substituir medições ausentes por estimativas. Usar dados sintéticos e diretório de saída fora do repositório; fazer backup dos dados reais antes de instalar.

## Ambiente

Registrar versão Ubuntu, arquitetura, desktop, servidor de display, resoluções/escalas e quantidade de monitores, versões Rust/Node/pnpm/LibreOffice, commit e SHA-256 do instalador. Registrar X11, XWayland e Wayland puro separadamente; ambientes indisponíveis ficam NOT TESTED. Captura, foco, ancoragem, escala e sobreposição em fullscreen dependem do compositor e de permissões. Não deduzir compatibilidade universal do teste em uma máquina.

## Instalação e fluxo atual

Seguir [INSTALL.md](INSTALL.md), instalar o `.deb` 1.0.0 e abrir pelo menu sem sudo. Registrar PASS/FAIL/NOT TESTED e evidência para cada item:

- Widget flutuante na lateral; hover abre o menu e atravessar o espaço até o painel mantém o menu aberto. Sair da região, blur e Esc fecham o menu.
- Menu inativo: Iniciar relatório e Sair. Menu ativo: Print, Escrever e Finalizar.
- Escrever: título/texto com acentos e quebras de linha, salvar, cancelar e preservar conteúdo ao alternar aplicativos.
- Captura nativa Rust/XCap em navegador e aplicativo desktop: seleção, marcação vermelha, desfazer, confirmação e prévia correta. Widget ausente da imagem salva.
- Cancelar captura com Esc/botão e fechar overlay; repetir capturas sem overlay órfão ou widget invisível.
- Reiniciar com relatório ativo e conferir contagem e itens persistidos.
- Finalizar abre um seletor de pasta; cancelamento mantém o relatório ativo. Testar destino com espaços e acentos.
- Sucesso cria uma pasta com Relatorio.pdf, Relatorio.odt e Relatorio.zip; mensagem confirma os três formatos. Conferir Markdown/imagens do ZIP, ODT no Writer e PDF no leitor: mesmas observações e imagens, proporção, paginação e acentos.
- Converter com Writer já aberto sem afetar os documentos do usuário; testar relatório vazio, texto longo e imagens altas/largas.
- Falha de conversão/destino mantém rascunho e não apresenta sucesso parcial nem sobrescreve pasta existente. Usar ambiente de teste para simular falhas.
- Conferir foco, escala e fullscreen no ambiente alvo sem inferir resultado em outros compositores.
- Confirmar inicialização automática no próximo login, instalação/remoção/reinstalação e preservação dos dados.

## Desempenho

Usar build release instalado, estabilizar por 30 segundos e identificar o PID com `pgrep -a -x faultquill`. Construir a ferramenta QA e medir em repouso sem relatório e com relatório ativo:

```bash
cargo build --manifest-path tools/qa/Cargo.toml --release --locked
tools/qa/target/release/fq-qa measure-idle PID --seconds 30 --interval 1 > /tmp/fq-idle.json
```

Registrar CPU de um núcleo e RSS agregado da árvore de processos. Páginas compartilhadas podem ser contadas mais de uma vez; conferir `all_process_sets_stable` e repetir se falso. Medir conversão separadamente, identificando o custo do LibreOffice.

Coletar ao menos 20 tentativas comparáveis com até 50 itens e evidências representativas. Captura: confirmação da imagem até formulário habilitado. Salvamento: clique em Salvar até contagem atualizada. Excluir o tempo humano de marcação e registrar método/incerteza, tentativas falhas e carga. A coluna histórica `save_to_report_ms` da ferramenta representa aqui esse intervalo de salvamento do item; exportação final é medida separadamente.

```bash
tools/qa/target/release/fq-qa summarize-latency /tmp/fq-latency.csv
```

O CSV usa `capture_to_form_ms,save_to_report_ms`. Registrar mediana e p95. CPU ociosa desprezível e p95 abaixo de 500 ms para captura/salvamento são metas, não resultados garantidos. Registrar duração da exportação tripla e reinício com 1, 10 e 50 itens. Não modificar validações para atingir uma meta.

## Evidências do candidato

| Verificação | Resultado registrado | Evidência |
| --- | --- | --- |
| Funcionamento geral informado pelo fundador | Confirmado pelo fundador | Relato na solicitação FQM-006; candidato/ambiente específicos não registrados |
| Ambiente e SHA-256 do candidato 1.0.0 | PENDING | |
| Instalação, remoção, reinstalação e autostart | NOT TESTED | |
| Checklist manual do candidato acima | NOT TESTED | |
| X11 / XWayland / Wayland puro, escalas e fullscreen | NOT TESTED | Registrar separadamente |
| Revisão visual PDF/ODT/ZIP do candidato | NOT TESTED | |
| CPU/RSS em repouso | NOT MEASURED | |
| Captura e salvamento mediana/p95 | NOT MEASURED | |
| Exportação e reinício com 1/10/50 itens | NOT MEASURED | |
| Aceitação formal da release | PENDING | Ver RELEASE-ACCEPTANCE.md |
