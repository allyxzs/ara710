import React from "react";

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
