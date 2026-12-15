# FaultQuill v1.0.0 — release acceptance

Version: 1.0.0
Status: PENDING
Maintainer: PENDING
Acceptance date: PENDING
Tested candidate commit: PENDING
Ubuntu environment: PENDING
Manual QA evidence: PENDING
Performance evidence: PENDING
Third-party review: PENDING

O fundador confirmou que testou o aplicativo e que está funcionando. Isso registra a confirmação funcional, sem atribuir resultados específicos de instalação, desempenho, licenças ou compatibilidade a um candidato ainda não identificado.

Marcar APPROVED somente após cada item ter evidência real. Registrar detalhes em docs/QA-UBUNTU.md ou referência local sanitizada. Não commitar dados pessoais ou capturas com segredos. Um segundo compositor é opcional se indisponível; marcar explicitamente NOT TESTED. O ambiente Ubuntu alvo precisa passar. Se uma meta de desempenho falhar, registrar investigação e decisão explícita do mantenedor.

- [ ] CI do candidato passa todos os gates, testes e verificação do conteúdo/dependências do Debian, incluindo libreoffice-writer.
- [ ] Ubuntu alvo passa abertura pelo menu, widget, hover, captura nativa repetida, marcações, cancelamento, foco e reinício.
- [ ] Uso real com navegador e aplicativo desktop: PDF, ODT e ZIP contêm as mesmas observações e imagens; revisão visual no Writer e leitor PDF concluída.
- [ ] Rascunho e contagem preservados ao cancelar o seletor ou falhar a conversão; sucesso encerra o relatório somente após publicação completa dos três arquivos.
- [ ] Instalação, remoção e reinstalação preservam dados; ícone e inicialização automática no login verificados no candidato.
- [ ] CPU/RSS reais e mediana/p95 de captura e salvamento registrados, com método, carga e limitações.
- [ ] Titular MIT confirmado; inventário, textos e obrigações de licenças/redistribuição revisados e cumpridos.
- [ ] Mantenedor aprova promoção estável e confirma ausência de defeitos que bloqueiem a release.

Após preencher, alterar Status para APPROVED, commitar e revisar via development. O workflow valida o registro explícito, não a veracidade das evidências. Revisar mudanças posteriores ao candidato e repetir testes relevantes. Não criar tag antes de CI verde em master.
