import { useEffect, useState } from "react";

export function Preco({ valor }) {
  const [formatado, setFormatado] = useState("");
  useEffect(() => {
    setFormatado(valor.toLocaleString("pt-BR", { style: "currency", currency: "BRL" }));
  }, [valor]);
  return <strong>{formatado}</strong>;
}
