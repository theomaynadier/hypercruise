SHELL := /bin/bash
export HYPER_SDK ?= $(HOME)/Android/Sdk
export HC_GRAPH ?= $(CURDIR)/data/maps/benchmark-data
export HC_CHROME ?= $(shell command -v google-chrome chromium chromium-browser 2>/dev/null | head -1)

.PHONY: help setup test test-ui test-all format preview dev release version-check clean

help:
	@echo "make setup      dépendances npm (outils de dev + transformateurs JS épinglés)"
	@echo "make test       suites unitaires JS (sans clé, sans SDK, sans réseau)"
	@echo "make test-ui    suites navigateur (Chrome requis, voir HC_CHROME)"
	@echo "make preview    interface dans un navigateur : http://localhost:8765"
	@echo "make dev        APK de développement (paquet .dev, clé jetable)"
	@echo "make release    APK HARDENED distribuable (clé historique exigée dans signing/)"
	@echo "make format     formate JS/CSS/HTML/Java avec Prettier"

setup:
	PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm install --no-audit --no-fund
	cd security && npm install --ignore-scripts --no-audit --no-fund

test:
	node tests/run.cjs

test-ui:
	node tests/run.cjs --ui

test-all:
	node tests/run.cjs --all

format:
	npx prettier --write app/assets "app/src/**/*.java"

preview:
	node tools/preview/serve.cjs

version-check:
	node tools/set-version.cjs --check

dev:
	./build.sh dev

release:
	./build.sh release

clean:
	rm -rf build
