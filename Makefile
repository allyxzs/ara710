# ARA 710 — Migrador de Framework
.PHONY: build test demo plano escanear serve grafico assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara710 demo

plano: build
	./bin/ara710 plano exemplo/package.json --alvo 19.1.0

escanear: build
	./bin/ara710 escanear exemplo/src --framework react

serve: build
	./bin/ara710 serve

grafico: build
	./bin/ara710 grafico assets/grafico.svg

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara710 grafico /tmp/grafico-710.svg
	diff assets/grafico.svg /tmp/grafico-710.svg

clean:
	cargo clean
