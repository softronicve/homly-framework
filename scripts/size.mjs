import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';

const read = path => readFileSync(new URL('../' + path, import.meta.url));
const lines = bytes => {
  const text = bytes.toString('utf8');
  return text === '' ? 0 : text.replace(/\r?\n$/, '').split(/\r?\n/).length;
};
const source = read('homly.js');
const minified = read('homly.min.js');
console.log('homly.js: ' + lines(source) + ' lines, ' + source.length + ' bytes');
console.log('homly.min.js: ' + lines(minified) + ' lines, ' + minified.length + ' bytes');
console.log('homly.min.js gzip -9: ' + gzipSync(minified, { level: 9 }).length + ' bytes');
