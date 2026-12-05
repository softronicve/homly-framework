import { createHash } from 'node:crypto';
import { lstat, readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const framework = fileURLToPath(new URL('../', import.meta.url));
const portal = process.argv[2]
  ? resolve(process.argv[2])
  : fileURLToPath(new URL('../../myhomly.com/', import.meta.url));
const artifacts = [
  ['homly.min.js', 'public/assets/vendor/homly.min.js'],
  ['renderers/homly.php', 'src/vendor/homly.php'],
  ['renderers/homly-ffi.php', 'src/vendor/homly-ffi.php', true],
];

async function sha256(path) {
  return createHash('sha256').update(await readFile(path)).digest('hex');
}

for (const [source, copy, optional] of artifacts) {
  try {
    if (optional) {
      try {
        const entry = await lstat(resolve(portal, copy));
        if (!entry.isFile()) throw new Error(`${copy}: se esperaba un archivo regular`);
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        console.log(`${copy}: adaptador opcional ausente`);
        continue;
      }
    }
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
