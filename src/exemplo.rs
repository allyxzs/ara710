//! Fixture determinística da demo: loja em React 17 querendo chegar ao 19,
//! com código-fonte embutido cheio de APIs depreciadas para a varredura.

use crate::nucleo::{escanear_textos, gerar_plano, ler_package_json, Plano, SemVer, Varredura};

pub const PACKAGE_JSON_DEMO: &str = r#"{
  "name": "loja-da-esquina",
  "version": "2.4.1",
  "private": true,
  "dependencies": {
    "react": "^17.0.2",
    "react-dom": "^17.0.2",
    "react-router-dom": "^5.3.0",
    "axios": "^1.6.0"
  },
  "devDependencies": {
    "@types/react": "^17.0.62",
    "@types/react-dom": "^17.0.20",
    "vite": "^5.0.0"
  }
}
"#;

pub const ALVO_DEMO: (u64, u64, u64) = (19, 1, 0);

const APP_JSX: &str = r#"import React from "react";
import ReactDOM from "react-dom";
import { App } from "./App";

ReactDOM.render(<App />, document.getElementById("raiz"));
"#;

const LEGADO_JSX: &str = r#"import React from "react";

export class Vitrine extends React.Component {
  componentWillMount() {
    this.buscarProdutos();
  }
  componentWillReceiveProps(proximas) {
    if (proximas.categoria !== this.props.categoria) this.buscarProdutos();
  }
  render() {
    return <div ref="vitrine">{this.props.children}</div>;
  }
}
Vitrine.propTypes = { categoria: () => null };
"#;

const MODERNO_JSX: &str = r#"import { useEffect, useState } from "react";

export function Preco({ valor }) {
  const [formatado, setFormatado] = useState("");
  useEffect(() => {
    setFormatado(valor.toLocaleString("pt-BR", { style: "currency", currency: "BRL" }));
  }, [valor]);
  return <strong>{formatado}</strong>;
}
"#;

pub fn fontes_demo() -> Vec<(String, String)> {
    vec![
        ("src/main.jsx".to_string(), APP_JSX.to_string()),
        ("src/Vitrine.jsx".to_string(), LEGADO_JSX.to_string()),
        ("src/Preco.jsx".to_string(), MODERNO_JSX.to_string()),
    ]
}

pub fn plano_demo() -> Plano {
    let pacote = ler_package_json(PACKAGE_JSON_DEMO).expect("fixture válida");
    gerar_plano(&pacote, Some(SemVer::nova(ALVO_DEMO.0, ALVO_DEMO.1, ALVO_DEMO.2)))
        .expect("plano da demo")
}

pub fn varredura_demo() -> Varredura {
    escanear_textos("react", &fontes_demo())
}
