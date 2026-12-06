<?php

return [
    'welcome' => 'Welcome, :name!',
    'apples' => ':count apple|:count apples',
    'ranges' => '{0} No items|[1,4] A few items (:count)|[5,*] Many items (:count)',
    'empty' => '',
    'only_en' => 'English only',
    'nested' => [
        'title' => 'Nested title',
        'deeper' => ['line' => 'Deep :Thing'],
    ],
    'list' => ['First', 'Second', 'Third'],
    'empty_list' => [],
    'shout' => 'Hello :NAME and :Name',
];
