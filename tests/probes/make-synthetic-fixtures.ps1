$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression

$folder = Join-Path ([IO.Path]::GetTempPath()) ('acm-synthetic-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $folder | Out-Null
$encoding = [Text.UTF8Encoding]::new($false)
$id = '68fad58f-a70d-438a-9410-f6aa1722f306'
$sample = @{
    id = $id
    title = 'Synthetic ChatGPT development conversation'
    current_node = 'user'
    mapping = @{
        user = @{
            parent = $null
            message = @{
                author = @{ role = 'user' }
                content = @{ parts = @('How can I debug a failing TypeScript test?') }
            }
        }
    }
}

$zipPath = Join-Path $folder 'chatgpt-synthetic.zip'
$stream = [IO.File]::Open($zipPath, [IO.FileMode]::CreateNew)
try {
    $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $writer = [IO.StreamWriter]::new($archive.CreateEntry('conversations.json').Open(), $encoding)
        try {
            $writer.Write((ConvertTo-Json -InputObject @($sample) -Depth 10 -Compress))
        } finally {
            $writer.Dispose()
        }
    } finally {
        $archive.Dispose()
    }
} finally {
    $stream.Dispose()
}

$rollout = @(
    (@{ type = 'session_meta'; payload = @{ id = $id } } | ConvertTo-Json -Depth 6 -Compress)
    (@{ type = 'response_item'; payload = @{
        type = 'message'
        role = 'user'
        content = @(@{ type = 'input_text'; text = 'Debug a failing Git workflow using the build log.' })
    } } | ConvertTo-Json -Depth 6 -Compress)
)
$rolloutPath = Join-Path $folder ('rollout-synthetic-' + $id + '.jsonl')
[IO.File]::WriteAllLines($rolloutPath, [string[]]$rollout, $encoding)
$zipPath
$rolloutPath
