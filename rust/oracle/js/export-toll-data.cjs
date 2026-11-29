#!/usr/bin/env node
/* Exporte app/assets/toll-data.js en JSON pour hc-core (rust/crates/hc-core/data/toll-data.json). */
'use strict';
const fs = require('fs');
const path = require('path');
const root = path.resolve(__dirname, '../../..');
require(path.join(root, 'app/assets/toll-data.js'));
const out = path.join(root, 'rust/crates/hc-core/data/toll-data.json');
fs.writeFileSync(out, JSON.stringify(globalThis.HCTollData));
console.log('écrit', out, fs.statSync(out).size, 'octets');
