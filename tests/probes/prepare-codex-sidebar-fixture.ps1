$ErrorActionPreference = 'Stop'

# Stage transcripts for an isolated Windows profile. Never open a live Codex home.
$root = Join-Path ([IO.Path]::GetTempPath()) ('acm-sidebar-' + [Guid]::NewGuid().ToString('N'))
$fixtureHome = Join-Path $root 'fixture-home'
$project = Join-Path $root 'synthetic-project'
$now = [DateTimeOffset]::Now
$day = $now.ToString('yyyy/MM/dd', [Globalization.CultureInfo]::InvariantCulture)
$sessions = Join-Path (Join-Path $fixtureHome 'sessions') $day
New-Item -ItemType Directory -Path $sessions, $project -Force | Out-Null
$encoding = [Text.UTF8Encoding]::new($false)

$threads = foreach ($label in @('Synthetic sidebar target', 'Synthetic sidebar anchor', 'Synthetic sidebar untouched')) {
    $id = [Guid]::NewGuid().ToString()
    $timestamp = $now.ToUniversalTime().ToString('o')
    $stamp = $now.ToString('yyyy-MM-ddTHH-mm-ss', [Globalization.CultureInfo]::InvariantCulture)
    $file = Join-Path $sessions "rollout-$stamp-$id.jsonl"
    $records = @(
        @{ timestamp = $timestamp; type = 'session_meta'; payload = @{
            id = $id
            session_id = $id
            timestamp = $timestamp
            cwd = $project
            originator = 'codex'
            cli_version = '0.172.0'
            source = 'cli'
            model_provider = 'openai'
        } }
        @{ timestamp = $timestamp; type = 'response_item'; payload = @{
            type = 'message'
            role = 'user'
            content = @(@{ type = 'input_text'; text = $label })
        } }
        @{ timestamp = $timestamp; type = 'event_msg'; payload = @{
            type = 'user_message'
            message = $label
            kind = 'plain'
        } }
    )
    $lines = @($records | ForEach-Object { ConvertTo-Json -InputObject $_ -Depth 8 -Compress })
    [IO.File]::WriteAllLines($file, [string[]]$lines, $encoding)
    [pscustomobject]@{ title = $label; id = $id; sha256 = (Get-FileHash -LiteralPath $file).Hash }
}

$manifest = [pscustomobject]@{
    fixtureHome = $fixtureHome
    project = $project
    threads = @($threads)
}
$json = ConvertTo-Json -InputObject $manifest -Depth 5
[IO.File]::WriteAllText((Join-Path $root 'manifest.json'), $json, $encoding)
$json
