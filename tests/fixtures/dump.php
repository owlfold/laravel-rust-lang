<?php

/**
 * What PHP Laravel's translator answers for tests/lang, made with Laravel's own Translator and
 * FileLoader. Writes the export (tests/export/*.json, with export/lang-export.php's functions) and
 * the expected answers (tests/fixtures/laravel.json).
 *
 *   php tests/fixtures/dump.php /path/to/laravel-app/vendor/autoload.php
 */

use Composer\InstalledVersions;
use Illuminate\Filesystem\Filesystem;
use Illuminate\Translation\FileLoader;
use Illuminate\Translation\Translator;

require $argv[1] ?? __DIR__.'/../../vendor/autoload.php';
define('OWLFOLD_LANG_EXPORT_LIBRARY', true);
require __DIR__.'/../../export/lang-export.php';

$root = dirname(__DIR__);
$loader = new FileLoader(new Filesystem, $root.'/lang');
$translator = new Translator($loader, 'en');
$translator->setFallback('en');

$locales = owlfold_lang_locales($loader);
is_dir($root.'/export') || mkdir($root.'/export');
foreach ($locales as $locale) {
    file_put_contents("{$root}/export/{$locale}.json", owlfold_lang_encode(owlfold_lang_export($loader, $locale)));
}

$keys = [
    'messages', 'messages.welcome', 'messages.apples', 'messages.ranges', 'messages.empty',
    'messages.only_en', 'messages.nested', 'messages.nested.title', 'messages.nested.deeper',
    'messages.nested.deeper.line', 'messages.list', 'messages.list.1', 'messages.empty_list',
    'messages.shout', 'Save', 'Hello, :name', 'Blank', 'no.such.key', 'Not translated at all',
];
$replace = ['name' => 'ada lovelace', 'thing' => 'ёлка'];
$numbers = [0, 1, 2, 3, 4, 5, 6, 10, 11, 12, 13, 14, 19, 20, 21, 22, 25, 100, 101, 102, 103, 111, 112, 1000, -1, -2, -5];
$plural = ['messages.apples', 'messages.ranges'];

$lines = [];
$choices = [];
foreach (array_merge($locales, ['xx']) as $locale) {
    foreach ($keys as $key) {
        $lines[] = ['locale' => $locale, 'key' => $key, 'value' => $translator->get($key, [], $locale)];
        $lines[] = ['locale' => $locale, 'key' => $key, 'replace' => $replace, 'value' => $translator->get($key, $replace, $locale)];
        $lines[] = ['locale' => $locale, 'key' => $key, 'has_for_locale' => $translator->hasForLocale($key, $locale)];
    }
    foreach ($plural as $key) {
        foreach ($numbers as $n) {
            $choices[] = ['locale' => $locale, 'key' => $key, 'number' => $n, 'value' => $translator->choice($key, $n, [], $locale)];
        }
    }
    $choices[] = ['locale' => $locale, 'key' => 'messages.apples', 'number' => 3, 'replace' => ['count' => 'three'], 'value' => $translator->choice('messages.apples', 3, ['count' => 'three'], $locale)];
}

echo json_encode([
    'laravel' => InstalledVersions::getPrettyVersion('laravel/framework'),
    'locales' => $locales,
    'lines' => $lines,
    'choices' => $choices,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES), "\n";
