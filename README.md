# ARA 710 · Migrador de Framework

![Demonstração da ponte de andaimes](assets/demo.gif)

<img src="assets/logo.svg" width="96" alt="Logo do ARA 710: ponte de andaimes com pranchas numeradas sobre o rio">

**Uma major por prancha, sem pular o rio.**

Upgrades de framework em passos seguros: o ARA 710 lê o `package.json` do
projeto, detecta o framework principal, compara a versão atual com a
versão-alvo (semver de verdade) e monta a travessia — um passo ordenado por
major, cada um com risco, esforço estimado, quebras conhecidas, codemods e
checklist. E ainda escaneia o código-fonte atrás das APIs depreciadas que
vão quebrar no caminho.

Tudo **local e privado**: Rust só com a biblioteca padrão (nenhuma crate
externa), servidor só em `127.0.0.1:7100`, sem rede, sem contas, sem
telemetria. Seu `package.json` e seu código nunca saem da máquina.

## O que ele faz

- **Parser JSON próprio** (stdlib) para ler o `package.json`, incluindo
  `dependencies`, `devDependencies` e `peerDependencies`.
- **Detecção do framework principal**: Next.js, Nuxt, Angular
  (`@angular/core`), React, Vue, Svelte, Astro, SolidJS, Preact, Ember,
  NestJS e Express. Meta-framework vence a biblioteca-base (Next > React,
  Nuxt > Vue).
- **Semver honesto**: entende ranges do npm (`^17.0.2`, `~3.4.0`,
  `>=16.8.0 <18`, `v15.1.0`, `17.x`, prereleases como `19.0.0-rc.1`) e
  recusa "migrar" para uma versão menor que a atual.
- **Plano por major, sem pular**: tabela de conhecimento embutida para as
  travessias reais — React 15→16→17→18→19, Vue 2→3, Angular 13→19,
  Next 11→15, Svelte 3→5, Nuxt 2→3 — e passo genérico (ler o guia oficial,
  atualizar companheiros, rodar a suíte) para os demais. Cada prancha traz
  risco de 1 a 5, esforço estimado em horas, quebras, codemods e checklist,
  mais uma prancha final para fixar a versão-alvo exata no lockfile.
- **Pacotes companheiros**: detecta quem precisa acompanhar a major
  (`react-dom`, `@types/react`, `vue-router`, `@angular/*`…).
- **Varredura de APIs depreciadas** no código-fonte (`.js`, `.jsx`, `.ts`,
  `.tsx`, `.vue`, `.svelte`, `.html`…), ignorando `node_modules`, `.git`,
  `dist` e afins: conta ocorrências por padrão e por arquivo, com a
  primeira linha de cada achado. Padrões reais por framework, por exemplo
  `ReactDOM.render`, `componentWillMount`, `forwardRef`, `propTypes`
  (React); `new Vue(`, `Vue.set`, `filters:`, `.sync` (Vue);
  `entryComponents`, `*ngIf` (Angular); `export let`, `on:click` (Svelte).

## Exemplo real (a demo)

A demonstração embutida é a loja fictícia **loja-da-esquina**, em React
17.0.2, querendo chegar ao 19.1.0:

```console
$ ./bin/ara710 demo
ARA 710 · Migrador de Framework — travessia de demonstração
Projeto: loja-da-esquina · Framework: React 17.0.2 (range "^17.0.2") → alvo 19.1.0
Companheiros para acompanhar: react-dom ^17.0.2, @types/react ^17.0.62, @types/react-dom ^17.0.20
Travessia: 3 prancha(s) · risco máximo 3/5 · esforço estimado 24 h

Prancha 1 · 17.0.2 → 18.0.0 · risco 3/5 (médio) · ~12 h
  React 17 → 18: createRoot, batching automático e renderização concorrente
  quebra: ReactDOM.render depreciado: use createRoot
  ...
  codemod: types-react-codemod: preset-18
  [ ] migrar o ponto de entrada para createRoot
  ...

Prancha 2 · 18.0.0 → 19.0.0 · risco 3/5 (médio) · ~10 h
  React 18 → 19: ref como prop, Actions e use()
  ...

Prancha 3 · 19.0.0 → 19.1.0 · risco 1/5 (baixo) · ~2 h
  Fixar o alvo exato 19.1.0 e travar no lockfile
  ...

Varredura de APIs depreciadas (react) · 3 arquivo(s) lido(s) · 4 ocorrência(s) em 2 arquivo(s)
  1x ReactDOM.render (removido no React 19)
  1x componentWillMount sem UNSAFE_
  1x componentWillReceiveProps sem UNSAFE_
  1x propTypes removido no React 19
src/Vitrine.jsx — 3 ocorrência(s)
src/main.jsx — 1 ocorrência(s)
```

Resumo da travessia da demo: **React 17.0.2 → 19.1.0 em 3 pranchas, risco
máximo 3/5, esforço estimado de 24 h, 4 ocorrências de APIs depreciadas em
2 dos 3 arquivos** escaneados. Os mesmos arquivos estão em
[`exemplo/`](exemplo/) para você rodar os comandos de verdade.

![Ponte de andaimes da demo](assets/print.png)

## Gráfico risco × esforço

Gerado pelo próprio código (`./bin/ara710 grafico`), determinístico byte a
byte:

![Gráfico de risco e esforço por prancha](assets/grafico.svg)

## Como rodar (CLI)

Requer apenas Rust (`cargo`) — nenhuma crate é baixada.

```console
$ cargo build --release        # ou: make build
$ ./bin/ara710 demo
$ ./bin/ara710 plano exemplo/package.json --alvo 19.1.0
$ ./bin/ara710 plano caminho/do/seu/package.json        # alvo sugerido embutido
$ ./bin/ara710 escanear exemplo/src --framework react
$ ./bin/ara710 escanear src --framework vue
$ ./bin/ara710 grafico assets/grafico.svg
$ ./bin/ara710 serve           # http://127.0.0.1:7100/
$ ./bin/ara710 --version
$ ./bin/ara710 --help
```

Sem `--alvo`, o plano usa a versão-alvo sugerida embutida para o framework
detectado (React 19.1.0, Vue 3.5.13, Angular 19.0.0, Next 15.1.0,
Svelte 5.16.0…). Se o alvo for menor que a versão atual, ele recusa:
isto é um migrador, não uma máquina do tempo.

Atalhos do `Makefile`: `make build`, `make test`, `make demo`,
`make plano`, `make escanear`, `make serve`, `make grafico`,
`make assets`, `make check`, `make clean`.

## Interface web — a ponte de andaimes

`./bin/ara710 serve` sobe a página-objeto em <http://127.0.0.1:7100/>: uma
**ponte de andaimes sobre o rio**, com a margem de cá (versão atual), a
margem de lá (versão-alvo) e as **pranchas numeradas clicáveis** — cada uma
é uma major da travessia. Clicar numa prancha mostra a placa de obra com
quebras, codemods e o checklist daquela major; marcar os itens avança a
barra de progresso da travessia e pinta a prancha de verde. O formulário ao
lado aceita colar outro `package.json` + versão-alvo e remonta a ponte
chamando a API local. HTML/CSS/JS inline, sem CDN e sem fonte externa.

## API JSON local

| Rota | Descrição |
| --- | --- |
| `GET /` | a ponte de andaimes (HTML) |
| `GET /api/health` | `{"ok":true,"servico":"ara710",...,"porta":7100}` |
| `GET /api/demo` | plano da demo + varredura, em JSON |
| `POST /api/plano` | corpo `{"packageJson":"...","alvo":"19.1.0"}` (ou o `package.json` cru) → plano em JSON |

Exemplo:

```console
$ curl -s http://127.0.0.1:7100/api/health
{"ok":true,"servico":"ara710","nome":"Migrador de Framework","versao":"1.0.0","porta":7100}

$ curl -s -X POST http://127.0.0.1:7100/api/plano \
    -H 'Content-Type: application/json' \
    -d '{"packageJson":"{\"name\":\"v\",\"dependencies\":{\"vue\":\"^2.7.0\"}}","alvo":"3.5.13"}'
```

O plano em JSON traz `framework`, `alvo`, `totalPassos`, `riscoMaximo`,
`esforcoTotalHoras`, `companheiros`, `avisos` e `passos[]` com `numero`,
`de`, `para`, `titulo`, `risco`, `esforcoHoras`, `quebras`, `codemods` e
`checklist` (e `varredura`, na demo). Erros voltam como `400 {"erro": "..."}`.

## Testes

```console
$ cargo test     # ou: make test
```

9 testes de integração em [`tests/integracao.rs`](tests/integracao.rs):
semver de ranges, parser JSON próprio, detecção e prioridade de
frameworks, âncoras da demo (3 pranchas, risco 3/5, 24 h, 4 ocorrências),
planos de Vue/Angular/Next, varredura por padrão, gráfico determinístico,
rotas da API (200/400/404/405) e o servidor de verdade numa porta efêmera.

## Estrutura

```
src/
  main.rs      CLI (demo/plano/escanear/grafico/serve)
  nucleo.rs    semver, detecção, tabela de conhecimento, plano, varredura
  json.rs      parser JSON próprio + escape de saída
  exemplo.rs   fixture determinística da demo (loja-da-esquina)
  grafico.rs   grafico.svg risco×esforço, determinístico
  web.rs       servidor HTTP stdlib + ponte de andaimes
tests/integracao.rs
exemplo/       package.json + src/ reais da demo
tools/make_assets.py   gera print.png e demo.gif (PIL, 820×460)
assets/        logo.svg, print.png, demo.gif, grafico.svg
bin/ara710     lançador executável
```

## Privacidade

Ferramenta local e determinística: nenhum dado sai da máquina, o servidor
escuta só em `127.0.0.1`, não há rede externa, contas nem telemetria — e
nenhuma IA na nuvem: o plano vem de uma tabela de conhecimento embutida e
das regras de semver, sempre igual para a mesma entrada.

## Licença

MIT — Copyright (c) 2026 allyxzs. Veja [LICENSE](LICENSE).
