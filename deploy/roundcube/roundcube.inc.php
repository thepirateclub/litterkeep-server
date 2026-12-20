<?php
// Mounted at /var/roundcube/config/90-litterkeep.inc.php by compose.yaml.
// The CA bundle is mounted at /run/litterkeep/ca.pem.

$tls_options = [
    'ssl' => [
        'verify_peer' => true,
        'verify_peer_name' => true,
        'cafile' => '/run/litterkeep/ca.pem',
    ],
];

$config['imap_conn_options'] = $tls_options;
$config['smtp_conn_options'] = $tls_options;
$config['managesieve_host'] = 'tls://%h:4190';
$config['managesieve_conn_options'] = $tls_options;
$config['managesieve_mbox_encoding'] = 'UTF-8';
// The server accepts high-bit body octets only with BODY=8BITMIME; Roundcube
// sends 8bit text without that MAIL parameter, so encode the text as 7-bit.
$config['force_7bit'] = true;
