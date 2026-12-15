# Instalação — FaultQuill 1.0.0

## Ubuntu amd64

Obtenha `FaultQuill_1.0.0_amd64.deb`, `FaultQuill_1.0.0_notices.tar.gz`, `LICENSE` e `SHA256SUMS` da mesma release oficial. Na pasta dos arquivos:

```bash
sha256sum -c SHA256SUMS
sudo apt install ./FaultQuill_1.0.0_amd64.deb
```

Checksums verificam integridade; a origem da release também precisa ser confiável. O apt instala as dependências declaradas, incluindo `libreoffice-writer` para converter ODT em PDF. A instalação pode precisar de rede para obter pacotes; o uso do aplicativo é local.

Abra FaultQuill no menu do Ubuntu, sem sudo. Um widget flutuante aparece na lateral do monitor; passe o ponteiro para abrir o menu. Na primeira execução de `/usr/bin/faultquill`, o aplicativo registra a inicialização automática no login do usuário. Builds de desenvolvimento não fazem esse registro. O usuário pode gerenciar a entrada nas configurações de aplicativos de inicialização do Ubuntu.

Inicie um relatório, adicione capturas com marcação ou texto e finalize escolhendo uma pasta. A pasta `Relatorio_<timestamp UTC>` contém PDF, ODT e ZIP. Se a conversão falhar, o rascunho permanece ativo; confira a instalação do Writer e a mensagem de erro. Cancelar o seletor também mantém o rascunho.

## Limitações

O destino deve permitir hard links e publicação atômica de pastas; prefira disco local compatível. Captura, foco, escala, múltiplos monitores e fullscreen dependem do servidor gráfico e compositor. Wayland puro e ambientes não registrados em [QA-UBUNTU.md](QA-UBUNTU.md) precisam de validação específica.

## Remoção e reinstalação

```bash
sudo apt remove fault-quill
```

Faça backup dos relatórios e dados do usuário antes de remover ou reinstalar. Confira a entrada de inicialização automática e remova-a nas configurações do Ubuntu se necessário. Valide a preservação de dados no ambiente alvo; não apague dados internos para solucionar falhas sem backup. O processo de publicação e a aceitação do instalador estão em [RELEASE.md](RELEASE.md).
