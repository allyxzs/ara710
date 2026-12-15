//! Servidor HTTP próprio (só stdlib, só 127.0.0.1) e a página-objeto:
//! ponte de andaimes sobre o rio, travessia por pranchas numeradas.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::exemplo::{plano_demo, varredura_demo, PACKAGE_JSON_DEMO};
use crate::json;
use crate::nucleo::{gerar_plano, ler_package_json, plano_json, SemVer};

pub const PORTA_PADRAO: u16 = 7100;
const JSON: &str = "application/json; charset=utf-8";
const HTML: &str = "text/html; charset=utf-8";

pub fn servir(porta: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", porta))?;
    println!(
        "ARA 710 · Migrador de Framework — ponte em http://127.0.0.1:{}/ (Ctrl+C para fechar)",
        porta
    );
    for fluxo in listener.incoming() {
        if let Ok(mut s) = fluxo {
            let _ = atender(&mut s);
        }
    }
    Ok(())
}

fn atender(s: &mut TcpStream) -> std::io::Result<()> {
    let mut dados: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let mut fim_cabecalho: Option<usize> = None;
    let mut tamanho_corpo = 0usize;
    loop {
        let lidos = s.read(&mut buf)?;
        if lidos == 0 {
            break;
        }
        dados.extend_from_slice(&buf[..lidos]);
        if dados.len() > 1_048_576 {
            break;
        }
        if fim_cabecalho.is_none() {
            if let Some(pos) = dados.windows(4).position(|w| w == b"\r\n\r\n") {
                fim_cabecalho = Some(pos + 4);
                let cab = String::from_utf8_lossy(&dados[..pos]).to_lowercase();
                for linha in cab.lines() {
                    if let Some(v) = linha.strip_prefix("content-length:") {
                        tamanho_corpo = v.trim().parse().unwrap_or(0);
                    }
                }
            }
        }
        if let Some(fim) = fim_cabecalho {
            if dados.len() >= fim + tamanho_corpo {
                break;
            }
        }
    }
    let texto = String::from_utf8_lossy(&dados).to_string();
    let mut partes = texto.splitn(2, "\r\n\r\n");
    let cabecalho = partes.next().unwrap_or("");
    let corpo = partes.next().unwrap_or("").to_string();
    let linha = cabecalho.lines().next().unwrap_or("");
    let mut tokens = linha.split_whitespace();
    let metodo = tokens.next().unwrap_or("GET");
    let caminho = tokens.next().unwrap_or("/");
    let (status, tipo, resposta) = rotear(metodo, caminho, &corpo);
    let status_texto = match status {
        200 => "200 OK",
        400 => "400 Bad Request",
        404 => "404 Not Found",
        405 => "405 Method Not Allowed",
        _ => "500 Internal Server Error",
    };
    let cab = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status_texto,
        tipo,
        resposta.len()
    );
    s.write_all(cab.as_bytes())?;
    s.write_all(resposta.as_bytes())?;
    s.flush()
}

/// Roteador puro (testável sem socket).
pub fn rotear(metodo: &str, caminho: &str, corpo: &str) -> (u16, &'static str, String) {
    let (rota, _query) = match caminho.split_once('?') {
        Some((r, q)) => (r, q),
        None => (caminho, ""),
    };
    match (metodo, rota) {
        ("GET", "/") => (200, HTML, pagina()),
        ("GET", "/api/health") => (
            200,
            JSON,
            format!(
                "{{\"ok\":true,\"servico\":\"ara710\",\"nome\":\"Migrador de Framework\",\"versao\":\"{}\",\"porta\":{}}}",
                env!("CARGO_PKG_VERSION"),
                PORTA_PADRAO
            ),
        ),
        ("GET", "/api/demo") => (200, JSON, plano_json(&plano_demo(), Some(&varredura_demo()))),
        ("POST", "/api/plano") => match plano_do_corpo(corpo) {
            Ok(j) => (200, JSON, j),
            Err(e) => (400, JSON, format!("{{\"erro\":{}}}", json::campo_str(&e))),
        },
        (_, "/") | (_, "/api/health") | (_, "/api/demo") | (_, "/api/plano") => {
            (405, JSON, "{\"erro\":\"método não permitido\"}".to_string())
        }
        _ => (404, JSON, "{\"erro\":\"rota não encontrada\"}".to_string()),
    }
}

/// Corpo aceito: {"packageJson": "...", "alvo": "19.1.0"} ou o próprio
/// package.json cru (alvo então é o sugerido para o framework).
fn plano_do_corpo(corpo: &str) -> Result<String, String> {
    let valor = json::analisar(corpo).map_err(|e| format!("corpo JSON inválido: {}", e))?;
    let (texto_pkg, alvo_txt) = match valor.get("packageJson").and_then(|v| v.texto()) {
        Some(pkg) => (
            pkg.to_string(),
            valor.get("alvo").and_then(|v| v.texto()).map(|s| s.to_string()),
        ),
        None => (corpo.to_string(), valor.get("alvo").and_then(|v| v.texto()).map(|s| s.to_string())),
    };
    let pacote = ler_package_json(&texto_pkg)?;
    let alvo = match alvo_txt.as_deref() {
        Some(t) if !t.trim().is_empty() => Some(
            SemVer::de_range(t).ok_or_else(|| format!("versão-alvo inválida: {}", t))?,
        ),
        _ => None,
    };
    let plano = gerar_plano(&pacote, alvo)?;
    Ok(plano_json(&plano, None))
}

pub fn pagina() -> String {
    PAGINA.replace("__PACKAGE_DEMO__", &json::escapar(PACKAGE_JSON_DEMO))
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 710 · Migrador de Framework — ponte de andaimes</title>
<style>
  * { box-sizing: border-box; }
  body { margin:0; font-family: Georgia, 'Times New Roman', serif; background:#dceef5; color:#173f52; }
  .ceu { background: linear-gradient(#bfe0ef, #eaf5f9 70%); padding: 22px 18px 0; }
  h1 { margin:0; font-size:30px; letter-spacing:.5px; }
  h1 .num { color:#c8552e; }
  .slogan { margin:4px 0 14px; font-style:italic; color:#40657a; }
  .cena { position:relative; max-width:1060px; margin:0 auto; }
  .margens { display:flex; justify-content:space-between; align-items:flex-end; padding:0 6px; }
  .margem { background:#7d9b6a; color:#fff; border:3px solid #5d7a4e; border-bottom:none;
            border-radius:10px 10px 0 0; padding:10px 16px; text-align:center; min-width:170px; }
  .margem small { display:block; opacity:.85; font-size:12px; }
  .margem b { font-size:22px; }
  .andaime { position:relative; height:150px; margin:0 90px; }
  .poste { position:absolute; bottom:0; width:7px; height:150px; background:repeating-linear-gradient(#8b98a0 0 18px,#6d7c84 18px 22px); border-radius:3px; }
  .travessa { position:absolute; left:0; right:0; height:6px; background:#6d7c84; }
  .pranchas { position:absolute; left:0; right:0; bottom:96px; display:flex; gap:8px; }
  .prancha { flex:1; cursor:pointer; border:2px solid #6e5230; border-radius:4px; padding:10px 4px 8px;
             background:repeating-linear-gradient(90deg,#b98d57 0 26px,#a67c48 26px 28px);
             color:#2e2010; font-family:inherit; text-align:center; transition:transform .15s; }
  .prancha:hover { transform:translateY(-3px); }
  .prancha .n { display:inline-block; background:#173f52; color:#fff; border-radius:50%;
                width:26px; height:26px; line-height:26px; font-weight:bold; }
  .prancha .v { display:block; font-size:13px; margin-top:4px; font-weight:bold; }
  .prancha .r { display:block; font-size:11px; }
  .prancha.ativa { outline:3px solid #c8552e; transform:translateY(-5px); }
  .prancha.atravessada { background:repeating-linear-gradient(90deg,#8fae7c 0 26px,#7d9b6a 26px 28px); }
  .rio { position:relative; height:86px; background:linear-gradient(#3d93bd,#2e7fa8); overflow:hidden; }
  .onda { position:absolute; white-space:nowrap; color:#bfe3f2; font-size:26px; letter-spacing:14px;
          animation: fluir 7s linear infinite; }
  .onda.o2 { top:34px; color:#7fc4de; animation-duration:11s; animation-direction:reverse; }
  @keyframes fluir { from { transform:translateX(0);} to { transform:translateX(-240px);} }
  .progresso { max-width:1060px; margin:14px auto 0; padding:0 18px; }
  .trilho { height:14px; background:#c8dde7; border:2px solid #6d7c84; border-radius:8px; overflow:hidden; }
  .barra { height:100%; width:0; background:repeating-linear-gradient(45deg,#c8552e 0 14px,#a8431f 14px 28px); transition:width .4s; }
  .progresso p { margin:6px 2px 0; font-size:14px; color:#40657a; }
  main { max-width:1060px; margin:0 auto; padding:18px; display:grid; grid-template-columns:1.4fr 1fr; gap:18px; }
  @media (max-width:800px){ main{grid-template-columns:1fr;} .andaime{margin:0 10px;} }
  .placa { background:#fdf6e3; border:3px solid #8a6b3f; border-radius:8px; padding:16px 20px;
           box-shadow:0 4px 0 #8a6b3f; }
  .placa h2 { margin:0 0 6px; font-size:20px; }
  .placa h3 { margin:14px 0 4px; font-size:15px; color:#c8552e; text-transform:uppercase; letter-spacing:1px; }
  .placa ul { margin:4px 0; padding-left:20px; }
  .placa label { display:block; cursor:pointer; margin:3px 0; }
  .risco { display:inline-block; padding:2px 10px; border-radius:12px; color:#fff; font-size:13px; }
  textarea, input { width:100%; font-family:ui-monospace,Menlo,monospace; font-size:13px;
    border:2px solid #8a6b3f; border-radius:6px; padding:8px; background:#fffdf4; color:#173f52; }
  textarea { height:190px; }
  button.acao { margin-top:10px; background:#c8552e; color:#fff; border:none; border-radius:6px;
    padding:11px 18px; font-family:inherit; font-size:16px; cursor:pointer; box-shadow:0 3px 0 #8f3a1c; }
  button.acao:active { transform:translateY(2px); box-shadow:none; }
  .erro { color:#a11; font-weight:bold; }
  footer { text-align:center; color:#40657a; padding:6px 18px 26px; font-size:14px; }
  code { background:#e8ddc0; padding:1px 5px; border-radius:4px; }
</style>
</head>
<body>
<div class="ceu">
  <div class="cena">
    <h1><span class="num">ARA 710</span> · Migrador de Framework</h1>
    <p class="slogan">Upgrades em passos seguros — uma major por prancha, sem pular o rio.</p>
    <div class="margens">
      <div class="margem"><small>margem de cá</small><b id="margem-de">React 17.0.2</b></div>
      <div class="margem"><small>margem de lá</small><b id="margem-para">19.1.0</b></div>
    </div>
    <div class="andaime" id="andaime">
      <div class="travessa" style="bottom:88px"></div>
      <div class="travessa" style="bottom:30px"></div>
      <div class="pranchas" id="pranchas"></div>
    </div>
  </div>
</div>
<div class="rio"><div class="onda" id="onda1"></div><div class="onda o2" id="onda2"></div></div>
<div class="progresso">
  <div class="trilho"><div class="barra" id="barra"></div></div>
  <p id="resumo">Carregando a travessia da demonstração…</p>
</div>
<main>
  <section class="placa" id="detalhe"><h2>Escolha uma prancha</h2>
    <p>Clique numa prancha numerada da ponte para ver quebras, codemods e o checklist daquela major. Marque os itens para avançar a travessia.</p>
  </section>
  <section class="placa">
    <h2>Planejar outra travessia</h2>
    <p>Cole o <code>package.json</code> do projeto e a versão-alvo. Nada sai da sua máquina.</p>
    <textarea id="pkg" spellcheck="false"></textarea>
    <p><label>Versão-alvo <input id="alvo" value="19.1.0"></label></p>
    <button class="acao" id="planejar">Montar a ponte</button>
    <p class="erro" id="erro"></p>
    <div id="varredura"></div>
  </section>
</main>
<footer>ARA 710 · local e privado · servidor só em 127.0.0.1:7100 · sem rede, sem contas, sem telemetria</footer>
<script>
const PKG_DEMO = "__PACKAGE_DEMO__";
document.getElementById('pkg').value = PKG_DEMO;
const ondas = '≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈≈';
document.getElementById('onda1').textContent = ondas;
document.getElementById('onda2').textContent = ondas;
let plano = null, ativa = -1;
const feitos = {}; // "passo-item" -> true

function corRisco(r){ return ['#5d7a4e','#7d9b6a','#d9a441','#c8552e','#8f2d1c'][r-1] || '#888'; }
function esc(s){ const d=document.createElement('div'); d.textContent=s; return d.innerHTML; }

function desenhar(){
  document.getElementById('margem-de').textContent = plano.framework.nome + ' ' + plano.framework.atual;
  document.getElementById('margem-para').textContent = plano.alvo;
  const caixa = document.getElementById('pranchas');
  caixa.innerHTML = '';
  // postes do andaime
  document.querySelectorAll('.poste').forEach(p=>p.remove());
  const andaime = document.getElementById('andaime');
  const n = Math.max(plano.passos.length, 1);
  for(let i=0;i<=n;i++){
    const poste = document.createElement('div');
    poste.className='poste';
    poste.style.left = 'calc(' + (i*100/n) + '% - 3px)';
    andaime.appendChild(poste);
  }
  plano.passos.forEach((p, i)=>{
    const b = document.createElement('button');
    b.className = 'prancha' + (i===ativa?' ativa':'') + (pranchaFeita(i)?' atravessada':'');
    b.innerHTML = '<span class="n">'+p.numero+'</span><span class="v">'+esc(p.de)+' → '+esc(p.para)+
      '</span><span class="r">risco '+p.risco+'/5 · ~'+p.esforcoHoras+' h</span>';
    b.onclick = ()=>{ ativa=i; desenhar(); detalhe(); };
    caixa.appendChild(b);
  });
  progresso();
}
function pranchaFeita(i){
  const p = plano.passos[i];
  return p.checklist.length>0 && p.checklist.every((_,j)=>feitos[i+'-'+j]);
}
function progresso(){
  let total=0, feito=0;
  plano.passos.forEach((p,i)=>p.checklist.forEach((_,j)=>{ total++; if(feitos[i+'-'+j]) feito++; }));
  const pct = total? Math.round(100*feito/total) : 100;
  document.getElementById('barra').style.width = pct+'%';
  document.getElementById('resumo').textContent =
    plano.projeto + ' · ' + plano.framework.nome + ' ' + plano.framework.atual + ' → ' + plano.alvo +
    ' · ' + plano.totalPassos + ' prancha(s) · risco máximo ' + plano.riscoMaximo + '/5 · esforço ~' +
    plano.esforcoTotalHoras + ' h · travessia ' + pct + '% (' + feito + '/' + total + ' itens)';
}
function detalhe(){
  const p = plano.passos[ativa];
  if(!p) return;
  let h = '<h2>Prancha '+p.numero+' · '+esc(p.de)+' → '+esc(p.para)+'</h2>';
  h += '<p>'+esc(p.titulo)+'</p>';
  h += '<p><span class="risco" style="background:'+corRisco(p.risco)+'">risco '+p.risco+'/5 ('+esc(p.riscoRotulo)+')</span> · esforço ~'+p.esforcoHoras+' h</p>';
  if(p.quebras.length){ h += '<h3>Quebras conhecidas</h3><ul>' + p.quebras.map(q=>'<li>'+esc(q)+'</li>').join('') + '</ul>'; }
  if(p.codemods.length){ h += '<h3>Codemods</h3><ul>' + p.codemods.map(c=>'<li><code>'+esc(c)+'</code></li>').join('') + '</ul>'; }
  h += '<h3>Checklist da prancha</h3>';
  p.checklist.forEach((item,j)=>{
    const id = ativa+'-'+j;
    h += '<label><input type="checkbox" data-item="'+id+'" '+(feitos[id]?'checked':'')+'> '+esc(item)+'</label>';
  });
  const el = document.getElementById('detalhe');
  el.innerHTML = h;
  el.querySelectorAll('input[type=checkbox]').forEach(cb=>{
    cb.onchange = ()=>{ feitos[cb.dataset.item] = cb.checked; desenhar(); };
  });
}
function mostrarVarredura(v){
  const el = document.getElementById('varredura');
  if(!v){ el.innerHTML=''; return; }
  let h = '<h3 style="color:#c8552e">APIs depreciadas na demo</h3><p>' + v.totalOcorrencias +
    ' ocorrência(s) em ' + v.porArquivo.length + ' de ' + v.arquivosLidos + ' arquivo(s):</p><ul>';
  v.porArquivo.forEach(a=>{ h += '<li><code>'+esc(a.arquivo)+'</code> — '+a.total+'</li>'; });
  el.innerHTML = h + '</ul>';
}
async function carregarDemo(){
  const r = await fetch('/api/demo');
  plano = await r.json();
  ativa = plano.passos.length? 0 : -1;
  desenhar(); detalhe(); mostrarVarredura(plano.varredura);
}
document.getElementById('planejar').onclick = async ()=>{
  const erro = document.getElementById('erro');
  erro.textContent = '';
  const r = await fetch('/api/plano', {method:'POST', headers:{'Content-Type':'application/json'},
    body: JSON.stringify({packageJson: document.getElementById('pkg').value,
                          alvo: document.getElementById('alvo').value})});
  const dados = await r.json();
  if(!r.ok){ erro.textContent = dados.erro || 'não consegui montar a ponte'; return; }
  plano = dados; ativa = plano.passos.length? 0 : -1;
  Object.keys(feitos).forEach(k=>delete feitos[k]);
  desenhar(); detalhe(); mostrarVarredura(null);
};
carregarDemo();
</script>
</body>
</html>
"##;
