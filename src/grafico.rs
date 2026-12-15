//! grafico.svg gerado pelo próprio código: risco e esforço por prancha
//! da travessia da demo. Determinístico byte a byte.

use crate::exemplo::plano_demo;
use crate::nucleo::Plano;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn grafico_svg() -> String {
    grafico_de(&plano_demo())
}

pub fn grafico_de(plano: &Plano) -> String {
    let largura = 820;
    let altura = 460;
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        largura, altura, largura, altura
    ));
    s.push_str("<rect width=\"820\" height=\"460\" fill=\"#eaf3f7\"/>\n");
    // rio ao fundo
    s.push_str("<rect y=\"368\" width=\"820\" height=\"92\" fill=\"#2e7fa8\"/>\n");
    for i in 0..10 {
        let x = 20 + i * 84;
        s.push_str(&format!(
            "<path d=\"M{} 392 q21 -10 42 0 q21 10 42 0\" fill=\"none\" stroke=\"#bfe3f2\" stroke-width=\"3\"/>\n",
            x
        ));
        s.push_str(&format!(
            "<path d=\"M{} 424 q21 -10 42 0 q21 10 42 0\" fill=\"none\" stroke=\"#7fc4de\" stroke-width=\"3\"/>\n",
            x + 30
        ));
    }
    s.push_str(&format!(
        "<text x=\"40\" y=\"52\" font-family=\"Georgia,serif\" font-size=\"27\" fill=\"#173f52\">Travessia {} {} → {}</text>\n",
        esc(plano.framework.nome),
        plano.framework.atual.texto(),
        plano.alvo.texto()
    ));
    s.push_str(&format!(
        "<text x=\"40\" y=\"80\" font-family=\"Georgia,serif\" font-size=\"15\" fill=\"#40657a\">{} prancha(s) · risco máximo {}/5 · esforço estimado {} h · projeto {}</text>\n",
        plano.passos.len(),
        plano.risco_maximo(),
        plano.esforco_total(),
        esc(&plano.projeto)
    ));
    // legenda
    s.push_str("<rect x=\"40\" y=\"98\" width=\"16\" height=\"12\" fill=\"#c8552e\"/>\n");
    s.push_str("<text x=\"62\" y=\"109\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#173f52\">risco (1–5)</text>\n");
    s.push_str("<rect x=\"170\" y=\"98\" width=\"16\" height=\"12\" fill=\"#8a6b3f\"/>\n");
    s.push_str("<text x=\"192\" y=\"109\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#173f52\">esforço estimado (h)</text>\n");

    let max_horas = plano.passos.iter().map(|p| p.esforco_horas).max().unwrap_or(1).max(1) as f64;
    let x0 = 210.0;
    let largura_max = 520.0;
    let mut y = 140.0;
    for passo in &plano.passos {
        s.push_str(&format!(
            "<text x=\"40\" y=\"{:.0}\" font-family=\"Georgia,serif\" font-size=\"15\" fill=\"#173f52\">Prancha {} · {}→{}</text>\n",
            y + 16.0,
            passo.numero,
            passo.de.texto(),
            passo.para.texto()
        ));
        // andaime: dois postes
        s.push_str(&format!(
            "<line x1=\"{:.0}\" y1=\"{:.0}\" x2=\"{:.0}\" y2=\"368\" stroke=\"#6d7c84\" stroke-width=\"4\"/>\n",
            x0, y + 34.0, x0
        ));
        let w_risco = largura_max * (passo.risco as f64 / 5.0);
        let w_horas = largura_max * (passo.esforco_horas as f64 / max_horas);
        s.push_str(&format!(
            "<rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"15\" fill=\"#c8552e\"/>\n",
            x0, y, w_risco
        ));
        s.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#173f52\">risco {}/5 ({})</text>\n",
            x0 + w_risco + 8.0,
            y + 13.0,
            passo.risco,
            passo.risco_rotulo()
        ));
        s.push_str(&format!(
            "<rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"15\" fill=\"#8a6b3f\"/>\n",
            x0,
            y + 19.0,
            w_horas
        ));
        s.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#173f52\">~{} h</text>\n",
            x0 + w_horas + 8.0,
            y + 32.0,
            passo.esforco_horas
        ));
        y += 64.0;
    }
    s.push_str("<text x=\"40\" y=\"448\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#dff2fa\">ARA 710 · Migrador de Framework — uma major por prancha, sem pular o rio</text>\n");
    s.push_str("</svg>\n");
    s
}
