# Gera o pacote portátil do Windows (issue #14, D57):
#   target\pacote\pii-veil-<versão>-windows-x64.zip
# com pii-veil-app.exe, pii-veil.exe, LEIA-ME.txt e exemplos\.
#
# Uso, na raiz do repositório (Windows PowerShell 5.1 ou PowerShell 7):
#   powershell -ExecutionPolicy Bypass -File empacotamento\empacotar.ps1
#
# Requer o mesmo ambiente do desenvolvimento: Rust (rust-toolchain.toml) e o
# Visual Studio Build Tools com o Windows SDK (link.exe e rc.exe).

$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

$versao = (Select-String -Path 'crates\app\Cargo.toml' -Pattern '^version = "(.+)"$').Matches[0].Groups[1].Value
$nome = "pii-veil-$versao-windows-x64"
$saida = Join-Path $raiz 'target\pacote'
$pasta = Join-Path $saida $nome
$zip = Join-Path $saida "$nome.zip"

# --locked: usa exatamente as versões do Cargo.lock.
cargo build --release --locked -p pii-veil-app -p pii-veil-cli
if ($LASTEXITCODE -ne 0) { throw "cargo build falhou ($LASTEXITCODE)" }

if (Test-Path $pasta) { Remove-Item -Recurse -Force $pasta }
if (Test-Path $zip) { Remove-Item -Force $zip }
New-Item -ItemType Directory -Force (Join-Path $pasta 'exemplos') | Out-Null

Copy-Item 'target\release\pii-veil-app.exe', 'target\release\pii-veil.exe' $pasta
# Só os exemplos fictícios versionados (receitas e CSVs de exemplo).
Copy-Item 'exemplos\receita-*.toml', 'exemplos\pacientes.csv', 'exemplos\exames.csv' (Join-Path $pasta 'exemplos')

# LEIA-ME em UTF-8 com BOM e CRLF, para o Bloco de Notas antigo do Windows 10.
$leiame = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'LEIA-ME.txt'), [Text.Encoding]::UTF8)
$leiame = $leiame.Replace('{versao}', $versao).Replace("`r`n", "`n").Replace("`n", "`r`n")
[IO.File]::WriteAllText((Join-Path $pasta 'LEIA-ME.txt'), $leiame, (New-Object Text.UTF8Encoding $true))

# Entradas com "/" (o CreateFromDirectory do Windows PowerShell 5.1 grava "\", que
# outras ferramentas de zip não entendem como pasta).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$arquivo = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
try {
    Get-ChildItem -Recurse -File $pasta | Sort-Object FullName | ForEach-Object {
        $entrada = "$nome/" + $_.FullName.Substring($pasta.Length + 1).Replace('\', '/')
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $_.FullName, $entrada, [IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
} finally {
    $arquivo.Dispose()
}

$tamanho = [math]::Round((Get-Item $zip).Length / 1MB, 1)
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash
Write-Host ""
Write-Host "Pacote: $zip ($tamanho MB)"
Write-Host "SHA-256: $hash"
