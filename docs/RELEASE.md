# FaultQuill 1.0.0 — release Ubuntu amd64

O desenvolvimento funcional do MVP está encerrado. O fundador confirmou o uso funcional; a publicação estável exige o registro formal do candidato. O mantenedor controla instalação, branches, tags e publicação. Sem publicação ou atualização automática.

## 1. Aceitação do candidato

Use o Node de `.node-version` e execute os quality gates do projeto. Siga [QA Ubuntu](QA-UBUNTU.md), registre o ambiente, os resultados e as medições reais. Construa e valide o instalador:

```bash
cargo build --manifest-path tools/qa/Cargo.toml --release --locked
pnpm tauri build --bundles deb
tools/qa/target/release/fq-release verify-deb src-tauri/target/release/bundle/deb/FaultQuill_1.0.0_amd64.deb 1.0.0
```

O verificador exige as dependências existentes e `libreoffice-writer`. Valide a conversão real com Writer instalado:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked export_bundle::tests::real_libreoffice_conversion -- --ignored --exact
```

Prepare os assets em um diretório novo:

```bash
tools/qa/target/release/fq-release stage-release 1.0.0 /tmp/fq-release-candidate-1.0.0
```

O staging requer as dependências frontend instaladas e o pacote construído. Inspecione inventário e textos de licenças no arquivo de notices; registre a revisão e resolva obrigações antes de distribuir. Preencha [aceitação](RELEASE-ACCEPTANCE.md); marque APPROVED apenas com evidências completas. Não invente medições ou aprovação. Alterações funcionais posteriores exigem repetir os testes relevantes.

## 2. Promoção e tag

Mantenha o fluxo existente por development e revisão para master. Exija CI verde, registros de QA revisados e aprovação antes do merge estável. Confirme o CI de master e crie manualmente uma tag anotada `v1.0.0` no commit aceito. Tag, Cargo, package.json, configuração Tauri e pacote Debian devem concordar. Nunca mova ou reutilize uma tag publicada.

O workflow existente valida a tag, ancestralidade em master e aceitação explícita; reutiliza o CI e transfere os artefatos verificados ao job com permissão de escrita. Esse job cria somente um GitHub Release em rascunho, sem sobrescrever release existente. Em falha, inspecione logs e o rascunho antes de repetir. Artefatos de CI expiram após 14 dias; os assets da release são separados.

## 3. Verificação e instalação

Baixe `FaultQuill_1.0.0_amd64.deb`, `FaultQuill_1.0.0_notices.tar.gz`, `LICENSE` e `SHA256SUMS` da mesma origem confiável. Execute `sha256sum -c SHA256SUMS`. Checksums não autenticam a origem por si só.

Siga [INSTALL.md](INSTALL.md) para instalar, abrir pelo menu e conferir o autostart no login. Teste o artefato exato do rascunho: widget, hover, captura nativa e marcação, texto e exportação PDF/ODT/ZIP. Confira os documentos e as mesmas imagens nos três formatos. Compartilhe a pasta exportada; dados internos de rascunho e recuperação não fazem parte da entrega.

## 4. Publicação manual

Revise assets, versão, checksums, notices, limitações gráficas, instalação e aprovação formal. Publique manualmente pelo GitHub Releases somente após aceite. Registre URL e SHA-256 do instalador no registro de aceitação ou documentação subsequente. Correções após publicação exigem nova versão e tag; não substitua silenciosamente os assets distribuídos.
