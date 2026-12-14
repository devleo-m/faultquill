# FaultQuill — Design System Obsidian

## Princípio

Uma ferramenta nativa de produtividade, discreta e precisa. Nenhum dashboard ou janela principal de gerenciamento. A única superfície ampla prevista é a captura temporária. O CSS é o único design system; não há biblioteca UI externa.

## Tokens

| Token | Valor | Uso |
|---|---|---|
| bg | #18171C | Campos e fundo |
| panel | #24222B | Widget, menu, formulário |
| surface | #35313F | Hover e superfícies secundárias |
| accent | #A78BFA | Ação principal e relatório ativo |
| text | #F5F3FA | Texto principal |
| muted | #A29DAD | Texto auxiliar e ícones secundários |
| border | #514B5C | Separadores e contornos |
| danger | #F87171 | Erros e ações destrutivas |
| success | #4ADE80 | Confirmação |
| annotation | #FF0000 | Retângulos gravados no PNG |

Usar os tokens de `src/styles.css`, não criar cores arbitrárias por componente. Cores auxiliares de hover, contraste e erro também estão centralizadas nesse arquivo.

Fonte system-ui, sem downloads. Texto principal 13 px; auxiliar 12 px; títulos 14 px/600. Espaçamentos 4, 8, 12, 16 e 20 px. Bordas 1 px. Raios 8 px para controles e 12 px para painéis. Ícones lineares 16 px/1,8 unidades de traço, SVG local; sem emojis. Marca oficial transparente de 28 px no botão visual de 48 px. Sombras discretas. Nenhum gradiente, blur ou animação permanente.

## Estados

- Ocioso: símbolo reconhecível sem transparência excessiva.
- Hover: mudança de superfície/contorno em 120 ms; no comportamento final, não abre menu.
- Pressionado: escala visual 0,96 em 80 ms, sem movimentar a janela nativa.
- Relatório ativo: borda roxa estática e contador discreto quando houver itens; o contador visual é limitado a 999+ sem alterar a contagem armazenada.
- Foco de teclado: contorno visível, não depende da cor do hover.
- Indisponível: contraste reduzido e ação bloqueada pela lógica existente.
- Menu/formulário: entrada suave de 150 ms. Saída de 100 ms planejada para a etapa B/D; não criar temporizadores para a aparência nesta etapa.
- Notificação: entrada em 180 ms, ícone SVG e texto; erro tem role alert, sucesso tem role status.
- prefers-reduced-motion: desativar as animações e transições decorativas.

## Fluxo aprovado para o produto final

1. Abrir: somente botão flutuante, lateral direita, margem de 16 px, centro vertical. Restaurar relatório ativo automaticamente.
2. Clique: menu compacto à esquerda, sem mover o botão. Sem relatório: Iniciar relatório/Sair. Com relatório: Print/Escrever/Finalizar. Fechar por clique fora ou Esc.
3. Print: ocultar widget; capturar o monitor; mostrar a imagem congelada ocupando toda a tela com escala correta. Abrir direto na marcação vermelha, sem seleção de recorte nem zoom automático; toolbar sobreposta com desfazer e limpar marcações. Confirmar salva a tela inteira, com ou sem marcações.
4. Formulário: título, texto e prévia quando existir; Salvar/Cancelar. Retornar ao widget.
5. Finalizar: diálogo nativo para nome/destino; ZIP contendo Markdown e PNGs; mensagem discreta de sucesso.

## Fases e status

FQM-001: PR #26 integrada, CI verde, captura e marcação relatadas pelo fundador; tamanho de captura não aceito.
FQM-002-A: PR #27 integrada; tokens e identidade visual.
FQM-002-B: PR #29 integrada; backend X11/XWayland e ancoragem. Testado pelo fundador no Ubuntu/GNOME com XWayland. Wayland puro NOT TESTED.
FQM-002-C: PR #30 integrada; overlay dedicado em tela cheia, escala, recorte, marcação, restauração do widget. Captura em tela cheia relatada pelo fundador. Outros compositores NOT TESTED.
FQM-002-D: Implementado. Formulário único (`ObservationForm`), notificação dimensionada (`fq-notice`), menu sem Descartar, guard de concorrência `run`/`lock`. Erros preservam dados e permitem retry. Overlay corrige `handleCancel` (busy=true na falha) e elimina inline styles. Manifesto `build.rs` corrigido. Gates CI verdes: 62 testes frontend, 26 Rust, .deb 4,80 MiB. QA manual pendente pelo fundador.
FQM-003: exportação ZIP planejada. Markdown já funciona; ZIP não implementado.
FQM-004: instalação e uso real planejados.

## Painel único de observação

- `ObservationForm` renderiza título, texto e prévia (quando existir); Salvar/Cancelar/Fechar.
- Imagem sem texto é permitida; PNG original preservado sem transformação.
- Erro de save mantém formulário e permite nova tentativa.
- Cancelar fecha o formulário sem salvar; relatório permanece ativo.

## Notificação (`fq-notice`)

- Sucesso: 324×112, role="status", desaparece automaticamente após 2500 ms.
- Erro: 324×200 (máx 184 px visível, scroll), role="alert", permanece até dispensar.
- Sem emojis. Ícone SVG + texto. Botão Dispensar disponível quando app inicializado.
- Erro de inicialização: sem Dispensar; apenas Tentar novamente enquanto `ready=false`.
- Esc fecha menu e notificação quando `ready=true`; ignorado em erro de inicialização.
- Blur fecha somente menu, nunca formulário nem overlay.

## Limitações residuais de posicionamento

A âncora centraliza a janela nativa. Menus mais altos que o botão deslocam Y do botão; não testado em Wayland puro. Não prometer posição exata em compositor não testado.

Não confundir protótipo aprovado, código implementado, testes automatizados e aceitação manual. Nunca inventar resultados.
