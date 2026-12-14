# Exportação ZIP — FaultQuill

## Formato do arquivo

```
relatorio_<unix>.zip
├── relatorio.md
└── imagens/
    ├── 001.png
    └── 002.png
```

- **Markdown UTF-8** com título, data UTC, e observações em ordem cronológica.
- Título vazio recebe `Item N`. Imagens numeradas sequencialmente pela ordem das imagens no rascunho.
- Caminhos relativos fixos: `![Evidência](./imagens/001.png)`.
- Relatório sem imagens contém somente `relatorio.md`. Relatório vazio é exportável.
- **Compressão ZIP Stored** (sem recompressão): PNG já é comprimido; Stored reduz dependências e tempo de exportação. O ZIP produzido é válido com CRC e diretório central conforme a especificação ZIP.

## Limites

- Imagens individuais: até 32 MiB por PNG (limite existente `MAX_PNG`).
- Itens por relatório: até 9.999 (limite existente `MAX_ITEMS`).
- Somente arquivos referenciados pelo rascunho entram no ZIP; nenhum caminho relativo arbitrário, symlink ou arquivo especial é aceito.

## Comportamento em sucesso

1. Usuário clica em **Finalizar** no menu.
2. Seletor nativo de arquivo abre com filtro `.zip` e nome sugerido `relatorio_<unix>.zip`.
3. Usuário escolhe destino e confirma.
4. FaultQuill valida o destino, cria arquivo temporário privado (`.faultquill-UUID.zip.part`) no mesmo diretório, escreve e verifica o ZIP, publica via `hard_link` atômico, e encerra o rascunho.
5. Widget retorna ao estado ocioso. Novo relatório pode ser iniciado.

## Comportamento em cancelamento

- Usuário fecha o seletor sem confirmar: `save_report` retorna `false`, rascunho permanece ativo, contador inalterado.

## Comportamento em falha

- **Destino com extensão errada**: erro com mensagem clara; rascunho ativo.
- **Arquivo já existe** (incluindo symlink): erro "O arquivo já existe. Escolha outro nome"; rascunho ativo. Nenhum arquivo do usuário é sobrescrito.
- **Destino dentro dos dados internos do FaultQuill**: recusado; rascunho ativo.
- **Diretório sem suporte a hard link** (ex.: partição diferente): recusado; use um diretório local no mesmo sistema de arquivos. Rascunho permanece intacto.
- **Imagem ausente ou inválida**: erro antes de publicar qualquer arquivo; rascunho intacto.
- **Falha de escrita ou verificação**: temporário removido; nenhum arquivo final criado; rascunho intacto.
- **Falha de fsync após publicação**: ZIP criado com aviso de falta de garantia de durabilidade; rascunho preservado para nova tentativa com outro nome. O ZIP do usuário nunca é removido para rollback.

## Garantia de não-sobrescrita

A publicação usa `fs::hard_link`, que falha atomicamente se o destino já existir (incluindo symlinks), mesmo em condições de corrida. Nunca grava diretamente no caminho final.

## ZIP Stored

A dependência `zip = { version = "=9.9.0", default-features = false }` é usada sem features adicionais de compressão. `CompressionMethod::Stored` armazena os arquivos sem recomprimir, o que é correto para PNGs (que já usam compressão interna) e reduz o tempo de exportação.

## Lock de instância

`Store::open` cria e bloqueia exclusivamente `.faultquill.lock` no diretório de dados com `File::try_lock` (Unix `flock`). Isso impede que duas instâncias do mesmo usuário operem no mesmo `data_dir` simultaneamente. O lock é liberado quando o processo encerra. O arquivo de lock nunca é removido durante a execução.

## Janela de falha entre publicação e encerramento

Após `fs::hard_link` publicar o ZIP e antes de `store.complete_export()` renomear o manifesto, uma queda de energia pode deixar o ZIP completo no destino e o rascunho ainda ativo. Nesse caso:
- O ZIP está dívido e completo no destino escolhido.
- O FaultQuill recuperará o rascunho normalmente ao reiniciar.
- Uma nova exportação com outro nome é possível.
- O FaultQuill não promete exactly-once diante de queda de energia entre dois sistemas de arquivos.

## Arquivos temporários

O temporário `.faultquill-UUID.zip.part` é criado no mesmo diretório do destino com modo `0o600`. Em caso de erro tratável, é removido automaticamente pelo guard RAII. Após SIGKILL, pode restar um `.zip.part` privado; ele não é removido por varredura automática e pode ser apagado manualmente.

## O que não é alterado

- Arquivos `.md` ou pastas `_evidencias` de exportações anteriores não são criados nem removidos.
- Rascunhos `.recovery-*` existentes são preservados.
- Imagens do rascunho só são removidas após `complete_export` confirmar o manifesto encerrado.
