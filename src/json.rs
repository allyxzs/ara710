//! Parser JSON próprio (só stdlib) + escape para saída JSON.

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Bool(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
}

impl Valor {
    pub fn get(&self, chave: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(pares) => pares.iter().find(|(k, _)| k == chave).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }
    pub fn objeto(&self) -> Option<&Vec<(String, Valor)>> {
        match self {
            Valor::Objeto(p) => Some(p),
            _ => None,
        }
    }
}

pub struct Parser<'a> {
    b: &'a [u8],
    pos: usize,
}

pub fn analisar(entrada: &str) -> Result<Valor, String> {
    let mut p = Parser { b: entrada.as_bytes(), pos: 0 };
    p.espacos();
    let v = p.valor()?;
    p.espacos();
    if p.pos != p.b.len() {
        return Err(format!("lixo após o JSON na posição {}", p.pos));
    }
    Ok(v)
}

impl<'a> Parser<'a> {
    fn espacos(&mut self) {
        while self.pos < self.b.len() && matches!(self.b[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }
    fn espiar(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }
    fn esperar(&mut self, c: u8) -> Result<(), String> {
        self.espacos();
        if self.espiar() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("esperava '{}' na posição {}", c as char, self.pos))
        }
    }
    fn valor(&mut self) -> Result<Valor, String> {
        self.espacos();
        match self.espiar() {
            Some(b'{') => self.objeto(),
            Some(b'[') => self.lista(),
            Some(b'"') => Ok(Valor::Texto(self.cadeia()?)),
            Some(b't') => self.literal("true", Valor::Bool(true)),
            Some(b'f') => self.literal("false", Valor::Bool(false)),
            Some(b'n') => self.literal("null", Valor::Nulo),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.numero(),
            _ => Err(format!("valor JSON inválido na posição {}", self.pos)),
        }
    }
    fn literal(&mut self, palavra: &str, v: Valor) -> Result<Valor, String> {
        if self.b[self.pos..].starts_with(palavra.as_bytes()) {
            self.pos += palavra.len();
            Ok(v)
        } else {
            Err(format!("literal inválido na posição {}", self.pos))
        }
    }
    fn numero(&mut self) -> Result<Valor, String> {
        let inicio = self.pos;
        while self.pos < self.b.len()
            && matches!(self.b[self.pos], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.b[inicio..self.pos]).unwrap_or("");
        s.parse::<f64>()
            .map(Valor::Numero)
            .map_err(|_| format!("número inválido: {}", s))
    }
    fn hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.b.len() {
            return Err("escape \\u incompleto".into());
        }
        let s = std::str::from_utf8(&self.b[self.pos..self.pos + 4]).unwrap_or("");
        self.pos += 4;
        u32::from_str_radix(s, 16).map_err(|_| "escape \\u inválido".to_string())
    }
    fn cadeia(&mut self) -> Result<String, String> {
        self.esperar(b'"')?;
        let mut out = String::new();
        loop {
            let c = self.espiar().ok_or("cadeia sem fechamento")?;
            self.pos += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = self.espiar().ok_or("escape incompleto")?;
                    self.pos += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp)
                                && self.b[self.pos..].starts_with(b"\\u")
                            {
                                self.pos += 2;
                                let baixo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&baixo) {
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (baixo - 0xDC00);
                                }
                            }
                            out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        _ => return Err("escape inválido".into()),
                    }
                }
                _ => {
                    // Recompõe o caractere UTF-8 a partir do byte inicial.
                    let inicio = self.pos - 1;
                    let extra = if c >= 0xF0 { 3 } else if c >= 0xE0 { 2 } else if c >= 0xC0 { 1 } else { 0 };
                    let fim = (inicio + 1 + extra).min(self.b.len());
                    out.push_str(&String::from_utf8_lossy(&self.b[inicio..fim]));
                    self.pos = fim;
                }
            }
        }
    }
    fn objeto(&mut self) -> Result<Valor, String> {
        self.esperar(b'{')?;
        let mut pares = Vec::new();
        self.espacos();
        if self.espiar() == Some(b'}') {
            self.pos += 1;
            return Ok(Valor::Objeto(pares));
        }
        loop {
            self.espacos();
            let chave = self.cadeia()?;
            self.esperar(b':')?;
            let v = self.valor()?;
            pares.push((chave, v));
            self.espacos();
            match self.espiar() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Valor::Objeto(pares));
                }
                _ => return Err(format!("esperava ',' ou '}}' na posição {}", self.pos)),
            }
        }
    }
    fn lista(&mut self) -> Result<Valor, String> {
        self.esperar(b'[')?;
        let mut itens = Vec::new();
        self.espacos();
        if self.espiar() == Some(b']') {
            self.pos += 1;
            return Ok(Valor::Lista(itens));
        }
        loop {
            itens.push(self.valor()?);
            self.espacos();
            match self.espiar() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Valor::Lista(itens));
                }
                _ => return Err(format!("esperava ',' ou ']' na posição {}", self.pos)),
            }
        }
    }
}

/// Escapa uma cadeia para inclusão entre aspas num JSON de saída.
pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn campo_str(s: &str) -> String {
    format!("\"{}\"", escapar(s))
}

pub fn lista_str(itens: &[String]) -> String {
    let partes: Vec<String> = itens.iter().map(|i| campo_str(i)).collect();
    format!("[{}]", partes.join(","))
}
