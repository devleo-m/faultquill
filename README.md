<div align="center">
  <img src="./assets/brand/faultquill-logo.svg" alt="FaultQuill" width="600" />

  <br/>
  <br/>

  **Capture. Escreva. Exporte.**

  Uma ferramenta desktop flutuante para capturar evidências e gerar relatórios Markdown enquanto você trabalha.

  <br/>

  ![Status](https://img.shields.io/badge/status-active_development-A78BFA?style=flat-square&labelColor=18171C)
  ![Platform](https://img.shields.io/badge/platform-Linux-F5F3FA?style=flat-square&labelColor=35313F)
  ![Stack](https://img.shields.io/badge/stack-Rust_%2B_Tauri_%2B_React-A78BFA?style=flat-square&labelColor=18171C)
  ![License](https://img.shields.io/badge/license-MIT-A78BFA?style=flat-square&labelColor=18171C)

</div>

---

## O que é o FaultQuill?

FaultQuill é um pequeno botão flutuante que fica discretamente na lateral direita do monitor. Enquanto você trabalha em qualquer outro aplicativo, pode clicar nele para registrar prints e anotações que, ao final, se tornam um relatório Markdown pronto para compartilhar com agentes de IA, equipe ou stakeholders.

**Princípio:** Se uma funcionalidade não ajuda diretamente a capturar, escrever ou finalizar um relatório Markdown, ela não pertence ao FaultQuill.

---

## Fluxo

```
Botão flutuante
  → Iniciar relatório
  → [Print | Escrever | Finalizar]
       ↓                  ↓               ↓
  Tela inteira + marcação   Formulário     Salvar Markdown
  Título + Texto      Título + Texto  + evidências
```

1. **Abrir** — aparece somente o botão flutuante (sem janela principal).
2. **Iniciar relatório** — um clique, sem configuração.
3. **Print** — captura o monitor principal inteiro e abre direto na marcação vermelha; confirme a imagem e depois preencha título e texto.
4. **Escrever** — apenas título e texto, sem imagem.
5. **Finalizar** — escolha o nome e o destino do arquivo `.md`. As imagens vão para uma pasta `_evidencias` ao lado do relatório.

---

## Formato do relatório

```markdown
# Relatório de desenvolvimento

Data: 2026-12-13

## 1. Botão não responde

Ao clicar no botão Salvar, nenhuma ação acontece.

![Evidência](./relatorio_1734123456_evidencias/001.png)

## 2. Melhorar alinhamento

O campo de pesquisa precisa ficar alinhado com o botão principal.
```

---

## Instalação (Ubuntu / Debian)

```bash
sudo dpkg -i FaultQuill_0.1.0_amd64.deb
# Dependências: flameshot, xdg-utils
```

---

## Desenvolvimento

```bash
pnpm install
pnpm tauri dev
```

**Quality gates:**

```bash
pnpm typecheck   # TypeScript
pnpm lint        # ESLint
pnpm test        # Vitest
cargo clippy     # Rust
pnpm tauri build # Build + deb
```

---

## Stack

- **Rust** — backend Tauri, persistência, geração de relatório, integração Flameshot
- **Tauri 2** — shell desktop, janela flutuante, diálogos nativos
- **React + TypeScript** — interface do widget flutuante
- **CSS** — sem bibliotecas UI externas

---

## Identidade visual

| Token | Valor |
|---|---|
| Fundo principal | `#18171C` |
| Fundo secundário | `#35313F` |
| Destaque | `#A78BFA` |
| Texto | `#F5F3FA` |
