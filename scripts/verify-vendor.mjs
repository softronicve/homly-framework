import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const framework = fileURLToPath(new URL('../', import.meta.url));
const portal = process.argv[2]
  ? resolve(process.argv[2])
  : fileURLToPath(new URL('../../myhomly.com/', import.meta.url));
const artifacts = [
  ['homly.min.js', 'public/assets/vendor/homly.min.js'],
  ['renderers/homly.php', 'src/vendor/homly.php'],
];

async function sha256(path) {
  return createHash('sha256').update(await readFile(path)).digest('hex');
}

for (const [source, copy] of artifacts) {
  try {
    const [expected, actual] = await Promise.all([
      sha256(resolve(framework, source)),
      sha256(resolve(portal, copy)),
    ]);
    if (expected !== actual) {
      console.error(`${copy}: se esperaba ${expected}, se obtuvo ${actual}`);
      process.exitCode = 1;
    } else {
      console.log(`${copy}: SHA-256 ${actual}`);
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
