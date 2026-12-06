import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import ts from 'typescript';

const read = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8');
const pkg = JSON.parse(read('package.json'));
assert.equal(JSON.parse(read('package-lock.json')).packages[''].version, pkg.version, 'npm lockfile version');
assert.ok(read('Cargo.toml').includes('version = "' + pkg.version + '"'), 'Cargo workspace version');
const size = execFileSync(process.execPath, ['scripts/size.mjs'], { encoding: 'utf8' }).trim();
assert.ok(read('README.md').includes(size), 'README metrics must match npm run size');
const integrity = 'sha384-' + createHash('sha384').update(read('homly.min.js'), 'utf8').digest('base64');
const gettingStarted = read('docs/getting-started.md');
assert.ok(gettingStarted.includes('@v' + pkg.version + '/homly.min.js'), 'CDN example must pin this version');
assert.deepEqual([...new Set(gettingStarted.match(/sha384-[A-Za-z0-9+/]{64}/g))], [integrity], 'CDN integrity must match the built ESM');

const codes = Object.keys(JSON.parse(read('errors.json'))).sort();
const sourceCodes = [...new Set(read('homly.js').match(/\bH\d{3}\b/g))].sort();
const docsCodes = [...read('docs/api-reference.md').matchAll(/^\| .(H\d{3}). \|/gm)].map(match => match[1]).sort();
assert.deepEqual(sourceCodes, codes, 'errors.json must describe every code in homly.js');
assert.deepEqual(docsCodes, codes, 'API reference must list every code in errors.json exactly once');

const compilerOptions = {
  strict: true,
  noEmit: true,
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.NodeNext,
  moduleResolution: ts.ModuleResolutionKind.NodeNext,
};
const program = ts.createProgram(['homly.d.ts', 'bindings/js/index.d.ts', 'tests/types/contracts.mts'], compilerOptions);
const diagnostics = ts.getPreEmitDiagnostics(program);
assert.equal(diagnostics.length, 0, ts.formatDiagnosticsWithColorAndContext(diagnostics, {
  getCurrentDirectory: () => process.cwd(),
  getCanonicalFileName: (file) => file,
  getNewLine: () => '\n',
}));

globalThis.HTMLElement ??= class {};
const runtime = await import('../homly.js');
const browserDeclarations = program.getSourceFile('homly.d.ts').statements;
const publicNames = (object) => Object.getOwnPropertyNames(object).filter(
  name => !name.startsWith('_') && !['length', 'name', 'prototype', 'constructor'].includes(name),
);

const checker = program.getTypeChecker();
const ssrModule = checker.getSymbolAtLocation(program.getSourceFile('bindings/js/index.d.ts'));
const ssrTypes = checker.getExportsOfModule(ssrModule);

let publicMembers = 0;
for (const [name, entity] of Object.entries(runtime)) {
  const declaration = browserDeclarations.find(node => ts.isClassDeclaration(node) && node.name?.text === name);
  assert.ok(declaration, 'missing public class ' + name);
  const reexport = ssrTypes.find(symbol => symbol.name === name);
  assert.ok(reexport, 'missing CSR type re-export from the SSR entry: ' + name);
  assert.equal(checker.getAliasedSymbol(reexport), checker.getSymbolAtLocation(declaration.name),
    'the SSR entry must re-export the canonical declaration: ' + name);
  for (const [isStatic, object] of [[true, entity], [false, entity.prototype]]) {
    const names = new Set(declaration.members.filter(
      node => !!node.modifiers?.some(mod => mod.kind === ts.SyntaxKind.StaticKeyword) === isStatic,
    ).map(node => node.name?.getText()));
    for (const key of publicNames(object)) {
      assert.ok(names.has(key), 'missing declaration for ' + name + (isStatic ? '.' : '#') + key);
      publicMembers++;
    }
  }
}
const ssr = await import('../bindings/js/index.mjs');
const ssrDeclarations = program.getSourceFile('bindings/js/index.d.ts').statements;
for (const name of Object.keys(ssr)) {
  assert.ok(ssrDeclarations.some(node =>
    (ts.isClassDeclaration(node) || ts.isFunctionDeclaration(node)) && node.name?.text === name,
  ), 'missing declaration for SSR export ' + name);
}
console.log('✓ API: ' + codes.length + ' error codes, ' + publicMembers + ' browser members, ' + Object.keys(ssr).length + ' SSR exports');
