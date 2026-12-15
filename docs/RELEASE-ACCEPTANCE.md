# FaultQuill v1.0.0 — release acceptance

Version: 1.0.0
Status: PENDING
Maintainer: devleo-m
Acceptance date: PENDING
Tested candidate commit: 7580e9e8f00d174527442403ab4be881574934f4
Ubuntu environment: Ubuntu 24.04.5 LTS; x86_64; ubuntu:GNOME; Wayland (ambiente da instalação local, sem inferir cobertura de outros compositores)
Manual QA evidence: Funcionamento geral confirmado pelo fundador na FQM-006; instalação 1.0.0 confirmada pelo log apt fornecido pelo fundador e por dpkg-query. Os demais itens manuais aguardam confirmação específica.
Performance evidence: PENDING
Third-party review: PENDING

O fundador confirmou que testou o aplicativo e que está funcionando. Isso registra a confirmação funcional, sem atribuir resultados específicos de instalação, desempenho, licenças ou compatibilidade a um candidato ainda não identificado.

Marcar APPROVED somente após cada item ter evidência real. Registrar detalhes em docs/QA-UBUNTU.md ou referência local sanitizada. Não commitar dados pessoais ou capturas com segredos. Um segundo compositor é opcional se indisponível; marcar explicitamente NOT TESTED. O ambiente Ubuntu alvo precisa passar. Se uma meta de desempenho falhar, registrar investigação e decisão explícita do mantenedor.

- [x] CI do candidato passa todos os gates, testes e verificação do conteúdo/dependências do Debian, incluindo libreoffice-writer.
- [ ] Ubuntu alvo passa abertura pelo menu, widget, hover, captura nativa repetida, marcações, cancelamento, foco e reinício.
- [ ] Uso real com navegador e aplicativo desktop: PDF, ODT e ZIP contêm as mesmas observações e imagens; revisão visual no Writer e leitor PDF concluída.
- [ ] Rascunho e contagem preservados ao cancelar o seletor ou falhar a conversão; sucesso encerra o relatório somente após publicação completa dos três arquivos.
- [ ] Instalação, remoção e reinstalação preservam dados; ícone e inicialização automática no login verificados no candidato.
- [ ] CPU/RSS reais e mediana/p95 de captura e salvamento registrados, com método, carga e limitações.
- [ ] Titular MIT confirmado; inventário, textos e obrigações de licenças/redistribuição revisados e cumpridos.
- [ ] Mantenedor aprova promoção estável e confirma ausência de defeitos que bloqueiem a release.

Após preencher, alterar Status para APPROVED, commitar e revisar via development. O workflow valida o registro explícito, não a veracidade das evidências. Revisar mudanças posteriores ao candidato e repetir testes relevantes. Não criar tag antes de CI verde em master.

## Evidências verificadas

- CI do commit publicado: https://github.com/devleo-m/faultquill/actions/runs/49432675803 — success.
- Execução de release bloqueada pela aprovação pendente: https://github.com/devleo-m/faultquill/actions/runs/49436798154. A compilação da ferramenta passou; a falha ocorreu em `check-acceptance`.
- Publicação manual existente: https://github.com/devleo-m/faultquill/releases/tag/v1.0.0.
- Downloads públicos de `.deb`, notices e LICENSE conferidos contra o `SHA256SUMS` publicado.
- SHA-256 do instalador publicado: `1683c30b7ff42f29eb9e0ddc202da363129b9f51fd670546b83316b7096fafb7`.
- `dpkg-query` confirmou `fault-quill`, estado `install ok installed`, versão `1.0.0` na máquina do fundador.

A execução histórica usa os arquivos da tag publicada. Corrigir este registro em outro commit não altera aquela execução; não mover a tag nem substituir os assets para tentar mudar seu resultado. Usar o registro completo e revisado na próxima versão.
