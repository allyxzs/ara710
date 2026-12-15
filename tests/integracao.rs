//! Testes de integração do ARA 710: semver, parser JSON, detecção, plano,
//! varredura, gráfico, CLI (via biblioteca) e servidor (roteador + socket).

use std::cmp::Ordering;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use ara710::exemplo::{plano_demo, varredura_demo, PACKAGE_JSON_DEMO};
use ara710::grafico::grafico_svg;
use ara710::json;
use ara710::nucleo::{
    detectar, escanear_textos, gerar_plano, ler_package_json, padroes, plano_json,
    relatorio_plano, SemVer,
};
use ara710::web::{pagina, rotear, servir};

#[test]
fn semver_de_range() {
    assert_eq!(SemVer::de_range("^17.0.2"), Some(SemVer::nova(17, 0, 2)));
    assert_eq!(SemVer::de_range("~3.4.21"), Some(SemVer::nova(3, 4, 21)));
    assert_eq!(SemVer::de_range(">=16.8.0 <18"), Some(SemVer::nova(16, 8, 0)));
    assert_eq!(SemVer::de_range("v15.1.0"), Some(SemVer::nova(15, 1, 0)));
    assert_eq!(SemVer::de_range("17.x"), Some(SemVer::nova(17, 0, 0)));
    assert_eq!(SemVer::de_range("*"), None);
    assert_eq!(SemVer::de_range("latest"), None);
    let pre = SemVer::de_range("^19.0.0-rc.1").unwrap();
    assert_eq!(pre.pre, "rc.1");
    assert_eq!(pre.cmp(&SemVer::nova(19, 0, 0)), Ordering::Less);
    assert!(SemVer::nova(18, 0, 0) > SemVer::nova(17, 9, 9));
}

#[test]
fn parser_json_proprio() {
    let v = json::analisar(r#"{"a":[1,2.5,true,null,"çã\u00e7o"],"b":{"c":"x\"y"}}"#).unwrap();
    assert_eq!(v.get("b").unwrap().get("c").unwrap().texto(), Some("x\"y"));
    match v.get("a").unwrap() {
        json::Valor::Lista(itens) => {
            assert_eq!(itens.len(), 5);
            assert_eq!(itens[4].texto(), Some("çãço"));
        }
        _ => panic!("esperava lista"),
    }
    assert!(json::analisar("{quebrado").is_err());
    assert!(json::analisar("{} lixo").is_err());
    assert_eq!(json::escapar("a\"b\nc"), "a\\\"b\\nc");
}

#[test]
fn deteccao_e_prioridade() {
    let pacote = ler_package_json(PACKAGE_JSON_DEMO).unwrap();
    assert_eq!(pacote.nome, "loja-da-esquina");
    let fw = detectar(&pacote).unwrap();
    assert_eq!(fw.id, "react");
    assert_eq!(fw.atual, SemVer::nova(17, 0, 2));

    // Next vence React; Nuxt vence Vue; Angular pelo @angular/core.
    let next = ler_package_json(
        r#"{"name":"x","dependencies":{"react":"^18.3.1","next":"14.2.5"}}"#,
    )
    .unwrap();
    assert_eq!(detectar(&next).unwrap().id, "next");
    let nuxt = ler_package_json(r#"{"name":"x","dependencies":{"vue":"^3.4.0","nuxt":"^3.12.0"}}"#).unwrap();
    assert_eq!(detectar(&nuxt).unwrap().id, "nuxt");
    let ng = ler_package_json(r#"{"name":"x","dependencies":{"@angular/core":"^16.2.0"}}"#).unwrap();
    let fw = detectar(&ng).unwrap();
    assert_eq!(fw.id, "angular");
    assert_eq!(fw.atual.major, 16);

    let nada = ler_package_json(r#"{"name":"x","dependencies":{"lodash":"^4.17.21"}}"#).unwrap();
    assert!(detectar(&nada).is_none());
    assert!(gerar_plano(&nada, None).is_err());
}

#[test]
fn demo_ancoras_do_plano() {
    let plano = plano_demo();
    assert_eq!(plano.framework.nome, "React");
    assert_eq!(plano.framework.atual.texto(), "17.0.2");
    assert_eq!(plano.alvo.texto(), "19.1.0");
    assert_eq!(plano.passos.len(), 3);
    assert_eq!(plano.passos[0].de.texto(), "17.0.2");
    assert_eq!(plano.passos[0].para.texto(), "18.0.0");
    assert_eq!(plano.passos[1].para.texto(), "19.0.0");
    assert_eq!(plano.passos[2].para.texto(), "19.1.0");
    assert_eq!(plano.risco_maximo(), 3);
    assert_eq!(plano.esforco_total(), 24);
    assert!(plano.passos[0].quebras.iter().any(|q| q.contains("createRoot")));
    assert!(plano.passos[1].codemods.iter().any(|c| c.contains("preset-19")));
    assert!(plano.companheiros_presentes.iter().any(|c| c.starts_with("react-dom")));
    let rel = relatorio_plano(&plano);
    assert!(rel.contains("Travessia: 3 prancha(s) · risco máximo 3/5 · esforço estimado 24 h"));
}

#[test]
fn planos_vue_angular_next_e_erros() {
    let vue = ler_package_json(r#"{"name":"v","dependencies":{"vue":"^2.7.16","vue-router":"^3.6.5"}}"#).unwrap();
    let plano = gerar_plano(&vue, Some(SemVer::nova(3, 5, 13))).unwrap();
    assert_eq!(plano.passos.len(), 2);
    assert_eq!(plano.passos[0].risco, 5);
    assert!(plano.passos[0].quebras.iter().any(|q| q.contains("filtros")));

    let ng = ler_package_json(r#"{"name":"n","dependencies":{"@angular/core":"^15.2.0"}}"#).unwrap();
    let plano = gerar_plano(&ng, Some(SemVer::nova(17, 0, 0))).unwrap();
    assert_eq!(plano.passos.len(), 2);
    assert!(plano.passos[1].titulo.contains("control flow"));

    let next = ler_package_json(r#"{"name":"x","dependencies":{"next":"14.2.5","react":"18.3.1"}}"#).unwrap();
    let plano = gerar_plano(&next, None).unwrap(); // alvo sugerido 15.1.0
    assert_eq!(plano.alvo.texto(), "15.1.0");
    assert!(plano.passos[0].quebras.iter().any(|q| q.contains("Promises")));

    // Mesma major: uma prancha só, risco 1. Downgrade: erro.
    let react = ler_package_json(PACKAGE_JSON_DEMO).unwrap();
    let plano = gerar_plano(&react, Some(SemVer::nova(17, 0, 2))).unwrap();
    assert_eq!(plano.passos.len(), 0);
    let plano = gerar_plano(&react, Some(SemVer::nova(17, 1, 0))).unwrap();
    assert_eq!(plano.passos.len(), 1);
    assert_eq!(plano.passos[0].risco, 1);
    assert!(gerar_plano(&react, Some(SemVer::nova(16, 0, 0))).is_err());
}

#[test]
fn varredura_demo_e_padroes() {
    let v = varredura_demo();
    assert_eq!(v.arquivos_lidos, 3);
    assert_eq!(v.total_ocorrencias, 4);
    assert_eq!(v.por_arquivo.len(), 2);
    assert_eq!(v.por_arquivo[0].arquivo, "src/Vitrine.jsx");
    assert_eq!(v.por_arquivo[0].total, 3);
    assert_eq!(v.por_arquivo[1].arquivo, "src/main.jsx");
    assert!(v.por_padrao.iter().any(|(r, n)| r.contains("ReactDOM.render") && *n == 1));

    let vue = escanear_textos(
        "vue",
        &[("a.vue".into(), "Vue.set(x); filters: {} .sync new Vue({})".into())],
    );
    assert_eq!(vue.total_ocorrencias, 4);
    assert!(!padroes("angular").is_empty());
    assert!(!padroes("svelte").is_empty());
    assert!(!padroes("desconhecido").is_empty());
}

#[test]
fn grafico_deterministico_e_json() {
    let a = grafico_svg();
    assert_eq!(a, grafico_svg());
    assert!(a.contains("Travessia React 17.0.2 → 19.1.0"));
    assert!(a.contains("Prancha 1"));
    let j = plano_json(&plano_demo(), Some(&varredura_demo()));
    let v = json::analisar(&j).unwrap();
    assert_eq!(v.get("totalPassos"), Some(&json::Valor::Numero(3.0)));
    assert_eq!(
        v.get("varredura").unwrap().get("totalOcorrencias"),
        Some(&json::Valor::Numero(4.0))
    );
}

#[test]
fn rotas_do_servidor() {
    let (status, tipo, corpo) = rotear("GET", "/api/health", "");
    assert_eq!(status, 200);
    assert!(tipo.contains("json"));
    assert!(corpo.contains("\"servico\":\"ara710\""));
    assert!(corpo.contains("\"porta\":7100"));

    let (status, _, corpo) = rotear("GET", "/api/demo", "");
    assert_eq!(status, 200);
    assert!(corpo.contains("\"totalPassos\":3"));

    let corpo_req = format!(
        "{{\"packageJson\":{},\"alvo\":\"3.5.13\"}}",
        json::campo_str(r#"{"name":"v","dependencies":{"vue":"^2.7.0"}}"#)
    );
    let (status, _, corpo) = rotear("POST", "/api/plano", &corpo_req);
    assert_eq!(status, 200);
    assert!(corpo.contains("\"nome\":\"Vue\""));

    // package.json cru também vale.
    let (status, _, _) = rotear("POST", "/api/plano", PACKAGE_JSON_DEMO);
    assert_eq!(status, 200);
    let (status, _, corpo) = rotear("POST", "/api/plano", "{quebrado");
    assert_eq!(status, 400);
    assert!(corpo.contains("erro"));
    assert_eq!(rotear("GET", "/nada", "").0, 404);
    assert_eq!(rotear("DELETE", "/api/demo", "").0, 405);

    let html = pagina();
    assert!(html.contains("ponte de andaimes"));
    assert!(html.contains("id=\"pranchas\""));
    assert!(!html.contains("http://cdn") && !html.contains("https://cdn"));
}

#[test]
fn servidor_socket_porta_efemera() {
    // Descobre uma porta livre, solta e sobe o servidor nela.
    let porta = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    std::thread::spawn(move || {
        let _ = servir(porta);
    });
    let mut resposta = String::new();
    for _ in 0..50 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", porta)) {
            s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            s.write_all(b"GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .unwrap();
            s.read_to_string(&mut resposta).unwrap();
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(resposta.contains("200 OK"), "resposta: {}", resposta);
    assert!(resposta.contains("\"ok\":true"));
}
