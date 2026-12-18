# Run on Windows with access to localhost's administrative share for TEMP's drive.
# Set HELM_CLI_BIN to an existing native CLI build for this source revision.
$ErrorActionPreference = 'Stop'
$cli = $env:HELM_CLI_BIN
if (-not $cli) {
    $cli = Join-Path $PSScriptRoot '../../../../target/debug/helm-cli.exe'
}
$cli = (Get-Item -LiteralPath $cli).FullName

function Invoke-Workspace($destination, $state, [scriptblock]$makeDirectives) {
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $cli
    $start.Arguments = "workspace --root `"$destination`" --no-auto-reconnect"
    foreach ($store in @('settings', 'session', 'connections', 'suggestions', 'hotlist', 'saved-searches')) {
        $file = Join-Path $state "$store.toml"
        $start.Arguments += " --$store-store `"$file`""
    }
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stderr = $child.StandardError.ReadToEndAsync()
        $child.StandardInput.WriteLine('query destination left')
        $capture = $child.StandardOutput.ReadLineAsync()
        if (-not $capture.Wait(15000) -or $capture.Result -notlike 'destination: *') {
            throw 'The CLI did not return a captured destination.'
        }
        $address = $capture.Result.Substring('destination: '.Length) | ConvertFrom-Json
        $stdout = $child.StandardOutput.ReadToEndAsync()
        foreach ($directive in (& $makeDirectives $address)) {
            $child.StandardInput.WriteLine($directive)
        }
        $child.StandardInput.Close()
        if (-not $child.WaitForExit(30000)) { throw 'helm-cli workspace timed out.' }
        if ($child.ExitCode -ne 0) {
            throw "helm-cli exited $($child.ExitCode). $($stderr.Result) $($stdout.Result)"
        }
        $stdout.Result -split '\r?\n'
    } finally {
        if (-not $child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

function New-Import($destination, [string[]]$sources) {
    @{ ImportFiles = @{
        destination = $destination
        sources = $sources
        intent = 'Copy'
        conflict = 'Fail'
        error = 'Stop'
    } } | ConvertTo-Json -Compress -Depth 8
}

$temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$volume = [IO.Path]::GetPathRoot($temp)
if ($volume -notmatch '^([A-Za-z]):\\$') {
    throw 'The fixture needs TEMP on a local Windows drive.'
}
$share = '\\localhost\' + $Matches[1] + '$\'
$root = Join-Path $temp ('helm-unc-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $source = Join-Path $root 'sample file.zip'
    $payload = Join-Path $root 'payload.txt'
    [IO.File]::WriteAllText($payload, "Helm UNC fixture $([guid]::NewGuid())")
    Compress-Archive -LiteralPath $payload -DestinationPath $source
    $standard = $share + $source.Substring($volume.Length)
    $extended = '\\?\UNC\' + $standard.Substring(2)
    $original = (Get-FileHash -LiteralPath $source).Hash
    if ((Get-FileHash -LiteralPath $standard).Hash -ne $original) {
        throw 'The loopback SMB share did not expose the exact fixture.'
    }

    foreach ($case in @('refused', 'standard', 'extended')) {
        $destination = Join-Path $root $case
        $state = Join-Path $root ("$case-state")
        New-Item -ItemType Directory -Path $destination, $state | Out-Null
        $copied = Join-Path $destination (Split-Path -Leaf $source)

        if ($case -eq 'refused') {
            $dotSegment = (Split-Path -Parent $standard) + '\.\' + (Split-Path -Leaf $source)
            $invalid = @($dotSegment, '\\.\pipe\helm-unc-fixture', 'file:///helm-unc-fixture.zip')
            $refusals = @(Invoke-Workspace $destination $state {
                param($address)
                foreach ($path in $invalid) {
                    'command-refused ' + (New-Import $address @($standard, $path))
                }
                'query-api "Jobs"'
            })
            if (@($refusals -match '^command-refused: \{"kind":"InvalidArguments"').Count -ne $invalid.Count -or
                $refusals -notcontains 'result: {"Jobs":[]}' -or
                @(Get-ChildItem -LiteralPath $destination -Force).Count -ne 0 -or
                (Get-FileHash -LiteralPath $source).Hash -ne $original) {
                throw "Malformed imports must refuse without queue entries or destination files. Output: $($refusals -join ' ')"
            }
            Write-Output 'Dot segment, device path and URL refused with an empty queue and unchanged files'
            continue
        }

        $valid = if ($case -eq 'standard') { $standard } else { $extended }
        $result = @(Invoke-Workspace $destination $state {
            param($address)
            'command ' + (New-Import $address @($valid))
        })
        if (-not ($result -match 'JobQueued')) { throw "The $case path did not queue a copy." }
        if ((Get-FileHash -LiteralPath $copied).Hash -ne $original -or
            (Get-FileHash -LiteralPath $source).Hash -ne $original) {
            throw "The $case copy must match the original and preserve the source."
        }
        Write-Output "$case UNC copy and unchanged source SHA-256 $original"
    }
    Write-Output 'Windows UNC import verified'
} finally {
    # Remove only the unique directory created under the resolved temp root above.
    $resolved = (Resolve-Path -LiteralPath $root).ProviderPath
    if ($resolved -eq $root -and (Split-Path -Parent $resolved) -eq $temp.TrimEnd('\')) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
