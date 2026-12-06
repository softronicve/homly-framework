<?php

declare(strict_types=1);

require __DIR__ . '/../renderers/homly-ffi.php';

use Homly\LimitExceeded;
use Homly\Render;
use Homly\RenderFfi;

function check(bool $ok, string $message): void
{
    if (!$ok) throw new RuntimeException($message);
    echo "✓ $message\n";
}

$template = '<p data-bind="x"></p>';
$state = ['x' => 'Red & Blue'];
$library = $argv[1] ?? null;
$manifest = $argv[2] ?? null;

$fallback = new RenderFfi(__DIR__ . '/missing-homly-ssr.so');
check($fallback->template($template, $state) === Render::template($template, $state), 'falls back when the binary is missing');
check($fallback->fragment($template, $state) === Render::fragment($template, $state), 'passes fragment mode to the fallback');

$parity = [
    [
        '<div class="keep old" hidden data-if="z" data-bind-class="old:off, new:z"></div>'
        .'<a href="/old" title="old" data-bind-attr="href:bad, title:gone"></a>'
        .'<input disabled data-bind-attr="disabled:off, aria-checked:off">',
        ['z' => '0', 'off' => false, 'gone' => null, 'bad' => 'ftp://example.com/item'],
        '<div class="keep new" data-if="z" data-bind-class="old:off, new:z"></div>'
        .'<a data-bind-attr="href:bad, title:gone"></a><input data-bind-attr="disabled:off, aria-checked:off" aria-checked="false">',
    ],
    [
        '<template data-for="items" data-key="id" data-index="i"><p data-bind="i"></p></template>',
        ['items' => [null, ['id' => null], ['id' => 0], ['id' => '0'], ['id' => '', 'i' => 90], ['id' => '']]],
        '<template data-for="items" data-key="id" data-index="i"><p data-bind="i"></p></template>'
        .'<p data-bind="i" data-homly-key="0">2</p><p data-bind="i" data-homly-key="">4</p>',
    ],
    [
        '<b data-bind="v"></b><i data-if="x" hidden></i><strong data-bind="n"></strong>',
        ['v' => [null, '0', (object) [], ["a\0b"]], 'x' => [], 'n' => 1e-6],
        '<b data-bind="v">,0,[object Object],a�b</b><i data-if="x"></i><strong data-bind="n">0.000001</strong>',
    ],
];
foreach ($parity as $index => [$source, $data, $expected]) {
    check($fallback->fragment($source, $data) === $expected, 'fallback follows shared binding semantics #'.($index + 1));
}

$loop = '<template data-for="rows" data-key="id"><p></p></template>';
$overLimit = ['rows' => array_fill(0, 10001, null)];
foreach ([
    'php' => static fn () => Render::fragment($loop, $overLimit),
    'ffi fallback' => static fn () => $fallback->fragment($loop, $overLimit),
] as $name => $render) {
    try {
        $render();
        throw new LogicException("$name accepted too many rows");
    } catch (LimitExceeded $error) {
        check($error->limit === 'max_loop_items', "$name raises a typed limit error");
    }
}

if ($library === null) exit(0);

if (($argv[3] ?? '') === 'disabled') {
    $fallback = new RenderFfi($library, __DIR__ . '/missing-manifest');
    check($fallback->template($template, $state) === Render::template($template, $state), 'uses PHP when FFI is disabled even with a binary present');
    exit(0);
}

$native = new RenderFfi($library, $manifest);
check($native->template($template, $state) === Render::template($template, $state), 'loads the verified library and renders a seed');
check($native->fragment($template, $state) === Render::fragment($template, $state), 'requests a native fragment without the seed');

foreach ($parity as $index => [$source, $data, $expected]) {
    check($native->fragment($source, $data) === $expected, 'native follows shared binding semantics #'.($index + 1));
}

$cachedManifest = tempnam(sys_get_temp_dir(), 'homly-cache-test-');
try {
    file_put_contents($cachedManifest, hash_file('sha256', $library).'  '.basename($library)."\n");
    new RenderFfi($library, $cachedManifest);
    file_put_contents($cachedManifest, 'unavailable SHA256SUMS');
    $cached = new RenderFfi($library, $cachedManifest);
    check($cached->fragment($template, $state) === Render::fragment($template, $state), 'reuses the verified binding in the same request');
} finally {
    unlink($cachedManifest);
}

try {
    $native->fragment($loop, $overLimit);
    throw new LogicException('native limit did not run');
} catch (LimitExceeded $error) {
    check($error->limit === 'max_loop_items', 'surfaces native limits without retrying in PHP');
}

try {
    $native->fragment("<p>\0</p>", $state);
    throw new LogicException('NUL was accepted');
} catch (InvalidArgumentException) {
    check(true, 'rejects NUL before calling the C ABI');
}

$wrongManifest = tempnam(sys_get_temp_dir(), 'homly-test-');
try {
    file_put_contents($wrongManifest, str_repeat('0', 64) . '  ' . basename($library) . "\n");
    try {
        new RenderFfi($library, $wrongManifest);
        throw new LogicException('unverified binary was accepted');
    } catch (RuntimeException $error) {
        check(str_contains($error->getMessage(), 'SHA-256'), 'rejects a mismatched digest');
    }

    try {
        new RenderFfi($library, __DIR__ . '/missing-manifest');
        throw new LogicException('missing manifest was accepted');
    } catch (RuntimeException $error) {
        check(str_contains($error->getMessage(), 'SHA256SUMS'), 'rejects a missing manifest when the binary is present');
    }
} finally {
    unlink($wrongManifest);
}
