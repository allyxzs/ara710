//! Núcleo do ARA 710 · Migrador de Framework.
//! Lê package.json, detecta o framework principal, compara semver com a
//! versão-alvo, gera um plano de travessia em passos por major (tabela de
//! conhecimento embutida) e escaneia código-fonte por APIs depreciadas.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::json::{self, Valor};

// ---------- Semver ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: String,
}

impl SemVer {
    pub fn nova(major: u64, minor: u64, patch: u64) -> Self {
        SemVer { major, minor, patch, pre: String::new() }
    }
    pub fn texto(&self) -> String {
        if self.pre.is_empty() {
            format!("{}.{}.{}", self.major, self.minor, self.patch)
        } else {
            format!("{}.{}.{}-{}", self.major, self.minor, self.patch, self.pre)
        }
    }
    /// Extrai a primeira versão concreta de um range do npm:
    /// "^17.0.2", "~3.4.0", ">=16 <18", "v15.1.0", "17.x" (x vira 0).
    pub fn de_range(range: &str) -> Option<SemVer> {
        let bytes: Vec<char> = range.chars().collect();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i].is_ascii_digit() {
                // início de um número: tenta ler major[.minor[.patch]]
                let mut partes: Vec<u64> = Vec::new();
                let mut j = i;
                loop {
                    let inicio = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if inicio == j {
                        break;
                    }
                    let n: String = bytes[inicio..j].iter().collect();
                    partes.push(n.parse().ok()?);
                    if j < bytes.len() && bytes[j] == '.' && partes.len() < 3 {
                        // ".x" ou ".*" contam como 0
                        if j + 1 < bytes.len() && matches!(bytes[j + 1], 'x' | 'X' | '*') {
                            partes.push(0);
                            j += 2;
                            break;
                        }
                        j += 1;
                        continue;
                    }
                    break;
                }
                if partes.is_empty() {
                    return None;
                }
                while partes.len() < 3 {
                    partes.push(0);
                }
                let mut pre = String::new();
                if j < bytes.len() && bytes[j] == '-' {
                    let inicio = j + 1;
                    let mut k = inicio;
                    while k < bytes.len()
                        && (bytes[k].is_ascii_alphanumeric() || bytes[k] == '.' || bytes[k] == '-')
                    {
                        k += 1;
                    }
                    pre = bytes[inicio..k].iter().collect();
                }
                return Some(SemVer { major: partes[0], minor: partes[1], patch: partes[2], pre });
            }
            i += 1;
        }
        None
    }
}

impl Ord for SemVer {
    fn cmp(&self, outro: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(outro.major, outro.minor, outro.patch))
            .then_with(|| match (self.pre.is_empty(), outro.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater, // release > prerelease
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&outro.pre),
            })
    }
}
impl PartialOrd for SemVer {
    fn partial_cmp(&self, outro: &Self) -> Option<Ordering> {
        Some(self.cmp(outro))
    }
}

// ---------- package.json ----------

#[derive(Debug, Clone)]
pub struct Dependencia {
    pub nome: String,
    pub range: String,
    pub versao: Option<SemVer>,
    pub dev: bool,
}

#[derive(Debug, Clone)]
pub struct Pacote {
    pub nome: String,
    pub versao: String,
    pub dependencias: Vec<Dependencia>,
}

pub fn ler_package_json(texto: &str) -> Result<Pacote, String> {
    let raiz = json::analisar(texto).map_err(|e| format!("package.json inválido: {}", e))?;
    if raiz.objeto().is_none() {
        return Err("package.json inválido: a raiz não é um objeto".into());
    }
    let nome = raiz.get("name").and_then(|v| v.texto()).unwrap_or("(sem nome)").to_string();
    let versao = raiz.get("version").and_then(|v| v.texto()).unwrap_or("0.0.0").to_string();
    let mut dependencias = Vec::new();
    for (campo, dev) in [("dependencies", false), ("devDependencies", true), ("peerDependencies", false)] {
        if let Some(pares) = raiz.get(campo).and_then(|v| v.objeto()) {
            for (nome_dep, valor) in pares {
                if dependencias.iter().any(|d: &Dependencia| &d.nome == nome_dep) {
                    continue;
                }
                let range = valor.texto().unwrap_or("").to_string();
                dependencias.push(Dependencia {
                    versao: SemVer::de_range(&range),
                    nome: nome_dep.clone(),
                    range,
                    dev,
                });
            }
        }
    }
    dependencias.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(Pacote { nome, versao, dependencias })
}

impl Pacote {
    pub fn dep(&self, nome: &str) -> Option<&Dependencia> {
        self.dependencias.iter().find(|d| d.nome == nome)
    }
}

// ---------- Frameworks conhecidos ----------

#[derive(Debug, Clone)]
pub struct Framework {
    pub id: &'static str,
    pub nome: &'static str,
    pub pacote: &'static str,
    pub range: String,
    pub atual: SemVer,
    /// Versão-alvo sugerida quando o usuário não informa uma.
    pub alvo_sugerido: SemVer,
}

/// Ordem de prioridade: meta-frameworks vencem a biblioteca-base
/// (next > react, nuxt > vue).
const CONHECIDOS: &[(&str, &str, &str, (u64, u64, u64))] = &[
    ("next", "Next.js", "next", (15, 1, 0)),
    ("nuxt", "Nuxt", "nuxt", (3, 15, 0)),
    ("angular", "Angular", "@angular/core", (19, 0, 0)),
    ("react", "React", "react", (19, 1, 0)),
    ("vue", "Vue", "vue", (3, 5, 13)),
    ("svelte", "Svelte", "svelte", (5, 16, 0)),
    ("astro", "Astro", "astro", (5, 1, 0)),
    ("solid", "SolidJS", "solid-js", (1, 9, 0)),
    ("preact", "Preact", "preact", (10, 25, 0)),
    ("ember", "Ember", "ember-source", (6, 1, 0)),
    ("nest", "NestJS", "@nestjs/core", (11, 0, 0)),
    ("express", "Express", "express", (4, 21, 0)),
];

pub fn detectar(pacote: &Pacote) -> Option<Framework> {
    for (id, nome, pkg, alvo) in CONHECIDOS {
        if let Some(dep) = pacote.dep(pkg) {
            if let Some(atual) = &dep.versao {
                return Some(Framework {
                    id,
                    nome,
                    pacote: pkg,
                    range: dep.range.clone(),
                    atual: atual.clone(),
                    alvo_sugerido: SemVer::nova(alvo.0, alvo.1, alvo.2),
                });
            }
        }
    }
    None
}

/// Pacotes companheiros que devem acompanhar a major do framework.
fn companheiros(id: &str) -> &'static [&'static str] {
    match id {
        "react" => &["react-dom", "@types/react", "@types/react-dom", "react-test-renderer"],
        "next" => &["react", "react-dom", "eslint-config-next", "@next/bundle-analyzer"],
        "vue" => &["vue-router", "vuex", "pinia", "@vue/compiler-sfc", "vue-tsc"],
        "nuxt" => &["vue", "vue-router"],
        "angular" => &[
            "@angular/common", "@angular/compiler", "@angular/platform-browser",
            "@angular/router", "@angular/forms", "@angular/cli",
        ],
        "svelte" => &["svelte-check", "svelte-preprocess"],
        _ => &[],
    }
}

// ---------- Plano de migração ----------

#[derive(Debug, Clone)]
pub struct Passo {
    pub numero: usize,
    pub de: SemVer,
    pub para: SemVer,
    pub titulo: String,
    /// 1 (tranquilo) a 5 (travessia com correnteza).
    pub risco: u8,
    pub esforco_horas: u32,
    pub quebras: Vec<String>,
    pub codemods: Vec<String>,
    pub checklist: Vec<String>,
}

impl Passo {
    pub fn risco_rotulo(&self) -> &'static str {
        match self.risco {
            1 => "baixo",
            2 => "baixo-médio",
            3 => "médio",
            4 => "alto",
            _ => "muito alto",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Plano {
    pub projeto: String,
    pub framework: Framework,
    pub alvo: SemVer,
    pub passos: Vec<Passo>,
    pub companheiros_presentes: Vec<String>,
    pub avisos: Vec<String>,
}

impl Plano {
    pub fn risco_maximo(&self) -> u8 {
        self.passos.iter().map(|p| p.risco).max().unwrap_or(0)
    }
    pub fn esforco_total(&self) -> u32 {
        self.passos.iter().map(|p| p.esforco_horas).sum()
    }
}

struct Conhecimento {
    titulo: &'static str,
    risco: u8,
    horas: u32,
    quebras: &'static [&'static str],
    codemods: &'static [&'static str],
    checklist: &'static [&'static str],
}

/// Tabela embutida de travessias conhecidas (framework, major de origem).
fn conhecimento(id: &str, de_major: u64) -> Option<Conhecimento> {
    let c = match (id, de_major) {
        ("react", 15) => Conhecimento {
            titulo: "React 15 → 16: nova arquitetura (Fiber) e PropTypes fora do núcleo",
            risco: 4, horas: 16,
            quebras: &["React.PropTypes removido (use o pacote prop-types)", "createClass removido do núcleo (create-react-class)", "componentes que retornam arrays/strings passam a valer"],
            codemods: &["react-codemod: React-PropTypes-to-prop-types", "react-codemod: create-element-to-jsx"],
            checklist: &["trocar React.PropTypes por prop-types", "rodar a suíte inteira: ordem de lifecycle mudou", "revisar error boundaries novos"],
        },
        ("react", 16) => Conhecimento {
            titulo: "React 16 → 17: ponte sem quebras, nova transformação JSX",
            risco: 2, horas: 4,
            quebras: &["delegação de eventos sai do document para a raiz", "componentWillMount/ReceiveProps/Update só com prefixo UNSAFE_"],
            codemods: &["react-codemod: rename-unsafe-lifecycles"],
            checklist: &["atualizar react e react-dom juntos", "adotar a nova transformação JSX (sem import React)", "conferir listeners presos ao document"],
        },
        ("react", 17) => Conhecimento {
            titulo: "React 17 → 18: createRoot, batching automático e renderização concorrente",
            risco: 3, horas: 12,
            quebras: &["ReactDOM.render depreciado: use createRoot", "StrictMode monta, desmonta e remonta em dev (efeitos rodam 2x)", "batching automático muda a ordem de setState em timeouts/promises", "tipos: children sai de FunctionComponent"],
            codemods: &["types-react-codemod: preset-18", "troca manual ReactDOM.render → createRoot(container).render"],
            checklist: &["migrar o ponto de entrada para createRoot", "auditar useEffect sem cleanup (StrictMode expõe vazamentos)", "atualizar @types/react e @types/react-dom para 18", "testar bibliotecas de UI presas ao React 17"],
        },
        ("react", 18) => Conhecimento {
            titulo: "React 18 → 19: ref como prop, Actions e use()",
            risco: 3, horas: 10,
            quebras: &["forwardRef depreciado: ref vira prop comum", "propTypes e defaultProps removidos de componentes de função", "refs de string removidas", "useFormState vira useActionState (react-dom)"],
            codemods: &["types-react-codemod: preset-19", "react-codemod: replace-reactdom-render (se restou algo)"],
            checklist: &["trocar forwardRef por ref como prop onde for simples", "remover propTypes/defaultProps de funções", "revisar formulários para Actions/useActionState", "atualizar @types/react para 19"],
        },
        ("vue", 2) => Conhecimento {
            titulo: "Vue 2 → 3: createApp, Composition API e fim dos filtros",
            risco: 5, horas: 40,
            quebras: &["new Vue() vira createApp()", "filtros removidos (use métodos/computed)", "Vue.set/Vue.delete removidos (proxy reativo)", ".sync vira v-model:prop", "$listeners fundido em $attrs", "beforeDestroy/destroyed viram beforeUnmount/unmounted"],
            codemods: &["vue-codemod (vuejs/vue-codemod): new-global-api, filters", "@vue/compat como ponte temporária"],
            checklist: &["subir @vue/compat e zerar os avisos um a um", "migrar vue-router 3 → 4 e vuex 3 → pinia/vuex 4", "trocar filtros por funções formatadoras", "revisar mixins e event bus (removido)"],
        },
        ("vue", 3) => Conhecimento {
            titulo: "Vue 3 → 4: travessia futura, revisar APIs depreciadas do 3.x",
            risco: 3, horas: 12,
            quebras: &["confirmar no guia oficial o que saiu do 3.x"],
            codemods: &["vue-codemod quando publicado"],
            checklist: &["zerar avisos de depreciação no console", "atualizar vue-router/pinia na mesma leva"],
        },
        ("angular", 13) => Conhecimento {
            titulo: "Angular 13 → 14: componentes standalone nascem",
            risco: 2, horas: 8,
            quebras: &["entryComponents já não é necessário", "tipos estritos em formulários reativos"],
            codemods: &["ng update @angular/core@14 @angular/cli@14"],
            checklist: &["rodar ng update (migrações automáticas)", "adotar standalone nas telas novas"],
        },
        ("angular", 14) => Conhecimento {
            titulo: "Angular 14 → 15: standalone estável, diretivas de host",
            risco: 2, horas: 8,
            quebras: &["guardas de rota como funções (classes depreciadas)"],
            codemods: &["ng update @angular/core@15 @angular/cli@15", "ng generate @angular/core:standalone"],
            checklist: &["converter rotas para guardas funcionais", "migrar módulos preguiçosos para standalone"],
        },
        ("angular", 15) => Conhecimento {
            titulo: "Angular 15 → 16: signals e esbuild no build",
            risco: 3, horas: 12,
            quebras: &["Node 14 sai do suporte", "ViewChild: consultas precisam de revisão em alguns casos"],
            codemods: &["ng update @angular/core@16 @angular/cli@16"],
            checklist: &["experimentar signals nas telas quentes", "testar o builder esbuild (application builder)"],
        },
        ("angular", 16) => Conhecimento {
            titulo: "Angular 16 → 17: novo control flow @if/@for e SSR renovado",
            risco: 3, horas: 12,
            quebras: &["*ngIf/*ngFor depreciados em favor de @if/@for", "Node 16 sai do suporte"],
            codemods: &["ng update @angular/core@17 @angular/cli@17", "ng generate @angular/core:control-flow"],
            checklist: &["converter templates com o schematic de control flow", "revisar SSR/hydration se houver"],
        },
        ("angular", 17) => Conhecimento {
            titulo: "Angular 17 → 18: zoneless experimental e Material 3",
            risco: 2, horas: 8,
            quebras: &["zone.js vira opcional (zoneless experimental)", "Material: temas M3 mudam tokens"],
            codemods: &["ng update @angular/core@18 @angular/cli@18"],
            checklist: &["testar zoneless numa rota isolada", "revisar temas do Material"],
        },
        ("angular", 18) => Conhecimento {
            titulo: "Angular 18 → 19: standalone por padrão, replay de eventos",
            risco: 2, horas: 8,
            quebras: &["standalone: true vira o padrão (declarar false onde for módulo)", "Node 18.19+ exigido"],
            codemods: &["ng update @angular/core@19 @angular/cli@19"],
            checklist: &["rodar ng update e revisar o diff de standalone", "ativar event replay se usar SSR"],
        },
        ("next", 11) => Conhecimento {
            titulo: "Next 11 → 12: SWC no lugar do Babel, middleware nasce",
            risco: 3, horas: 10,
            quebras: &["compilador SWC: plugins Babel customizados quebram", "next/image muda de comportamento"],
            codemods: &["@next/codemod: next-image-to-legacy-image (se preciso)"],
            checklist: &["remover .babelrc se não for essencial", "testar imagens e fontes"],
        },
        ("next", 12) => Conhecimento {
            titulo: "Next 12 → 13: app router, Turbopack e Link sem <a>",
            risco: 4, horas: 24,
            quebras: &["<Link><a> deixa de ser necessário (e quebra tipos)", "next/image vira next/legacy/image para o antigo", "getServerSideProps não existe no app router"],
            codemods: &["@next/codemod: new-link", "@next/codemod: next-image-experimental"],
            checklist: &["rodar o codemod new-link", "migrar uma rota piloto para app/", "revisar fontes com next/font"],
        },
        ("next", 13) => Conhecimento {
            titulo: "Next 13 → 14: Server Actions estáveis",
            risco: 2, horas: 6,
            quebras: &["Node 16.14+ exigido", "metadata: viewport/themeColor saem do objeto principal"],
            codemods: &["@next/codemod: metadata-to-viewport-export"],
            checklist: &["separar viewport do metadata", "adotar Server Actions nos formulários"],
        },
        ("next", 14) => Conhecimento {
            titulo: "Next 14 → 15: APIs de request assíncronas e cache sem padrão",
            risco: 4, horas: 16,
            quebras: &["cookies(), headers(), params e searchParams viram Promises (await obrigatório)", "GET route handlers e fetch não são mais cacheados por padrão", "React 19 acompanhando"],
            codemods: &["@next/codemod: next-async-request-api"],
            checklist: &["rodar o codemod de APIs assíncronas", "auditar cache: force-cache onde era implícito", "subir react/react-dom para 19 juntos"],
        },
        ("svelte", 3) => Conhecimento {
            titulo: "Svelte 3 → 4: manutenção, sem grandes quebras",
            risco: 2, horas: 4,
            quebras: &["Node 16+ exigido", "algumas APIs internas removidas"],
            codemods: &["svelte-migrate: svelte-4"],
            checklist: &["rodar svelte-migrate", "atualizar svelte-check"],
        },
        ("svelte", 4) => Conhecimento {
            titulo: "Svelte 4 → 5: runes ($state, $props) e eventos novos",
            risco: 4, horas: 20,
            quebras: &["export let vira $props()", "on:click vira onclick", "createEventDispatcher depreciado (callbacks)", "<slot> vira snippets {@render}"],
            codemods: &["svelte-migrate: svelte-5"],
            checklist: &["rodar svelte-migrate por pasta", "converter slots para snippets nas telas novas"],
        },
        ("nuxt", 2) => Conhecimento {
            titulo: "Nuxt 2 → 3: Vue 3, Nitro e nova estrutura de pastas",
            risco: 5, horas: 40,
            quebras: &["Vue 2 → 3 junto", "plugins/módulos da v2 não servem", "asyncData/fetch mudam para useFetch/useAsyncData"],
            codemods: &["@nuxt/bridge como ponte", "vue-codemod para os componentes"],
            checklist: &["subir com @nuxt/bridge primeiro", "migrar módulos um a um"],
        },
        _ => return None,
    };
    Some(c)
}

fn passo_generico(nome: &str, de: u64, para: u64) -> Conhecimento {
    // Textos montados na hora; vazamos as cadeias para caber no &'static str
    // (processo curto de CLI — custo desprezível e determinístico).
    let titulo = Box::leak(format!("{} {} → {}: major nova, ler o guia oficial de migração", nome, de, para).into_boxed_str());
    Conhecimento {
        titulo,
        risco: 3,
        horas: 12,
        quebras: &["majors costumam remover APIs depreciadas: conferir o changelog oficial"],
        codemods: &["procurar codemod oficial da versão antes de editar à mão"],
        checklist: &["ler o guia de migração oficial", "atualizar companheiros na mesma leva", "rodar a suíte inteira antes da próxima prancha"],
    }
}

pub fn gerar_plano(pacote: &Pacote, alvo: Option<SemVer>) -> Result<Plano, String> {
    let fw = detectar(pacote).ok_or_else(|| {
        "nenhum framework conhecido nas dependências (react, vue, @angular/core, next, svelte…)".to_string()
    })?;
    let alvo = alvo.unwrap_or_else(|| fw.alvo_sugerido.clone());
    if alvo < fw.atual {
        return Err(format!(
            "alvo {} é menor que a versão atual {} — isto é um migrador, não uma máquina do tempo",
            alvo.texto(),
            fw.atual.texto()
        ));
    }
    let mut passos: Vec<Passo> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();
    if alvo == fw.atual {
        avisos.push(format!("já está na versão-alvo {}: nenhuma prancha necessária", alvo.texto()));
    } else if alvo.major == fw.atual.major {
        passos.push(Passo {
            numero: 1,
            de: fw.atual.clone(),
            para: alvo.clone(),
            titulo: format!("{} {} → {}: mesma major, atualização menor", fw.nome, fw.atual.texto(), alvo.texto()),
            risco: 1,
            esforco_horas: 2,
            quebras: vec!["sem quebras esperadas dentro da mesma major (semver)".into()],
            codemods: vec![],
            checklist: vec![
                "atualizar o pacote e os companheiros".into(),
                "rodar a suíte de testes".into(),
                "ler o changelog das minors intermediárias".into(),
            ],
        });
    } else {
        let mut numero = 1;
        for major in fw.atual.major..alvo.major {
            let de = if major == fw.atual.major { fw.atual.clone() } else { SemVer::nova(major, 0, 0) };
            let para = SemVer::nova(major + 1, 0, 0);
            let c = conhecimento(fw.id, major).unwrap_or_else(|| passo_generico(fw.nome, major, major + 1));
            passos.push(Passo {
                numero,
                de,
                para,
                titulo: c.titulo.to_string(),
                risco: c.risco,
                esforco_horas: c.horas,
                quebras: c.quebras.iter().map(|s| s.to_string()).collect(),
                codemods: c.codemods.iter().map(|s| s.to_string()).collect(),
                checklist: c.checklist.iter().map(|s| s.to_string()).collect(),
            });
            numero += 1;
        }
        // Prancha final: fixar exatamente a versão-alvo (minor/patch).
        if alvo != SemVer::nova(alvo.major, 0, 0) {
            passos.push(Passo {
                numero,
                de: SemVer::nova(alvo.major, 0, 0),
                para: alvo.clone(),
                titulo: format!("Fixar o alvo exato {} e travar no lockfile", alvo.texto()),
                risco: 1,
                esforco_horas: 2,
                quebras: vec!["minors/patches não quebram por semver; conferir changelog".into()],
                codemods: vec![],
                checklist: vec![
                    format!("instalar {}@{} exato", fw.pacote, alvo.texto()),
                    "commitar o lockfile atualizado".into(),
                    "rodar build de produção e smoke test".into(),
                ],
            });
        }
    }
    let companheiros_presentes: Vec<String> = companheiros(fw.id)
        .iter()
        .filter_map(|nome| pacote.dep(nome).map(|d| format!("{} {}", d.nome, d.range)))
        .collect();
    if fw.atual.pre.is_empty() == false {
        avisos.push(format!("versão atual {} é prerelease: trate a primeira prancha com cuidado redobrado", fw.atual.texto()));
    }
    if passos.len() >= 3 {
        avisos.push("travessia longa: uma major por vez, com release e testes entre pranchas — nunca pular major".into());
    }
    Ok(Plano {
        projeto: pacote.nome.clone(),
        framework: fw,
        alvo,
        passos,
        companheiros_presentes,
        avisos,
    })
}

// ---------- Scanner de APIs depreciadas ----------

#[derive(Debug, Clone)]
pub struct Padrao {
    pub trecho: &'static str,
    pub rotulo: &'static str,
    pub sugestao: &'static str,
}

pub fn padroes(framework_id: &str) -> Vec<Padrao> {
    let p = |trecho, rotulo, sugestao| Padrao { trecho, rotulo, sugestao };
    match framework_id {
        "react" | "next" => vec![
            p("ReactDOM.render", "ReactDOM.render (removido no React 19)", "createRoot(container).render(...)"),
            p("ReactDOM.hydrate", "ReactDOM.hydrate depreciado", "hydrateRoot(container, ...)"),
            p("componentWillMount", "componentWillMount sem UNSAFE_", "componentDidMount ou construtor"),
            p("componentWillReceiveProps", "componentWillReceiveProps sem UNSAFE_", "getDerivedStateFromProps"),
            p("componentWillUpdate", "componentWillUpdate sem UNSAFE_", "getSnapshotBeforeUpdate"),
            p("UNSAFE_", "lifecycle UNSAFE_ ainda presente", "migrar para o substituto moderno"),
            p("createClass", "createClass removido do núcleo", "classe ES6 ou função com hooks"),
            p("findDOMNode", "findDOMNode depreciado", "ref no elemento"),
            p("forwardRef", "forwardRef depreciado no React 19", "ref como prop comum"),
            p("propTypes", "propTypes removido no React 19", "TypeScript ou validação própria"),
            p("getInitialProps", "getInitialProps (Next legado)", "getServerSideProps ou Server Components"),
            p("layout=", "next/image com layout= (legado)", "fill ou width/height"),
        ],
        "vue" | "nuxt" => vec![
            p("new Vue(", "new Vue() (Vue 2)", "createApp(...)"),
            p("Vue.set", "Vue.set removido no Vue 3", "atribuição direta (proxy reativo)"),
            p("Vue.delete", "Vue.delete removido no Vue 3", "delete direto"),
            p("Vue.filter", "Vue.filter: filtros removidos", "função formatadora importada"),
            p("filters:", "opção filters (Vue 2)", "métodos/computed"),
            p("Vue.component", "registro global Vue.component", "app.component(...)"),
            p("Vue.use", "Vue.use global", "app.use(...)"),
            p(".sync", "modificador .sync (Vue 2)", "v-model:prop"),
            p("$listeners", "$listeners fundido em $attrs", "$attrs"),
            p("beforeDestroy", "beforeDestroy (Vue 2)", "beforeUnmount"),
            p("destroyed(", "destroyed (Vue 2)", "unmounted"),
            p("slot-scope", "slot-scope (Vue 2)", "v-slot"),
        ],
        "angular" => vec![
            p("entryComponents", "entryComponents desnecessário", "standalone ou declarations"),
            p("HttpModule", "HttpModule antigo", "HttpClientModule / provideHttpClient"),
            p("@angular/http", "pacote @angular/http removido", "@angular/common/http"),
            p("::ng-deep", "::ng-deep depreciado", "variáveis CSS / encapsulamento"),
            p("*ngIf", "*ngIf (control flow novo)", "@if"),
            p("*ngFor", "*ngFor (control flow novo)", "@for"),
            p("ReflectiveInjector", "ReflectiveInjector removido", "Injector.create"),
        ],
        "svelte" => vec![
            p("export let", "export let (Svelte 4)", "$props()"),
            p("on:click", "on:click (Svelte 4)", "onclick"),
            p("createEventDispatcher", "createEventDispatcher depreciado", "props callback"),
            p("<slot", "<slot> (Svelte 4)", "snippets {@render}"),
            p("$:", "declaração reativa $: (Svelte 4)", "$derived / $effect"),
        ],
        _ => {
            // Genérico: união dos padrões mais comuns.
            let mut todos = padroes("react");
            todos.extend(padroes("vue"));
            todos
        }
    }
}

#[derive(Debug, Clone)]
pub struct AchadoArquivo {
    pub arquivo: String,
    pub total: usize,
    /// (rótulo do padrão, ocorrências, primeira linha)
    pub detalhes: Vec<(String, usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct Varredura {
    pub framework_id: String,
    pub arquivos_lidos: usize,
    pub total_ocorrencias: usize,
    pub por_arquivo: Vec<AchadoArquivo>,
    /// (rótulo, total) ordenado desc.
    pub por_padrao: Vec<(String, usize)>,
}

fn contar_ocorrencias(texto: &str, trecho: &str) -> (usize, usize) {
    let mut total = 0;
    let mut primeira_linha = 0;
    let mut inicio = 0;
    while let Some(pos) = texto[inicio..].find(trecho) {
        let abs = inicio + pos;
        total += 1;
        if primeira_linha == 0 {
            primeira_linha = texto[..abs].matches('\n').count() + 1;
        }
        inicio = abs + trecho.len();
    }
    (total, primeira_linha)
}

/// Escaneia textos já em memória: (nome do arquivo, conteúdo).
pub fn escanear_textos(framework_id: &str, arquivos: &[(String, String)]) -> Varredura {
    let lista = padroes(framework_id);
    let mut por_arquivo = Vec::new();
    let mut totais: Vec<(String, usize)> = lista.iter().map(|p| (p.rotulo.to_string(), 0)).collect();
    let mut total_geral = 0;
    for (nome, conteudo) in arquivos {
        let mut detalhes = Vec::new();
        let mut total = 0;
        for (i, padrao) in lista.iter().enumerate() {
            let (n, linha) = contar_ocorrencias(conteudo, padrao.trecho);
            if n > 0 {
                detalhes.push((padrao.rotulo.to_string(), n, linha));
                totais[i].1 += n;
                total += n;
            }
        }
        if total > 0 {
            total_geral += total;
            por_arquivo.push(AchadoArquivo { arquivo: nome.clone(), total, detalhes });
        }
    }
    por_arquivo.sort_by(|a, b| b.total.cmp(&a.total).then(a.arquivo.cmp(&b.arquivo)));
    let mut por_padrao: Vec<(String, usize)> = totais.into_iter().filter(|(_, n)| *n > 0).collect();
    por_padrao.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Varredura {
        framework_id: framework_id.to_string(),
        arquivos_lidos: arquivos.len(),
        total_ocorrencias: total_geral,
        por_arquivo,
        por_padrao,
    }
}

const EXTENSOES: &[&str] = &["js", "jsx", "ts", "tsx", "mjs", "cjs", "vue", "svelte", "html"];
const IGNORAR: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".next", "coverage"];

fn coletar(dir: &Path, base: &Path, saida: &mut Vec<(String, String)>) {
    if saida.len() >= 5000 {
        return;
    }
    let entradas = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut caminhos: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    caminhos.sort();
    for caminho in caminhos {
        let nome = caminho.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if caminho.is_dir() {
            if !IGNORAR.contains(&nome.as_str()) && !nome.starts_with('.') {
                coletar(&caminho, base, saida);
            }
        } else if caminho.is_file() {
            let ext = caminho.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if EXTENSOES.contains(&ext.as_str()) {
                if let Ok(meta) = caminho.metadata() {
                    if meta.len() > 2_000_000 {
                        continue;
                    }
                }
                if let Ok(bytes) = std::fs::read(&caminho) {
                    let rel = caminho.strip_prefix(base).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
                    saida.push((rel, String::from_utf8_lossy(&bytes).to_string()));
                }
            }
        }
    }
}

pub fn escanear_pasta(framework_id: &str, pasta: &Path) -> Result<Varredura, String> {
    if !pasta.is_dir() {
        return Err(format!("pasta não encontrada: {}", pasta.display()));
    }
    let mut arquivos = Vec::new();
    coletar(pasta, pasta, &mut arquivos);
    Ok(escanear_textos(framework_id, &arquivos))
}

// ---------- Relatórios (texto e JSON) ----------

pub fn relatorio_plano(plano: &Plano) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Projeto: {} · Framework: {} {} (range \"{}\") → alvo {}\n",
        plano.projeto,
        plano.framework.nome,
        plano.framework.atual.texto(),
        plano.framework.range,
        plano.alvo.texto()
    ));
    if !plano.companheiros_presentes.is_empty() {
        s.push_str(&format!("Companheiros para acompanhar: {}\n", plano.companheiros_presentes.join(", ")));
    }
    s.push_str(&format!(
        "Travessia: {} prancha(s) · risco máximo {}/5 · esforço estimado {} h\n",
        plano.passos.len(),
        plano.risco_maximo(),
        plano.esforco_total()
    ));
    for passo in &plano.passos {
        s.push_str(&format!(
            "\nPrancha {} · {} → {} · risco {}/5 ({}) · ~{} h\n  {}\n",
            passo.numero,
            passo.de.texto(),
            passo.para.texto(),
            passo.risco,
            passo.risco_rotulo(),
            passo.esforco_horas,
            passo.titulo
        ));
        for q in &passo.quebras {
            s.push_str(&format!("  quebra: {}\n", q));
        }
        for c in &passo.codemods {
            s.push_str(&format!("  codemod: {}\n", c));
        }
        for item in &passo.checklist {
            s.push_str(&format!("  [ ] {}\n", item));
        }
    }
    for aviso in &plano.avisos {
        s.push_str(&format!("\nAviso: {}\n", aviso));
    }
    s
}

pub fn relatorio_varredura(v: &Varredura) -> String {
    let mut s = format!(
        "Varredura de APIs depreciadas ({}) · {} arquivo(s) lido(s) · {} ocorrência(s) em {} arquivo(s)\n",
        v.framework_id,
        v.arquivos_lidos,
        v.total_ocorrencias,
        v.por_arquivo.len()
    );
    for (rotulo, n) in &v.por_padrao {
        s.push_str(&format!("  {}x {}\n", n, rotulo));
    }
    for arq in &v.por_arquivo {
        s.push_str(&format!("{} — {} ocorrência(s)\n", arq.arquivo, arq.total));
        for (rotulo, n, linha) in &arq.detalhes {
            s.push_str(&format!("    {}x {} (linha {})\n", n, rotulo, linha));
        }
    }
    s
}

pub fn plano_json(plano: &Plano, varredura: Option<&Varredura>) -> String {
    let passos: Vec<String> = plano
        .passos
        .iter()
        .map(|p| {
            format!(
                "{{\"numero\":{},\"de\":{},\"para\":{},\"titulo\":{},\"risco\":{},\"riscoRotulo\":{},\"esforcoHoras\":{},\"quebras\":{},\"codemods\":{},\"checklist\":{}}}",
                p.numero,
                json::campo_str(&p.de.texto()),
                json::campo_str(&p.para.texto()),
                json::campo_str(&p.titulo),
                p.risco,
                json::campo_str(p.risco_rotulo()),
                p.esforco_horas,
                json::lista_str(&p.quebras),
                json::lista_str(&p.codemods),
                json::lista_str(&p.checklist),
            )
        })
        .collect();
    let varredura_json = match varredura {
        Some(v) => {
            let arquivos: Vec<String> = v
                .por_arquivo
                .iter()
                .map(|a| {
                    let detalhes: Vec<String> = a
                        .detalhes
                        .iter()
                        .map(|(r, n, l)| {
                            format!(
                                "{{\"padrao\":{},\"ocorrencias\":{},\"linha\":{}}}",
                                json::campo_str(r),
                                n,
                                l
                            )
                        })
                        .collect();
                    format!(
                        "{{\"arquivo\":{},\"total\":{},\"detalhes\":[{}]}}",
                        json::campo_str(&a.arquivo),
                        a.total,
                        detalhes.join(",")
                    )
                })
                .collect();
            let padroes: Vec<String> = v
                .por_padrao
                .iter()
                .map(|(r, n)| format!("{{\"padrao\":{},\"ocorrencias\":{}}}", json::campo_str(r), n))
                .collect();
            format!(
                ",\"varredura\":{{\"framework\":{},\"arquivosLidos\":{},\"totalOcorrencias\":{},\"porPadrao\":[{}],\"porArquivo\":[{}]}}",
                json::campo_str(&v.framework_id),
                v.arquivos_lidos,
                v.total_ocorrencias,
                padroes.join(","),
                arquivos.join(",")
            )
        }
        None => String::new(),
    };
    format!(
        "{{\"projeto\":{},\"framework\":{{\"id\":{},\"nome\":{},\"pacote\":{},\"range\":{},\"atual\":{}}},\"alvo\":{},\"totalPassos\":{},\"riscoMaximo\":{},\"esforcoTotalHoras\":{},\"companheiros\":{},\"avisos\":{},\"passos\":[{}]{}}}",
        json::campo_str(&plano.projeto),
        json::campo_str(plano.framework.id),
        json::campo_str(plano.framework.nome),
        json::campo_str(plano.framework.pacote),
        json::campo_str(&plano.framework.range),
        json::campo_str(&plano.framework.atual.texto()),
        json::campo_str(&plano.alvo.texto()),
        plano.passos.len(),
        plano.risco_maximo(),
        plano.esforco_total(),
        json::lista_str(&plano.companheiros_presentes),
        json::lista_str(&plano.avisos),
        passos.join(","),
        varredura_json
    )
}

// Mantém Valor referenciado (uso futuro/checagem de tipos).
#[allow(dead_code)]
fn _tipo(_: &Valor) {}
