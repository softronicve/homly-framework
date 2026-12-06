<?php

declare(strict_types=1);

namespace Homly;

require_once __DIR__ . '/homly.php';

/** Optional PHP 8.4 adapter for a local, verified Homly SSR release binary. */
final class RenderFfi
{
    private const CDEF = '
        char *homly_ssr_render(const char *, const char *, const char *);
        void homly_ssr_free_string(char *);
    ';

    /** @var array<string, \FFI> */
    private static array $bindings = [];

    private readonly ?\FFI $ffi;

    /**
     * Paths come from deployment configuration. Keep both files in a directory
     * the PHP worker cannot write. Defaults to SHA256SUMS next to the binary.
     */
    public function __construct(?string $library = null, ?string $manifest = null)
    {
        $this->ffi = self::load($library, $manifest);
    }

    /** Generate a verified header for ffi.preload before starting PHP-FPM. */
    public static function preloadHeader(string $library, ?string $manifest = null): string
    {
        $path = self::verifiedPath($library, $manifest);
        if ($path === null) {
            throw new \RuntimeException('Homly SSR library is unavailable for preloading');
        }
        if (strpbrk($path, "\"\r\n\\") !== false) {
            throw new \InvalidArgumentException('Homly FFI preload requires a Unix library path without quotes or newlines');
        }
        $scope = self::scopeName($library, $manifest);

        return "#define FFI_SCOPE \"$scope\"\n#define FFI_LIB \"$path\"\n".self::CDEF;
    }

    public function template(string $html, array $state, bool $seed = true): string
    {
        if (str_contains($html, "\0")) {
            throw new \InvalidArgumentException('Homly SSR template contains a NUL byte');
        }
        if ($this->ffi === null) {
            return Render::template($html, $state, $seed);
        }
        if (strlen($html) > Render::MAX_TEMPLATE_BYTES) {
            throw new LimitExceeded('max_template_bytes', 'render limit exceeded: max_template_bytes ('.Render::MAX_TEMPLATE_BYTES.')');
        }
        $json = Render::encodeState($state);
        $options = json_encode([
            'seed' => $seed,
            'local' => getenv('MYHOMLY_ENV') === 'local' || getenv('HOMLY_ENV') === 'local',
        ], JSON_THROW_ON_ERROR);
        $response = $this->ffi->homly_ssr_render($html, $json, $options);
        if ($response === null || \FFI::isNull($response)) {
            throw new \RuntimeException('Homly SSR returned a null response');
        }
        try {
            $result = json_decode(\FFI::string($response), true, 8, JSON_THROW_ON_ERROR);
        } finally {
            $this->ffi->homly_ssr_free_string($response);
        }

        if (($result['ok'] ?? null) === true && is_string($result['html'] ?? null)) {
            return $result['html'];
        }
        if (($result['ok'] ?? null) === false && is_string($result['error'] ?? null)) {
            if (($result['error_code'] ?? null) === 'limit_exceeded' && is_string($result['limit'] ?? null)) {
                throw new LimitExceeded($result['limit'], $result['error']);
            }
            throw new \RuntimeException($result['error']);
        }
        throw new \RuntimeException('Homly SSR returned a malformed response');
    }

    public function fragment(string $html, array $state): string
    {
        return $this->template($html, $state, seed: false);
    }

    private static function load(?string $library, ?string $manifest): ?\FFI
    {
        if ($library === null || ($mode = self::ffiMode()) === null) return null;
        $scope = self::scopeName($library, $manifest);
        if (isset(self::$bindings[$scope])) return self::$bindings[$scope];

        $preloaded = self::preloaded($scope);
        if ($preloaded !== null) return self::$bindings[$scope] = $preloaded;
        // FPM requires a persistent scope so requests never load a library.
        if (PHP_SAPI === 'fpm-fcgi' || ($mode === 'preload' && PHP_SAPI !== 'cli')) return null;
        $path = self::verifiedPath($library, $manifest);

        return $path === null ? null : (self::$bindings[$scope] = \FFI::cdef(self::CDEF, $path));
    }

    private static function ffiMode(): ?string
    {
        if (!class_exists(\FFI::class, false)) return null;
        $mode = strtolower((string) ini_get('ffi.enable'));

        return in_array($mode, ['1', 'true', 'on', 'yes', 'preload'], true) ? $mode : null;
    }

    private static function preloaded(string $scope): ?\FFI
    {
        try {
            return \FFI::scope($scope);
        } catch (\FFI\Exception) {
            return null;
        }
    }

    private static function scopeName(string $library, ?string $manifest): string
    {
        return 'HOMLY_SSR_'.hash('sha256', $library."\0".($manifest ?? ''));
    }

    private static function verifiedPath(string $library, ?string $manifest): ?string
    {
        $path = realpath($library);
        if ($path === false || !is_file($path)) return null;
        self::verify($path, $manifest ?? dirname($path) . '/SHA256SUMS');

        return $path;
    }

    private static function verify(string $library, string $manifest): void
    {
        $path = realpath($manifest);
        if ($path === false || !is_file($path) || !is_readable($path)) {
            throw new \RuntimeException('Homly SSR SHA256SUMS manifest is unavailable');
        }
        $contents = file_get_contents($path, length: 65537);
        if ($contents === false || strlen($contents) > 65536) {
            throw new \RuntimeException('Homly SSR SHA256SUMS manifest is invalid');
        }

        $expected = null;
        $filename = basename($library);
        foreach (preg_split('/\r?\n/', $contents, flags: PREG_SPLIT_NO_EMPTY) as $line) {
            if (!preg_match('/\A([a-f0-9]{64}) [ *]([a-z0-9._-]+)\z/i', $line, $entry)) {
                throw new \RuntimeException('Homly SSR SHA256SUMS manifest is invalid');
            }
            if ($entry[2] !== $filename) continue;
            if ($expected !== null) {
                throw new \RuntimeException('Homly SSR SHA256SUMS has duplicate entries for the binary');
            }
            $expected = strtolower($entry[1]);
        }
        $actual = hash_file('sha256', $library);
        if ($expected === null || $actual === false || !hash_equals($expected, $actual)) {
            throw new \RuntimeException('Homly SSR binary failed SHA-256 verification');
        }
    }
}
