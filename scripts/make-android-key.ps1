<#
.SYNOPSIS
Makes the Android release signing key (docs/release.md) and prepares the text for the GitHub secret.

.DESCRIPTION
Run it in PowerShell on your own machine. keytool asks for the password itself, so the password is
never on a command line, in a file or in this script's output. The key is written outside the
repository, and an existing key is never overwritten.

.PARAMETER OutDir
Where the key goes. Default: mfa-provider-keys in your user folder. Back it up offline.

.PARAMETER CheckOnly
Only find keytool and say where it is.
#>
param(
    [string]$OutDir = (Join-Path $env:USERPROFILE "mfa-provider-keys"),
    [switch]$CheckOnly
)

$ErrorActionPreference = "Stop"
$Alias = "mfa-provider"
$KeystoreName = "release.jks"

function Find-Keytool {
    $candidates = @(
        "$env:ProgramFiles\Android\Android Studio\jbr\bin\keytool.exe",
        "${env:ProgramFiles(x86)}\Android\Android Studio\jbr\bin\keytool.exe",
        "$env:LOCALAPPDATA\Programs\Android Studio\jbr\bin\keytool.exe"
    )
    if ($env:JAVA_HOME) { $candidates += Join-Path $env:JAVA_HOME "bin\keytool.exe" }
    $found = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if ($found) { return $found }
    $onPath = Get-Command keytool -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    throw "keytool not found. Install a JDK or Android Studio, or set JAVA_HOME."
}

function Assert-OutsideRepository([string]$directory) {
    $repository = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
    $target = [IO.Path]::GetFullPath($directory)
    if ($target.StartsWith($repository, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Choose a folder outside the repository ($repository): a key must never be committed."
    }
}

$keytool = Find-Keytool
Write-Host "keytool: $keytool"
if ($CheckOnly) { return }

Assert-OutsideRepository $OutDir
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$keystore = Join-Path $OutDir $KeystoreName
if (Test-Path $keystore) { throw "$keystore already exists. It is never overwritten: move it away on purpose if you really want a new key." }

Write-Host ""
Write-Host "ONE password protects everything: the file $KeystoreName and the key '$Alias' inside it."
Write-Host "(A modern PKCS12 key store cannot have two: Java ignores a separate key password, so a second"
Write-Host " password would add no security. Make this one long and random, from your password manager.)"
Write-Host ""
Write-Host "keytool will now ask:"
Write-Host "  'Enter keystore password'     choose the password, a long one"
Write-Host "  'Re-enter new password'       the same again, to avoid a typo"
Write-Host "  'Enter key password for <$Alias>'  (if it asks) press RETURN: it must be the same"
Write-Host ""
Write-Host "If this key or its password is lost, installed copies can never be updated."
Write-Host ""
& $keytool -genkeypair -v -keystore $keystore -alias $Alias -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=MFA Provider, O=area51"
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $keystore)) { throw "keytool did not make the key." }

$base64File = Join-Path $OutDir "release.jks.base64.txt"
[Convert]::ToBase64String([IO.File]::ReadAllBytes($keystore)) | Set-Content -Path $base64File -NoNewline
Get-Content -Raw $base64File | Set-Clipboard

Write-Host ""
Write-Host "Done. Your key: $keystore"
Write-Host ""
Write-Host "Next, in the GitHub repository: Settings, Environments, the Environment named release (docs/release.md, step 3)."
Write-Host "Add these as Environment secrets, not as repository secrets:"
Write-Host "  ANDROID_KEYSTORE_BASE64    paste now: it is on your clipboard (also in $base64File)"
Write-Host "  ANDROID_KEYSTORE_PASSWORD  the password you just chose (for the file $KeystoreName)"
Write-Host "  ANDROID_KEY_ALIAS          $Alias (the name of the key, not a password)"
Write-Host "  ANDROID_KEY_PASSWORD       the SAME password again (for the key '$Alias'; one password covers both)"
Write-Host ""
Write-Host "Google's pepk tool asks for the same two things, in this order: 'keystore password' (the file), then"
Write-Host "'key password' for $Alias. Enter the same password both times."
Write-Host ""
Write-Host "Afterwards: empty the clipboard (Set-Clipboard `$null), delete $base64File, and back up $keystore offline."
Write-Host "To see the key's fingerprints (Google Play asks for them): & `"$keytool`" -list -v -keystore `"$keystore`" -alias $Alias"
