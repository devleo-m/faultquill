# FaultQuill v1.0.0 — release acceptance

Version: 1.0.0
Status: PENDING
Maintainer: devleo-m
Acceptance date: PENDING
Tested candidate commit: PENDING
Ubuntu environment: PENDING
Manual QA evidence: PENDING
Performance evidence: PENDING
Third-party review: PENDING

O fundador confirmou que testou o aplicativo e que está funcionando e solicitou a publicação da versão 1.0.0. A PR #37 passou no CI da PR e da development; a preparação 1.0.0 foi integrada pelas PRs #38 e #39. Isso registra a confirmação funcional, sem atribuir resultados específicos de instalação, desempenho, licenças ou compatibilidade a um candidato ainda não identificado.

O workflow pode gerar um rascunho não publicado antes do aceite, para permitir a instalação e revisão dos seus artefatos exatos. Marcar APPROVED somente após cada item ter evidência real. Registrar detalhes em docs/QA-UBUNTU.md ou referência local sanitizada. Não commitar dados pessoais ou capturas com segredos. Um segundo compositor é opcional se indisponível; marcar explicitamente NOT TESTED. O ambiente Ubuntu alvo precisa passar. Se uma meta de desempenho falhar, registrar investigação e decisão explícita do mantenedor.

- [ ] CI do candidato passa todos os gates, testes e verificação do conteúdo/dependências do Debian, incluindo libreoffice-writer.
- [ ] Ubuntu alvo passa abertura pelo menu, widget, hover, captura nativa repetida, marcações, cancelamento, foco e reinício.
- [ ] Uso real com navegador e aplicativo desktop: PDF, ODT e ZIP contêm as mesmas observações e imagens; revisão visual no Writer e leitor PDF concluída.
- [ ] Rascunho e contagem preservados ao cancelar o seletor ou falhar a conversão; sucesso encerra o relatório somente após publicação completa dos três arquivos.
- [ ] Instalação, remoção e reinstalação preservam dados; ícone e inicialização automática no login verificados no candidato.
- [ ] CPU/RSS reais e mediana/p95 de captura e salvamento registrados, com método, carga e limitações.
- [ ] Titular MIT confirmado; inventário, textos e obrigações de licenças/redistribuição revisados e cumpridos.
- [ ] Mantenedor aprova promoção estável e confirma ausência de defeitos que bloqueiem a release.

Após preencher, alterar Status para APPROVED, commitar e revisar via development. O workflow informa o estado do aceite ao criar o rascunho; a publicação manual continua condicionada à aprovação registrada. Revisar mudanças posteriores ao candidato e repetir testes relevantes. Não criar tag antes de CI verde em master. Não publicar o rascunho enquanto o aceite estiver pendente.
