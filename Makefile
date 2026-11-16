SHELL := /bin/bash
SDK ?= $(HOME)/Android/Sdk
export HYPER_SDK ?= $(SDK)
export HC_GRAPH ?= $(CURDIR)/data/maps/benchmark-data

JS_TESTS := mixed-routing-0825.cjs ui-local-vm-test.js reroute-089.cjs reroute-ui-089.cjs \
            nav-camera-0815.cjs nav-motion-088.cjs speed-limit-0819.cjs speed-limit-ui-0819.cjs \
            navigation-hud-0820.cjs

.PHONY: help setup sdk deps check test test-native benchmark build build-hardened docker clean

help:
	@echo "make setup          SDK Android + dépendances npm (security/)"
	@echo "make check          vérifie l'environnement de build"
	@echo "make test           tests JS (routage, UI, navigation)"
	@echo "make build          APK de dev (D8, assets non obfusqués)"
	@echo "make build-hardened APK renforcé (R8 + Terser), exige signing/"
	@echo "make test-native    contrôles natifs d'allure/accès (après build)"
	@echo "make benchmark      benchmark moteur réel (cartes RD5 requises)"
	@echo "make docker         build renforcé reproductible via Docker"

setup: sdk deps

sdk:
	@test -f $(SDK)/build-tools/35.0.0/aapt2 && test -f $(SDK)/platforms/android-35/android.jar \
	  || { echo "SDK absent dans $(SDK) : voir docs/ENVIRONNEMENT.md"; exit 1; }

deps:
	cd security && npm install --ignore-scripts --no-audit --no-fund

check:
	bash security/check-build-env.sh

test:
	@fail=0; for t in $(JS_TESTS); do \
	  if node tests/$$t >/tmp/hc-test.log 2>&1; then echo "PASS $$t"; \
	  else echo "FAIL $$t"; tail -5 /tmp/hc-test.log; fail=1; fi; done; exit $$fail

build: sdk
	bash build.sh

build-hardened: sdk deps
	HYPER_HARDENED=1 HYPER_REQUIRE_SIGNING_KEY=1 bash build.sh

test-native:
	java --module jdk.compiler/com.sun.tools.javac.Main --release 11 -classpath build/classes -d build/classes \
	  tests/ProfilePolicy0824.java tests/BenchmarkRouter0825.java
	java -cp build/classes btools.router.ProfilePolicy0824 app/assets/routing

benchmark:
	node tests/benchmark-0825.cjs

docker:
	bash compile-docker.sh

clean:
	rm -rf build output
