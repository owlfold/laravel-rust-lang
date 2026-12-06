<?php

/**
 * Export a PHP Laravel application's translations for owlfold-laravel-lang.
 *
 * Writes one {locale}.json per locale: every group (lang/{locale}/*.php, plus the lines of
 * packages and of Laravel itself that the translator loads) and every JSON line
 * (lang/{locale}.json), exactly as the application's translator loads them.
 *
 *   php lang-export.php <laravel-app-folder> <output-folder> [--locales=en,ru] [--check]
 *
 * --locales  only these locales (default: every locale found in the lang folders)
 * --check    write nothing; exit with 1 when the export in <output-folder> is out of date
 *
 * It boots the application (bootstrap/app.php) to use its own translation loader, and only reads.
 * To use the functions from your own code, define OWLFOLD_LANG_EXPORT_LIBRARY before requiring it.
 */

use Illuminate\Contracts\Console\Kernel;
use Illuminate\Contracts\Translation\Loader;

/**
 * One locale's translations, in the export format.
 */
function owlfold_lang_export(Loader $loader, string $locale): array
{
    $names = [];
    foreach ($loader->paths() as $path) {
        foreach (glob("{$path}/{$locale}/*.php") ?: [] as $file) {
            $names[basename($file, '.php')] = true;
        }
    }
    $names = array_keys($names);
    sort($names);

    $groups = [];
    foreach ($names as $group) {
        $groups[$group] = $loader->load($locale, $group, '*');
    }

    return [
        'owlfold-laravel-lang' => 1,
        'locale' => $locale,
        'groups' => $groups === [] ? new stdClass : $groups,
        'json' => ($json = $loader->load($locale, '*', '*')) === [] ? new stdClass : $json,
    ];
}

/**
 * Every locale that has a lang/{locale} folder or a lang/{locale}.json file.
 */
function owlfold_lang_locales(Loader $loader): array
{
    $locales = [];
    $paths = array_unique(array_merge($loader->paths(), $loader->jsonPaths()));
    foreach ($paths as $path) {
        foreach (glob("{$path}/*", GLOB_ONLYDIR) ?: [] as $dir) {
            if (basename($dir) !== 'vendor') {
                $locales[basename($dir)] = true;
            }
        }
        foreach (glob("{$path}/*.json") ?: [] as $file) {
            $locales[basename($file, '.json')] = true;
        }
    }
    $locales = array_keys($locales);
    sort($locales);

    return $locales;
}

function owlfold_lang_encode(array $export): string
{
    return json_encode(
        $export,
        JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR
    )."\n";
}

if (defined('OWLFOLD_LANG_EXPORT_LIBRARY')) {
    return;
}

$args = array_values(array_filter(array_slice($argv, 1), fn ($a) => ! str_starts_with($a, '--')));
$options = array_filter(array_slice($argv, 1), fn ($a) => str_starts_with($a, '--'));
if (count($args) !== 2) {
    fwrite(STDERR, "Usage: php lang-export.php <laravel-app-folder> <output-folder> [--locales=en,ru] [--check]\n");
    exit(2);
}
[$root, $output] = $args;
$check = in_array('--check', $options, true);

require $root.'/vendor/autoload.php';
$app = require $root.'/bootstrap/app.php';
$app->make(Kernel::class)->bootstrap();
$loader = $app['translator']->getLoader();

$locales = owlfold_lang_locales($loader);
foreach ($options as $option) {
    if (str_starts_with($option, '--locales=')) {
        $locales = array_values(array_filter(explode(',', substr($option, 10))));
    }
}

$stale = [];
foreach ($locales as $locale) {
    $path = rtrim($output, '/')."/{$locale}.json";
    $json = owlfold_lang_encode(owlfold_lang_export($loader, $locale));
    if ((is_file($path) ? file_get_contents($path) : null) === $json) {
        continue;
    }
    $stale[] = $locale;
    if (! $check) {
        is_dir(dirname($path)) || mkdir(dirname($path), 0755, true);
        file_put_contents($path, $json);
    }
}

if ($check && $stale !== []) {
    fwrite(STDERR, 'Out of date: '.implode(', ', $stale)."\n");
    exit(1);
}
echo $stale === [] ? "Up to date.\n" : ($check ? '' : 'Written: '.implode(', ', $stale)."\n");
