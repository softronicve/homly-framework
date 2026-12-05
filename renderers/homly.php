<?php

declare(strict_types=1);

namespace Homly;

/** A renderer refused an input or expansion limit. */
final class LimitExceeded extends \RuntimeException
{
    public function __construct(public readonly string $limit, string $message, ?\Throwable $previous = null)
    {
        parent::__construct($message, previous: $previous);
    }
}

/** PHP 8.4 renderer for the Homly hydration protocol. */
final class Render
{
    public const MAX_TEMPLATE_BYTES = 256 * 1024;

    private const MAX_STATE_BYTES = 1024 * 1024;
    private const MAX_DEPTH = 64;
    private const MAX_LOOP_ITEMS = 10000;
    private const MAX_RENDERED_BYTES = 8 * 1024 * 1024;
    private const MAX_RENDERED_NODES = 100000;
    private const HREF_ATTRS = ['href', 'xlink:href'];
    private const SRC_ATTRS = ['src', 'poster'];
    private const FORM_ATTRS = ['action', 'formaction'];
    private const SAFE_DATA_IMAGE = '#^data:image/(?:png|jpe?g|gif|webp|avif|bmp|x-icon);#i';
    private const RAW_TEXT = ['script', 'style', 'xmp', 'iframe', 'noembed', 'noframes', 'noscript', 'plaintext'];

    /** Render the component's inner HTML and optionally prepend its hydration seed. */
    public static function template(string $html, array $state, bool $seed = true): string
    {
        self::checkLimit('max_template_bytes', strlen($html), self::MAX_TEMPLATE_BYTES);
        $json = self::encodeState($state);
        $doc = \Dom\HTMLDocument::createEmpty();
        $root = $doc->createElement('div');
        $root->innerHTML = $html;
        $scope = (array) json_decode($json, false, self::MAX_DEPTH + 1, JSON_THROW_ON_ERROR);
        $budget = ['items' => 0, 'bytes' => strlen($html), 'nodes' => 0];
        self::bind($root, $scope, [], $doc, $budget, 0);

        $out = $root->innerHTML;
        if ($seed) {
            $seedJson = json_encode($scope === [] ? [] : (object) $scope, JSON_UNESCAPED_UNICODE | JSON_HEX_TAG | JSON_HEX_AMP | JSON_THROW_ON_ERROR);
            $out = '<script type="application/json" data-homly-state="">'.$seedJson.'</script>'.$out;
        }
        self::checkLimit('max_rendered_bytes', strlen($out), self::MAX_RENDERED_BYTES);

        return $out;
    }

    public static function fragment(string $html, array $state): string
    {
        return self::template($html, $state, seed: false);
    }

    /** @internal Shared JSON transport for the PHP FFI adapter. */
    public static function encodeState(array $state): string
    {
        try {
            $json = json_encode((object) $state, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES, self::MAX_DEPTH);
        } catch (\JsonException $error) {
            if ($error->getCode() === JSON_ERROR_DEPTH) {
                throw new LimitExceeded('max_nesting_depth', 'render limit exceeded: max_nesting_depth ('.self::MAX_DEPTH.')', previous: $error);
            }
            throw $error;
        }
        self::checkLimit('max_state_bytes', strlen($json), self::MAX_STATE_BYTES);

        return $json;
    }

    private static function bind(\Dom\Element $root, array $own, array $parent, \Dom\HTMLDocument $doc, array &$budget, int $depth): void
    {
        $state = $own + $parent;
        $pending = [];
        self::pushChildren($root, $depth + 1, $pending);
        $lists = [];
        while ($pending !== []) {
            [$node, $level] = array_pop($pending);
            self::checkLimit('max_nesting_depth', $level, self::MAX_DEPTH);
            self::charge($budget, 1 + $node->attributes->length, 0);
            $name = $node->localName;
            if ($node->hasAttribute('data-homly-ssr') && str_contains($name, '-')) continue;
            self::bindElement($node, $state, $budget);

            if ($name === 'template') {
                if ($node->hasAttribute('data-for')) $lists[] = [$node, $level];
            } elseif (!in_array($name, self::RAW_TEXT, true)) {
                self::pushChildren($node, $level + 1, $pending);
            }
        }

        foreach ($lists as [$template, $level]) {
            self::bindList($template, $own, $doc, $budget, $level);
        }
    }

    private static function pushChildren(\Dom\Element $node, int $depth, array &$pending): void
    {
        for ($child = $node->lastElementChild; $child !== null; $child = $child->previousElementSibling) {
            $pending[] = [$child, $depth];
        }
    }

    private static function bindElement(\Dom\Element $node, array $state, array &$budget): void
    {
        $key = $node->getAttribute('data-bind');
        if ($key !== null && array_key_exists($key, $state)) {
            if (in_array($node->localName, self::RAW_TEXT, true)) {
                throw new \InvalidArgumentException("data-bind is unsafe on <{$node->localName}>");
            }
            $value = self::htmlValue(self::text($state[$key]));
            self::charge($budget, 1, strlen($value));
            $node->textContent = $value;
        }

        $key = $node->getAttribute('data-if');
        if ($key !== null && array_key_exists($key, $state)) {
            if (self::truthy($state[$key])) $node->removeAttribute('hidden');
            else {
                self::charge($budget, 1, strlen('hidden'));
                $node->setAttribute('hidden', '');
            }
        }

        $classes = $node->getAttribute('data-bind-class');
        if ($classes !== null) {
            $original = $node->getAttribute('class') ?? '';
            $tokens = preg_split('/[\x09\x0a\x0c\x0d\x20]+/', $original, flags: PREG_SPLIT_NO_EMPTY);
            $changed = false;
            foreach (self::pairs($classes) as [$class, $key]) {
                if (!array_key_exists($key, $state) || preg_match('/[\x09\x0a\x0c\x0d\x20]/', $class)) continue;
                $present = in_array($class, $tokens, true);
                if ($present === self::truthy($state[$key])) continue;
                if ($present) $tokens = array_values(array_filter($tokens, static fn ($token) => $token !== $class));
                else $tokens[] = $class;
                $changed = true;
            }
            if ($changed) {
                $class = implode(' ', $tokens);
                self::charge($budget, 1, strlen($class));
                $node->setAttribute('class', $class);
            }
        }

        $attrs = $node->getAttribute('data-bind-attr');
        if ($attrs !== null) {
            foreach (self::pairs($attrs, attributes: true) as [$attr, $key]) {
                if (array_key_exists($key, $state)) self::applyAttr($node, $attr, $state[$key], $budget);
            }
        }
    }

    private static function bindList(\Dom\Element $template, array $own, \Dom\HTMLDocument $doc, array &$budget, int $level): void
    {
        $arrayKey = $template->getAttribute('data-for');
        $keyField = $template->getAttribute('data-key');
        if ($keyField === null || $keyField === '') {
            throw new \InvalidArgumentException("data-for=\"$arrayKey\" requiere data-key");
        }
        $items = $own[$arrayKey] ?? null;
        if (!is_array($items) || $items === []) return;
        $budget['items'] += count($items);
        self::checkLimit('max_loop_items', $budget['items'], self::MAX_LOOP_ITEMS);

        $markup = $template->innerHTML;
        preg_match('/\A(?:\s|<!--.*?-->)*<([a-z]+)\b/is', $markup, $match);
        // HTML5 fragment parsing needs a table context for table row roots.
        $context = match (strtolower($match[1] ?? '')) {
            'tr' => 'tbody',
            'td', 'th' => 'tr',
            'caption', 'colgroup', 'tbody', 'thead', 'tfoot' => 'table',
            'col' => 'colgroup',
            default => 'div',
        };
        $source = $doc->createElement($context);
        self::charge($budget, 4, strlen($markup));
        $source->innerHTML = $markup;
        $prototype = $source->firstElementChild;
        if ($prototype === null) return;
        $wrapper = $doc->createElement($context);
        $rowMarkup = $doc->saveHtml($prototype);
        $rowBytes = strlen($rowMarkup);
        $indexName = $template->getAttribute('data-index');
        $seen = [];
        $anchor = $template;
        foreach ($items as $index => $item) {
            if (!is_array($item) && !($item instanceof \stdClass)) continue;
            $row = (array) $item;
            if (!isset($row[$keyField])) continue;
            $key = self::htmlValue(self::text($row[$keyField]));
            self::charge($budget, 0, strlen($key));
            if (isset($seen[$key])) continue;
            $seen[$key] = true;

            self::charge($budget, 1, $rowBytes + strlen($key) + strlen('data-homly-key'));
            $wrapper->innerHTML = $rowMarkup;
            $node = $wrapper->firstElementChild;
            if ($indexName !== null && $indexName !== '') $row[$indexName] = $index;
            self::bind($wrapper, $row, $own, $doc, $budget, $level);
            $node->setAttribute('data-homly-key', $key);
            $anchor->after($node);
            $anchor = $node;
            $wrapper->replaceChildren();
        }
    }

    private static function pairs(string $spec, bool $attributes = false): iterable
    {
        foreach (explode(',', $spec) as $pair) {
            $separator = $attributes ? strrpos($pair, ':') : strpos($pair, ':');
            if ($separator === false) continue;
            $name = self::trim($pair, 0, $separator);
            $key = self::trim($pair, $separator + 1);
            if ($name !== '' && $key !== '') yield [$name, $key];
        }
    }

    private static function applyAttr(\Dom\Element $el, string $attr, mixed $val, array &$budget): void
    {
        if (preg_match('~[\p{Cc}\p{Z}\s"\'<>/=\x60]~u', $attr)) return;
        $name = strtolower($attr);
        $xlink = $name === 'xlink:href' && $el->namespaceURI !== 'http://www.w3.org/1999/xhtml'
            ? 'http://www.w3.org/1999/xlink' : null;
        $isAria = str_starts_with($name, 'aria-');
        $omitted = $val === null || $val === '' || ($val === false && !$isAria);
        $text = $omitted || (is_bool($val) && !$isAria) ? '' : self::text($val);
        if ($omitted || !self::attrAllowed($name, $text)) {
            if ($xlink !== null) $el->removeAttributeNS($xlink, 'href');
            else $el->removeAttribute($attr);
            return;
        }

        $text = self::htmlValue($text);
        self::charge($budget, 1, strlen($attr) + strlen($text));
        if ($xlink !== null) $el->setAttributeNS($xlink, 'xlink:href', $text);
        else $el->setAttribute($attr, $text);
    }

    private static function attrAllowed(string $name, string $val): bool
    {
        if (str_starts_with($name, 'on') || $name === 'srcdoc') return false;
        if (!in_array($name, [...self::HREF_ATTRS, ...self::SRC_ATTRS, ...self::FORM_ATTRS], true)) return true;
        if (str_contains($val, '\\') || preg_match('/[\x00-\x1f\x7f]/', $val)) return false;
        $str = self::trim($val);
        if ($str === '' || str_starts_with($str, '//')) return false;
        if (in_array($name, self::SRC_ATTRS, true) && preg_match(self::SAFE_DATA_IMAGE, $str)) return true;

        if (!preg_match('/^([a-z][a-z0-9+.-]*):/i', $str, $scheme)) {
            return !preg_match('#^[^/?\#]*:#', $str);
        }
        $scheme = strtolower($scheme[1]);
        if ($scheme === 'https' || $scheme === 'http') {
            if (!preg_match('#^https?://[^/?\#]+#i', $str)) return false;
            $parts = parse_url($str);
            $host = is_array($parts) ? strtolower(rawurldecode($parts['host'] ?? '')) : '';
            if ($host === '' || preg_match('~[\x00-\x20\x7f%/#?@\\\\]~', $host)) return false;
            if (str_starts_with($host, '[')) {
                if (!str_ends_with($host, ']') || !filter_var(substr($host, 1, -1), FILTER_VALIDATE_IP, FILTER_FLAG_IPV6)) return false;
            } elseif (strpbrk($host, ':[]<>^|') !== false) {
                return false;
            }
            if ($scheme === 'https') return true;
            $local = getenv('MYHOMLY_ENV') === 'local' || getenv('HOMLY_ENV') === 'local';

            return $local && ($host === 'localhost' || $host === '127.0.0.1' || str_ends_with($host, '.localhost')
                || (str_starts_with($host, '[') && inet_pton(substr($host, 1, -1)) === inet_pton('::1')));
        }

        return in_array($name, self::HREF_ATTRS, true) && ($scheme === 'mailto' || $scheme === 'tel')
            && self::trim($str, strlen($scheme) + 1) !== '';
    }

    private static function trim(string $value, int $start = 0, ?int $length = null): string
    {
        return preg_replace('/\A[\p{Z}\x{FEFF}\x09-\x0d]+|[\p{Z}\x{FEFF}\x09-\x0d]+\z/u', '', substr($value, $start, $length));
    }

    private static function truthy(mixed $value): bool
    {
        return $value !== null && $value !== false && $value !== '' && $value !== 0 && $value !== 0.0;
    }

    private static function htmlValue(string $value): string
    {
        return str_replace("\0", "\u{fffd}", $value);
    }

    private static function text(mixed $value): string
    {
        return match (true) {
            $value === null => '',
            is_bool($value) => $value ? 'true' : 'false',
            is_array($value) => implode(',', array_map(self::text(...), $value)),
            is_object($value) => '[object Object]',
            is_int($value), is_float($value) => self::numberText((float) $value),
            default => $value,
        };
    }

    private static function numberText(float $number): string
    {
        if ($number == 0.0) return '0';
        $value = json_encode($number, JSON_THROW_ON_ERROR);
        if (!str_contains($value, 'e')) return $value;
        [$mantissa, $exponent] = explode('e', $value);
        if (str_ends_with($mantissa, '.0')) $mantissa = substr($mantissa, 0, -2);
        $power = (int) $exponent;
        if ($power < -6 || $power >= 21) return $mantissa.'e'.($power >= 0 ? '+' : '').$power;

        $sign = $number < 0 ? '-' : '';
        $unsigned = ltrim($mantissa, '-');
        $dot = strpos($unsigned, '.');
        $position = ($dot !== false ? $dot : strlen($unsigned)) + $power;
        $digits = str_replace('.', '', $unsigned);
        if ($position <= 0) return $sign.'0.'.str_repeat('0', -$position).$digits;
        if ($position >= strlen($digits)) return $sign.str_pad($digits, $position, '0');

        return $sign.substr($digits, 0, $position).'.'.substr($digits, $position);
    }

    private static function charge(array &$budget, int $nodes, int $bytes): void
    {
        $budget['nodes'] += $nodes;
        $budget['bytes'] += $bytes;
        self::checkLimit('max_rendered_nodes', $budget['nodes'], self::MAX_RENDERED_NODES);
        self::checkLimit('max_rendered_bytes', $budget['bytes'], self::MAX_RENDERED_BYTES);
    }

    private static function checkLimit(string $name, int $used, int $maximum): void
    {
        if ($used > $maximum) {
            throw new LimitExceeded($name, "render limit exceeded: $name ($maximum)");
        }
    }
}
