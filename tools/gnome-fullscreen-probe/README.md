# FaultQuill — teste isolado de sobreposição GNOME

Este diretório contém uma extensão de diagnóstico, não a interface de produção. Ela não acessa relatórios, não executa o FaultQuill e não modifica janelas de outros aplicativos. O objetivo é provar que um ator de `Main.layoutManager.addTopChrome` com `trackFullscreen: false` continua visível sobre aplicativos em tela cheia real no Ubuntu do fundador. O marcador verde `FQ` permite distinguir o teste do aplicativo real.

## Teste manual no Ubuntu/GNOME

1. Termine operações do FaultQuill e feche-o normalmente. Não teste capturas com o marcador de diagnóstico ativo. Execute `gnome-shell --version` e `printf '%s\n' "$XDG_SESSION_TYPE" "$XDG_CURRENT_DESKTOP"`; registre os resultados. O código usa ES Modules do GNOME 45+; os majors listados no metadata são candidatos de teste local, não certificações de compatibilidade. Não desative a validação de versão das extensões.
2. No diretório raiz do repositório, como usuário normal, execute:

```bash
probe="$PWD/tools/gnome-fullscreen-probe/faultquill-probe@faultquill.local"
work=$(mktemp -d)
gnome-extensions pack --out-dir="$work" "$probe"
gnome-extensions install "$work/faultquill-probe@faultquill.local.shell-extension.zip"
gnome-extensions enable faultquill-probe@faultquill.local
```

Se o Shell não reconhecer uma extensão recém-instalada, faça logout/login depois de salvar o trabalho; execute somente o comando `enable` novamente. Em caso de extensão de teste já instalada, desabilite e desinstale essa UUID antes de repetir. Não reinicie GNOME Shell à força no Wayland, não use sudo. Se o FaultQuill iniciar automaticamente após login, encerre-o normalmente antes do teste. Confira `gnome-extensions info faultquill-probe@faultquill.local`.

3. Abra um navegador maximizado e depois F11 (tela cheia real). Teste vídeo em fullscreen, VS Code em F11, alternância de workspace e retorno do fullscreen. O marcador deve permanecer a 4 px lógicos da borda direita, verticalmente centralizado. Passe o mouse sobre o marcador e mova-o para o menu: deve aparecer `Overlay GNOME OK`; sair da região deve fechar o menu após aproximadamente 250 ms. Cliques fora das duas superfícies devem continuar chegando ao aplicativo testado. O foco do aplicativo não deve mudar por hover. Bloqueio de sessão e visão geral não fazem parte do requisito de sobreposição.
4. Desabilite e desinstale após o teste:

```bash
gnome-extensions disable faultquill-probe@faultquill.local
gnome-extensions uninstall faultquill-probe@faultquill.local
```

O marcador não deve permanecer na tela. Se a desinstalação exigir novo login, salve o trabalho primeiro. Registre PASS/FAIL por cenário e eventual erro em `gnome-extensions info`. Não marque o widget de produção como corrigido em fullscreen apenas porque o marcador passou. Se a prova funcionar, a integração do widget/menu reais à camada do GNOME será a próxima tarefa, com ocultação coordenada durante capturas e fallback Tauri. Se falhar, não altere Mutter nem force o foco; entregue evidências do cenário.
