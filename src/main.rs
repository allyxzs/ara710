//! CLI do ARA 710 · Migrador de Framework:
//! demo, plano, escanear, grafico, serve, --version/--help.

use std::path::Path;
use std::process::ExitCode;

use ara710::exemplo::{plano_demo, varredura_demo};
use ara710::grafico::grafico_svg;
use ara710::nucleo::{
    escanear_pasta, gerar_plano, ler_package_json, relatorio_plano, relatorio_varredura, SemVer,
};
use ara710::web::{servir, PORTA_PADRAO};

const AJUDA: &str = "\
ARA 710 · Migrador de Framework — uma major por prancha, sem pular o rio
Upgrades em passos seguros: plano por major, risco, codemods, checklist e
varredura de APIs depreciadas. 100% local, em português.

Uso:
  ara710 demo                          travessia de demonstração (React 17 → 19.1.0)
  ara710 plano <package.json> [--alvo X.Y.Z]
                                       plano de migração a partir do package.json
  ara710 escanear <pasta> [--framework react]
                                       procura APIs depreciadas no código-fonte
  ara710 grafico [caminho]             gera o SVG risco×esforço (padrão: assets/grafico.svg)
  ara710 serve [porta]                 ponte de andaimes em http://127.0.0.1:7100/
  ara710 --version                     versão
  ara710 --help                        esta ajuda

Frameworks detectados: Next.js, Nuxt, Angular, React, Vue, Svelte, Astro,
SolidJS, Preact, Ember, NestJS e Express (meta-framework vence a base).
Sem --alvo, usa a versão-alvo sugerida embutida para o framework.

Exemplos:
  ara710 plano exemplo/package.json --alvo 19.1.0
  ara710 escanear exemplo/src --framework react

Nada sai da sua máquina: o servidor escuta só em 127.0.0.1 e não há rede,
contas nem telemetria. Sem crates externas — só a stdlib do Rust.";

fn erro(msg: String) -> ExitCode {
    eprintln!("erro: {}", msg);
    ExitCode::from(2)
}

fn opcao(args: &[String], nome: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == nome).map(|w| w[1].clone())
}

fn plano_cli(args: &[String]) -> ExitCode {
    let caminho = match args.first() {
        Some(c) => c.clone(),
        None => return erro("uso: ara710 plano <package.json> [--alvo X.Y.Z]".into()),
    };
    let texto = match std::fs::read_to_string(&caminho) {
        Ok(t) => t,
        Err(e) => return erro(format!("não consegui ler {}: {}", caminho, e)),
    };
    let pacote = match ler_package_json(&texto) {
        Ok(p) => p,
        Err(e) => return erro(e),
    };
    let alvo = match opcao(args, "--alvo") {
        Some(t) => match SemVer::de_range(&t) {
            Some(v) => Some(v),
            None => return erro(format!("versão-alvo inválida: {}", t)),
        },
        None => None,
    };
    match gerar_plano(&pacote, alvo) {
        Ok(plano) => {
            print!("{}", relatorio_plano(&plano));
            ExitCode::SUCCESS
        }
        Err(e) => erro(e),
    }
}

fn escanear_cli(args: &[String]) -> ExitCode {
    let pasta = match args.first() {
        Some(c) => c.clone(),
        None => return erro("uso: ara710 escanear <pasta> [--framework react]".into()),
    };
    let framework = opcao(args, "--framework").unwrap_or_else(|| "react".to_string());
    match escanear_pasta(&framework, Path::new(&pasta)) {
        Ok(v) => {
            print!("{}", relatorio_varredura(&v));
            ExitCode::SUCCESS
        }
        Err(e) => erro(e),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("--help");
    match comando {
        "demo" => {
            println!("ARA 710 · Migrador de Framework — travessia de demonstração");
            print!("{}", relatorio_plano(&plano_demo()));
            println!();
            print!("{}", relatorio_varredura(&varredura_demo()));
            ExitCode::SUCCESS
        }
        "plano" => plano_cli(&args[1..]),
        "escanear" => escanear_cli(&args[1..]),
        "grafico" => {
            let caminho = args.get(1).cloned().unwrap_or_else(|| "assets/grafico.svg".to_string());
            match std::fs::write(&caminho, grafico_svg()) {
                Ok(()) => {
                    println!("gráfico gravado em {}", caminho);
                    ExitCode::SUCCESS
                }
                Err(e) => erro(format!("não consegui gravar {}: {}", caminho, e)),
            }
        }
        "serve" => {
            let porta = args
                .get(1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(PORTA_PADRAO);
            match servir(porta) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => erro(format!("não consegui subir o servidor na porta {}: {}", porta, e)),
            }
        }
        "--version" | "-V" | "version" => {
            println!("ara710 {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            println!("{}", AJUDA);
            ExitCode::SUCCESS
        }
        outro => erro(format!("comando desconhecido: {} (tente --help)", outro)),
    }
}
