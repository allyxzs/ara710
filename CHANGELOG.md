# Changelog

## 1.0.0 — 2026-12-15

- Lançamento inicial do ARA 710 · Migrador de Framework.
- Leitura de `package.json` com parser JSON próprio (só stdlib do Rust).
- Detecção do framework principal (Next.js, Nuxt, Angular, React, Vue,
  Svelte, Astro, SolidJS, Preact, Ember, NestJS, Express), com
  meta-framework vencendo a biblioteca-base.
- Comparação semver (ranges do npm: `^`, `~`, `>=`, `v`, `x`, prerelease)
  e plano de migração em passos ordenados por major, com tabela de
  conhecimento embutida (React 15→19, Vue 2→3, Angular 13→19,
  Next 11→15, Svelte 3→5, Nuxt 2→3 e genérico para os demais).
- Risco (1–5), esforço estimado, quebras conhecidas, codemods e
  checklist por passo; pacotes companheiros detectados.
- Varredura de código-fonte por APIs depreciadas do framework, com
  ocorrências por padrão e por arquivo (com primeira linha).
- CLI: `demo`, `plano`, `escanear`, `grafico`, `serve`,
  `--version`/`--help`.
- Interface web-objeto: ponte de andaimes sobre o rio, pranchas
  numeradas clicáveis, progresso da travessia e formulário de
  `package.json` + alvo chamando a API local.
- API JSON local: `GET /api/health`, `GET /api/demo`, `POST /api/plano`.
- `grafico.svg` determinístico gerado pelo próprio código; logo, print
  e GIF gerados por `tools/make_assets.py`.
