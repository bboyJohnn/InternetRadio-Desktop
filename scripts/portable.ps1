# Run in Windows PowerShell or pwsh with the MSVC Rust toolchain and Windows SDK.
[CmdletBinding()]
param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\target\portable'))
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$output = [System.IO.Path]::GetFullPath($OutputDirectory)
$triple = 'x86_64-pc-windows-msvc'
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $root
try {
    $metadata = cargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
    $version = $metadata.packages[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Use a numeric release version.' }
    $target = [System.IO.Path]::GetFullPath($metadata.target_directory)
    $resource = Join-Path $target 'radio-portable.res'
    $source = Join-Path $target 'radio-portable.rc'
    [void][System.IO.Directory]::CreateDirectory($target)
    $rc = (Get-Command rc.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
    if (!$rc) {
        $base = [Environment]::GetFolderPath('ProgramFilesX86')
        $rc = Get-ChildItem -Path (Join-Path $base 'Windows Kits\10\bin\10.*\x64\rc.exe') |
            Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (!$rc) { throw 'Windows SDK resource compiler (rc.exe) was not found.' }
    $numbers = $version.Replace('.', ',') + ',0'
    @"
1 ICON "assets/icon.ico"
1 VERSIONINFO
FILEVERSION $numbers
PRODUCTVERSION $numbers
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "bboyJohnn"
      VALUE "FileDescription", "Internet Radio Desktop"
      VALUE "FileVersion", "$version"
      VALUE "OriginalFilename", "InternetRadio.exe"
      VALUE "ProductName", "Internet Radio Desktop"
      VALUE "ProductVersion", "$version"
      VALUE "LegalCopyright", "Copyright (c) 2026 bboyJohnn"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"@ | Set-Content -LiteralPath $source -Encoding ascii
    & $rc /nologo /fo $resource $source
    if ($LASTEXITCODE) { throw 'Resource compilation failed.' }

    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        # The last matching prefix wins. Keep generated source paths private too.
        "--remap-path-prefix=$env:USERPROFILE=home",
        "--remap-path-prefix=$root=.",
        "--remap-path-prefix=$target=target"
    ) -join [char]31
    cargo rustc --release --locked --target $triple --bin internet-radio -- -C "link-arg=$resource"
    if ($LASTEXITCODE) { throw 'Rust release build failed.' }

    $exe = Join-Path $target "$triple\release\internet-radio.exe"
    if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version) {
        throw 'Executable version mismatch.'
    }
    # Always stage in a fresh directory so an existing Data folder cannot enter the ZIP.
    $stage = Join-Path $target ('package-' + [guid]::NewGuid().ToString('N'))
    $app = Join-Path $stage 'InternetRadio-Portable'
    [void][System.IO.Directory]::CreateDirectory($app)
    [void][System.IO.Directory]::CreateDirectory($output)
    Copy-Item -LiteralPath $exe -Destination (Join-Path $app 'InternetRadio.exe')
    Copy-Item -LiteralPath 'LICENSE','NOTICE.txt','scripts\START-HERE.txt' -Destination $app
    $credits = Join-Path $app 'assets'
    [void][System.IO.Directory]::CreateDirectory($credits)
    Copy-Item -LiteralPath 'assets\lucide-LICENSE.txt','assets\genre-images-credits.txt','assets\flag-credits.txt' -Destination $credits
    Set-Content -LiteralPath (Join-Path $app 'portable.flag') -Encoding ascii -Value 'Keep this file beside InternetRadio.exe for portable mode.'
    $name = 'InternetRadio-Portable-Windows-x64.zip'
    $zip = Join-Path $output $name
    Compress-Archive -LiteralPath $app -DestinationPath $zip -CompressionLevel Optimal -Force
    $sha = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii -Value "$sha  $name"
    Write-Output "Internet Radio $version  |  $zip  |  SHA256 $sha"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
