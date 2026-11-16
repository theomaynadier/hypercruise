#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build/classes
python3 - <<'PY'
from pathlib import Path
modules = ['brouter-util', 'brouter-codec', 'brouter-expressions', 'brouter-mapaccess', 'brouter-core', 'brouter-server']
files = sorted(str(p) for module in modules for p in Path(module, 'src/main/java').rglob('*.java'))
files.append('ThermalChecks.java')
Path('build/sources.txt').write_text('\n'.join(files)+'\n')
PY
javac --release 11 -d build/classes @build/sources.txt
java -cp build/classes btools.router.ThermalChecks profiles/lookups.dat profiles/hypercruise-306-thermal.brf
jar --create --file Hypercruise-BRouter-306-prototype.jar --main-class btools.server.BRouter -C build/classes .
